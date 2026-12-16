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
use crate::models::{Instance, InstanceStore, INSTANCE_SUB_DIRS};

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
    #[serde(default)]
    pub memory_mb: Option<u32>,
    #[serde(default)]
    pub java_path: Option<String>,
}

/// Yeni profil oluşturur ve izole klasör yapısını hazırlar.
///
/// Frontend: `invoke("instances_create", { args: { name, mcVersion, memoryMb } })`
#[tauri::command]
pub async fn instances_create(app: AppHandle, args: CreateInstanceArgs) -> AppResult<Instance> {
    let name = args.name.trim().to_string();
    let mc_version = args.mc_version.trim().to_string();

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

    let mut store = load_instances(&app).await?;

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
    instance.memory_mb = args.memory_mb.unwrap_or(4096).clamp(1024, 32_768);
    instance.java_path = args.java_path.filter(|path| !path.trim().is_empty());

    let instance_path = instance_dir(&app, &instance.id)?;
    prepare_instance_dirs(&instance_path).await?;
    instance.game_dir = instance_path.to_string_lossy().to_string();

    store.instances.push(instance.clone());
    save_instances(&app, &store).await?;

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
    let (program, args): (&str, Vec<String>) = (
        "explorer.exe",
        vec![path.to_string_lossy().to_string()],
    );

    #[cfg(target_os = "macos")]
    let (program, args): (&str, Vec<String>) = (
        "open",
        vec![path.to_string_lossy().to_string()],
    );

    #[cfg(all(unix, not(target_os = "macos")))]
    let (program, args): (&str, Vec<String>) = (
        "xdg-open",
        vec![path.to_string_lossy().to_string()],
    );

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
