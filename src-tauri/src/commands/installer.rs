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
use crate::models::mrpack::client_supported;
use crate::models::version_detail::{ExtractRules, Library, VersionDetail};
use crate::models::{
    MrpackExportResult, MrpackImportResult, MrpackIndex, MrpackInfo, MrpackProgress, Notice,
    INSTANCE_SUB_DIRS, MRPACK_PROGRESS_EVENT,
};
use crate::AppState;

/// Aynı anda indirilecek dosya sayısı.
const MAX_CONCURRENT_DOWNLOADS: usize = 8;
/// Dosya başına deneme sayısı (ilk deneme dahil).
const MAX_ATTEMPTS: u32 = 3;
/// İlerleme event'i gönderme aralığı.
const EMIT_INTERVAL: Duration = Duration::from_millis(120);
pub const PROGRESS_EVENT: &str = "install://progress";

/// Zip çıkarımında izin verilen **toplam açılmış** boyut (zip-bomb koruması).
///
/// `natives` jar'ları ve `.mrpack` `overrides/` dosyaları için geçerlidir.
/// 512 MiB meşru bir kurulumun çok üzerindedir; bozuk/kötü niyetli bir arşivin
/// diski doldurmasını engeller.
pub(crate) const MAX_EXTRACTED_BYTES: u64 = 512 * 1024 * 1024;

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

        let stage = self.current_stage();

        InstallProgress {
            task_id: self.task_id.clone(),
            version_id: self.version_id.clone(),
            stage,
            file_name: file_name.to_string(),
            completed_files: completed,
            total_files: self.total_files,
            downloaded_bytes: downloaded,
            total_bytes: self.total_bytes,
            percent,
            finished,
            message: message.to_string(),
            // Arayüz metni aşamadan üretilir (TR/EN) — bkz. `src/i18n/progress.ts`.
            message_key: format!("install.stage.{}", stage.as_str()),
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
///
/// `pub(crate)`: `loader::install_jar_installer` (Forge/NeoForge yükleyicisi)
/// de aynı iptal altyapısını kullanır (`installer_cancel_install` ile iptal).
pub(crate) fn register_cancel(state: &AppState, task_id: &str) -> Arc<AtomicBool> {
    let flag = Arc::new(AtomicBool::new(false));

    if let Ok(mut map) = state.installs.lock() {
        map.insert(task_id.to_string(), Arc::clone(&flag));
    }

    flag
}

/// İptal kaydını haritadan siler (`pub(crate)` — bkz. `register_cancel`).
pub(crate) fn clear_cancel(state: &AppState, task_id: &str) {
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

/// Kullanıcının ayarladığı paralel indirme sayısı (`settings.json`).
///
/// Ayar dosyası okunamazsa `MAX_CONCURRENT_DOWNLOADS` (8) kullanılır; değer
/// `1..=16` aralığına kırpılır.
async fn download_concurrency(app: &AppHandle) -> usize {
    crate::commands::settings::load_settings(app)
        .await
        .map(|settings| settings.download_concurrency as usize)
        .unwrap_or(MAX_CONCURRENT_DOWNLOADS)
        .clamp(1, 16)
}

/// Kuyruğu kontrollü eşzamanlılıkla işler; iptal edilirse hata döner.
async fn run_queue(
    app: &AppHandle,
    http: &reqwest::Client,
    tasks: Vec<DownloadTask>,
    reporter: &Arc<ProgressReporter>,
    cancel: &Arc<AtomicBool>,
    concurrency: usize,
) -> AppResult<()> {
    let mut in_flight: FuturesUnordered<_> = FuturesUnordered::new();
    let mut pending = tasks.into_iter();

    loop {
        // Eşzamanlılık sınırına kadar yeni görev başlat.
        while in_flight.len() < concurrency {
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

/// Natives jar'larını **düz (flat)** olarak hedef dizine çıkarır.
///
/// Yeni Mojang manifestleri (26.x / LWJGL 3.4) native dosyaları iç içe taşır:
/// `windows/x64/org/lwjgl/lwjgl.dll`. `-Djava.library.path` ve
/// `-Dorg.lwjgl.librarypath` bir **klasör** listesi olduğundan DLL'ler hedef
/// klasörün **köküne** yazılır (`natives/lwjgl.dll`). `extract.exclude`
/// kuralları orijinal (iç içe) yola göre uygulanır, `META-INF/` atlanır ve
/// yalnızca platform ikilileri (dll/so/dylib/jnilib) yazılır.
pub async fn extract_natives_to_dir(
    jars: Vec<(PathBuf, Option<ExtractRules>)>,
    dest: PathBuf,
) -> AppResult<u64> {
    extract_natives_to_dir_with_limit(jars, dest, MAX_EXTRACTED_BYTES).await
}

/// `extract_natives_to_dir` ile aynı iş; `max_bytes` toplam açılmış boyut
/// sınırıdır (testlerde düşük değerle doğrulanabilir).
async fn extract_natives_to_dir_with_limit(
    jars: Vec<(PathBuf, Option<ExtractRules>)>,
    dest: PathBuf,
    max_bytes: u64,
) -> AppResult<u64> {
    tokio::fs::create_dir_all(&dest).await?;

    if jars.is_empty() {
        return Ok(0);
    }

    let extracted = tokio::task::spawn_blocking(move || -> AppResult<u64> {
        use std::io::copy;
        use zip::ZipArchive;

        let mut total: u64 = 0;
        let mut total_bytes: u64 = 0;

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

                // Düz çıkarım: iç içe yolun (`windows/x64/org/lwjgl/lwjgl.dll`)
                // yalnızca dosya adı kullanılır → `natives/lwjgl.dll`.
                let Some(file_name) = enclosed.file_name() else {
                    continue;
                };

                let target = dest.join(file_name);

                if let Ok(mut out) = std::fs::File::create(&target) {
                    if let Ok(copied) = copy(&mut entry, &mut out) {
                        total_bytes += copied;

                        // Güvenlik: toplam açılmış boyut sınırı (zip-bomb).
                        // Başlıktaki boyut sahte olabileceği için gerçek
                        // kopyalanan bayt sayılır.
                        if total_bytes > max_bytes {
                            drop(out);
                            let _ = std::fs::remove_file(&target);

                            return Err(AppError::Other(format!(
                                "Arşiv boyut sınırı aşıldı ({max_bytes} bayt): natives çıkarımı durduruldu."
                            )));
                        }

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

/// `natives/` klasöründe **kök düzeyinde** çıkarılmış **LWJGL** kütüphanesi var mı?
///
/// Yalnızca platformun LWJGL ikilisi aranır: `lwjgl.dll` (LWJGL 3 ve LWJGL 2
/// 32-bit), `lwjgl64.dll` (LWJGL 2 64-bit), `liblwjgl.so`, `liblwjgl.dylib`.
/// Kökte rastgele başka bir dll olması (`jtracy-jni-windows.dll` gibi) profili
/// "hazır" saymaz — E2E'de eski/bozuk kurulumda tam bu yüzden otomatik onarım
/// tetiklenmiyordu. İç içe klasörlerdeki dosyalar (`natives/windows/x64/...`,
/// eski hatalı çıkarım) da "hazır" sayılmaz; `-Djava.library.path` /
/// `-Dorg.lwjgl.librarypath` kök klasörü gösterir.
pub async fn natives_ready(natives_dir: &Path) -> bool {
    let Ok(mut entries) = tokio::fs::read_dir(natives_dir).await else {
        return false;
    };

    while let Ok(Some(entry)) = entries.next_entry().await {
        let Ok(file_type) = entry.file_type().await else {
            continue;
        };

        if !file_type.is_file() {
            // Alt klasörler (ör. eski `windows/x64/...`) hesaba katılmaz.
            continue;
        }

        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();

        if is_native_binary(&name) && name.contains("lwjgl") {
            return true;
        }
    }

    false
}

/// Natives çıkarılacak arşiv listesi: `(jar yolu, extract kuralları)`.
///
/// İki kaynağın birleşimi (yinelenen yollar tekilleştirilir):
/// 1. **`LaunchPlan.natives`** — eski `classifiers` jar'ları ve modern
///    `natives-windows` / `natives-windows-x86_64` / `natives-windows-arm64`
///    artefaktları (`resolve_libraries` mimariye göre süzer).
/// 2. **`libraries` taraması** — bu bağlama uygun `natives-*` sınıflandırıcılı
///    her girdi; plan'da kaçmış olsa bile çıkarılır.
pub fn native_archive_list(
    plan: &crate::launch_plan::LaunchPlan,
    libraries: &[Library],
    libraries_dir: &Path,
    ctx: &RuleContext,
) -> Vec<(PathBuf, Option<ExtractRules>)> {
    let mut jars: Vec<(PathBuf, Option<ExtractRules>)> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();

    // 1) Planın natives listesi (extract kuralları kütüphane adından bulunur).
    for native in &plan.natives {
        let jar = libraries_dir.join(&native.relative_path);

        if seen.contains(&jar) {
            continue;
        }

        let rules = libraries
            .iter()
            .find(|library| library.name == native.name)
            .and_then(|library| library.extract.clone());

        seen.push(jar.clone());
        jars.push((jar, rules));
    }

    // 2) `libraries` içindeki platforma uygun `natives-*` sınıflandırıcılı girdiler.
    let mut classified: Vec<(&Library, &str)> = libraries
        .iter()
        .filter_map(|library| {
            let classifier = crate::launch_plan::native_classifier_of(&library.name)?;

            if !crate::launch_plan::evaluate_rules(&library.rules, ctx)
                || !crate::launch_plan::native_classifier_matches_os(classifier, ctx)
                || !crate::launch_plan::native_classifier_matches_arch(classifier, ctx)
            {
                return None;
            }

            Some((library, classifier))
        })
        .collect();

    // ARM64'te arm64'e özel jar varsa genel (pratikte x64) sınıflandırıcılı jar atlanır.
    if ctx.arch.eq_ignore_ascii_case("arm64")
        && classified
            .iter()
            .any(|(_, classifier)| crate::launch_plan::is_arm64_classifier(classifier))
    {
        classified.retain(|(_, classifier)| crate::launch_plan::is_arm64_classifier(classifier));
    }

    for (library, _) in classified {
        let Some(artifact) = library.downloads.artifact.as_ref() else {
            continue;
        };

        let relative_path = artifact
            .path
            .clone()
            .unwrap_or_else(|| crate::launch_plan::maven_to_path(&library.name));
        let jar = libraries_dir.join(relative_path);

        if seen.contains(&jar) {
            continue;
        }

        seen.push(jar.clone());
        jars.push((jar, library.extract.clone()));
    }

    jars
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
        message_key: "install.stage.preparing".to_string(),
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
    install_version_inner(&app, &state, &version_id, instance_id.as_deref()).await
}

/// Sürüm kurulumunun gövdesi (komut dışından da kullanılır).
///
/// Yükleyici kurulumu (`commands::loader`) temel sürüm kurulu değilse bunu
/// çağırarak önce vanilla sürümü indirir.
pub async fn install_version_inner(
    app: &AppHandle,
    state: &AppState,
    version_id: &str,
    instance_id: Option<&str>,
) -> AppResult<InstallResult> {
    if !is_safe_id(version_id) {
        return Err(AppError::Config(format!(
            "Geçersiz sürüm kimliği: {version_id}"
        )));
    }

    let task_id = match instance_id {
        Some(instance) => format!("install-{instance}-{version_id}"),
        None => format!("install-{version_id}"),
    };

    let root = install_root(app)?;
    let libraries_dir = root.join("libraries");
    let assets_dir = root.join("assets");
    let version_dir = root.join("versions").join(version_id);
    let client_jar = version_dir.join(format!("{version_id}.jar"));

    let natives_dir = match instance_id {
        Some(instance) => instance_dir(app, instance)?.join("natives"),
        None => version_dir.join("natives"),
    };

    let game_dir = match instance_id {
        Some(instance) => {
            let dir = instance_dir(app, instance)?;
            prepare_instance_dirs(&dir).await?;
            dir
        }
        None => version_dir.clone(),
    };

    for dir in [&libraries_dir, &assets_dir, &version_dir, &natives_dir] {
        tokio::fs::create_dir_all(dir).await?;
    }

    emit_preparing(app, &task_id, version_id, "Sürüm bilgileri hazırlanıyor...");

    let detail: VersionDetail = crate::commands::versions::read_cached_detail(app, version_id)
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

    let cancel = register_cancel(state, &task_id);
    let http = state.http.clone();

    let outcome = install_inner(
        app,
        &http,
        &detail,
        &plan,
        &task_id,
        version_id,
        &libraries_dir,
        &assets_dir,
        &client_jar,
        &natives_dir,
        &cancel,
    )
    .await;

    clear_cancel(state, &task_id);

    match outcome {
        Ok(mut result) => {
            result.instance_id = instance_id.map(str::to_string);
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

    /* 4) Kütüphaneler → client → asset'ler (tek kuyruk, ayarlardaki eşzamanlılık). */
    reporter.set_stage(InstallStage::Libraries);
    reporter.emit("", true);

    let concurrency = download_concurrency(app).await;
    let result = run_queue(app, http, all_tasks, &reporter, cancel, concurrency).await;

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

    /* 5) Natives çıkar (düz çıkarım: `natives/lwjgl.dll`). */
    let native_jars = native_archive_list(
        plan,
        &detail.libraries,
        libraries_dir,
        &RuleContext::current(),
    );

    if !native_jars.is_empty() {
        reporter.set_stage(InstallStage::Natives);
        reporter.emit("", true);

        result.extracted_natives =
            extract_natives_to_dir(native_jars, natives_dir.to_path_buf()).await?;
    }

    /* 6) `versions/<id>/<id>.json` — standart Mojang düzeni.
     *
     * Önbellekteki **ham** `version.json` buraya kopyalanır. Forge/NeoForge
     * yükleyicileri (client jar'ı bulamazlarsa) ve resmî launcher bu dosyayı
     * bekler; `versions/<id>/<id>.jar` ile aynı klasörde durur. */
    if let Some(raw) = crate::commands::versions::read_cached_detail_raw(app, version_id).await? {
        let version_json = client_jar.with_extension("json");

        if !tokio::fs::try_exists(&version_json).await.unwrap_or(false) {
            if let Some(parent) = version_json.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }

            tokio::fs::write(&version_json, raw).await?;
        }
    }

    reporter.finish();

    Ok(result)
}

/* ----------------------- .mrpack mod paketi içe aktarma ------------------- */

/// `.mrpack` zip arşivinden `modrinth.index.json` içeriğini okur (bloke etmez).
fn read_mrpack_index(archive: &Path) -> AppResult<MrpackIndex> {
    let file = std::fs::File::open(archive).map_err(|err| {
        AppError::NotFound(format!(
            "Mod paketi açılamadı ({}): {err}",
            archive.display()
        ))
    })?;

    let mut zip = zip::ZipArchive::new(file).map_err(|err| {
        AppError::Config(format!("Geçersiz .mrpack dosyası (zip okunamadı): {err}"))
    })?;

    let mut entry = zip.by_name("modrinth.index.json").map_err(|_| {
        AppError::Config(
            "Paket geçerli bir .mrpack değil: `modrinth.index.json` bulunamadı.".to_string(),
        )
    })?;

    let mut contents = String::new();
    std::io::Read::read_to_string(&mut entry, &mut contents)?;

    serde_json::from_str::<MrpackIndex>(&contents)
        .map_err(|err| AppError::Config(format!("`modrinth.index.json` okunamadı: {err}")))
}

/// Paket dosyasının göreli yolunu doğrular ve parçalara ayırır.
///
/// Mutlak yollar, sürücü harfleri ve `..` bileşenleri reddedilir; boş bileşen
/// ve ters bölü (`\`) normalize edilir. Güvenli değilse `None` döner.
pub(crate) fn safe_relative_parts(path: &str) -> Option<Vec<String>> {
    let normalized = path.trim().replace('\\', "/");

    if normalized.is_empty() || normalized.starts_with('/') || normalized.contains(':') {
        return None;
    }

    let mut parts: Vec<String> = Vec::new();

    for part in normalized.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }

        if part == ".." {
            return None;
        }

        parts.push(part.to_string());
    }

    (!parts.is_empty()).then_some(parts)
}

/// Index'ten içe aktarma özetini üretir (indirme yapmaz).
fn summarize_index(index: &MrpackIndex, source: &str) -> AppResult<MrpackInfo> {
    if !index.game.is_empty() && !index.game.eq_ignore_ascii_case("minecraft") {
        return Err(AppError::Config(format!(
            "Desteklenmeyen paket oyunu: {} (yalnızca Minecraft desteklenir).",
            index.game
        )));
    }

    if index.dependencies.minecraft.trim().is_empty() {
        return Err(AppError::Config(format!(
            "Paket Minecraft sürümü belirtmiyor: {source}"
        )));
    }

    let (loader, loader_version) = index.dependencies.loader();
    let mut file_count = 0u32;
    let mut skipped_count = 0u32;
    let mut total_size = 0u64;

    for file in &index.files {
        if !client_supported(file) {
            skipped_count += 1;
            continue;
        }

        file_count += 1;
        total_size += file.file_size;
    }

    Ok(MrpackInfo {
        name: if index.name.trim().is_empty() {
            "Mod Paketi".to_string()
        } else {
            index.name.trim().to_string()
        },
        version_id: index.version_id.clone(),
        summary: index.summary.clone(),
        mc_version: index.dependencies.minecraft.trim().to_string(),
        loader,
        loader_version,
        file_count,
        skipped_count,
        total_size,
    })
}

/// `.mrpack` paketini açmadan özetini döndürür (UI önizlemesi için).
///
/// Frontend: `invoke("installer_inspect_mrpack", { mrpackPath })`
#[tauri::command]
pub async fn installer_inspect_mrpack(mrpack_path: String) -> AppResult<MrpackInfo> {
    let path = PathBuf::from(mrpack_path.trim());
    let archive = path.clone();

    let index = tokio::task::spawn_blocking(move || read_mrpack_index(&archive))
        .await
        .map_err(|err| AppError::Other(format!("Paket okuma görevi iptal edildi: {err}")))??;

    summarize_index(&index, &path.to_string_lossy())
}

/// Paket içindeki `overrides/` ve `client-overrides/` klasörlerini hedefe kopyalar.
///
/// `server-overrides/` atlanır. Yol geçişi (`..`) içeren girdiler yok sayılır.
/// Döndürülen değer kopyalanan dosya sayısıdır.
fn extract_mrpack_overrides(archive: &Path, dest: &Path) -> AppResult<u64> {
    use std::io::copy;

    let file = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|err| AppError::Config(format!("Paket açılamadı: {err}")))?;

    let mut copied: u64 = 0;
    let mut total_bytes: u64 = 0;

    for index in 0..zip.len() {
        let Ok(mut entry) = zip.by_index(index) else {
            continue;
        };

        if entry.is_dir() {
            continue;
        }

        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };

        let name = enclosed.to_string_lossy().replace('\\', "/");

        let relative = name
            .strip_prefix("overrides/")
            .or_else(|| name.strip_prefix("client-overrides/"));

        let Some(relative) = relative else {
            continue;
        };

        let Some(parts) = safe_relative_parts(relative) else {
            continue;
        };

        let mut target = dest.to_path_buf();
        for part in &parts {
            target.push(part);
        }

        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut out = std::fs::File::create(&target)?;
        let written = copy(&mut entry, &mut out)?;
        total_bytes += written;

        // Güvenlik: toplam açılmış boyut sınırı (zip-bomb).
        if total_bytes > MAX_EXTRACTED_BYTES {
            drop(out);
            let _ = std::fs::remove_file(&target);

            return Err(AppError::Other(format!(
                "Paket boyut sınırı aşıldı ({MAX_EXTRACTED_BYTES} bayt): overrides kopyalama durduruldu."
            )));
        }

        copied += 1;
    }

    Ok(copied)
}

/// `.mrpack` ilerleme yayınlayıcı (throttle + sayaçlar).
struct MrpackReporter<'a> {
    app: &'a AppHandle,
    task_id: &'a str,
    pack_name: &'a str,
    stage: Mutex<&'static str>,
    total_files: u64,
    total_bytes: u64,
    completed: u64,
    bytes: u64,
    last_emit: Instant,
}

impl MrpackReporter<'_> {
    fn set_stage(&self, stage: &'static str) {
        if let Ok(mut guard) = self.stage.lock() {
            *guard = stage;
        }
    }

    fn emit(&mut self, file_name: &str, finished: bool, message: &str, force: bool) {
        if !force && self.last_emit.elapsed() < EMIT_INTERVAL {
            return;
        }

        self.last_emit = Instant::now();

        let stage = self.stage.lock().map(|guard| *guard).unwrap_or("preparing");

        let percent = if self.total_files > 0 {
            (self.completed as f64 / self.total_files as f64 * 100.0).clamp(0.0, 100.0)
        } else if finished {
            100.0
        } else {
            0.0
        };

        let _ = self.app.emit(
            MRPACK_PROGRESS_EVENT,
            MrpackProgress {
                task_id: self.task_id.to_string(),
                pack_name: self.pack_name.to_string(),
                stage: stage.to_string(),
                file_name: file_name.to_string(),
                completed_files: self.completed,
                total_files: self.total_files,
                downloaded_bytes: self.bytes,
                total_bytes: self.total_bytes,
                percent,
                finished,
                message: message.to_string(),
                message_key: format!("mrpack.stage.{stage}"),
            },
        );
    }
}

/// Kuyruğu kontrollü eşzamanlılıkla işler (ilerleme `MrpackReporter` ile).
async fn run_mrpack_queue(
    app: &AppHandle,
    http: &reqwest::Client,
    tasks: Vec<DownloadTask>,
    reporter: &mut MrpackReporter<'_>,
    concurrency: usize,
) -> AppResult<()> {
    let cancel = Arc::new(AtomicBool::new(false));
    let mut in_flight: FuturesUnordered<_> = FuturesUnordered::new();
    let mut pending = tasks.into_iter();

    loop {
        while in_flight.len() < concurrency {
            let Some(task) = pending.next() else {
                break;
            };

            let app = app.clone();
            let http = http.clone();
            let cancel = Arc::clone(&cancel);

            in_flight.push(async move {
                download_with_retry(&app, &http, &task, &cancel).await?;
                Ok::<DownloadTask, AppError>(task)
            });
        }

        if in_flight.is_empty() {
            break;
        }

        match in_flight.next().await {
            Some(Ok(task)) => {
                reporter.completed += 1;
                reporter.bytes += task.size;
                reporter.emit(
                    &task.label,
                    false,
                    &format!("İndirildi: {}", task.label),
                    false,
                );
            }
            Some(Err(err)) => return Err(err),
            None => break,
        }
    }

    Ok(())
}

/// `.mrpack` paketini içe aktarır: profil oluşturur, dosyaları indirir, kopyalar.
///
/// Akış: index oku → profil oluştur (sürüm + yükleyici index'ten) →
/// `files[]` SHA1 doğrulamalı paralel kuyruk (`mrpack://progress`) →
/// `overrides/` + `client-overrides/` kopyala.
///
/// Frontend: `invoke("installer_import_mrpack", { mrpackPath, instanceName })`
#[tauri::command]
pub async fn installer_import_mrpack(
    app: AppHandle,
    state: State<'_, AppState>,
    mrpack_path: String,
    instance_name: Option<String>,
) -> AppResult<MrpackImportResult> {
    use crate::commands::instances::create_instance_internal;

    let path = PathBuf::from(mrpack_path.trim());

    if !tokio::fs::try_exists(&path).await.unwrap_or(false) {
        return Err(AppError::NotFound(format!(
            "Mod paketi bulunamadı: {}",
            path.display()
        )));
    }

    let archive = path.clone();
    let index = tokio::task::spawn_blocking(move || read_mrpack_index(&archive))
        .await
        .map_err(|err| AppError::Other(format!("Paket okuma görevi iptal edildi: {err}")))??;

    let info = summarize_index(&index, &path.to_string_lossy())?;
    let task_id = format!("mrpack-{}", uuid::Uuid::new_v4());

    let pack_name = instance_name
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| info.name.clone());

    // 1) Profil oluştur (yükleyici + sürüm index'ten gelir).
    let instance = create_instance_internal(
        &app,
        &pack_name,
        &info.mc_version,
        info.loader,
        info.loader_version.clone(),
        4096,
        None,
    )
    .await?;

    let target_dir = instance_dir(&app, &instance.id)?;

    let mut reporter = MrpackReporter {
        app: &app,
        task_id: &task_id,
        pack_name: &pack_name,
        stage: Mutex::new("preparing"),
        total_files: info.file_count as u64,
        total_bytes: info.total_size,
        completed: 0,
        bytes: 0,
        last_emit: Instant::now() - EMIT_INTERVAL,
    };

    reporter.emit(
        "",
        false,
        &format!("{}: {} dosya hazırlanıyor...", pack_name, info.file_count),
        true,
    );

    // 2) İndirme görevleri (sunucuya özel `unsupported` dosyalar atlanır).
    let mut warnings: Vec<Notice> = Vec::new();
    let mut tasks: Vec<DownloadTask> = Vec::new();
    let mut files_skipped: u64 = 0;

    for file in &index.files {
        if !client_supported(file) {
            files_skipped += 1;
            continue;
        }

        let Some(parts) = safe_relative_parts(&file.path) else {
            warnings.push(Notice::new(
                "mrpack.warn.invalidPath",
                &[&file.path],
                format!("Geçersiz dosya yolu atlandı: {}", file.path),
            ));
            continue;
        };

        let Some(url) = file
            .downloads
            .iter()
            .find(|url| url.trim().starts_with("http"))
            .cloned()
        else {
            warnings.push(Notice::new(
                "mrpack.warn.noDownloadUrl",
                &[&file.path],
                format!("İndirme adresi yok, atlandı: {}", file.path),
            ));
            continue;
        };

        let mut dest = target_dir.clone();
        for part in &parts {
            dest.push(part);
        }

        let label = parts.last().cloned().unwrap_or_else(|| file.path.clone());

        tasks.push(DownloadTask {
            url,
            dest,
            sha1: (!file.hashes.sha1.is_empty()).then(|| file.hashes.sha1.clone()),
            label,
            size: file.file_size,
        });
    }

    // 3) Paralel indirme (SHA1 doğrulamalı, ayarlardaki eşzamanlılık).
    reporter.set_stage("downloading");
    reporter.emit("", false, "Mod dosyaları indiriliyor...", true);

    let files_installed = tasks.len() as u64;
    let concurrency = download_concurrency(&app).await;
    run_mrpack_queue(&app, &state.http, tasks, &mut reporter, concurrency).await?;

    // 4) overrides kopyala.
    reporter.set_stage("overrides");
    reporter.emit("", false, "Yapılandırma dosyaları kopyalanıyor...", true);

    let overrides_archive = path.clone();
    let overrides_dest = target_dir.clone();

    let overrides_copied = tokio::task::spawn_blocking(move || {
        extract_mrpack_overrides(&overrides_archive, &overrides_dest)
    })
    .await
    .map_err(|err| AppError::Other(format!("Overrides görevi iptal edildi: {err}")))??;

    // 5) Bitti.
    reporter.set_stage("finished");
    reporter.emit("", true, "Mod paketi içe aktarıldı", true);

    let total_bytes = reporter.bytes;

    Ok(MrpackImportResult {
        task_id,
        instance,
        pack_name,
        files_installed,
        downloaded_files: files_installed,
        files_skipped,
        overrides_copied,
        cached_files: 0,
        total_bytes,
        warnings,
    })
}

/* ------------------ Modrinth modpack sürümünden kurulum ------------------- */

/// Modrinth'teki bir **modpack sürümünü** indirip içe aktarır.
///
/// Akış: `version_id` verilmişse onu, değilse projenin en yeni sürümünü al →
/// birincil `.mrpack` dosyasını `<app_cache_dir>/modpacks/` altına SHA1
/// doğrulamalı indir → `installer_import_mrpack` (profil oluştur + dosyalar +
/// overrides) akışını çalıştır.
///
/// Frontend: `invoke("installer_install_modpack_version", { projectId, versionId })`
#[tauri::command]
pub async fn installer_install_modpack_version(
    app: AppHandle,
    state: State<'_, AppState>,
    project_id: String,
    version_id: Option<String>,
) -> AppResult<MrpackImportResult> {
    use crate::commands::modrinth;
    use tauri::Manager;

    let project_id = project_id.trim().to_string();

    if !modrinth::is_safe_project_id(&project_id) {
        return Err(AppError::Config(format!(
            "Geçersiz Modrinth proje kimliği: {project_id}"
        )));
    }

    // 1) Sürüm: verilmişse doğrula, değilse projenin yayınlanma tarihine göre en yenisi.
    let version = match version_id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        Some(id) => modrinth::fetch_version(&state.http, id).await?,
        None => {
            let mut versions = modrinth::fetch_versions(&state.http, &project_id).await?;

            versions.sort_by(|a, b| b.date_published.cmp(&a.date_published));

            versions.into_iter().next().ok_or_else(|| {
                AppError::NotFound(format!("Mod paketi sürümü bulunamadı: {project_id}"))
            })?
        }
    };

    // 2) Birincil dosya (`.mrpack`) + indirme adresi.
    let file = modrinth::pick_primary_file(&version).ok_or_else(|| {
        AppError::Config(format!("Mod paketi dosyası bulunamadı: {}", version.name))
    })?;

    let url = file.url.clone();

    if !url.starts_with("http") {
        return Err(AppError::Config(format!(
            "Mod paketi için indirme adresi yok: {}",
            file.filename
        )));
    }

    let file_name = modrinth::safe_file_name(&file.filename)?;

    // 3) Önbelleğe indir (SHA1 doğrulamalı).
    let cache_dir = app
        .path()
        .app_cache_dir()
        .map_err(|err| AppError::Config(format!("Önbellek dizini bulunamadı: {err}")))?
        .join("modpacks");

    tokio::fs::create_dir_all(&cache_dir).await?;

    let archive = cache_dir.join(&file_name);
    let expected_sha1 = (!file.hashes.sha1.trim().is_empty()).then_some(file.hashes.sha1.as_str());

    crate::commands::downloader::download_file_verified_quiet(
        &app,
        &state.http,
        &url,
        &archive,
        expected_sha1,
    )
    .await?;

    // 4) Mevcut içe aktarma akışı (profil oluşturur, dosyaları indirir, overrides kopyalar).
    installer_import_mrpack(app, state, archive.to_string_lossy().to_string(), None).await
}

/* --------------------------- .mrpack dışa aktarma ------------------------- */

/// Dışa aktarımda `overrides/` altına kopyalanan profil klasörleri.
const EXPORT_OVERRIDE_DIRS: &[&str] = &["config", "resourcepacks", "shaderpacks"];
/// Dışa aktarımda `overrides/` altına kopyalanan tek dosyalar.
const EXPORT_OVERRIDE_FILES: &[&str] = &["options.txt"];

/// Bir dosyayı arşive yazarken kullanılan kayıt: `(arşiv içi yol, disk yolu)`.
type OverrideEntry = (String, PathBuf);

/// `dir` altındaki tüm dosyaları `prefix` altına toplar (özyinelemeli).
fn collect_override_dir(dir: &Path, prefix: &str, out: &mut Vec<OverrideEntry>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().to_string();
        let archive_path = format!("{prefix}/{name}");

        if path.is_dir() {
            collect_override_dir(&path, &archive_path, out);
        } else if path.is_file() {
            out.push((archive_path, path));
        }
    }
}

/// `.mrpack` arşivini yazar (bloke eden iş → `spawn_blocking` içinde çağrılır).
fn write_mrpack_archive(
    out_path: &Path,
    index_json: &str,
    entries: &[OverrideEntry],
) -> AppResult<u64> {
    use std::io::Write;

    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent)?;
    }

    let file = std::fs::File::create(out_path)?;
    let mut writer = zip::ZipWriter::new(file);
    let options: zip::write::SimpleFileOptions = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);

    let zip_err = |err: zip::result::ZipError| AppError::Other(format!("Arşiv yazılamadı: {err}"));

    let mut total_bytes: u64 = 0;

    writer
        .start_file("modrinth.index.json", options)
        .map_err(zip_err)?;
    writer.write_all(index_json.as_bytes())?;
    total_bytes += index_json.len() as u64;

    for (archive_path, source) in entries {
        let bytes = std::fs::read(source)?;

        writer
            .start_file(archive_path.as_str(), options)
            .map_err(zip_err)?;
        writer.write_all(&bytes)?;
        total_bytes += bytes.len() as u64;
    }

    writer.finish().map_err(zip_err)?;

    Ok(total_bytes)
}

/// Profili `.mrpack` mod paketi olarak dışa aktarır.
///
/// * `modrinth.index.json` → `mods/` altındaki jar'lar Modrinth SHA1 aramasıyla
///   eşleştirilir (`path`, `hashes`, `downloads`, `fileSize`).
/// * Modrinth'te bulunmayan (özel/elle eklenmiş) jar'lar `overrides/mods/`
///   altına konur — içe aktaran launcher doğrudan kopyalar.
/// * `config/`, `resourcepacks/`, `shaderpacks/` klasörleri ve `options.txt`
///   `overrides/` altına eklenir.
///
/// Frontend: `invoke("installer_export_mrpack", { instanceId, outPath })`
#[tauri::command]
pub async fn installer_export_mrpack(
    app: AppHandle,
    state: State<'_, AppState>,
    instance_id: String,
    out_path: String,
) -> AppResult<MrpackExportResult> {
    use crate::commands::instances::load_instances;
    use crate::models::mods::is_mod_file;
    use crate::models::LoaderKind;

    if !is_safe_id(&instance_id) {
        return Err(AppError::Config(format!(
            "Geçersiz profil kimliği: {instance_id}"
        )));
    }

    let out_path = PathBuf::from(out_path.trim());

    if out_path.as_os_str().is_empty() {
        return Err(AppError::Config("Çıktı yolu boş olamaz.".to_string()));
    }

    let store = load_instances(&app).await?;
    let instance = store
        .instances
        .into_iter()
        .find(|instance| instance.id == instance_id)
        .ok_or_else(|| AppError::NotFound(format!("Profil bulunamadı: {instance_id}")))?;

    let root = instance_dir(&app, &instance_id)?;
    let mods_dir = root.join("mods");

    // 1) mods/ altındaki jar'ların SHA1'i.
    let mut jars: Vec<(String, PathBuf, String)> = Vec::new();

    if let Ok(mut entries) = tokio::fs::read_dir(&mods_dir).await {
        while let Ok(Some(entry)) = entries.next_entry().await {
            let file_name = entry.file_name().to_string_lossy().to_string();

            if !is_mod_file(&file_name) {
                continue;
            }

            let path = entry.path();

            if let Ok(sha1) = crate::commands::downloader::hash_file_sha1(&path).await {
                jars.push((file_name, path, sha1.to_ascii_lowercase()));
            }
        }
    }

    // 2) Modrinth hash araması → tanınan modlar `files[]` içine girer.
    let sha1s: Vec<String> = jars.iter().map(|(_, _, sha1)| sha1.clone()).collect();
    let matched = if sha1s.is_empty() {
        std::collections::HashMap::new()
    } else {
        crate::commands::modrinth::fetch_version_files(&state.http, &sha1s).await?
    };

    let mut files: Vec<serde_json::Value> = Vec::new();
    let mut overrides: Vec<OverrideEntry> = Vec::new();
    let mut unknown_mods: u32 = 0;

    for (file_name, path, sha1) in &jars {
        let known = matched.get(sha1).and_then(|version| {
            version
                .files
                .iter()
                .find(|file| file.hashes.sha1.eq_ignore_ascii_case(sha1))
                .filter(|file| file.url.starts_with("http"))
        });

        match known {
            Some(file) => files.push(serde_json::json!({
                "path": format!("mods/{file_name}"),
                "hashes": { "sha1": sha1, "sha512": file.hashes.sha512 },
                "env": { "client": "required", "server": "required" },
                "downloads": [file.url],
                "fileSize": file.size,
            })),
            None => {
                unknown_mods += 1;
                overrides.push((format!("overrides/mods/{file_name}"), path.clone()));
            }
        }
    }

    // 3) overrides/ — yapılandırma ve kaynak paketleri.
    for dir in EXPORT_OVERRIDE_DIRS {
        collect_override_dir(&root.join(dir), &format!("overrides/{dir}"), &mut overrides);
    }

    for file in EXPORT_OVERRIDE_FILES {
        let path = root.join(file);

        if path.is_file() {
            overrides.push((format!("overrides/{file}"), path));
        }
    }

    // 4) modrinth.index.json
    let mut dependencies = serde_json::Map::new();
    dependencies.insert(
        "minecraft".to_string(),
        serde_json::Value::String(instance.mc_version.clone()),
    );

    if let Some(loader_version) = instance.loader_version.clone() {
        let key = match instance.loader {
            LoaderKind::Fabric => Some("fabric-loader"),
            LoaderKind::Quilt => Some("quilt-loader"),
            LoaderKind::Forge => Some("forge"),
            LoaderKind::Neoforge => Some("neoforge"),
            LoaderKind::Vanilla => None,
        };

        if let Some(key) = key {
            dependencies.insert(key.to_string(), serde_json::Value::String(loader_version));
        }
    }

    let index_json = serde_json::to_string_pretty(&serde_json::json!({
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": instance.mc_version,
        "name": instance.name,
        "files": files,
        "dependencies": dependencies,
    }))?;

    let files_count = files.len() as u32;
    let overrides_count = overrides.len() as u32;

    // 5) Zip yaz (bloke etmeyen görev).
    let out_for_task = out_path.clone();
    let entries_for_task = overrides.clone();

    let total_bytes = tokio::task::spawn_blocking(move || {
        write_mrpack_archive(&out_for_task, &index_json, &entries_for_task)
    })
    .await
    .map_err(|err| AppError::Other(format!("Dışa aktarma görevi iptal edildi: {err}")))??;

    Ok(MrpackExportResult {
        path: out_path.to_string_lossy().to_string(),
        files: files_count,
        overrides: overrides_count,
        unknown_mods,
        total_bytes,
    })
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

    /// Modrinth `.mrpack` `modrinth.index.json` biçiminden örnek.
    const MRPACK_INDEX: &str = r#"{
        "formatVersion": 1,
        "game": "minecraft",
        "versionId": "1.2.0",
        "name": "Performans Paketi",
        "summary": "Sodium + Iris",
        "files": [
            {
                "path": "mods/sodium-fabric-0.9.4.jar",
                "hashes": { "sha1": "db5d21e783f2cf8d8beaaca2e4e41acf39368463", "sha512": "e4de" },
                "env": { "client": "required", "server": "optional" },
                "downloads": ["https://cdn.modrinth.com/data/AANobbMI/versions/Q5eO2uNw/sodium.jar"],
                "fileSize": 2228088
            },
            {
                "path": "mods/server-only.jar",
                "hashes": { "sha1": "aaaa" },
                "env": { "client": "unsupported", "server": "required" },
                "downloads": ["https://cdn.modrinth.com/server-only.jar"],
                "fileSize": 100
            }
        ],
        "dependencies": { "minecraft": "1.21.4", "fabric-loader": "0.16.9" }
    }"#;

    #[test]
    fn mrpack_indexi_ve_yukleyici_ayristiriliyor() {
        let index: MrpackIndex =
            serde_json::from_str(MRPACK_INDEX).expect("mrpack index ayrıştırılamadı");

        assert_eq!(index.name, "Performans Paketi");
        assert_eq!(index.version_id, "1.2.0");
        assert_eq!(index.dependencies.minecraft, "1.21.4");
        assert_eq!(index.files.len(), 2);

        let (loader, version) = index.dependencies.loader();
        assert_eq!(loader, crate::models::LoaderKind::Fabric);
        assert_eq!(version.as_deref(), Some("0.16.9"));

        // `env.client == "unsupported"` dosyası istemcide atlanır.
        assert!(client_supported(&index.files[0]));
        assert!(!client_supported(&index.files[1]));

        let info = summarize_index(&index, "test.mrpack").expect("özet üretilemedi");
        assert_eq!(info.file_count, 1);
        assert_eq!(info.skipped_count, 1);
        assert_eq!(info.total_size, 2228088);
        assert_eq!(info.mc_version, "1.21.4");
    }

    #[test]
    fn mrpack_diger_yukleyiciler_de_taninıyor() {
        let forge: MrpackIndex = serde_json::from_str(
            r#"{ "game": "minecraft", "dependencies": { "minecraft": "1.20.1", "forge": "47.2.0" } }"#,
        )
        .expect("forge ayrıştırılamadı");
        assert_eq!(
            forge.dependencies.loader(),
            (crate::models::LoaderKind::Forge, Some("47.2.0".to_string()))
        );

        let neoforge: MrpackIndex = serde_json::from_str(
            r#"{ "game": "minecraft", "dependencies": { "minecraft": "1.21.1", "neoforge": "21.1.1" } }"#,
        )
        .expect("neoforge ayrıştırılamadı");
        assert_eq!(
            neoforge.dependencies.loader().0,
            crate::models::LoaderKind::Neoforge
        );

        let quilt: MrpackIndex = serde_json::from_str(
            r#"{ "game": "minecraft", "dependencies": { "minecraft": "1.21.4", "quilt-loader": "0.27.0" } }"#,
        )
        .expect("quilt ayrıştırılamadı");
        assert_eq!(
            quilt.dependencies.loader().0,
            crate::models::LoaderKind::Quilt
        );

        let vanilla: MrpackIndex = serde_json::from_str(
            r#"{ "game": "minecraft", "dependencies": { "minecraft": "1.21.4" } }"#,
        )
        .expect("vanilla ayrıştırılamadı");
        assert_eq!(
            vanilla.dependencies.loader(),
            (crate::models::LoaderKind::Vanilla, None)
        );
    }

    #[test]
    fn mrpack_gecersiz_paket_reddediliyor() {
        // Minecraft sürümü yok → hata.
        let index: MrpackIndex =
            serde_json::from_str(r#"{ "name": "X" }"#).expect("ayrıştırılamadı");
        assert!(summarize_index(&index, "x.mrpack").is_err());

        // Minecraft dışı oyun → hata.
        let other: MrpackIndex = serde_json::from_str(
            r#"{ "game": "terraria", "dependencies": { "minecraft": "1.21.4" } }"#,
        )
        .expect("ayrıştırılamadı");
        assert!(summarize_index(&other, "x.mrpack").is_err());
    }

    #[test]
    fn guvenli_goreli_yol_kontrolu() {
        assert_eq!(
            safe_relative_parts("mods/sodium.jar"),
            Some(vec!["mods".to_string(), "sodium.jar".to_string()])
        );
        assert_eq!(
            safe_relative_parts("config\\sub\\file.toml"),
            Some(vec![
                "config".to_string(),
                "sub".to_string(),
                "file.toml".to_string()
            ])
        );

        // Yol geçişi / mutlak yol / sürücü harfi reddedilir.
        assert_eq!(safe_relative_parts("../evil.jar"), None);
        assert_eq!(safe_relative_parts("mods/../../evil.jar"), None);
        assert_eq!(safe_relative_parts("/etc/passwd"), None);
        assert_eq!(safe_relative_parts("C:/Windows/system32/x.dll"), None);
        assert_eq!(safe_relative_parts("   "), None);
    }

    #[test]
    fn mrpack_zip_okunuyor_ve_overrides_kopyalaniyor() {
        use std::io::Write;

        let base =
            std::env::temp_dir().join(format!("mineforge-mrpack-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&base).expect("geçici dizin oluşturulamadı");

        let archive_path = base.join("pack.mrpack");

        {
            let file = std::fs::File::create(&archive_path).expect("mrpack oluşturulamadı");
            let mut writer = zip::ZipWriter::new(file);
            let options: zip::write::SimpleFileOptions = Default::default();

            writer
                .start_file("modrinth.index.json", options)
                .expect("index yazılamadı");
            writer
                .write_all(MRPACK_INDEX.as_bytes())
                .expect("index içeriği yazılamadı");

            writer
                .start_file("overrides/config/sodium-options.json", options)
                .expect("override yazılamadı");
            writer
                .write_all(br#"{"quality":2}"#)
                .expect("override içeriği");

            writer
                .start_file("client-overrides/options.txt", options)
                .expect("client override yazılamadı");
            writer.write_all(b"lang:tr_tr").expect("override içeriği");

            // Sunucuya özel dosyalar kopyalanmamalı.
            writer
                .start_file("server-overrides/server.properties", options)
                .expect("server override yazılamadı");
            writer
                .write_all(b"online-mode=true")
                .expect("override içeriği");

            writer.finish().expect("zip kapatılamadı");
        }

        let index = read_mrpack_index(&archive_path).expect("index okunamadı");
        assert_eq!(index.name, "Performans Paketi");

        let dest = base.join("instance");
        std::fs::create_dir_all(&dest).expect("hedef dizin oluşturulamadı");

        let copied =
            extract_mrpack_overrides(&archive_path, &dest).expect("overrides kopyalanamadı");
        assert_eq!(copied, 2, "overrides + client-overrides kopyalanmalı");

        assert!(dest.join("config").join("sodium-options.json").is_file());
        assert!(dest.join("options.txt").is_file());
        assert!(!dest.join("server.properties").exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn ic_ice_yollu_natives_jari_duz_cikarilir_ve_hazir_durumu_dogru() {
        use std::io::Write;

        let base =
            std::env::temp_dir().join(format!("mineforge-natives-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&base).expect("geçici dizin oluşturulamadı");

        // 26.x (LWJGL 3.4) natives jar düzeni: dosyalar `windows/x64/...` içinde.
        let jar_path = base.join("lwjgl-3.4.3-mojang-natives-windows.jar");

        {
            let file = std::fs::File::create(&jar_path).expect("jar oluşturulamadı");
            let mut writer = zip::ZipWriter::new(file);
            let options: zip::write::SimpleFileOptions = Default::default();

            writer
                .start_file("windows/x64/org/lwjgl/lwjgl.dll", options)
                .expect("lwjgl.dll yazılamadı");
            writer.write_all(b"LWJGL-X64").expect("içerik");

            writer
                .start_file("windows/x64/org/lwjgl/freetype/freetype.dll", options)
                .expect("freetype.dll yazılamadı");
            writer.write_all(b"FREETYPE").expect("içerik");

            // META-INF altındaki kopyalar ve hash dosyaları çıkarılmamalı.
            writer
                .start_file("META-INF/windows/x64/org/lwjgl/lwjgl.dll", options)
                .expect("META-INF yazılamadı");
            writer.write_all(b"COPIED").expect("içerik");

            writer
                .start_file("META-INF/windows/x64/org/lwjgl/lwjgl.dll.sha1", options)
                .expect("sha1 yazılamadı");
            writer.write_all(b"hash").expect("içerik");

            writer.finish().expect("zip kapatılamadı");
        }

        let natives = base.join("natives");
        let extracted = extract_natives_to_dir(vec![(jar_path, None)], natives.clone())
            .await
            .expect("çıkarma başarısız");

        assert_eq!(extracted, 2, "yalnızca iki dll çıkarılmalı");
        // Düz çıkarım: DLL'ler `natives/` kökünde (iç içe klasör yok).
        assert!(natives.join("lwjgl.dll").is_file());
        assert!(natives.join("freetype.dll").is_file());
        assert!(!natives.join("windows").exists());
        assert!(!natives.join("lwjgl.dll.sha1").exists());

        // `natives_ready`: kökte lwjgl.dll var → hazır.
        assert!(natives_ready(&natives).await);

        // Klasör yoksa → hazır değil.
        assert!(!natives_ready(&base.join("yok")).await);

        // Yalnızca iç içe dosya (eski hatalı çıkarım: `windows/x64/lwjgl.dll`) → hazır değil.
        let nested = base.join("nested");
        std::fs::create_dir_all(nested.join("windows").join("x64")).expect("iç içe dizin");
        std::fs::write(nested.join("windows").join("x64").join("lwjgl.dll"), b"x")
            .expect("iç içe dosya");
        assert!(!natives_ready(&nested).await);

        // Kökte LWJGL dışı bir dll (ör. jtracy) → hazır SAYILMAZ.
        // E2E regresyonu: eski bozuk kurulumda (`natives/windows/x64/...` + kökte
        // yalnızca `jtracy-jni-windows.dll`) otomatik onarım bu yüzden tetiklenmiyordu.
        let other = base.join("other");
        std::fs::create_dir_all(&other).expect("dizin");
        std::fs::write(other.join("jtracy-jni-windows.dll"), b"x").expect("dosya");
        assert!(!natives_ready(&other).await);

        // LWJGL 2'nin 64-bit ikilisi (`lwjgl64.dll`) da kabul edilir.
        std::fs::write(other.join("lwjgl64.dll"), b"x").expect("dosya");
        assert!(natives_ready(&other).await);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[tokio::test]
    async fn natives_cikarimi_toplam_boyut_sinirini_uygular() {
        use std::io::Write;

        let base = std::env::temp_dir().join(format!(
            "mineforge-natives-limit-test-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&base).expect("geçici dizin");

        let jar_path = base.join("natives-windows.jar");
        {
            let file = std::fs::File::create(&jar_path).expect("jar oluşturulamadı");
            let mut writer = zip::ZipWriter::new(file);
            let options: zip::write::SimpleFileOptions = Default::default();

            writer
                .start_file("windows/x64/lwjgl.dll", options)
                .expect("lwjgl.dll yazılamadı");
            writer.write_all(b"LWJGL-X64").expect("içerik"); // 9 bayt

            writer
                .start_file("windows/x64/freetype.dll", options)
                .expect("freetype.dll yazılamadı");
            writer.write_all(b"FREETYPE").expect("içerik"); // 8 bayt

            writer.finish().expect("zip kapatılamadı");
        }

        let natives = base.join("natives");

        // 10 baytlık sınır: ilk dosya (9) geçer, ikinciyle toplam 17 olur → hata.
        let err = extract_natives_to_dir_with_limit(vec![(jar_path, None)], natives.clone(), 10)
            .await
            .expect_err("boyut sınırı aşılmalı");

        let message = err.to_string();
        assert!(
            message.contains("boyut sınırı"),
            "beklenen mesaj: {message}"
        );
        // Sınırı aşan dosya diskte kalmamalı.
        assert!(!natives.join("freetype.dll").exists());

        let _ = std::fs::remove_dir_all(&base);
    }

    /* ---------------------- .mrpack dışa aktarma ------------------------- */

    #[test]
    fn mrpack_arsivi_index_ve_overrides_ile_yaziliyor() {
        let base =
            std::env::temp_dir().join(format!("mineforge-export-test-{}", uuid::Uuid::new_v4()));
        let archive = base.join("pack.mrpack");

        // overrides kaynağı: config/options.txt
        let config_dir = base.join("src").join("config");
        std::fs::create_dir_all(&config_dir).expect("dizin");
        std::fs::write(config_dir.join("options.txt"), b"fov:0.5\n").expect("dosya");

        let mut entries: Vec<OverrideEntry> = Vec::new();
        collect_override_dir(
            &base.join("src").join("config"),
            "overrides/config",
            &mut entries,
        );
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].0, "overrides/config/options.txt");

        let index = serde_json::json!({
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "1.20.1",
            "name": "Test Pack",
            "files": [{
                "path": "mods/sodium.jar",
                "hashes": { "sha1": "abc", "sha512": "def" },
                "env": { "client": "required", "server": "required" },
                "downloads": ["https://cdn.modrinth.com/x.jar"],
                "fileSize": 1234,
            }],
            "dependencies": { "minecraft": "1.20.1", "fabric-loader": "0.20.1" },
        })
        .to_string();

        let written = write_mrpack_archive(&archive, &index, &entries).expect("yazma");
        assert!(written > 0);

        // Arşivi geri oku.
        let file = std::fs::File::open(&archive).expect("açma");
        let mut zip = zip::ZipArchive::new(file).expect("zip");

        let mut index_json = String::new();
        std::io::Read::read_to_string(
            &mut zip.by_name("modrinth.index.json").expect("index yok"),
            &mut index_json,
        )
        .expect("okuma");

        let parsed: MrpackIndex = serde_json::from_str(&index_json).expect("index ayrıştırma");
        assert_eq!(parsed.files.len(), 1);
        assert_eq!(parsed.files[0].path, "mods/sodium.jar");
        assert_eq!(parsed.dependencies.fabric_loader.as_deref(), Some("0.20.1"));
        assert_eq!(parsed.game, "minecraft");

        let mut options = String::new();
        std::io::Read::read_to_string(
            &mut zip
                .by_name("overrides/config/options.txt")
                .expect("override yok"),
            &mut options,
        )
        .expect("okuma");
        assert!(options.starts_with("fov:"));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn arsiv_yeniden_ice_aktarilabilir() {
        // Dışa aktarılan bir `.mrpack`, içe aktarma ayrıştırıcısıyla okunabilmeli.
        let base = std::env::temp_dir().join(format!(
            "mineforge-export-roundtrip-{}",
            uuid::Uuid::new_v4()
        ));
        let archive = base.join("roundtrip.mrpack");

        let index = serde_json::json!({
            "formatVersion": 1,
            "game": "minecraft",
            "versionId": "1.20.1",
            "name": "Roundtrip",
            "files": [],
            "dependencies": { "minecraft": "1.20.1" },
        })
        .to_string();

        write_mrpack_archive(&archive, &index, &[]).expect("yazma");

        let read = read_mrpack_index(&archive).expect("okuma");
        assert_eq!(read.name, "Roundtrip");
        assert_eq!(read.dependencies.minecraft, "1.20.1");

        let _ = std::fs::remove_dir_all(&base);
    }
}
