//! Mod yükleyicisi (Fabric / Quilt / Forge / NeoForge) kurulumu.
//!
//! - **Fabric / Quilt:** meta API'den `profile/json` (`inheritsFrom` + maven
//!   `url` tabanlı kütüphaneler) alınır, `versions/<id>/<id>.json` yazılır ve
//!   kütüphaneler SHA1 doğrulamalı kuyrukla indirilir. Java gerekmez.
//! - **Forge / NeoForge:** resmî installer jar (`.sha1` doğrulamalı) indirilir
//!   ve `java -jar installer.jar --installClient <kök>` ile çalıştırılır.
//!   Installer kendi kütüphanelerini indirir ve `versions/<id>/<id>.json` üretir.
//!
//! Kurallar (`.clinerules`): tüm ağ/disk I/O `tokio` (async); ilerleme
//! `loader://progress` event'iyle ~120 ms aralıkla yayınlanır; hatalar
//! `AppError` üzerinden Türkçe döner; arayüz bloke olmaz.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use futures_util::stream::{self, StreamExt};
use serde::Deserialize;
use tauri::{AppHandle, Emitter, Manager, State};

use crate::commands::{downloader, installer, launcher, versions};
use crate::error::{AppError, AppResult};
use crate::launch_plan::maven_to_path;
use crate::models::instance::LoaderKind;
use crate::models::loader::{
    LoaderInstallProgress, LoaderInstallResult, LoaderStage, LoaderVersionSummary,
    LOADER_PROGRESS_EVENT,
};
use crate::models::version_detail::VersionDetail;
use crate::AppState;

/// Fabric meta API kökü.
const FABRIC_META: &str = "https://meta.fabricmc.net/v2";
/// Quilt meta API kökü.
const QUILT_META: &str = "https://meta.quiltmc.org/v3";
/// Forge maven deposu (artifact + maven-metadata.xml).
const FORGE_MAVEN: &str = "https://maven.minecraftforge.net/net/minecraftforge/forge";
/// Forge önerilen/en son sürüm promosyonları (JSON).
const FORGE_PROMOTIONS: &str =
    "https://files.minecraftforge.net/net/minecraftforge/forge/promotions_slim.json";
/// NeoForge maven deposu (artifact + maven-metadata.xml).
const NEOFORGE_MAVEN: &str = "https://maven.neoforged.net/releases/net/neoforged/neoforge";

/// Aynı anda indirilecek kütüphane sayısı.
const MAX_CONCURRENT_DOWNLOADS: usize = 8;
/// İlerleme event'i gönderme aralığı.
const EMIT_INTERVAL: Duration = Duration::from_millis(120);
/// `installer_list_loader_versions` yanıtında dönen en fazla sürüm.
const MAX_LISTED_VERSIONS: usize = 60;

/* --------------------------- Yardımcı dönüşümler ------------------------- */

/// Frontend'den gelen yükleyici adını `LoaderKind`'a çevirir.
pub fn parse_loader_kind(value: &str) -> AppResult<LoaderKind> {
    match value.trim().to_ascii_lowercase().as_str() {
        "vanilla" => Ok(LoaderKind::Vanilla),
        "fabric" => Ok(LoaderKind::Fabric),
        "quilt" => Ok(LoaderKind::Quilt),
        "forge" => Ok(LoaderKind::Forge),
        "neoforge" | "neo-forge" | "neo" => Ok(LoaderKind::Neoforge),
        other => Err(AppError::Config(format!(
            "Bilinmeyen mod yükleyicisi: {other} (desteklenen: fabric, quilt, forge, neoforge)"
        ))),
    }
}

/// Yükleyicinin görünen adı (Türkçe mesajlarda kullanılır).
pub fn loader_label(loader: LoaderKind) -> &'static str {
    match loader {
        LoaderKind::Vanilla => "Vanilla",
        LoaderKind::Fabric => "Fabric",
        LoaderKind::Quilt => "Quilt",
        LoaderKind::Forge => "Forge",
        LoaderKind::Neoforge => "NeoForge",
    }
}

/// Yükleyici sürümü güvenli mi? (dosya adı / yol enjeksiyonu koruması)
pub fn is_safe_loader_version(value: &str) -> bool {
    let value = value.trim();

    !value.is_empty()
        && value.len() <= 64
        && !value.contains("..")
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

/// Forge'un maven tam sürümü: `54.1.22` → `1.21.4-54.1.22`
/// (zaten `1.21.4-54.1.22` biçimindeyse olduğu gibi döner).
pub fn forge_full_version(mc_version: &str, loader_version: &str) -> String {
    let loader_version = loader_version.trim();

    if loader_version.starts_with(&format!("{mc_version}-")) {
        loader_version.to_string()
    } else {
        format!("{mc_version}-{loader_version}")
    }
}

/// Yükleyici profilinin standart `versions/<id>/<id>.json` kimliği.
pub fn loader_profile_id(mc_version: &str, loader: LoaderKind, loader_version: &str) -> String {
    let loader_version = loader_version.trim();

    match loader {
        LoaderKind::Fabric => format!("fabric-loader-{loader_version}-{mc_version}"),
        LoaderKind::Quilt => format!("quilt-loader-{loader_version}-{mc_version}"),
        LoaderKind::Forge => forge_full_version(mc_version, loader_version),
        LoaderKind::Neoforge => format!("neoforge-{loader_version}"),
        LoaderKind::Vanilla => mc_version.to_string(),
    }
}

/// `versions/<id>/<id>.json` yolu.
pub fn loader_profile_path(root: &Path, profile_id: &str) -> PathBuf {
    root.join("versions")
        .join(profile_id)
        .join(format!("{profile_id}.json"))
}

/// Fabric profil JSON adresi.
pub fn fabric_profile_url(mc_version: &str, loader_version: &str) -> String {
    format!("{FABRIC_META}/versions/loader/{mc_version}/{loader_version}/profile/json")
}

/// Quilt profil JSON adresi.
pub fn quilt_profile_url(mc_version: &str, loader_version: &str) -> String {
    format!("{QUILT_META}/versions/loader/{mc_version}/{loader_version}/profile/json")
}

/// Forge installer jar adresi.
pub fn forge_installer_url(mc_version: &str, loader_version: &str) -> String {
    let full = forge_full_version(mc_version, loader_version);

    format!("{FORGE_MAVEN}/{full}/forge-{full}-installer.jar")
}

/// NeoForge installer jar adresi.
pub fn neoforge_installer_url(loader_version: &str) -> String {
    format!("{NEOFORGE_MAVEN}/{loader_version}/neoforge-{loader_version}-installer.jar")
}

/// NeoForge sürüm öneki: `1.21.4` → `21.4`.
pub fn neoforge_mc_prefix(mc_version: &str) -> String {
    match mc_version.strip_prefix("1.") {
        Some(rest) => rest.to_string(),
        None => mc_version.to_string(),
    }
}

/// NeoForge maven sürümü bu Minecraft sürümüne ait mi?
///
/// - `1.20.1` özel durumu: sürümler `1.20.1-47.1.x` biçimindedir.
/// - Diğerleri: `1.21.4` → `21.4.*` (beta/snapshot hariç).
pub fn matches_neoforge_version(version: &str, mc_version: &str) -> bool {
    if mc_version == "1.20.1" {
        return version.starts_with("1.20.1-") && !version.contains("beta");
    }

    let prefix = format!("{}.", neoforge_mc_prefix(mc_version));

    version.starts_with(&prefix) && !version.contains('-') && !version.contains('+')
}

/// `<version>...</version>` XML etiketlerinden sürüm listesi çıkarır
/// (maven-metadata.xml; ek XML crate'i eklememek için basit tarama).
pub fn extract_xml_versions(xml: &str) -> Vec<String> {
    let mut versions: Vec<String> = Vec::new();
    let mut rest = xml;

    while let Some(start) = rest.find("<version>") {
        let after = &rest[start + "<version>".len()..];

        let Some(end) = after.find("</version>") else {
            break;
        };

        let value = after[..end].trim();

        if !value.is_empty() {
            versions.push(value.to_string());
        }

        rest = &after[end + "</version>".len()..];
    }

    versions
}

/// Sürümü sayısal parçalara ayırır (`21.4.123` → `[21, 4, 123]`).
fn version_key(version: &str) -> Vec<u64> {
    version
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .filter_map(|part| part.parse::<u64>().ok())
        .collect()
}

/// Sürümleri sayısal olarak yeniden eskiye sıralar.
pub fn sort_versions_desc(versions: &mut [String]) {
    versions.sort_by(|left, right| {
        version_key(right)
            .cmp(&version_key(left))
            .then_with(|| right.cmp(left))
    });
}

/* ----------------------------- İlerleme durumu --------------------------- */

/// `loader://progress` yayınlayıcısı (throttle + paylaşılan atomik sayaçlar).
struct ProgressReporter {
    app: AppHandle,
    task_id: String,
    version_id: String,
    loader: String,
    loader_version: String,
    stage: Mutex<LoaderStage>,
    total_files: AtomicU64,
    completed: AtomicU64,
    total_bytes: AtomicU64,
    downloaded_bytes: AtomicU64,
    downloaded_files: AtomicU64,
    cached_files: AtomicU64,
    last_emit: Mutex<Instant>,
}

impl ProgressReporter {
    fn new(
        app: &AppHandle,
        task_id: &str,
        version_id: &str,
        loader: LoaderKind,
        loader_version: &str,
    ) -> Self {
        Self {
            app: app.clone(),
            task_id: task_id.to_string(),
            version_id: version_id.to_string(),
            loader: loader.as_str().to_string(),
            loader_version: loader_version.to_string(),
            stage: Mutex::new(LoaderStage::Preparing),
            total_files: AtomicU64::new(0),
            completed: AtomicU64::new(0),
            total_bytes: AtomicU64::new(0),
            downloaded_bytes: AtomicU64::new(0),
            downloaded_files: AtomicU64::new(0),
            cached_files: AtomicU64::new(0),
            last_emit: Mutex::new(Instant::now() - EMIT_INTERVAL),
        }
    }

    fn set_stage(&self, stage: LoaderStage) {
        if let Ok(mut guard) = self.stage.lock() {
            *guard = stage;
        }
    }

    fn current_stage(&self) -> LoaderStage {
        self.stage
            .lock()
            .map(|guard| *guard)
            .unwrap_or(LoaderStage::Preparing)
    }

    /// İndirilecek toplam dosya/bayt sayısını belirler.
    fn set_totals(&self, files: u64, bytes: u64) {
        self.total_files.store(files, Ordering::Relaxed);
        self.total_bytes.store(bytes, Ordering::Relaxed);
    }

    /// Bir dosya tamamlandığında sayaçları günceller.
    fn add_file(&self, bytes: u64, cached: bool) {
        self.completed.fetch_add(1, Ordering::Relaxed);
        self.downloaded_bytes.fetch_add(bytes, Ordering::Relaxed);

        if cached {
            self.cached_files.fetch_add(1, Ordering::Relaxed);
        } else {
            self.downloaded_files.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn snapshot(&self, file_name: &str, finished: bool, message: &str) -> LoaderInstallProgress {
        let stage = self.current_stage();

        self.snapshot_keyed(
            file_name,
            finished,
            message,
            &format!("loader.stage.{}", stage.as_str()),
        )
    }

    /// `message_key` boş bırakılırsa arayüz `message` metnine düşer (hata gibi
    /// dinamik metinler için).
    fn snapshot_keyed(
        &self,
        file_name: &str,
        finished: bool,
        message: &str,
        message_key: &str,
    ) -> LoaderInstallProgress {
        let completed = self.completed.load(Ordering::Relaxed);
        let total_files = self.total_files.load(Ordering::Relaxed);
        let downloaded = self.downloaded_bytes.load(Ordering::Relaxed);
        let total_bytes = self.total_bytes.load(Ordering::Relaxed);

        let percent = if total_files > 0 {
            (completed as f64 / total_files as f64 * 100.0).clamp(0.0, 100.0)
        } else if finished {
            100.0
        } else {
            0.0
        };

        LoaderInstallProgress {
            task_id: self.task_id.clone(),
            version_id: self.version_id.clone(),
            loader: self.loader.clone(),
            loader_version: self.loader_version.clone(),
            stage: self.current_stage(),
            file_name: file_name.to_string(),
            completed_files: completed,
            total_files,
            downloaded_bytes: downloaded,
            total_bytes,
            percent,
            finished,
            message: message.to_string(),
            message_key: message_key.to_string(),
        }
    }

    /// Throttle'lı event gönderimi (`force = true` her zaman gönderir).
    fn emit(&self, file_name: &str, force: bool, message: &str) {
        if !force {
            let Ok(mut last) = self.last_emit.lock() else {
                return;
            };

            if last.elapsed() < EMIT_INTERVAL {
                return;
            }

            *last = Instant::now();
        }

        let _ = self.app.emit(
            LOADER_PROGRESS_EVENT,
            self.snapshot(file_name, false, message),
        );
    }

    fn finish(&self, message: &str) {
        self.set_stage(LoaderStage::Finished);
        let _ = self
            .app
            .emit(LOADER_PROGRESS_EVENT, self.snapshot("", true, message));
    }

    fn fail(&self, message: &str) {
        // Hata metni dinamik (Türkçe) → çeviri anahtarı yok, arayüz `message`'ı gösterir.
        let _ = self.app.emit(
            LOADER_PROGRESS_EVENT,
            self.snapshot_keyed("", true, message, ""),
        );
    }
}

/* --------------------------- Kütüphane kuyruğu --------------------------- */

/// Kuyruğa girecek tek bir yükleyici kütüphanesi.
#[derive(Debug, Clone)]
struct LoaderLibTask {
    url: String,
    dest: PathBuf,
    sha1: Option<String>,
    label: String,
    size: u64,
}

/// Profil kütüphanelerinden indirme görevleri üretir.
///
/// Mojang biçimi (`downloads.artifact`) ve Fabric/Quilt biçimi (maven tabanı
/// `url` + koordinat `name`) desteklenir.
fn library_tasks_from_detail(
    detail: &VersionDetail,
    libraries_dir: &Path,
) -> (Vec<LoaderLibTask>, Vec<String>) {
    let mut tasks: Vec<LoaderLibTask> = Vec::new();
    let mut notes: Vec<String> = Vec::new();

    for library in &detail.libraries {
        if let Some(artifact) = library.downloads.artifact.as_ref() {
            if artifact.url.trim().is_empty() {
                continue;
            }

            let relative = artifact
                .path
                .clone()
                .unwrap_or_else(|| maven_to_path(&library.name));

            tasks.push(LoaderLibTask {
                url: artifact.url.clone(),
                dest: libraries_dir.join(relative),
                sha1: Some(artifact.sha1.clone()).filter(|sha1| !sha1.trim().is_empty()),
                label: library.name.clone(),
                size: artifact.size,
            });

            continue;
        }

        if let Some(base_url) = library
            .url
            .as_deref()
            .map(str::trim)
            .filter(|url| !url.is_empty())
        {
            let relative = maven_to_path(&library.name);

            tasks.push(LoaderLibTask {
                url: format!("{}/{}", base_url.trim_end_matches('/'), relative),
                dest: libraries_dir.join(relative),
                sha1: library.sha1.clone().filter(|sha1| !sha1.trim().is_empty()),
                label: library.name.clone(),
                size: library.size.unwrap_or(0),
            });

            continue;
        }

        notes.push(format!(
            "Kütüphane indirme adresi bulunamadı, atlandı: {}",
            library.name
        ));
    }

    (tasks, notes)
}

/// Tek kütüphaneyi indirir; dosya zaten doğruysa ağa çıkmaz.
///
/// Dönüş: `(bayt, önbellekten_mi)`
async fn download_library(
    app: &AppHandle,
    http: &reqwest::Client,
    task: &LoaderLibTask,
) -> AppResult<(u64, bool)> {
    // Önbellek denetimi: sha1 varsa hash, yoksa (Fabric/Quilt'te sık) dosya varlığı.
    let cached = match task.sha1.as_deref() {
        Some(sha1) => downloader::file_sha1_matches(&task.dest, sha1).await,
        None => tokio::fs::metadata(&task.dest)
            .await
            .map(|meta| meta.len() > 0)
            .unwrap_or(false),
    };

    if cached {
        let bytes = tokio::fs::metadata(&task.dest)
            .await
            .map(|meta| meta.len())
            .unwrap_or(task.size);

        return Ok((bytes, true));
    }

    let downloaded = downloader::download_file_verified_quiet(
        app,
        http,
        &task.url,
        &task.dest,
        task.sha1.as_deref(),
    )
    .await?;

    Ok((downloaded.bytes, false))
}

/// Kütüphaneleri kontrollü eşzamanlılıkla (8) indirir.
async fn download_libraries(
    app: &AppHandle,
    http: &reqwest::Client,
    tasks: Vec<LoaderLibTask>,
    reporter: &Arc<ProgressReporter>,
    label: &str,
) -> AppResult<()> {
    let message = format!("{label} kütüphaneleri indiriliyor...");

    let mut pending = stream::iter(tasks.into_iter().map(|task| {
        let app = app.clone();
        let http = http.clone();
        let reporter = Arc::clone(reporter);
        let message = message.clone();

        async move {
            match download_library(&app, &http, &task).await {
                Ok((bytes, cached)) => {
                    reporter.add_file(bytes, cached);
                    reporter.emit(&task.label, false, &message);
                    Ok::<(), AppError>(())
                }
                Err(err) => Err(AppError::Other(format!(
                    "Yükleyici kütüphanesi indirilemedi ({}): {err}",
                    task.label
                ))),
            }
        }
    }))
    .buffer_unordered(MAX_CONCURRENT_DOWNLOADS);

    while let Some(result) = pending.next().await {
        result?;
    }

    Ok(())
}

/* ---------------------- Yükleyici profil sonucu -------------------------- */

/// Profil kurulumunun (Fabric/Quilt ya da Forge/NeoForge) ortak sonucu.
struct ProfileOutcome {
    profile_id: String,
    profile_path: PathBuf,
    downloaded_files: u64,
    cached_files: u64,
    downloaded_bytes: u64,
    notes: Vec<String>,
}

/* ------------------------ Fabric / Quilt (meta API) ---------------------- */

/// Fabric/Quilt profil JSON'unu indirir, `versions/<id>/<id>.json` altına
/// yazar ve kütüphaneleri SHA1 doğrulamalı indirir.
async fn install_meta_profile(
    app: &AppHandle,
    http: &reqwest::Client,
    root: &Path,
    mc_version: &str,
    loader: LoaderKind,
    loader_version: &str,
    reporter: &Arc<ProgressReporter>,
) -> AppResult<ProfileOutcome> {
    let label = loader_label(loader);

    reporter.set_stage(LoaderStage::Profile);
    reporter.emit("", true, &format!("{label} profili alınıyor..."));

    let url = match loader {
        LoaderKind::Quilt => quilt_profile_url(mc_version, loader_version),
        _ => fabric_profile_url(mc_version, loader_version),
    };

    let response = http.get(&url).send().await?;

    if !response.status().is_success() {
        return Err(AppError::NotFound(format!(
            "{label} {loader_version} sürümü Minecraft {mc_version} için bulunamadı (HTTP {}).",
            response.status()
        )));
    }

    let raw_json = response.text().await?;

    let profile: VersionDetail = serde_json::from_str(&raw_json)
        .map_err(|err| AppError::Manifest(format!("{label} profil JSON'u okunamadı: {err}")))?;

    if profile.id.trim().is_empty() || !installer::is_safe_id(&profile.id) {
        return Err(AppError::Manifest(format!(
            "{label} profil kimliği geçersiz: {}",
            profile.id
        )));
    }

    let mut notes: Vec<String> = Vec::new();

    if profile.inherits_from.as_deref() != Some(mc_version) {
        notes.push(format!(
            "{label} profili beklenen temel sürüme işaret etmiyor (inheritsFrom: {}).",
            profile.inherits_from.as_deref().unwrap_or("yok")
        ));
    }

    // Profil JSON'u Mojang/launcher düzeniyle saklanır.
    let profile_dir = root.join("versions").join(&profile.id);
    tokio::fs::create_dir_all(&profile_dir).await?;
    let profile_path = profile_dir.join(format!("{}.json", profile.id));
    tokio::fs::write(&profile_path, raw_json.as_bytes()).await?;

    let libraries_dir = root.join("libraries");
    let (tasks, lib_notes) = library_tasks_from_detail(&profile, &libraries_dir);
    notes.extend(lib_notes);

    reporter.set_totals(
        tasks.len() as u64,
        tasks.iter().map(|task| task.size).sum::<u64>(),
    );
    reporter.set_stage(LoaderStage::Libraries);
    reporter.emit("", true, &format!("{label} kütüphaneleri indiriliyor..."));

    download_libraries(app, http, tasks, reporter, label).await?;

    Ok(ProfileOutcome {
        profile_id: profile.id.clone(),
        profile_path,
        downloaded_files: reporter.downloaded_files.load(Ordering::Relaxed),
        cached_files: reporter.cached_files.load(Ordering::Relaxed),
        downloaded_bytes: reporter.downloaded_bytes.load(Ordering::Relaxed),
        notes,
    })
}

/* -------------------- Forge / NeoForge (installer jar) ------------------- */

/// Yükleyici installer jar'larının önbellek dizini: `<app_cache_dir>/loaders`.
fn installer_cache_dir(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|err| AppError::Config(format!("Önbellek dizini bulunamadı: {err}")))?;

    Ok(dir.join("loaders"))
}

/// Forge/NeoForge resmî yükleyicisi için üst süre (15 dakika).
///
/// Yükleyici ağ ya da Java tarafında takılırsa kurulum sonsuza kadar asılı
/// kalmasın diye `wait_child_guarded` bu süreyi aşınca süreci öldürür.
const INSTALLER_TIMEOUT: Duration = Duration::from_secs(15 * 60);

/// İptal kaydını blok sonunda temizler (hata yolları dahil).
struct CancelCleanup<'a> {
    state: &'a AppState,
    task_id: String,
}

impl Drop for CancelCleanup<'_> {
    fn drop(&mut self) {
        installer::clear_cancel(self.state, &self.task_id);
    }
}

/// Çocuk süreci bekler; iptal bayrağı veya zaman aşımında süreci öldürür.
///
/// 250 ms'lik dilimlerle beklenir; her dilimde iptal bayrağı ve üst süre
/// denetlenir. `cancel` `None` ise yalnızca zaman aşımı uygulanır.
async fn wait_child_guarded(
    child: &mut tokio::process::Child,
    cancel: Option<&Arc<AtomicBool>>,
    timeout: Duration,
) -> AppResult<std::process::ExitStatus> {
    let deadline = tokio::time::Instant::now() + timeout;

    loop {
        if cancel.is_some_and(|flag| flag.load(Ordering::Relaxed)) {
            let _ = child.kill().await;
            return Err(AppError::Process(
                "Yükleyici kurulumu iptal edildi.".to_string(),
            ));
        }

        let now = tokio::time::Instant::now();

        if now >= deadline {
            let _ = child.kill().await;
            return Err(AppError::Process(format!(
                "Yükleyici kurulumu zaman aşımına uğradı ({} dakika). Ağ bağlantınızı kontrol edip tekrar deneyin.",
                timeout.as_secs() / 60
            )));
        }

        let slice = deadline
            .saturating_duration_since(now)
            .min(Duration::from_millis(250));

        match tokio::time::timeout(slice, child.wait()).await {
            Ok(status) => {
                return status.map_err(|err| {
                    AppError::Process(format!("Yükleyici beklenirken hata: {err}"))
                });
            }
            Err(_) => continue,
        }
    }
}

/// `.sha1` dosyasını indirir; 40 haneli hex değilse `None` döner (doğrulama atlanır).
async fn fetch_expected_sha1(http: &reqwest::Client, url: &str) -> Option<String> {
    let response = http.get(url).send().await.ok()?;

    if !response.status().is_success() {
        return None;
    }

    let text = response.text().await.ok()?;
    let value = text
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_string();

    (value.len() == 40 && value.chars().all(|c| c.is_ascii_hexdigit())).then_some(value)
}

/// Bir satır okuyucu görevi başlatır (stdout/stderr → kanal).
fn spawn_line_reader<R>(
    stream: R,
    tx: tokio::sync::mpsc::UnboundedSender<String>,
) -> tokio::task::JoinHandle<()>
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    tokio::spawn(async move {
        use tokio::io::{AsyncBufReadExt, BufReader};

        let mut lines = BufReader::new(stream).lines();

        while let Ok(Some(line)) = lines.next_line().await {
            if tx.send(line).is_err() {
                break;
            }
        }
    })
}

/// Forge/NeoForge resmî yükleyicileri `minecraft` kökünde bir **launcher profil
/// dosyası** (`launcher_profiles.json` ya da Microsoft Store varyantı) bulunmasını
/// şart koşar; yoksa `There is no minecraft launcher profile in "<kök>", you need
/// to run the launcher first!` hatasıyla çıkarlar (resmî launcher bu dosyayı
/// kendisi oluşturur).
///
/// Dosya yoksa geçerli, minimal bir profil dosyası yazılır; yükleyici kurulum
/// sonunda kendi profilini (`profiles` nesnesi) buraya ekler.
async fn ensure_launcher_profiles(root: &Path) -> AppResult<()> {
    const PROFILES_FILE: &str = "launcher_profiles.json";
    const STORE_FILE: &str = "launcher_profiles_microsoft_store.json";

    if tokio::fs::try_exists(root.join(PROFILES_FILE))
        .await
        .unwrap_or(false)
        || tokio::fs::try_exists(root.join(STORE_FILE))
            .await
            .unwrap_or(false)
    {
        return Ok(());
    }

    tokio::fs::create_dir_all(root).await?;

    // Resmî launcher'ın `launcher_profiles.json` yapısıyla uyumlu minimal içerik.
    let content = r#"{
  "profiles": {},
  "settings": {
    "crashAssistance": true,
    "enableAnalytics": false,
    "enableAdvanced": false,
    "enableRelease": true,
    "hasSeenOldMinecraft": true,
    "javaArgs": "",
    "keepLauncherOpen": false,
    "locale": "en_us",
    "openIfPinned": false,
    "profileSorting": "lastPlayed",
    "showOnboarding": false,
    "showReleaseTime": true,
    "showSnapshots": false,
    "soundOn": true,
    "syncForce": false,
    "useCustomResolution": false,
    "useNewSkin": true
  },
  "version": 3
}
"#;

    tokio::fs::write(root.join(PROFILES_FILE), content.as_bytes()).await?;

    Ok(())
}

/// `versions/<mc>/<mc>.json` (Mojang düzeni) yoksa önbellekteki **ham**
/// `version.json` içeriğinden yazar.
///
/// Forge/NeoForge yükleyicisi client jar'ı diskte bulamazsa vanilla sürüm
/// JSON'una (`Util.getVanillaVersion`) ihtiyaç duyar; ayrıca bu dosya
/// `minecraft` dizininin standart düzeninin parçasıdır (resmî launcher ve
/// diğer araçlar `versions/<id>/<id>.json` bekler).
async fn ensure_vanilla_version_json(
    app: &AppHandle,
    root: &Path,
    mc_version: &str,
) -> AppResult<()> {
    let path = root
        .join("versions")
        .join(mc_version)
        .join(format!("{mc_version}.json"));

    if tokio::fs::try_exists(&path).await.unwrap_or(false) {
        return Ok(());
    }

    let Some(raw) = versions::read_cached_detail_raw(app, mc_version).await? else {
        return Ok(());
    };

    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    tokio::fs::write(&path, raw).await?;

    Ok(())
}

/// Resmî Forge/NeoForge installer jar'ını indirir ve
/// `java -jar installer.jar --installClient <kök>` ile çalıştırır.
async fn install_jar_installer(
    app: &AppHandle,
    state: &AppState,
    root: &Path,
    mc_version: &str,
    loader: LoaderKind,
    loader_version: &str,
    base_detail: &VersionDetail,
    reporter: &Arc<ProgressReporter>,
) -> AppResult<ProfileOutcome> {
    let label = loader_label(loader);
    let http = &state.http;

    let installer_url = match loader {
        LoaderKind::Neoforge => neoforge_installer_url(loader_version),
        _ => forge_installer_url(mc_version, loader_version),
    };

    reporter.set_stage(LoaderStage::Profile);
    reporter.emit("", true, &format!("{label} yükleyicisi indiriliyor..."));

    let expected_sha1 = fetch_expected_sha1(http, &format!("{installer_url}.sha1")).await;

    let cache_dir = installer_cache_dir(app)?;
    tokio::fs::create_dir_all(&cache_dir).await?;

    let file_name = installer_url
        .rsplit('/')
        .next()
        .unwrap_or("loader-installer.jar")
        .to_string();

    if !installer::is_safe_id(&file_name.replace(".jar", "")) {
        return Err(AppError::Config(format!(
            "Yükleyici dosya adı güvenli değil: {file_name}"
        )));
    }

    let installer_path = cache_dir.join(&file_name);

    let already_cached = match expected_sha1.as_deref() {
        Some(sha1) => downloader::file_sha1_matches(&installer_path, sha1).await,
        None => tokio::fs::metadata(&installer_path)
            .await
            .map(|meta| meta.len() > 0)
            .unwrap_or(false),
    };

    let mut downloaded_files: u64 = 0;
    let mut cached_files: u64 = 0;
    let mut downloaded_bytes: u64 = 0;

    if already_cached {
        cached_files = 1;
    } else {
        let result = downloader::download_file_verified_quiet(
            app,
            http,
            &installer_url,
            &installer_path,
            expected_sha1.as_deref(),
        )
        .await?;

        downloaded_files = 1;
        downloaded_bytes = result.bytes;
    }

    // Installer'ı çalıştıracak Java (gereken ana sürüm temel sürümden gelir).
    let java_path =
        launcher::resolve_java(app, http, None, base_detail.required_java_major()).await?;

    // Forge/NeoForge yükleyicisi `--installClient` için standart Minecraft klasör
    // düzenini bekler: `versions/`, `libraries/`, `versions/<mc>/<mc>.json` ve en
    // önemlisi `launcher_profiles.json` (yoksa "There is no minecraft launcher
    // profile in ..., you need to run the launcher first!" hatasıyla çıkar).
    for dir in [root.join("versions"), root.join("libraries")] {
        tokio::fs::create_dir_all(&dir).await?;
    }

    ensure_launcher_profiles(root).await?;
    ensure_vanilla_version_json(app, root, mc_version).await?;

    reporter.set_stage(LoaderStage::Installing);
    reporter.emit(
        &file_name,
        true,
        &format!("{label} resmî yükleyicisi çalıştırılıyor... (biraz sürebilir)"),
    );

    let mut command = tokio::process::Command::new(&java_path);
    command
        .arg("-jar")
        .arg(&installer_path)
        .arg("--installClient")
        .arg(root)
        .current_dir(root)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());

    // Konsol penceresi açmasın.
    #[cfg(windows)]
    {
        command.creation_flags(0x0800_0000);
    }

    let mut child = command
        .spawn()
        .map_err(|err| AppError::Process(format!("{label} yükleyicisi başlatılamadı: {err}")))?;

    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();

    let stdout_task = stdout.map(|stream| spawn_line_reader(stream, tx.clone()));
    let stderr_task = stderr.map(|stream| spawn_line_reader(stream, tx.clone()));

    // Kanalın kapanması için asıl gönderici bırakılır.
    drop(tx);

    let mut tail: VecDeque<String> = VecDeque::new();
    let mut reader_open = true;

    // İptal + zaman aşımı koruması: yükleyici ağ/Java takılmasında sonsuza
    // kadar asılı kalmasın. Aynı `task_id` `installer_cancel_install` ile
    // iptal edilebilir; kayıt blok sonunda `CancelCleanup` ile temizlenir.
    let cancel = installer::register_cancel(state, &reporter.task_id);
    let _cancel_cleanup = CancelCleanup {
        state,
        task_id: reporter.task_id.clone(),
    };

    let wait = wait_child_guarded(&mut child, Some(&cancel), INSTALLER_TIMEOUT);
    tokio::pin!(wait);

    let status = loop {
        tokio::select! {
            line = rx.recv(), if reader_open => {
                match line {
                    Some(line) => {
                        let line = line.trim().to_string();
                        if line.is_empty() {
                            continue;
                        }

                        let short: String = line.chars().take(120).collect();
                        tail.push_back(short.clone());
                        if tail.len() > 8 {
                            tail.pop_front();
                        }

                        reporter.emit(&file_name, false, &format!("{label}: {short}"));
                    }
                    None => reader_open = false,
                }
            }
            result = &mut wait => break result?,
        }
    };

    if let Some(handle) = stdout_task {
        let _ = handle.await;
    }

    if let Some(handle) = stderr_task {
        let _ = handle.await;
    }

    if !status.success() {
        let detail = tail
            .iter()
            .rev()
            .take(2)
            .cloned()
            .collect::<Vec<String>>()
            .join(" | ");

        return Err(AppError::Process(format!(
            "{label} yükleyicisi başarısız oldu (çıkış kodu: {}). {}",
            status
                .code()
                .map(|code| code.to_string())
                .unwrap_or_else(|| "bilinmiyor".to_string()),
            if detail.is_empty() {
                "Çıktı alınamadı.".to_string()
            } else {
                format!("Son çıktı: {detail}")
            }
        )));
    }

    // Installer profil kimliğini kendisi belirler → önce beklenen, sonra tarama.
    let expected_id = loader_profile_id(mc_version, loader, loader_version);
    let expected_path = loader_profile_path(root, &expected_id);

    let (profile_id, profile_path) = if tokio::fs::try_exists(&expected_path).await.unwrap_or(false)
    {
        (expected_id.clone(), expected_path)
    } else if let Some(found) =
        scan_loader_profile(&root.join("versions"), mc_version, loader).await
    {
        let path = loader_profile_path(root, &found);
        (found, path)
    } else {
        return Err(AppError::NotFound(format!(
                "{label} yükleyicisi tamamlandı ancak profil dosyası bulunamadı (beklenen: {expected_id})."
            )));
    };

    Ok(ProfileOutcome {
        profile_id,
        profile_path,
        downloaded_files,
        cached_files,
        downloaded_bytes,
        notes: vec![format!(
            "{label} resmî yükleyicisi kendi kütüphanelerini indirdi; sayaçlar yalnızca yükleyici jar'ını içerir."
        )],
    })
}

/* --------------------------- Profil keşfi / okuma ------------------------ */

/// `versions/` altında `inheritsFrom == mc_version` olan ve adı yükleyiciyle
/// eşleşen profil kimliğini bulur (Forge/NeoForge installer kimliği kendisi belirler).
pub async fn scan_loader_profile(
    versions_dir: &Path,
    mc_version: &str,
    loader: LoaderKind,
) -> Option<String> {
    let mut entries = tokio::fs::read_dir(versions_dir).await.ok()?;

    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();

        if !path.is_dir() {
            continue;
        }

        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };

        let lower = name.to_ascii_lowercase();

        let matches_loader = match loader {
            LoaderKind::Fabric => lower.contains("fabric"),
            LoaderKind::Quilt => lower.contains("quilt"),
            LoaderKind::Forge => lower.contains("forge") && !lower.contains("neoforge"),
            LoaderKind::Neoforge => lower.contains("neoforge"),
            LoaderKind::Vanilla => false,
        };

        if !matches_loader {
            continue;
        }

        let json_path = path.join(format!("{name}.json"));
        let Ok(bytes) = tokio::fs::read(&json_path).await else {
            continue;
        };

        let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            continue;
        };

        if value.get("inheritsFrom").and_then(|item| item.as_str()) == Some(mc_version) {
            return Some(name.to_string());
        }
    }

    None
}

/// `versions/<id>/<id>.json` dosyasını okur (başlatma planı için).
pub async fn read_loader_profile(
    app: &AppHandle,
    profile_id: &str,
) -> AppResult<Option<VersionDetail>> {
    if !installer::is_safe_id(profile_id) {
        return Err(AppError::Config(format!(
            "Geçersiz yükleyici profil kimliği: {profile_id}"
        )));
    }

    let root = installer::install_root(app)?;
    let path = loader_profile_path(&root, profile_id);

    let Ok(bytes) = tokio::fs::read(&path).await else {
        return Ok(None);
    };

    Ok(serde_json::from_slice::<VersionDetail>(&bytes).ok())
}

/// Profil kaydını yükleyici bilgisiyle günceller.
async fn update_instance_loader(
    app: &AppHandle,
    instance_id: &str,
    loader: LoaderKind,
    loader_version: &str,
    loader_version_id: &str,
) -> AppResult<()> {
    let mut store = crate::commands::instances::load_instances(app).await?;

    let instance = store
        .instances
        .iter_mut()
        .find(|instance| instance.id == instance_id)
        .ok_or_else(|| AppError::NotFound(format!("Profil bulunamadı: {instance_id}")))?;

    instance.loader = loader;
    instance.loader_version = Some(loader_version.to_string());
    instance.loader_version_id = Some(loader_version_id.to_string());

    crate::commands::instances::save_instances(app, &store).await?;

    Ok(())
}

/* ------------------------------ Ana kurulum ------------------------------ */

/// Yükleyici kurulumunun gövdesi.
///
/// `installer_install_loader` komutu **ve** `launcher_launch_instance`
/// (eksik yükleyici dosyalarını otomatik onarma) bu fonksiyonu kullanır.
///
/// `instance_id` verilirse profil kaydı (`instances.json`) yükleyici bilgisiyle
/// güncellenir.
pub async fn install_loader_inner(
    app: &AppHandle,
    state: &AppState,
    mc_version: &str,
    loader: LoaderKind,
    loader_version: &str,
    instance_id: Option<&str>,
) -> AppResult<LoaderInstallResult> {
    if loader == LoaderKind::Vanilla {
        return Err(AppError::Config(
            "Vanilla için mod yükleyicisi kurulmaz.".to_string(),
        ));
    }

    if !installer::is_safe_id(mc_version) {
        return Err(AppError::Config(format!(
            "Geçersiz sürüm kimliği: {mc_version}"
        )));
    }

    let loader_version = loader_version.trim();

    if !is_safe_loader_version(loader_version) {
        return Err(AppError::Config(format!(
            "Geçersiz yükleyici sürümü: {loader_version}"
        )));
    }

    let label = loader_label(loader);
    let task_id = format!("loader-{mc_version}-{}", loader.as_str());

    let reporter = Arc::new(ProgressReporter::new(
        app,
        &task_id,
        mc_version,
        loader,
        loader_version,
    ));

    reporter.set_stage(LoaderStage::Preparing);
    reporter.emit("", true, &format!("{label} yükleyicisi hazırlanıyor..."));

    match install_loader_steps(
        app,
        state,
        mc_version,
        loader,
        loader_version,
        instance_id,
        &reporter,
    )
    .await
    {
        Ok(result) => {
            reporter.finish(&format!("{label} {loader_version} yükleyicisi kuruldu"));
            Ok(result)
        }
        Err(err) => {
            reporter.fail(&err.to_string());
            Err(err)
        }
    }
}

#[allow(clippy::too_many_arguments)]
async fn install_loader_steps(
    app: &AppHandle,
    state: &AppState,
    mc_version: &str,
    loader: LoaderKind,
    loader_version: &str,
    instance_id: Option<&str>,
    reporter: &Arc<ProgressReporter>,
) -> AppResult<LoaderInstallResult> {
    let http = &state.http;
    let root = installer::install_root(app)?;
    let versions_dir = root.join("versions");

    /* 1) Temel sürüm detayı (önbellekte yoksa manifestten çekilir). */
    let base_detail = match versions::read_cached_detail(app, mc_version).await? {
        Some(detail) => detail,
        None => versions::fetch_detail_inner(app, http, mc_version, false).await?,
    };

    /* 2) Temel sürüm kurulu değilse önce o kurulur (install://progress akar). */
    let base_jar = versions_dir
        .join(mc_version)
        .join(format!("{mc_version}.jar"));

    if !tokio::fs::try_exists(&base_jar).await.unwrap_or(false) {
        reporter.set_stage(LoaderStage::Preparing);
        reporter.emit(
            "",
            true,
            &format!("Temel sürüm ({mc_version}) kuruluyor..."),
        );

        installer::install_version_inner(app, state, mc_version, instance_id).await?;
    }

    /* 3) Yükleyiciye özgü profil + kütüphaneler. */
    let outcome = match loader {
        LoaderKind::Fabric | LoaderKind::Quilt => {
            install_meta_profile(
                app,
                http,
                &root,
                mc_version,
                loader,
                loader_version,
                reporter,
            )
            .await?
        }
        LoaderKind::Forge | LoaderKind::Neoforge => {
            install_jar_installer(
                app,
                state,
                &root,
                mc_version,
                loader,
                loader_version,
                &base_detail,
                reporter,
            )
            .await?
        }
        LoaderKind::Vanilla => unreachable!("Vanilla yukarıda reddedildi"),
    };

    /* 4) Profil dosyası gerçekten oluştu mu? */
    if !tokio::fs::try_exists(&outcome.profile_path)
        .await
        .unwrap_or(false)
    {
        return Err(AppError::NotFound(format!(
            "Yükleyici profil dosyası bulunamadı: {}",
            outcome.profile_path.display()
        )));
    }

    /* 5) Profil kaydını güncelle (instance verildiyse). */
    if let Some(instance_id) = instance_id {
        update_instance_loader(
            app,
            instance_id,
            loader,
            loader_version,
            &outcome.profile_id,
        )
        .await?;
    }

    Ok(LoaderInstallResult {
        task_id: reporter.task_id.clone(),
        version_id: mc_version.to_string(),
        loader: loader.as_str().to_string(),
        loader_version: loader_version.to_string(),
        loader_version_id: outcome.profile_id,
        profile_path: outcome.profile_path.to_string_lossy().to_string(),
        downloaded_files: outcome.downloaded_files,
        cached_files: outcome.cached_files,
        downloaded_bytes: outcome.downloaded_bytes,
        notes: outcome.notes,
    })
}

/* ---------------------------- Sürüm listeleri ---------------------------- */

/// Fabric/Quilt meta API yanıtındaki tek kayıt.
#[derive(Debug, Deserialize)]
struct MetaLoaderEntry {
    loader: MetaLoaderInfo,
}

#[derive(Debug, Deserialize)]
struct MetaLoaderInfo {
    version: String,
    #[serde(default)]
    stable: Option<bool>,
}

/// Fabric veya Quilt yükleyici sürümlerini listeler.
async fn meta_loader_versions(
    http: &reqwest::Client,
    base_url: &str,
    mc_version: &str,
    loader: LoaderKind,
) -> AppResult<Vec<LoaderVersionSummary>> {
    let label = loader_label(loader);
    let url = format!("{base_url}/versions/loader/{mc_version}");

    let response = http.get(&url).send().await?;

    if !response.status().is_success() {
        return Err(AppError::NotFound(format!(
            "{label} sürüm listesi alınamadı (Minecraft {mc_version}, HTTP {}).",
            response.status()
        )));
    }

    let entries: Vec<MetaLoaderEntry> = response
        .json()
        .await
        .map_err(|err| AppError::Manifest(format!("{label} sürüm listesi okunamadı: {err}")))?;

    Ok(entries
        .into_iter()
        .map(|entry| LoaderVersionSummary {
            version: entry.loader.version,
            mc_version: mc_version.to_string(),
            loader: loader.as_str().to_string(),
            stable: entry.loader.stable,
            recommended: None,
        })
        .take(MAX_LISTED_VERSIONS)
        .collect())
}

/// Forge sürümlerini listeler (maven-metadata.xml → `{mc}-{forge}` öneki).
async fn forge_loader_versions(
    http: &reqwest::Client,
    mc_version: &str,
) -> AppResult<Vec<LoaderVersionSummary>> {
    // Önerilen / en son sürümler (promosyon dosyası hata verse de devam edilir).
    let mut recommended: Option<String> = None;
    let mut latest: Option<String> = None;

    if let Ok(response) = http.get(FORGE_PROMOTIONS).send().await {
        if response.status().is_success() {
            if let Ok(value) = response.json::<serde_json::Value>().await {
                if let Some(promos) = value.get("promos").and_then(|promos| promos.as_object()) {
                    recommended = promos
                        .get(&format!("{mc_version}-recommended"))
                        .and_then(|item| item.as_str())
                        .map(str::to_string);
                    latest = promos
                        .get(&format!("{mc_version}-latest"))
                        .and_then(|item| item.as_str())
                        .map(str::to_string);
                }
            }
        }
    }

    let xml_url = format!("{FORGE_MAVEN}/maven-metadata.xml");
    let mut versions: Vec<String> = Vec::new();

    let response = http.get(&xml_url).send().await?;

    if response.status().is_success() {
        let text = response.text().await?;
        let prefix = format!("{mc_version}-");

        for raw in extract_xml_versions(&text) {
            if let Some(rest) = raw.strip_prefix(&prefix) {
                // `1.8.9-11.15.1.2318-1.8.9` gibi ek parçalı biçimler de olabilir.
                if !rest.is_empty() && !versions.contains(&rest.to_string()) {
                    versions.push(rest.to_string());
                }
            }
        }
    }

    // Metadata başarısız olsa bile promosyonlardan en az birkaç sürüm sun.
    for candidate in [recommended.clone(), latest.clone()].into_iter().flatten() {
        if !versions.contains(&candidate) {
            versions.push(candidate);
        }
    }

    if versions.is_empty() {
        return Err(AppError::NotFound(format!(
            "Forge sürümü bulunamadı (Minecraft {mc_version})."
        )));
    }

    sort_versions_desc(&mut versions);
    versions.truncate(MAX_LISTED_VERSIONS);

    Ok(versions
        .into_iter()
        .map(|version| {
            let is_recommended = recommended.as_deref() == Some(version.as_str());
            let is_latest = latest.as_deref() == Some(version.as_str());

            LoaderVersionSummary {
                recommended: if is_recommended {
                    Some(true)
                } else if is_latest {
                    Some(false)
                } else {
                    None
                },
                version,
                mc_version: mc_version.to_string(),
                loader: LoaderKind::Forge.as_str().to_string(),
                stable: None,
            }
        })
        .collect())
}

/// NeoForge sürümlerini listeler (maven-metadata.xml → `21.4.*` eşlemesi).
async fn neoforge_loader_versions(
    http: &reqwest::Client,
    mc_version: &str,
) -> AppResult<Vec<LoaderVersionSummary>> {
    let xml_url = format!("{NEOFORGE_MAVEN}/maven-metadata.xml");
    let response = http.get(&xml_url).send().await?;

    if !response.status().is_success() {
        return Err(AppError::Other(format!(
            "NeoForge sürüm listesi alınamadı (HTTP {}).",
            response.status()
        )));
    }

    let text = response.text().await?;

    let mut versions: Vec<String> = extract_xml_versions(&text)
        .into_iter()
        .filter(|version| matches_neoforge_version(version, mc_version))
        .collect();

    if versions.is_empty() {
        return Err(AppError::NotFound(format!(
            "NeoForge sürümü bulunamadı (Minecraft {mc_version})."
        )));
    }

    sort_versions_desc(&mut versions);
    versions.truncate(MAX_LISTED_VERSIONS);

    Ok(versions
        .into_iter()
        .map(|version| LoaderVersionSummary {
            version,
            mc_version: mc_version.to_string(),
            loader: LoaderKind::Neoforge.as_str().to_string(),
            stable: None,
            recommended: None,
        })
        .collect())
}

/* -------------------------------- Komutlar ------------------------------- */

/// Yükleyici sürümlerini listeler (Fabric/Quilt meta API, Forge/NeoForge maven).
///
/// Frontend: `invoke("installer_list_loader_versions", { mcVersion, loader })`
#[tauri::command]
pub async fn installer_list_loader_versions(
    state: State<'_, AppState>,
    mc_version: String,
    loader: String,
) -> AppResult<Vec<LoaderVersionSummary>> {
    let loader = parse_loader_kind(&loader)?;

    if !installer::is_safe_id(&mc_version) {
        return Err(AppError::Config(format!(
            "Geçersiz sürüm kimliği: {mc_version}"
        )));
    }

    match loader {
        LoaderKind::Fabric => {
            meta_loader_versions(&state.http, FABRIC_META, &mc_version, loader).await
        }
        LoaderKind::Quilt => {
            meta_loader_versions(&state.http, QUILT_META, &mc_version, loader).await
        }
        LoaderKind::Forge => forge_loader_versions(&state.http, &mc_version).await,
        LoaderKind::Neoforge => neoforge_loader_versions(&state.http, &mc_version).await,
        LoaderKind::Vanilla => Ok(Vec::new()),
    }
}

/// Mod yükleyicisini (Fabric / Quilt / Forge / NeoForge) kurar.
///
/// - Temel sürüm kurulu değilse önce kurulur.
/// - `instance_id` verilirse profil kaydı yükleyici bilgisiyle güncellenir.
/// - İlerleme `loader://progress` event'iyle yayınlanır.
///
/// Frontend: `invoke("installer_install_loader", { versionId, loader, loaderVersion, instanceId })`
#[tauri::command]
pub async fn installer_install_loader(
    app: AppHandle,
    state: State<'_, AppState>,
    version_id: String,
    loader: String,
    loader_version: String,
    instance_id: Option<String>,
) -> AppResult<LoaderInstallResult> {
    let loader = parse_loader_kind(&loader)?;

    install_loader_inner(
        &app,
        &state,
        &version_id,
        loader,
        &loader_version,
        instance_id.as_deref(),
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn yukleyici_adi_ayristirilir() {
        assert_eq!(parse_loader_kind("fabric").unwrap(), LoaderKind::Fabric);
        assert_eq!(parse_loader_kind("Quilt").unwrap(), LoaderKind::Quilt);
        assert_eq!(parse_loader_kind("FORGE").unwrap(), LoaderKind::Forge);
        assert_eq!(parse_loader_kind("neoforge").unwrap(), LoaderKind::Neoforge);
        assert_eq!(parse_loader_kind(" vanilla ").unwrap(), LoaderKind::Vanilla);

        let error = parse_loader_kind("optifine").unwrap_err().to_string();
        assert!(
            error.contains("Bilinmeyen mod yükleyicisi"),
            "hata: {error}"
        );
    }

    #[test]
    fn güvensiz_yukleyici_surumu_reddedilir() {
        assert!(is_safe_loader_version("0.16.9"));
        assert!(is_safe_loader_version("54.1.22"));
        assert!(is_safe_loader_version("0.27.1"));
        assert!(is_safe_loader_version("21.4.123"));
        assert!(is_safe_loader_version("1.20.1-47.1.106"));

        assert!(!is_safe_loader_version(""));
        assert!(!is_safe_loader_version("../evil"));
        assert!(!is_safe_loader_version("0.16.9/../../x"));
        assert!(!is_safe_loader_version(&"9".repeat(80)));
    }

    #[test]
    fn forge_tam_surumu_ve_installer_adresi() {
        // Kısa biçim → MC sürümü başa eklenir.
        assert_eq!(forge_full_version("1.21.4", "54.1.22"), "1.21.4-54.1.22");
        // Zaten tam biçim → olduğu gibi kalır.
        assert_eq!(
            forge_full_version("1.20.1", "1.20.1-47.4.28"),
            "1.20.1-47.4.28"
        );

        assert_eq!(
            forge_installer_url("1.21.4", "54.1.22"),
            "https://maven.minecraftforge.net/net/minecraftforge/forge/1.21.4-54.1.22/forge-1.21.4-54.1.22-installer.jar"
        );
    }

    #[test]
    fn neoforge_installer_adresi() {
        assert_eq!(
            neoforge_installer_url("21.4.123"),
            "https://maven.neoforged.net/releases/net/neoforged/neoforge/21.4.123/neoforge-21.4.123-installer.jar"
        );
    }

    #[test]
    fn profil_kimlikleri_standart_bicimde() {
        assert_eq!(
            loader_profile_id("1.21.4", LoaderKind::Fabric, "0.16.9"),
            "fabric-loader-0.16.9-1.21.4"
        );
        assert_eq!(
            loader_profile_id("1.21.4", LoaderKind::Quilt, "0.27.1"),
            "quilt-loader-0.27.1-1.21.4"
        );
        assert_eq!(
            loader_profile_id("1.21.4", LoaderKind::Forge, "54.1.22"),
            "1.21.4-54.1.22"
        );
        assert_eq!(
            loader_profile_id("1.21.4", LoaderKind::Neoforge, "21.4.123"),
            "neoforge-21.4.123"
        );
        assert_eq!(
            loader_profile_id("1.21.4", LoaderKind::Vanilla, ""),
            "1.21.4"
        );
    }

    #[test]
    fn profil_adresleri_dogru_kurulur() {
        assert_eq!(
            fabric_profile_url("1.21.4", "0.16.9"),
            "https://meta.fabricmc.net/v2/versions/loader/1.21.4/0.16.9/profile/json"
        );
        assert_eq!(
            quilt_profile_url("1.21.4", "0.27.1"),
            "https://meta.quiltmc.org/v3/versions/loader/1.21.4/0.27.1/profile/json"
        );
    }

    #[test]
    fn neoforge_surum_eslesmesi() {
        assert_eq!(neoforge_mc_prefix("1.21.4"), "21.4");
        assert_eq!(neoforge_mc_prefix("1.20.4"), "20.4");
        // 1.20.1 özel durumu `matches_neoforge_version` içinde ele alınır.
        assert_eq!(neoforge_mc_prefix("1.20.1"), "20.1");

        assert!(matches_neoforge_version("21.4.123", "1.21.4"));
        assert!(matches_neoforge_version("21.4.161", "1.21.4"));
        assert!(!matches_neoforge_version("21.1.100", "1.21.4"));
        assert!(!matches_neoforge_version("21.4.123-beta", "1.21.4"));
        assert!(!matches_neoforge_version("21.4.0+snapshot-1", "1.21.4"));

        // 1.20.1 özel biçimi
        assert!(matches_neoforge_version("1.20.1-47.1.106", "1.20.1"));
        assert!(!matches_neoforge_version("47.1.106", "1.20.1"));
        assert!(!matches_neoforge_version("1.20.1-47.1.106-beta", "1.20.1"));
    }

    #[test]
    fn maven_meta_tasi_xml_okunur() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<metadata>
  <versioning>
    <latest>21.4.161</latest>
    <versions>
      <version>21.4.123</version>
      <version>21.4.161</version>
      <version>21.3.0</version>
    </versions>
  </versioning>
</metadata>"#;

        assert_eq!(
            extract_xml_versions(xml),
            vec!["21.4.123", "21.4.161", "21.3.0"]
        );
    }

    #[test]
    fn surumler_sayisal_olarak_siralanir() {
        let mut versions = vec![
            "54.1.2".to_string(),
            "54.1.22".to_string(),
            "54.0.1".to_string(),
            "21.4.161".to_string(),
            "21.4.9".to_string(),
        ];

        sort_versions_desc(&mut versions);

        assert_eq!(
            versions,
            vec!["54.1.22", "54.1.2", "54.0.1", "21.4.161", "21.4.9"]
        );
    }

    #[tokio::test]
    async fn launcher_profiles_dosyasi_eksikse_olusturulur_ve_mevcudu_ezmez() {
        let root =
            std::env::temp_dir().join(format!("mineforge-profiles-test-{}", uuid::Uuid::new_v4()));

        // Kök dizin yokken bile dosya oluşturulur (resmî launcher'ın yapısıyla uyumlu).
        ensure_launcher_profiles(&root)
            .await
            .expect("launcher_profiles.json yazılamadı");

        let path = root.join("launcher_profiles.json");
        assert!(path.is_file(), "launcher_profiles.json oluşturulmalı");

        let value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).expect("dosya okunamadı"))
                .expect("geçerli JSON olmalı");
        assert!(
            value.get("profiles").is_some_and(|p| p.is_object()),
            "profiles nesnesi olmalı: {value}"
        );
        assert_eq!(
            value.get("version").and_then(|v| v.as_u64()),
            Some(3),
            "version = 3 olmalı"
        );

        // Var olan dosya (ör. yükleyicinin eklediği profiller) EZİLMEZ.
        std::fs::write(
            &path,
            r#"{"profiles":{"neoforge-21.1.268":{"lastVersionId":"neoforge-21.1.268"}}}"#,
        )
        .expect("özel içerik yazılamadı");

        ensure_launcher_profiles(&root).await.unwrap();

        let after = std::fs::read_to_string(&path).expect("dosya okunamadı");
        assert!(
            after.contains("neoforge-21.1.268"),
            "mevcut profil içeriği korunmalı: {after}"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn microsoft_store_profil_dosyasi_varsa_yeni_dosya_yazilmaz() {
        let root =
            std::env::temp_dir().join(format!("mineforge-store-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).expect("dizin oluşturulamadı");
        std::fs::write(root.join("launcher_profiles_microsoft_store.json"), "{}")
            .expect("store dosyası yazılamadı");

        ensure_launcher_profiles(&root).await.unwrap();

        assert!(
            !root.join("launcher_profiles.json").exists(),
            "store varyantı varken ikinci dosya yazılmamalı"
        );

        let _ = std::fs::remove_dir_all(&root);
    }

    /* ------------------------- Canlı doğrulama testleri ------------------- */

    /// Canlı: `cargo test --lib -- --ignored canli_`
    #[ignore = "canlı ağ erişimi gerektirir"]
    #[tokio::test]
    async fn canli_yukleyici_listeleri_okunur() {
        let http = reqwest::Client::builder()
            .user_agent("MineForge/test")
            .build()
            .expect("HTTP istemcisi");

        let fabric = meta_loader_versions(&http, FABRIC_META, "1.21.4", LoaderKind::Fabric)
            .await
            .expect("Fabric listesi alınamadı");
        assert!(!fabric.is_empty());
        assert!(fabric.iter().all(|item| item.loader == "fabric"));

        let quilt = meta_loader_versions(&http, QUILT_META, "1.21.4", LoaderKind::Quilt)
            .await
            .expect("Quilt listesi alınamadı");
        assert!(!quilt.is_empty());

        let forge = forge_loader_versions(&http, "1.20.1")
            .await
            .expect("Forge listesi alınamadı");
        assert!(!forge.is_empty());
        assert!(forge.iter().any(|item| item.recommended == Some(true)));

        let neoforge = neoforge_loader_versions(&http, "1.21.4")
            .await
            .expect("NeoForge listesi alınamadı");
        assert!(!neoforge.is_empty());
        assert!(neoforge
            .iter()
            .all(|item| item.version.starts_with("21.4.")));
    }

    /// Canlı: Fabric profil JSON'u modelimize (`VersionDetail`) ayrıştırılıyor mu?
    #[ignore = "canlı ağ erişimi gerektirir"]
    #[tokio::test]
    async fn canli_fabric_profili_ayristirilir() {
        let http = reqwest::Client::builder()
            .user_agent("MineForge/test")
            .build()
            .expect("HTTP istemcisi");

        let response = http
            .get(fabric_profile_url("1.21.4", "0.16.9"))
            .send()
            .await
            .expect("Fabric profili istenemedi");
        assert!(response.status().is_success());

        let text = response.text().await.expect("gövde okunamadı");
        let profile: VersionDetail =
            serde_json::from_str(&text).expect("Fabric profili ayrıştırılamadı");

        assert_eq!(profile.inherits_from.as_deref(), Some("1.21.4"));
        assert!(profile.main_class.contains("KnotClient"));
        assert!(!profile.libraries.is_empty());

        // En az bir kütüphane maven `url` tabanlı olmalı (Fabric biçimi).
        assert!(profile
            .libraries
            .iter()
            .any(|library| library.url.as_deref() == Some("https://maven.fabricmc.net/")));
    }

    /* ------------------- Yükleyici süreç koruması (timeout/iptal) --------- */

    /// Uzun süren bir süreç başlatır (platformdan bağımsız test yardımcısı).
    fn uzun_surec() -> tokio::process::Command {
        #[cfg(windows)]
        {
            let mut cmd = tokio::process::Command::new("cmd");
            cmd.args(["/c", "ping", "-n", "20", "127.0.0.1"]);
            cmd.stdout(Stdio::null()).stderr(Stdio::null());
            cmd
        }

        #[cfg(not(windows))]
        {
            let mut cmd = tokio::process::Command::new("sleep");
            cmd.arg("20");
            cmd
        }
    }

    #[tokio::test]
    async fn yukleyici_zaman_asiminda_oldurulur() {
        let mut child = uzun_surec().spawn().expect("süreç başlatılamadı");

        let err = wait_child_guarded(&mut child, None, Duration::from_millis(300))
            .await
            .expect_err("zaman aşımı bekleniyordu");

        assert!(err.to_string().contains("zaman aşımı"), "{err}");
    }

    #[tokio::test]
    async fn yukleyici_iptal_bayragiyla_durdurulur() {
        let mut child = uzun_surec().spawn().expect("süreç başlatılamadı");
        let cancel = Arc::new(AtomicBool::new(true));

        let err = wait_child_guarded(&mut child, Some(&cancel), Duration::from_secs(30))
            .await
            .expect_err("iptal bekleniyordu");

        assert!(err.to_string().contains("iptal"), "{err}");
    }

    #[tokio::test]
    async fn yukleyici_normal_cikista_dilim_kesintileri_sonucu_kaybetmez() {
        // Süreç ~1 sn sürer → 250 ms'lik bekleme dilimleri kesintiye uğrar;
        // çıkış durumu yine de kaybolmadan dönmelidir (dilim iptali sonrası
        // kurtarma).
        #[cfg(windows)]
        let mut cmd = {
            let mut c = tokio::process::Command::new("cmd");
            c.args(["/c", "ping", "-n", "2", "127.0.0.1"]);
            c.stdout(Stdio::null()).stderr(Stdio::null());
            c
        };

        #[cfg(not(windows))]
        let mut cmd = tokio::process::Command::new("true");

        let mut child = cmd.spawn().expect("süreç başlatılamadı");

        let status = wait_child_guarded(&mut child, None, Duration::from_secs(30))
            .await
            .expect("normal çıkış");

        assert!(status.success(), "beklenen başarılı çıkış");
    }
}
