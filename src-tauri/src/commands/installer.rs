//! Paralel kurulum motoru: kütüphaneler, client jar, asset'ler ve natives.
//!
//! Kurallar (`.clinerules`):
//! - Tüm ağ/disk I/O async (`reqwest`, `tokio::fs`), hash `spawn_blocking` içinde.
//! - Kontrollü eşzamanlılık (`buffer_unordered`), dosya başına yeniden deneme.
//! - İptal `Arc<AtomicBool>` ile; her dosya öncesi kontrol edilir.
//! - İlerleme `install://progress` event'i ile ~120 ms aralıkla yayınlanır.
//! - Natives çıkarma senkron `zip` API'si → `spawn_blocking` (ana thread bloke olmaz).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::stream::{FuturesUnordered, StreamExt};
use tauri::{AppHandle, Emitter, Manager, State};

use crate::commands::downloader;
use crate::error::{AppError, AppResult};
use crate::launch_plan::{build_launch_plan, LaunchPaths, RuleContext};
use crate::models::install::{InstallProgress, InstallResult, InstallStage};
use crate::models::version_detail::{ExtractRules, VersionDetail};
use crate::models::INSTANCE_SUB_DIRS;
use crate::AppState;

/// Aynı anda indirilecek dosya sayısı.
const MAX_CONCURRENT_DOWNLOADS: usize = 8;
/// Dosya başına deneme sayısı (ilk deneme dahil).
const MAX_ATTEMPTS: u32 = 3;
/// İlerleme event'i gönderme aralığı.
const EMIT_INTERVAL: Duration = Duration::from_millis(120);
pub const PROGRESS_EVENT: &str = "install://progress";

/* ------------------------------- Yardımcılar ----------------------------- */

/// Kurulum kök dizini: `<app_data_dir>/minecraft`.
pub fn install_root(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Config(format!("Uygulama veri dizini bulunamadı: {err}")))?;

    Ok(dir.join("minecraft"))
}

/// Profil dizini: `<app_data_dir>/instances/<id>`.
pub fn instance_dir(app: &AppHandle, instance_id: &str) -> AppResult<PathBuf> {
    if !is_safe_id(instance_id) {
        return Err(AppError::Config(format!(
            "Geçersiz profil kimliği: {instance_id}"
        )));
    }

    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Config(format!("Uygulama veri dizini bulunamadı: {err}")))?;

    Ok(dir.join("instances").join(instance_id))
}

/// Kimlik güvenli mi? (yol geçişi koruması)
pub fn is_safe_id(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && !value.contains("..")
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

/// Profil dizinini ve izole alt klasörleri hazırlar.
pub async fn prepare_instance_dirs(dir: &Path) -> AppResult<()> {
    tokio::fs::create_dir_all(dir).await?;

    for sub in INSTANCE_SUB_DIRS {
        tokio::fs::create_dir_all(dir.join(sub)).await?;
    }

    Ok(())
}

/* ----------------------------- İlerleme durumu --------------------------- */

/// İlerleme yayınlayıcı (throttle + paylaşılan atomik sayaçlar).
struct ProgressReporter {
    app: AppHandle,
    task_id: String,
    version_id: String,
    stage: Mutex<InstallStage>,
    total_files: u64,
    total_bytes: u64,
    completed: AtomicU64,
    bytes: AtomicU64,
    downloaded_files: AtomicU64,
    cached_files: AtomicU64,
    last_emit: Mutex<Instant>,
}

impl ProgressReporter {
    fn new(
        app: &AppHandle,
        task_id: &str,
        version_id: &str,
        total_files: u64,
        total_bytes: u64,
    ) -> Self {
        Self {
            app: app.clone(),
            task_id: task_id.to_string(),
            version_id: version_id.to_string(),
            stage: Mutex::new(InstallStage::Preparing),
            total_files,
            total_bytes,
            completed: AtomicU64::new(0),
            bytes: AtomicU64::new(0),
            downloaded_files: AtomicU64::new(0),
            cached_files: AtomicU64::new(0),
            last_emit: Mutex::new(Instant::now() - EMIT_INTERVAL),
        }
    }

    fn set_stage(&self, stage: InstallStage) {
        if let Ok(mut guard) = self.stage.lock() {
            *guard = stage;
        }
    }

    fn current_stage(&self) -> InstallStage {
        self.stage
            .lock()
            .map(|guard| *guard)
            .unwrap_or(InstallStage::Preparing)
    }

    /// Bir dosya tamamlandığında sayaçları günceller.
    fn add_file(&self, bytes: u64, cached: bool) {
        self.completed.fetch_add(1, Ordering::Relaxed);
        self.bytes.fetch_add(bytes, Ordering::Relaxed);

        if cached {
            self.cached_files.fetch_add(1, Ordering::Relaxed);
        } else {
            self.downloaded_files.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn snapshot(&self, file_name: &str, finished: bool, message: &str) -> InstallProgress {
        let completed = self.completed.load(Ordering::Relaxed);
        let downloaded = self.bytes.load(Ordering::Relaxed);

        let percent = if self.total_files > 0 {
            (completed as f64 / self.total_files as f64 * 100.0).clamp(0.0, 100.0)
        } else if finished {
            100.0
        } else {
            0.0
        };

        InstallProgress {
            task_id: self.task_id.clone(),
            version_id: self.version_id.clone(),
            stage: self.current_stage(),
            file_name: file_name.to_string(),
            completed_files: completed,
            total_files: self.total_files,
            downloaded_bytes: downloaded,
            total_bytes: self.total_bytes,
            percent,
            finished,
            message: message.to_string(),
        }
    }

    /// Throttle'lı event gönderimi (`force = true` her zaman gönderir).
    fn emit(&self, file_name: &str, force: bool) {
        if !force {
            let Ok(mut last) = self.last_emit.lock() else {
                return;
            };

            if last.elapsed() < EMIT_INTERVAL {
                return;
            }

            *last = Instant::now();
        }

        let message = stage_message(self.current_stage());
        let progress = self.snapshot(file_name, false, message);
        let _ = self.app.emit(PROGRESS_EVENT, progress);
    }

    fn finish(&self) {
        self.set_stage(InstallStage::Finished);
        let progress = self.snapshot("", true, "Kurulum tamamlandı");
        let _ = self.app.emit(PROGRESS_EVENT, progress);
    }

    fn fail(&self, message: &str) {
        let progress = self.snapshot("", true, message);
        let _ = self.app.emit(PROGRESS_EVENT, progress);
    }
}

fn stage_message(stage: InstallStage) -> &'static str {
    match stage {
        InstallStage::Preparing => "Hazırlanıyor...",
        InstallStage::Libraries => "Kütüphaneler indiriliyor...",
        InstallStage::Client => "Client jar indiriliyor...",
        InstallStage::Assets => "Oyun dosyaları (asset) indiriliyor...",
        InstallStage::Natives => "Natives çıkarılıyor...",
        InstallStage::Finished => "Kurulum tamamlandı",
    }
}

/* -------------------------------- İptal --------------------------------- */

/// İptal bayrağını kaydeder (aynı görev için yeniden kurulum eskisini ezer).
fn register_cancel(state: &AppState, task_id: &str) -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));

    if let Ok(mut map) = state.installs.lock() {
        map.insert(task_id.to_string(), Arc::clone(&flag));
    }

    flag
}

fn clear_cancel(state: &AppState, task_id: &str) {
    if let Ok(mut map) = state.installs.lock() {
        map.remove(task_id);
    }
}

/* ---------------------------- İndirme kuyruğu ---------------------------- */

/// Kuyruğa girecek tek bir dosya.
#[derive(Debug, Clone)]
struct DownloadTask {
    url: String,
    dest: PathBuf,
    sha1: Option<String>,
    /// Log/UI için görünen ad.
    label: String,
    size: u64,
}

/// Tek dosyayı yeniden denemeli indirir (iptal bayrağına duyarlı).
async fn download_with_retry(
    app: &AppHandle,
    http: &reqwest::Client,
    task: &DownloadTask,
    cancel: &Arc<AtomicBool>,
) -> AppResult<()> {
    let mut last_error: Option<AppError> = None;

    for attempt in 1..=MAX_ATTEMPTS {
        if cancel.load(Ordering::Relaxed) {
            return Err(AppError::Other("Kurulum iptal edildi.".to_string()));
        }

        match downloader::download_file_verified_quiet(
            app,
            http,
            &task.url,
            &task.dest,
            task.sha1.as_deref(),
        )
        .await
        {
            Ok(_) => return Ok(()),
            Err(err) => {
                last_error = Some(err);

                if attempt < MAX_ATTEMPTS {
                    // Kısa geri çekilme: 200 ms, 400 ms
                    tokio::time::sleep(Duration::from_millis(200 * attempt as u64)).await;
                }
            }
        }
    }

    Err(last_error
        .unwrap_or_else(|| AppError::Other(format!("Dosya indirilemedi: {}", task.label))))
}

/// Kuyruğu kontrollü eşzamanlılıkla işler; iptal edilirse hata döner.
async fn run_queue(
    app: &AppHandle,
    http: &reqwest::Client,
    tasks: Vec<DownloadTask>,
    reporter: &Arc<ProgressReporter>,
    cancel: &Arc<AtomicBool>,
) -> AppResult<()> {
    let mut in_flight: FuturesUnordered<_> = FuturesUnordered::new();
    let mut pending = tasks.into_iter();

    loop {
        // Eşzamanlılık sınırına kadar yeni görev başlat.
        while in_flight.len() < MAX_CONCURRENT_DOWNLOADS {
            if cancel.load(Ordering::Relaxed) {
                return Err(AppError::Other("Kurulum iptal edildi.".to_string()));
            }

            let Some(task) = pending.next() else {
                break;
            };

            let app = app.clone();
            let http = http.clone();
            let reporter = Arc::clone(reporter);
            let cancel = Arc::clone(cancel);

            in_flight.push(async move {
                download_with_retry(&app, &http, &task, &cancel).await?;
                reporter.add_file(task.size, false);
                reporter.emit(&task.label, false);
                Ok::<(), AppError>(())
            });
        }

        if in_flight.is_empty() {
            break;
        }

        match in_flight.next().await {
            Some(Ok(())) => {}
            Some(Err(err)) => {
                cancel.store(true, Ordering::Relaxed);
                return Err(err);
            }
            None => break,
        }
    }

    Ok(())
}

/* ------------------------------- Asset ağacı ----------------------------- */

/// `assetIndex` JSON'u: `objects` haritası ad → (hash, boyut).
#[derive(Debug, serde::Deserialize)]
struct AssetIndexFile {
    #[serde(default)]
    objects: std::collections::HashMap<String, AssetObject>,
}

#[derive(Debug, serde::Deserialize)]
struct AssetObject {
    hash: String,
    #[serde(default)]
    size: u64,
}

/// `assets/objects/<ilk2-karakter>/<hash>` yolu.
fn asset_object_path(assets_dir: &Path, hash: &str) -> PathBuf {
    let prefix = hash.get(0..2).unwrap_or("00");
    assets_dir.join("objects").join(prefix).join(hash)
}

/// Asset indeksi dosyasını okuyup tüm nesne görevlerini üretir.
async fn asset_tasks(assets_dir: &Path, index_path: &Path) -> AppResult<Vec<DownloadTask>> {
    let bytes = tokio::fs::read(index_path).await?;
    let index: AssetIndexFile = serde_json::from_slice(&bytes)
        .map_err(|err| AppError::Manifest(format!("Asset indeksi okunamadı: {err}")))?;

    let mut tasks = Vec::with_capacity(index.objects.len());

    for (name, object) in index.objects {
        if object.hash.len() < 4 {
            continue;
        }

        tasks.push(DownloadTask {
            // Mojang asset CDN'i hash tabanlıdır.
            url: format!(
                "https://resources.download.minecraft.net/{}/{}",
                &object.hash[0..2],
                object.hash
            ),
            dest: asset_object_path(assets_dir, &object.hash),
            sha1: Some(object.hash.clone()),
            label: name,
            size: object.size,
        });
    }

    Ok(tasks)
}

/* --------------------------- Natives çıkarma ----------------------------- */

/// Native ikili dosya mı? (`.dll`, `.so`, `.dylib`, `.jnilib`)
fn is_native_binary(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".dll")
        || lower.ends_with(".so")
        || lower.ends_with(".dylib")
        || lower.ends_with(".jnilib")
}

/// Çıkarılacak dosya `extract.exclude` kurallarına takılıyor mu?
fn is_excluded(name: &str, rules: Option<&ExtractRules>) -> bool {
    let Some(rules) = rules else {
        return false;
    };

    rules
        .exclude
        .iter()
        .any(|pattern| !pattern.is_empty() && name.starts_with(pattern.as_str()))
}

/// Natives jar'larını hedef dizine çıkarır (senkron `zip` → `spawn_blocking`).
///
/// `extract.exclude` kurallarına uyar, `META-INF` girdilerini atlar ve
/// yalnızca platform ikililerini (dll/so/dylib) yazar.
async fn extract_natives(
    jars: Vec<(PathBuf, Option<ExtractRules>)>,
    dest: PathBuf,
) -> AppResult<u64> {
    if jars.is_empty() {
        return Ok(0);
    }

    tokio::fs::create_dir_all(&dest).await?;

    let extracted = tokio::task::spawn_blocking(move || -> AppResult<u64> {
        use std::io::copy;
        use zip::ZipArchive;

        let mut total: u64 = 0;

        for (jar, rules) in jars {
            let Ok(file) = std::fs::File::open(&jar) else {
                continue;
            };

            let Ok(mut archive) = ZipArchive::new(file) else {
                continue;
            };

            for index in 0..archive.len() {
                let Ok(mut entry) = archive.by_index(index) else {
                    continue;
                };

                if entry.is_dir() {
                    continue;
                }

                // Güvenlik: yol geçişi (`../`) engellenir.
                let Some(enclosed) = entry.enclosed_name() else {
                    continue;
                };

                let name = enclosed.to_string_lossy().replace('\\', "/");

                if name.starts_with("META-INF/")
                    || is_excluded(&name, rules.as_ref())
                    || !is_native_binary(&name)
                {
                    continue;
                }

                let target = dest.join(&name);

                if let Some(parent) = target.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }

                if let Ok(mut out) = std::fs::File::create(&target) {
                    if copy(&mut entry, &mut out).is_ok() {
                        total += 1;
                    }
                }
            }
        }

        Ok(total)
    })
    .await
    .map_err(|err| AppError::Other(format!("Natives çıkarma görevi iptal edildi: {err}")))??;

    Ok(extracted)
}

/* ------------------------------- Ana komut ------------------------------- */

/// Tek seferlik "hazırlanıyor" bildirimi (toplam henüz bilinmiyor).
fn emit_preparing(app: &AppHandle, task_id: &str, version_id: &str, message: &str) {
    let progress = InstallProgress {
        task_id: task_id.to_string(),
        version_id: version_id.to_string(),
        stage: InstallStage::Preparing,
        file_name: String::new(),
        completed_files: 0,
        total_files: 0,
        downloaded_bytes: 0,
        total_bytes: 0,
        percent: 0.0,
        finished: false,
        message: message.to_string(),
    };

    let _ = app.emit(PROGRESS_EVENT, progress);
}

/// Bir sürümü kurar: kütüphaneler + client jar + asset'ler + natives.
///
/// `instance_id` verilirse natives ve oyun dizini o profile ait olur; aksi
/// halde sürüm klasörü kullanılır. Kütüphane ve asset'ler **paylaşımlıdır**
/// (`<app_data>/minecraft/`).
///
/// Frontend: `invoke("installer_install_version", { versionId, instanceId })`
#[tauri::command]
pub async fn installer_install_version(
    app: AppHandle,
    state: State<'_, AppState>,
    version_id: String,
    instance_id: Option<String>,
) -> AppResult<InstallResult> {
    if !is_safe_id(&version_id) {
        return Err(AppError::Config(format!(
            "Geçersiz sürüm kimliği: {version_id}"
        )));
    }

    let task_id = match instance_id.as_deref() {
        Some(instance) => format!("install-{instance}-{version_id}"),
        None => format!("install-{version_id}"),
    };

    let root = install_root(&app)?;
    let libraries_dir = root.join("libraries");
    let assets_dir = root.join("assets");
    let version_dir = root.join("versions").join(&version_id);
    let client_jar = version_dir.join(format!("{version_id}.jar"));

    let natives_dir = match instance_id.as_deref() {
        Some(instance) => instance_dir(&app, instance)?.join("natives"),
        None => version_dir.join("natives"),
    };

    let game_dir = match instance_id.as_deref() {
        Some(instance) => {
            let dir = instance_dir(&app, instance)?;
            prepare_instance_dirs(&dir).await?;
            dir
        }
        None => version_dir.clone(),
    };

    for dir in [&libraries_dir, &assets_dir, &version_dir, &natives_dir] {
        tokio::fs::create_dir_all(dir).await?;
    }

    emit_preparing(
        &app,
        &task_id,
        &version_id,
        "Sürüm bilgileri hazırlanıyor...",
    );

    let detail: VersionDetail = crate::commands::versions::read_cached_detail(&app, &version_id)
        .await?
        .ok_or_else(|| {
            AppError::NotFound(format!(
                "Sürüm detayı önbellekte yok: {version_id}. Önce `versions_fetch_detail` çağırın."
            ))
        })?;

    let paths = LaunchPaths::new(&libraries_dir, &natives_dir, &assets_dir, &game_dir)
        .with_client_jar(&client_jar);

    let plan = build_launch_plan(
        &detail,
        &RuleContext::current(),
        &paths,
        &Default::default(),
    )?;

    let cancel = register_cancel(&state, &task_id);
    let http = state.http.clone();

    let outcome = install_inner(
        &app,
        &http,
        &detail,
        &plan,
        &task_id,
        &version_id,
        &libraries_dir,
        &assets_dir,
        &client_jar,
        &natives_dir,
        &cancel,
    )
    .await;

    clear_cancel(&state, &task_id);

    match outcome {
        Ok(mut result) => {
            result.instance_id = instance_id;
            Ok(result)
        }
        Err(err) => Err(err),
    }
}

/// Kurulumu iptal eder (`installer_install_version` hata ile döner).
#[tauri::command]
pub async fn installer_cancel_install(
    state: State<'_, AppState>,
    task_id: String,
) -> AppResult<()> {
    let flag = state
        .installs
        .lock()
        .ok()
        .and_then(|map| map.get(&task_id).map(Arc::clone));

    match flag {
        Some(flag) => {
            flag.store(true, Ordering::Relaxed);
            Ok(())
        }
        None => Err(AppError::NotFound(format!(
            "Aktif kurulum bulunamadı: {task_id}"
        ))),
    }
}

/// Kurulum gövdesi: ölçüm → kuyruk(lar) → natives.
#[allow(clippy::too_many_arguments)]
async fn install_inner(
    app: &AppHandle,
    http: &reqwest::Client,
    detail: &VersionDetail,
    plan: &crate::launch_plan::LaunchPlan,
    task_id: &str,
    version_id: &str,
    libraries_dir: &Path,
    assets_dir: &Path,
    client_jar: &Path,
    natives_dir: &Path,
    cancel: &Arc<AtomicBool>,
) -> AppResult<InstallResult> {
    /* 1) Asset indeksini indir (toplamları hesaplamak için gerekli). */
    let index_path = match detail.asset_index.as_ref() {
        Some(index) if !index.url.is_empty() => {
            let path = assets_dir
                .join("indexes")
                .join(format!("{}.json", index.id));

            downloader::download_file_verified_quiet(
                app,
                http,
                &index.url,
                &path,
                Some(index.sha1.as_str()),
            )
            .await?;

            Some(path)
        }
        _ => None,
    };

    /* 2) Görev listelerini kur. */
    let mut library_tasks: Vec<DownloadTask> = Vec::new();

    for library in plan.libraries.iter().chain(plan.natives.iter()) {
        library_tasks.push(DownloadTask {
            url: library.url.clone(),
            dest: libraries_dir.join(&library.relative_path),
            sha1: Some(library.sha1.clone()).filter(|sha1| !sha1.is_empty()),
            label: library.name.clone(),
            size: library.size,
        });
    }

    let client_task = detail.downloads.client.as_ref().map(|client| DownloadTask {
        url: client.url.clone(),
        dest: client_jar.to_path_buf(),
        sha1: Some(client.sha1.clone()).filter(|sha1| !sha1.is_empty()),
        label: format!("{version_id}.jar"),
        size: client.size,
    });

    let asset_list = match index_path.as_ref() {
        Some(path) => asset_tasks(assets_dir, path).await?,
        None => Vec::new(),
    };

    /* 3) Toplamları hesapla ve yayınlayıcıyı kur. */
    let mut all_tasks: Vec<DownloadTask> = Vec::new();
    all_tasks.extend(library_tasks);
    if let Some(client) = client_task {
        all_tasks.push(client);
    }
    all_tasks.extend(asset_list);

    let total_files = all_tasks.len() as u64 + u64::from(index_path.is_some());
    let total_bytes = all_tasks.iter().map(|task| task.size).sum::<u64>()
        + detail
            .asset_index
            .as_ref()
            .map(|index| index.size)
            .unwrap_or(0);

    let reporter = Arc::new(ProgressReporter::new(
        app,
        task_id,
        version_id,
        total_files,
        total_bytes,
    ));

    // İndeks zaten indirildi → sayaçlara ekle.
    if index_path.is_some() {
        reporter.add_file(
            detail
                .asset_index
                .as_ref()
                .map(|index| index.size)
                .unwrap_or(0),
            false,
        );
    }

    /* 4) Kütüphaneler → client → asset'ler (tek kuyruk, 8 eşzamanlı). */
    reporter.set_stage(InstallStage::Libraries);
    reporter.emit("", true);

    let result = run_queue(app, http, all_tasks, &reporter, cancel).await;

    let mut result = match result {
        Ok(()) => InstallResult {
            task_id: task_id.to_string(),
            version_id: version_id.to_string(),
            instance_id: None,
            downloaded_files: reporter.downloaded_files.load(Ordering::Relaxed),
            cached_files: reporter.cached_files.load(Ordering::Relaxed),
            downloaded_bytes: reporter.bytes.load(Ordering::Relaxed),
            client_jar: client_jar.to_string_lossy().to_string(),
            libraries_dir: libraries_dir.to_string_lossy().to_string(),
            assets_dir: assets_dir.to_string_lossy().to_string(),
            natives_dir: natives_dir.to_string_lossy().to_string(),
            extracted_natives: 0,
        },
        Err(err) => {
            reporter.fail(&err.to_string());
            return Err(err);
        }
    };

    /* 5) Natives çıkar. */
    if !plan.natives.is_empty() {
        reporter.set_stage(InstallStage::Natives);
        reporter.emit("", true);

        // Kütüphane adı → extract kuralları eşlemesi.
        let mut extract_rules: std::collections::HashMap<String, Option<ExtractRules>> =
            std::collections::HashMap::new();

        for library in &detail.libraries {
            extract_rules.insert(library.name.clone(), library.extract.clone());
        }

        let jars: Vec<(PathBuf, Option<ExtractRules>)> = plan
            .natives
            .iter()
            .map(|native| {
                let rules = extract_rules.get(&native.name).cloned().flatten();
                (libraries_dir.join(&native.relative_path), rules)
            })
            .collect();

        result.extracted_natives = extract_natives(jars, natives_dir.to_path_buf()).await?;
    }

    reporter.finish();

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kimlik_dogrulamasi_yol_gecisini_engelliyor() {
        assert!(is_safe_id("1.21.4"));
        assert!(is_safe_id("install-abc_123"));
        assert!(is_safe_id("24w45a"));

        assert!(!is_safe_id(""));
        assert!(!is_safe_id("../etc/passwd"));
        assert!(!is_safe_id("a/b"));
        assert!(!is_safe_id("a\\b"));
        assert!(!is_safe_id(&"x".repeat(65)));
    }

    #[test]
    fn asset_yolu_ilk_iki_karakterle_dallaniyor() {
        let root = Path::new("/mc/assets");
        let path = asset_object_path(root, "abcdef0123456789");

        let expected = root.join("objects").join("ab").join("abcdef0123456789");
        assert_eq!(path, expected);
    }

    #[test]
    fn yalnizca_platform_ikilileri_cikariliyor() {
        assert!(is_native_binary("lwjgl.dll"));
        assert!(is_native_binary("liblwjgl.so"));
        assert!(is_native_binary("liblwjgl.dylib"));
        assert!(is_native_binary("liblwjgl.jnilib"));

        assert!(!is_native_binary("META-INF/MANIFEST.MF"));
        assert!(!is_native_binary("LICENSE"));
        assert!(!is_native_binary("lwjgl.jar"));
    }

    #[test]
    fn extract_exclude_kurallari_uygulaniyor() {
        let rules = ExtractRules {
            exclude: vec!["META-INF/".to_string(), "docs/".to_string()],
        };

        assert!(is_excluded("META-INF/MANIFEST.MF", Some(&rules)));
        assert!(is_excluded("docs/readme.txt", Some(&rules)));
        assert!(!is_excluded("lwjgl.dll", Some(&rules)));
        // Kural yoksa hiçbir şey dışlanmaz.
        assert!(!is_excluded("META-INF/MANIFEST.MF", None));
    }

    #[test]
    fn stage_mesajlari_turkce() {
        assert_eq!(
            stage_message(InstallStage::Libraries),
            "Kütüphaneler indiriliyor..."
        );
        assert_eq!(
            stage_message(InstallStage::Natives),
            "Natives çıkarılıyor..."
        );
        assert_eq!(stage_message(InstallStage::Finished), "Kurulum tamamlandı");
    }
}
