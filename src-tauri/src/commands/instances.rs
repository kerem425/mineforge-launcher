//! Profil (instance) yönetimi.
//!
//! Her profil `<app_data_dir>/instances/<id>/` altında izole bir klasör yapısına
//! sahiptir (`mods`, `resourcepacks`, `shaderpacks`, `config`, `saves`).
//! Profil listesi `instances.json` dosyasında kalıcı tutulur.
//!
//! Tüm dosya işlemleri async (`tokio::fs`), yazma **atomik** (`.part` → rename).

use std::path::PathBuf;

use serde::Deserialize;
use tauri::{AppHandle, Manager};

use crate::commands::installer::{instance_dir, is_safe_id, prepare_instance_dirs};
use crate::error::{AppError, AppResult};
use crate::models::mods::{
    base_mod_name, display_mod_name, is_disabled_jar, is_mod_file, InstalledMod, DISABLED_SUFFIX,
};
use crate::models::{CrashReport, Instance, InstanceStore, LoaderKind, INSTANCE_SUB_DIRS};

const STORE_FILE: &str = "instances.json";

/// `<app_data_dir>/instances.json`
fn store_path(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Config(format!("Uygulama veri dizini bulunamadı: {err}")))?;

    Ok(dir.join(STORE_FILE))
}

/// `instances.json` dosyasını okur (yoksa boş liste).
///
/// Bozuk dosya uygulamayı kilitlemez: bozuk içerik `.bak` olarak saklanır ve
/// boş listeyle devam edilir.
pub async fn load_instances(app: &AppHandle) -> AppResult<InstanceStore> {
    let path = store_path(app)?;

    if !tokio::fs::try_exists(&path).await.unwrap_or(false) {
        return Ok(InstanceStore::default());
    }

    let bytes = tokio::fs::read(&path).await?;

    match serde_json::from_slice::<InstanceStore>(&bytes) {
        Ok(store) => Ok(store),
        Err(_) => {
            let backup = path.with_extension("json.bak");
            let _ = tokio::fs::rename(&path, &backup).await;
            Ok(InstanceStore::default())
        }
    }
}

/// `instances.json` dosyasını atomik olarak yazar.
pub async fn save_instances(app: &AppHandle, store: &InstanceStore) -> AppResult<()> {
    let path = store_path(app)?;

    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let json = serde_json::to_vec_pretty(store)?;
    let part = path.with_extension("json.part");

    tokio::fs::write(&part, json).await?;

    if let Err(err) = tokio::fs::rename(&part, &path).await {
        let _ = tokio::fs::remove_file(&part).await;
        return Err(err.into());
    }

    Ok(())
}

/// Profil listesini döndürür (son oynanan en üstte).
#[tauri::command]
pub async fn instances_list(app: AppHandle) -> AppResult<Vec<Instance>> {
    let mut store = load_instances(&app).await?;

    store.instances.sort_by(|a, b| {
        b.last_played_at
            .as_deref()
            .unwrap_or("")
            .cmp(a.last_played_at.as_deref().unwrap_or(""))
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    Ok(store.instances)
}

/// `instances_create` parametreleri.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInstanceArgs {
    pub name: String,
    pub mc_version: String,
    /// Verilmezse `settings.json → memoryMb` (yoksa 4096) kullanılır.
    #[serde(default)]
    pub memory_mb: Option<u32>,
    /// Başlangıç belleği (`-Xms`); verilmezse profil varsayılanında kalır.
    #[serde(default)]
    pub min_memory_mb: Option<u32>,
    #[serde(default)]
    pub java_path: Option<String>,
}

/// Yeni profil oluşturur ve izole klasör yapısını hazırlar.
///
/// Frontend: `invoke("instances_create", { args: { name, mcVersion, memoryMb, minMemoryMb } })`
///
/// `memoryMb` gönderilmezse global ayar (`settings.json`) kullanılır; böylece
/// Ayarlar sayfasındaki RAM tercihi yeni profillere de uygulanır.
#[tauri::command]
pub async fn instances_create(app: AppHandle, args: CreateInstanceArgs) -> AppResult<Instance> {
    let memory_mb = match args.memory_mb {
        Some(value) => value,
        None => crate::commands::settings::default_memory_mb(&app).await,
    };

    let instance = create_instance_internal(
        &app,
        &args.name,
        &args.mc_version,
        LoaderKind::Vanilla,
        None,
        memory_mb,
        args.java_path.as_deref(),
    )
    .await?;

    match args.min_memory_mb {
        Some(min_memory) => set_min_memory(&app, &instance.id, min_memory).await,
        None => Ok(instance),
    }
}

/// Profilin başlangıç belleğini (`-Xms`) günceller.
///
/// Değer `256..=memoryMb` aralığına kırpılır: başlangıç belleği ayrılan
/// maksimumu asla aşmamalıdır.
async fn set_min_memory(
    app: &AppHandle,
    instance_id: &str,
    min_memory: u32,
) -> AppResult<Instance> {
    let mut store = load_instances(app).await?;

    let instance = store
        .instances
        .iter_mut()
        .find(|instance| instance.id == instance_id)
        .ok_or_else(|| AppError::NotFound(format!("Profil bulunamadı: {instance_id}")))?;

    let max = instance.memory_mb;
    instance.min_memory_mb = Some(min_memory.clamp(256, max));

    let updated = instance.clone();
    save_instances(app, &store).await?;

    Ok(updated)
}

/// Profil kaydını oluşturur (komut dışından da kullanılır: `.mrpack` içe aktarma).
///
/// Ad doğrulaması, aynı adlı profil kontrolü, izole klasör hazırlığı ve
/// `instances.json` yazımı burada tek yerde toplanır.
pub async fn create_instance_internal(
    app: &AppHandle,
    name: &str,
    mc_version: &str,
    loader: LoaderKind,
    loader_version: Option<String>,
    memory_mb: u32,
    java_path: Option<&str>,
) -> AppResult<Instance> {
    let name = name.trim().to_string();
    let mc_version = mc_version.trim().to_string();

    if name.len() < 2 || name.len() > 48 {
        return Err(AppError::Config(
            "Profil adı 2-48 karakter arasında olmalıdır.".to_string(),
        ));
    }

    if !is_safe_id(&mc_version) {
        return Err(AppError::Config(format!(
            "Geçersiz sürüm kimliği: {mc_version}"
        )));
    }

    let mut store = load_instances(app).await?;

    // Aynı adla ikinci profil oluşturulmasın (kullanıcı karışmasın).
    if store
        .instances
        .iter()
        .any(|instance| instance.name.eq_ignore_ascii_case(&name))
    {
        return Err(AppError::Config(format!(
            "Bu adda bir profil zaten var: {name}"
        )));
    }

    let mut instance = Instance::new(&name, &mc_version);
    instance.loader = loader;
    instance.loader_version = loader_version.filter(|version| !version.trim().is_empty());
    instance.memory_mb = memory_mb.clamp(1024, 32_768);
    instance.java_path = java_path
        .map(|path| path.trim().to_string())
        .filter(|path| !path.is_empty());

    let instance_path = instance_dir(app, &instance.id)?;
    prepare_instance_dirs(&instance_path).await?;
    instance.game_dir = instance_path.to_string_lossy().to_string();

    store.instances.push(instance.clone());
    save_instances(app, &store).await?;

    Ok(instance)
}

/// Profili ve tüm dosyalarını siler.
///
/// Frontend: `invoke("instances_delete", { instanceId })`
#[tauri::command]
pub async fn instances_delete(app: AppHandle, instance_id: String) -> AppResult<()> {
    if !is_safe_id(&instance_id) {
        return Err(AppError::Config(format!(
            "Geçersiz profil kimliği: {instance_id}"
        )));
    }

    let mut store = load_instances(&app).await?;
    let before = store.instances.len();

    store
        .instances
        .retain(|instance| instance.id != instance_id);

    if store.instances.len() == before {
        return Err(AppError::NotFound(format!(
            "Profil bulunamadı: {instance_id}"
        )));
    }

    save_instances(&app, &store).await?;

    // Klasör silinemezse profil kaydı yine de kaldırılmış olur.
    let dir = instance_dir(&app, &instance_id)?;
    let _ = tokio::fs::remove_dir_all(&dir).await;

    Ok(())
}

/// Profil ayarlarını günceller (bellek / başlangıç belleği / Java yolu).
#[tauri::command]
pub async fn instances_update_settings(
    app: AppHandle,
    instance_id: String,
    memory_mb: Option<u32>,
    min_memory_mb: Option<u32>,
    java_path: Option<String>,
) -> AppResult<Instance> {
    let mut store = load_instances(&app).await?;

    let instance = store
        .instances
        .iter_mut()
        .find(|instance| instance.id == instance_id)
        .ok_or_else(|| AppError::NotFound(format!("Profil bulunamadı: {instance_id}")))?;

    if let Some(memory) = memory_mb {
        instance.memory_mb = memory.clamp(1024, 32_768);
    }

    if let Some(min_memory) = min_memory_mb {
        // Başlangıç belleği, ayrılan maksimumu asla aşmamalı.
        let max = instance.memory_mb;
        instance.min_memory_mb = Some(min_memory.clamp(256, max));
    }

    if let Some(java) = java_path {
        instance.java_path = (!java.trim().is_empty()).then_some(java);
    }

    let updated = instance.clone();
    save_instances(&app, &store).await?;

    Ok(updated)
}

/// Profil klasörünü (veya `mods`/`saves`/`config` gibi bir alt klasörünü)
/// sistem dosya yöneticisinde açar.
///
/// Frontend: `invoke("instances_open_folder", { instanceId, subDir })`
#[tauri::command]
pub async fn instances_open_folder(
    app: AppHandle,
    instance_id: String,
    sub_dir: Option<String>,
) -> AppResult<String> {
    if !is_safe_id(&instance_id) {
        return Err(AppError::Config(format!(
            "Geçersiz profil kimliği: {instance_id}"
        )));
    }

    let mut target = instance_dir(&app, &instance_id)?;

    if !tokio::fs::try_exists(&target).await.unwrap_or(false) {
        return Err(AppError::NotFound(format!(
            "Profil klasörü bulunamadı: {}",
            target.display()
        )));
    }

    if let Some(sub) = sub_dir.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        // Yalnızca izin verilen alt klasörler açılabilir (yol geçişi koruması).
        if !INSTANCE_SUB_DIRS.contains(&sub) {
            return Err(AppError::Config(format!(
                "Geçersiz alt klasör: {sub}. İzin verilenler: {}",
                INSTANCE_SUB_DIRS.join(", ")
            )));
        }

        target = target.join(sub);
        tokio::fs::create_dir_all(&target).await?;
    }

    open_in_file_manager(&target).await?;

    Ok(target.to_string_lossy().to_string())
}

/// Platformun dosya yöneticisini verilen dizinle açar.
async fn open_in_file_manager(path: &PathBuf) -> AppResult<()> {
    #[cfg(target_os = "windows")]
    let (program, args): (&str, Vec<String>) =
        ("explorer.exe", vec![path.to_string_lossy().to_string()]);

    #[cfg(target_os = "macos")]
    let (program, args): (&str, Vec<String>) = ("open", vec![path.to_string_lossy().to_string()]);

    #[cfg(all(unix, not(target_os = "macos")))]
    let (program, args): (&str, Vec<String>) =
        ("xdg-open", vec![path.to_string_lossy().to_string()]);

    let mut command = tokio::process::Command::new(program);
    command
        .args(&args)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());

    command
        .spawn()
        .map_err(|err| AppError::Process(format!("Dosya yöneticisi açılamadı: {err}")))?;

    Ok(())
}

/// `last_played_at` alanını şimdiye ayarlar (oyun başlatıldığında çağrılır).
pub async fn touch_last_played(app: &AppHandle, instance_id: &str) -> AppResult<()> {
    let mut store = load_instances(app).await?;

    if let Some(instance) = store
        .instances
        .iter_mut()
        .find(|instance| instance.id == instance_id)
    {
        instance.last_played_at = Some(chrono::Utc::now().to_rfc3339());
        save_instances(app, &store).await?;
    }

    Ok(())
}

/// Profil için hazırlanan izole alt klasör adları (UI bilgisi).
#[tauri::command]
pub fn instances_sub_dirs() -> Vec<&'static str> {
    INSTANCE_SUB_DIRS.to_vec()
}

/* ------------------------------ Kurulu modlar ----------------------------- */

/// `mods/` dizini: `<instances>/<id>/mods`.
fn mods_dir(app: &AppHandle, instance_id: &str) -> AppResult<PathBuf> {
    Ok(instance_dir(app, instance_id)?.join("mods"))
}

/// Dosya adı güvenli mi? (yol geçişi / ayırıcı / sürücü harfi yasak)
///
/// `mods/` içindeki tek bir dosyayı hedeflediğimiz için yalnızca düz dosya adı
/// kabul edilir: ayırıcı (`/`, `\`), `..`, `:` ve kontrol karakterleri reddedilir.
pub(crate) fn is_safe_file_name(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 200
        && !value.contains("..")
        && !value.contains('/')
        && !value.contains('\\')
        && !value.contains(':')
        && !value.chars().any(|c| c.is_control())
}

/// Profilin `mods/` klasöründeki modları listeler (`.jar` ve `.jar.disabled`).
///
/// Sıralama: etkin modlar önce, sonra mod adına göre alfabetik.
///
/// Frontend: `invoke("instances_list_mods", { instanceId })`
#[tauri::command]
pub async fn instances_list_mods(
    app: AppHandle,
    instance_id: String,
) -> AppResult<Vec<InstalledMod>> {
    if !is_safe_id(&instance_id) {
        return Err(AppError::Config(format!(
            "Geçersiz profil kimliği: {instance_id}"
        )));
    }

    let dir = mods_dir(&app, &instance_id)?;

    if !tokio::fs::try_exists(&dir).await.unwrap_or(false) {
        return Ok(Vec::new());
    }

    let mut entries = tokio::fs::read_dir(&dir).await?;
    let mut mods: Vec<InstalledMod> = Vec::new();

    while let Some(entry) = entries.next_entry().await? {
        let file_name = entry.file_name().to_string_lossy().to_string();

        if !is_mod_file(&file_name) {
            continue;
        }

        let metadata = match entry.metadata().await {
            Ok(metadata) if metadata.is_file() => metadata,
            _ => continue,
        };

        let enabled = !is_disabled_jar(&file_name);
        let base = base_mod_name(&file_name).to_string();
        let modified_at = metadata
            .modified()
            .ok()
            .map(|time| chrono::DateTime::<chrono::Utc>::from(time).to_rfc3339());

        mods.push(InstalledMod {
            mod_name: display_mod_name(&base),
            base_name: base,
            file_name,
            size: metadata.len(),
            enabled,
            modified_at,
        });
    }

    mods.sort_by(|a, b| {
        b.enabled
            .cmp(&a.enabled)
            .then_with(|| a.mod_name.to_lowercase().cmp(&b.mod_name.to_lowercase()))
            .then_with(|| a.file_name.cmp(&b.file_name))
    });

    Ok(mods)
}

/// Modu etkinleştirir / devre dışı bırakır (`.jar` ↔ `.jar.disabled`).
///
/// Diskteki dosya adı `file_name` ile verilir (`.disabled` dahil). Hedef ad
/// zaten varsa Türkçe hata döner (üzerine yazılmaz).
///
/// Frontend: `invoke("mods_toggle_mod", { instanceId, fileName, enabled })`
#[tauri::command]
pub async fn mods_toggle_mod(
    app: AppHandle,
    instance_id: String,
    file_name: String,
    enabled: bool,
) -> AppResult<InstalledMod> {
    if !is_safe_id(&instance_id) {
        return Err(AppError::Config(format!(
            "Geçersiz profil kimliği: {instance_id}"
        )));
    }

    if !is_safe_file_name(&file_name) || !is_mod_file(&file_name) {
        return Err(AppError::Config(format!(
            "Geçersiz mod dosyası adı: {file_name}"
        )));
    }

    let dir = mods_dir(&app, &instance_id)?;
    let source = dir.join(&file_name);

    if !tokio::fs::try_exists(&source).await.unwrap_or(false) {
        return Err(AppError::NotFound(format!(
            "Mod dosyası bulunamadı: {file_name}"
        )));
    }

    let base = base_mod_name(&file_name).to_string();
    let target_name = if enabled {
        base.clone()
    } else {
        format!("{base}{DISABLED_SUFFIX}")
    };

    if target_name != file_name {
        let target = dir.join(&target_name);

        if tokio::fs::try_exists(&target).await.unwrap_or(false) {
            return Err(AppError::Config(format!(
                "Hedef dosya zaten var: {target_name}. Önce mevcut kopyayı kaldırın."
            )));
        }

        tokio::fs::rename(&source, &target).await?;
    }

    let metadata = tokio::fs::metadata(dir.join(&target_name)).await?;
    let modified_at = metadata
        .modified()
        .ok()
        .map(|time| chrono::DateTime::<chrono::Utc>::from(time).to_rfc3339());

    Ok(InstalledMod {
        mod_name: display_mod_name(&base),
        base_name: base,
        file_name: target_name,
        size: metadata.len(),
        enabled,
        modified_at,
    })
}

/// Mod dosyasını `mods/` klasöründen siler.
///
/// Frontend: `invoke("mods_delete_mod", { instanceId, fileName })`
#[tauri::command]
pub async fn mods_delete_mod(
    app: AppHandle,
    instance_id: String,
    file_name: String,
) -> AppResult<()> {
    if !is_safe_id(&instance_id) {
        return Err(AppError::Config(format!(
            "Geçersiz profil kimliği: {instance_id}"
        )));
    }

    if !is_safe_file_name(&file_name) || !is_mod_file(&file_name) {
        return Err(AppError::Config(format!(
            "Geçersiz mod dosyası adı: {file_name}"
        )));
    }

    let path = mods_dir(&app, &instance_id)?.join(&file_name);

    if !tokio::fs::try_exists(&path).await.unwrap_or(false) {
        return Err(AppError::NotFound(format!(
            "Mod dosyası bulunamadı: {file_name}"
        )));
    }

    tokio::fs::remove_file(&path).await?;

    Ok(())
}

/* ---------------------------- Çökme raporları ----------------------------- */

/// Çökme kartında gösterilecek önizleme satırı sayısı.
const CRASH_PREVIEW_LINES: usize = 20;

/// `crash-reports/*.txt` içeriğinden özet üretir (saf, test edilebilir).
fn build_crash_report(
    file_name: String,
    path: PathBuf,
    modified_at: Option<String>,
    size: u64,
    content: &str,
) -> CrashReport {
    let preview: Vec<String> = content
        .lines()
        .take(CRASH_PREVIEW_LINES)
        .map(str::to_string)
        .collect();

    CrashReport {
        file_name,
        path: path.to_string_lossy().to_string(),
        modified_at,
        size,
        preview,
        line_count: content.lines().count(),
    }
}

/// Profildeki en yeni `crash-reports/*.txt` dosyasını okur.
///
/// Rapor yoksa `None` döner (hata değildir — oyun hiç çökmemiş olabilir).
///
/// Frontend: `invoke("instances_read_crash_report", { instanceId })`
#[tauri::command]
pub async fn instances_read_crash_report(
    app: AppHandle,
    instance_id: String,
) -> AppResult<Option<CrashReport>> {
    if !is_safe_id(&instance_id) {
        return Err(AppError::Config(format!(
            "Geçersiz profil kimliği: {instance_id}"
        )));
    }

    let dir = instance_dir(&app, &instance_id)?.join("crash-reports");

    if !tokio::fs::try_exists(&dir).await.unwrap_or(false) {
        return Ok(None);
    }

    // En yeni rapor: dizini tara (dosya sayısı küçüktür, `read_dir` yeterli).
    let mut newest: Option<(std::time::SystemTime, PathBuf)> = None;
    let mut entries = tokio::fs::read_dir(&dir).await?;

    while let Some(entry) = entries.next_entry().await? {
        let path = entry.path();

        let is_report = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("txt"));

        if !is_report {
            continue;
        }

        let Ok(meta) = entry.metadata().await else {
            continue;
        };

        if !meta.is_file() {
            continue;
        }

        let modified = meta.modified().unwrap_or(std::time::UNIX_EPOCH);

        if newest.as_ref().is_none_or(|(best, _)| modified > *best) {
            newest = Some((modified, path));
        }
    }

    let Some((modified, path)) = newest else {
        return Ok(None);
    };

    let meta = tokio::fs::metadata(&path).await?;
    let content = tokio::fs::read_to_string(&path).await.unwrap_or_default();

    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_default();

    let modified_at = Some(chrono::DateTime::<chrono::Utc>::from(modified).to_rfc3339());

    Ok(Some(build_crash_report(
        file_name,
        path,
        modified_at,
        meta.len(),
        &content,
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guvenli_dosya_adi_kontrolu() {
        assert!(is_safe_file_name("sodium-fabric-0.9.4.jar"));
        assert!(is_safe_file_name("fabric-api-0.115.0.jar.disabled"));

        // Yol geçişi / ayırıcı / sürücü harfi reddedilir.
        assert!(!is_safe_file_name(""));
        assert!(!is_safe_file_name("../evil.jar"));
        assert!(!is_safe_file_name("sub/mod.jar"));
        assert!(!is_safe_file_name("sub\\mod.jar"));
        assert!(!is_safe_file_name("C:mod.jar"));
        assert!(!is_safe_file_name("a..jar"));
        assert!(!is_safe_file_name(&"x".repeat(201)));
    }

    #[test]
    fn mod_dosyasi_tanima_ve_temel_ad() {
        assert!(is_mod_file("sodium.jar"));
        assert!(is_mod_file("sodium.jar.disabled"));
        assert!(!is_mod_file("sodium.zip"));
        assert!(!is_mod_file("notes.txt"));

        assert!(!is_disabled_jar("sodium.jar"));
        assert!(is_disabled_jar("sodium.jar.disabled"));

        assert_eq!(base_mod_name("sodium.jar"), "sodium.jar");
        assert_eq!(base_mod_name("sodium.jar.disabled"), "sodium.jar");
    }

    #[test]
    fn gorunen_mod_adi_turetiliyor() {
        assert_eq!(display_mod_name("sodium-fabric-0.9.4.jar"), "sodium fabric");
        assert_eq!(
            display_mod_name("fabric-api-0.115.0+1.21.4.jar"),
            "fabric api"
        );
        assert_eq!(display_mod_name("iris-1.8.0.jar.disabled"), "iris");
        // Sürüm bilgisi olmayan isimler olduğu gibi kalır.
        assert_eq!(display_mod_name("jei.jar"), "jei");
    }

    #[test]
    fn cokme_raporu_ozeti_ilk_satirlari_alir() {
        let content = "---- Minecraft Crash Report ----\nTime: 2026-12-30\nDescription: Rendering overlay\n\nMore lines\n";
        let report = build_crash_report(
            "crash-2026-12-30.txt".to_string(),
            PathBuf::from("/tmp/crash-reports/crash-2026-12-30.txt"),
            Some("2026-12-30T21:14:03Z".to_string()),
            123,
            content,
        );

        assert_eq!(report.file_name, "crash-2026-12-30.txt");
        assert_eq!(report.preview.len(), 5);
        assert_eq!(report.preview[0], "---- Minecraft Crash Report ----");
        assert_eq!(report.line_count, 5);
        assert_eq!(report.size, 123);
    }

    #[test]
    fn cokme_raporu_onizlemesi_yirmi_satirla_sinirlanir() {
        let content = (1..=50)
            .map(|i| format!("satir {i}"))
            .collect::<Vec<_>>()
            .join("\n");
        let report = build_crash_report(String::new(), PathBuf::from("x.txt"), None, 1, &content);

        assert_eq!(report.preview.len(), CRASH_PREVIEW_LINES);
        assert_eq!(report.preview[19], "satir 20");
        assert_eq!(report.line_count, 50);
        assert!(report.modified_at.is_none());
    }

    #[test]
    fn alt_klasor_listesi_cokme_raporlarini_icerir() {
        assert!(INSTANCE_SUB_DIRS.contains(&"crash-reports"));
    }
}
