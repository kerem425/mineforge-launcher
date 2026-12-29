//! Java çalışma zamanı tespiti ve **otomatik JRE kurulumu (Adoptium)**.
//!
//! Taranan yerler: `JAVA_HOME`, `PATH`, yaygın JDK kurulum dizinleri,
//! `.minecraft/runtime` (Mojang'ın JRE'leri) ve `<app_data_dir>/runtimes/java-*`
//! (MineForge'un indirdiği Temurin JRE'leri).
//!
//! Her aday `java -XshowSettings:properties -version` ile asenkron olarak
//! sorgulanır (6 sn timeout) — ana thread asla bloke olmaz.
//!
//! Otomatik kurulum: Adoptium v3 API → OS/mimariye uygun JRE arşivi (`.zip`
//! veya `.tar.gz`) → `runtimes/downloads/` → SHA-256 doğrulama →
//! `runtimes/java-<major>/` altına izole çıkarma. İlerleme `java://progress`
//! event'i ile ~120 ms aralıkla UI'a yayınlanır.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use tauri::{AppHandle, Emitter, Manager, State};
use tokio::io::AsyncWriteExt;
use tokio::process::Command;

use crate::error::{AppError, AppResult};
use crate::models::java::{
    JavaInstallProgress, JavaInstallResult, JavaInstallStage, JavaInstallation,
};
use crate::AppState;

const PROBE_TIMEOUT: Duration = Duration::from_secs(6);
/// `.minecraft/runtime` altında en fazla kaç klasör derinliği taranır.
const RUNTIME_MAX_DEPTH: usize = 5;

/// Adoptium v3 "son sürümler" uç noktası (hotspot JVM, Eclipse Temurin).
const ADOPTIUM_LATEST_URL: &str = "https://api.adoptium.net/v3/assets/latest";
/// API isteği zaman aşımı (küçük JSON yanıtı).
const ADOPTIUM_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// İlerleme event'i aralığı.
const EMIT_INTERVAL: Duration = Duration::from_millis(120);
/// SHA-256 okuma parçası (1 MiB).
const HASH_CHUNK: usize = 1024 * 1024;
/// `java://progress` event adı.
pub const JAVA_PROGRESS_EVENT: &str = "java://progress";

fn java_executable_name() -> &'static str {
    if cfg!(windows) {
        "java.exe"
    } else {
        "java"
    }
}

fn javaw_executable_name() -> &'static str {
    if cfg!(windows) {
        "javaw.exe"
    } else {
        "java"
    }
}

/// Dizinde `bin/java(.exe)` var mı? Varsa yolunu ekler.
async fn push_if_jdk(root: &Path, out: &mut Vec<PathBuf>) {
    let candidate = root.join("bin").join(java_executable_name());
    if tokio::fs::try_exists(&candidate).await.unwrap_or(false) {
        out.push(candidate);
    }
}

/// Alt klasörleri (JDK kurulumları gibi) tek seviye tarar.
async fn push_children_jdks(root: &Path, out: &mut Vec<PathBuf>) {
    let Ok(mut entries) = tokio::fs::read_dir(root).await else {
        return;
    };

    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        if path.is_dir() {
            push_if_jdk(&path, out).await;
        }
    }
}

/// Mojang runtime dizini gibi iç içe yapıları sınırlı derinlikte tarar.
async fn walk_for_java(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth == 0 {
        return;
    }

    let Ok(mut entries) = tokio::fs::read_dir(dir).await else {
        return;
    };

    while let Ok(Some(entry)) = entries.next_entry().await {
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let candidate = path.join(java_executable_name());
        if tokio::fs::try_exists(&candidate).await.unwrap_or(false) {
            out.push(candidate);
        }

        Box::pin(walk_for_java(&path, depth - 1, out)).await;
    }
}

async fn collect_candidates() -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    // 1) JAVA_HOME
    if let Ok(java_home) = std::env::var("JAVA_HOME") {
        if !java_home.trim().is_empty() {
            push_if_jdk(Path::new(&java_home), &mut candidates).await;
        }
    }

    // 2) PATH üzerindeki java
    if let Ok(path_var) = std::env::var("PATH") {
        for entry in std::env::split_paths(&path_var) {
            let candidate = entry.join(java_executable_name());
            if tokio::fs::try_exists(&candidate).await.unwrap_or(false) {
                candidates.push(candidate);
            }
        }
    }

    // 3) Yaygın kurulum kökleri
    let mut roots: Vec<PathBuf> = Vec::new();

    if cfg!(windows) {
        for base in [
            r"C:\Program Files\Java",
            r"C:\Program Files\Eclipse Adoptium",
            r"C:\Program Files\Microsoft",
            r"C:\Program Files\Zulu",
            r"C:\Program Files\BellSoft",
            r"C:\Program Files\Amazon Corretto",
            r"C:\Program Files\Semeru",
            r"C:\Program Files (x86)\Java",
        ] {
            roots.push(PathBuf::from(base));
        }

        if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
            roots.push(
                Path::new(&local_app_data)
                    .join("Programs")
                    .join("Eclipse Adoptium"),
            );
        }
    } else {
        roots.push(PathBuf::from("/usr/lib/jvm"));
        roots.push(PathBuf::from("/Library/Java/JavaVirtualMachines"));
    }

    for root in &roots {
        push_if_jdk(root, &mut candidates).await;
        push_children_jdks(root, &mut candidates).await;
    }

    // 4) Mojang'ın indirdiği JRE'ler: .minecraft/runtime
    if let Some(data_dir) = dirs::data_dir() {
        let runtime_dir = data_dir.join(".minecraft").join("runtime");
        walk_for_java(&runtime_dir, RUNTIME_MAX_DEPTH, &mut candidates).await;
    }

    candidates
}

fn parse_major(version: &str) -> u32 {
    if version.starts_with("1.") {
        // "1.8.0_402" → 8
        version
            .split('.')
            .nth(1)
            .and_then(|part| part.parse::<u32>().ok())
            .unwrap_or(0)
    } else {
        // "21.0.5" → 21
        version
            .split(['.', '-', '+'])
            .next()
            .and_then(|part| part.parse::<u32>().ok())
            .unwrap_or(0)
    }
}

fn extract_property<'a>(output: &'a str, key: &str) -> Option<&'a str> {
    output.lines().find_map(|line| {
        let line = line.trim();
        let rest = line.strip_prefix(key)?;
        let value = rest.trim_start().strip_prefix('=')?.trim();
        if value.is_empty() {
            None
        } else {
            Some(value)
        }
    })
}

/// `java -XshowSettings:properties -version` çıktısını ayrıştırır.
async fn probe_java(path: &Path) -> Option<JavaInstallation> {
    let probe = async {
        let mut command = Command::new(path);
        command
            .arg("-XshowSettings:properties")
            .arg("-version")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // GUI uygulamasında konsol penceresi açılmasın.
        #[cfg(windows)]
        {
            command.creation_flags(0x0800_0000);
        }

        command.output().await.ok()
    };

    let output = tokio::time::timeout(PROBE_TIMEOUT, probe).await.ok()??;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let combined = format!("{stdout}\n{stderr}");

    let version_string = extract_property(&combined, "java.version")
        .or_else(|| {
            // "-version" çıktısı: openjdk version "21.0.5" 2024-10-15
            combined.lines().find_map(|line| {
                let line = line.trim();
                if !line.contains("version") {
                    return None;
                }
                let start = line.find('"')? + 1;
                let end = line[start..].find('"')? + start;
                Some(&line[start..end])
            })
        })?
        .to_string();

    let version_major = parse_major(&version_string);

    let vendor = extract_property(&combined, "java.vendor")
        .unwrap_or("Bilinmiyor")
        .to_string();

    let arch = extract_property(&combined, "os.arch").unwrap_or("");
    let is64_bit = arch.contains("64") || arch.contains("aarch64");

    // Oyun başlatmada konsol penceresi olmaması için javaw.exe tercih edilir.
    let launch_path = match path.parent() {
        Some(dir) => {
            let javaw = dir.join(javaw_executable_name());
            if tokio::fs::try_exists(&javaw).await.unwrap_or(false) {
                javaw
            } else {
                path.to_path_buf()
            }
        }
        None => path.to_path_buf(),
    };

    Some(JavaInstallation {
        path: launch_path.to_string_lossy().to_string(),
        version_major,
        version_string,
        vendor,
        is64_bit,
        // Yönetilen runtime kontrolü `detect_installations` içinde yapılır.
        is_managed: false,
    })
}

/// Windows'ta `fs::canonicalize` yolun başına `\\?\` ("verbatim") öneki ekler.
/// Bu önek UI'da (`\\?\C:\...`) çirkin görünür; ayrıca `starts_with(runtimes_root)`
/// gibi önek karşılaştırmalarını bozar. Sade yola indirgenir.
///
/// `\\?\UNC\server\share` → `\\server\share` (ağ yolları korunur).
fn strip_verbatim_prefix(path: PathBuf) -> PathBuf {
    let text = path.to_string_lossy();

    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        return PathBuf::from(format!(r"\\{rest}"));
    }

    if let Some(rest) = text.strip_prefix(r"\\?\") {
        return PathBuf::from(rest);
    }

    path
}

/// Sistemdeki tüm Java kurulumlarını (sürüme göre azalan) döndürür.
#[tauri::command]
pub async fn java_detect_installations(app: AppHandle) -> AppResult<Vec<JavaInstallation>> {
    Ok(detect_installations(&app).await)
}

/// Komut dışından da kullanılabilen tarama (oyun başlatma Java seçimi için).
///
/// `<app_data_dir>/runtimes/java-*` altındaki MineForge JRE'leri de taranır ve
/// `is_managed = true` olarak işaretlenir.
pub async fn detect_installations(app: &AppHandle) -> Vec<JavaInstallation> {
    let mut candidates = collect_candidates().await;

    // MineForge'un indirdiği JRE'ler: runtimes/java-8, runtimes/java-21, ...
    let managed_root = runtimes_root(app).ok();
    if let Some(root) = managed_root.as_ref() {
        push_children_jdks(root, &mut candidates).await;
    }

    let mut seen: HashSet<String> = HashSet::new();
    let mut installations: Vec<JavaInstallation> = Vec::new();

    for candidate in candidates {
        // Symlink/tekrarları ayıkla
        let canonical = strip_verbatim_prefix(
            tokio::fs::canonicalize(&candidate)
                .await
                .unwrap_or_else(|_| candidate.clone()),
        );

        let key = canonical.to_string_lossy().to_lowercase();
        if !seen.insert(key) {
            continue;
        }

        if let Some(mut java) = probe_java(&canonical).await {
            if java.version_major > 0 {
                if let Some(root) = managed_root.as_ref() {
                    java.is_managed = canonical.starts_with(root);
                }
                installations.push(java);
            }
        }
    }

    installations.sort_by(|a, b| {
        b.version_major
            .cmp(&a.version_major)
            .then_with(|| b.is_managed.cmp(&a.is_managed))
            .then_with(|| a.path.cmp(&b.path))
    });
    installations.dedup_by(|a, b| a.version_major == b.version_major && a.path == b.path);

    installations
}

/* ------------------------ Yönetilen runtime dizinleri -------------------- */

/// `<app_data_dir>/runtimes`
pub fn runtimes_root(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Config(format!("Uygulama veri dizini bulunamadı: {err}")))?;

    Ok(dir.join("runtimes"))
}

/// `<app_data_dir>/runtimes/java-<major>` — sürüm başına izole klasör.
pub fn runtime_dir(app: &AppHandle, major: u32) -> AppResult<PathBuf> {
    Ok(runtimes_root(app)?.join(format!("java-{major}")))
}

/// `<app_data_dir>/runtimes/downloads` — indirilen arşivlerin önbelleği.
pub fn downloads_dir(app: &AppHandle) -> AppResult<PathBuf> {
    Ok(runtimes_root(app)?.join("downloads"))
}

fn validate_major(major: u32) -> AppResult<()> {
    if !(8..=99).contains(&major) {
        return Err(AppError::Config(format!(
            "Geçersiz Java ana sürümü: {major}. (8-99 arası olmalı, örn. 8, 17, 21)"
        )));
    }

    Ok(())
}

/// Adoptium API'nin beklediği işletim sistemi adı (`windows` / `linux` / `mac`).
fn adoptium_os() -> &'static str {
    if cfg!(windows) {
        "windows"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    }
}

/// Adoptium API'nin beklediği mimari adı (`x64` / `aarch64` / `x32` / `arm`).
fn adoptium_arch() -> &'static str {
    match std::env::consts::ARCH {
        "x86_64" => "x64",
        "aarch64" => "aarch64",
        "x86" => "x32",
        "arm" => "arm",
        other => other,
    }
}

/// Arşiv adı `.tar.gz` / `.tgz` mi? (Linux/macOS) — aksi halde `.zip`.
fn is_tar_gz_archive(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.ends_with(".tar.gz") || lower.ends_with(".tgz")
}

/// Dizinde çalıştırılabilir Java var mı? (`bin/javaw.exe` veya `bin/java`)
fn has_java_binary(dir: &Path) -> bool {
    let bin = dir.join("bin");

    bin.join(javaw_executable_name()).exists() || bin.join(java_executable_name()).exists()
}

/* ------------------------------ Adoptium API ----------------------------- */

#[derive(Debug, Deserialize)]
struct AdoptiumAsset {
    binary: AdoptiumBinary,
    #[serde(default)]
    version: AdoptiumVersion,
}

#[derive(Debug, Deserialize)]
struct AdoptiumBinary {
    package: AdoptiumPackage,
}

#[derive(Debug, Deserialize)]
struct AdoptiumPackage {
    /// Arşiv dosya adı (örn. `OpenJDK21U-jre_x64_windows_hotspot_21.0.13.1_2.zip`).
    name: String,
    /// Doğrudan indirme adresi (GitHub release).
    link: String,
    #[serde(default)]
    size: u64,
    /// SHA-256 (hex) — boşsa doğrulama atlanır.
    #[serde(default)]
    checksum: String,
}

#[derive(Debug, Default, Deserialize)]
struct AdoptiumVersion {
    #[serde(default)]
    major: u32,
}

/// Adoptium'dan istenen ana sürüme uygun JRE arşivini bulur.
async fn fetch_adoptium_asset(http: &reqwest::Client, major: u32) -> AppResult<AdoptiumAsset> {
    let url = format!(
        "{}/{major}/hotspot?architecture={}&image_type=jre&os={}&vendor=eclipse",
        ADOPTIUM_LATEST_URL,
        adoptium_arch(),
        adoptium_os()
    );

    let response = http
        .get(&url)
        .timeout(ADOPTIUM_REQUEST_TIMEOUT)
        .send()
        .await
        .map_err(|err| {
            AppError::Other(format!(
                "Adoptium API'sine ulaşılamadı: {err}. İnternet bağlantınızı kontrol edin."
            ))
        })?;

    if !response.status().is_success() {
        return Err(AppError::Other(format!(
            "Adoptium API'si beklenmeyen yanıt döndü (HTTP {}).",
            response.status()
        )));
    }

    let assets: Vec<AdoptiumAsset> = response
        .json()
        .await
        .map_err(|err| AppError::Other(format!("Adoptium yanıtı okunamadı: {err}")))?;

    // En yüksek sürümü tercih et (genelde tek eleman döner).
    assets
        .into_iter()
        .max_by_key(|asset| asset.version.major)
        .ok_or_else(|| {
            AppError::Other(format!(
                "Java {major} için Adoptium'da JRE bulunamadı (os: {}, mimari: {}).",
                adoptium_os(),
                adoptium_arch()
            ))
        })
}

/// API'den gelen dosya adını güvenli tek dosya adına indirger.
fn sanitize_archive_name(name: &str) -> AppResult<String> {
    let file_name = Path::new(name)
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default();

    if file_name.is_empty() || file_name.contains("..") {
        return Err(AppError::Config(format!(
            "Adoptium arşiv adı geçersiz: {name}"
        )));
    }

    Ok(file_name)
}

/* ---------------------------- İlerleme / hash ---------------------------- */

fn emit_java_progress(app: &AppHandle, progress: JavaInstallProgress) {
    let _ = app.emit(JAVA_PROGRESS_EVENT, progress);
}

/// Tek seferlik aşama bildirimi (yüzde sabit).
fn emit_stage(
    app: &AppHandle,
    task_id: &str,
    major: u32,
    stage: JavaInstallStage,
    percent: f64,
    message: &str,
) {
    emit_java_progress(
        app,
        JavaInstallProgress {
            task_id: task_id.to_string(),
            major_version: major,
            stage,
            file_name: String::new(),
            downloaded_bytes: 0,
            total_bytes: 0,
            percent,
            finished: false,
            message: message.to_string(),
            message_key: format!("java.stage.{}", stage.as_str()),
        },
    );
}

/// Dosyanın SHA-256 özetini chunk bazlı hesaplar (CPU yoğun → `spawn_blocking`).
async fn hash_file_sha256(path: &Path) -> AppResult<String> {
    let path = path.to_path_buf();

    let hash = tokio::task::spawn_blocking(move || -> std::io::Result<String> {
        use std::io::Read;

        let mut file = std::fs::File::open(&path)?;
        let mut hasher = Sha256::new();
        let mut buffer = vec![0u8; HASH_CHUNK];

        loop {
            let read = file.read(&mut buffer)?;
            if read == 0 {
                break;
            }
            hasher.update(&buffer[..read]);
        }

        Ok(hex::encode(hasher.finalize()))
    })
    .await
    .map_err(|err| AppError::Other(format!("Hash görevi iptal edildi: {err}")))??;

    Ok(hash)
}

/// Arşivi indirir; ilerlemeyi `java://progress` ile yayınlar.
async fn download_archive(
    app: &AppHandle,
    http: &reqwest::Client,
    url: &str,
    dest: &Path,
    expected_size: u64,
    expected_sha256: Option<&str>,
    major: u32,
    task_id: &str,
    file_name: &str,
) -> AppResult<()> {
    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let response = http
        .get(url)
        .send()
        .await
        .map_err(|err| AppError::Other(format!("JRE arşivi indirilemedi: {err}")))?;

    if !response.status().is_success() {
        return Err(AppError::Other(format!(
            "JRE arşivi indirilemedi (HTTP {}).",
            response.status()
        )));
    }

    let total_bytes = response.content_length().unwrap_or(expected_size);
    let part_path = {
        let mut os = dest.as_os_str().to_os_string();
        os.push(".part");
        PathBuf::from(os)
    };

    let mut file = tokio::fs::File::create(&part_path).await?;
    let mut stream = response.bytes_stream();
    let mut hasher = Sha256::new();

    let mut downloaded: u64 = 0;
    let started = Instant::now();
    let mut last_emit = started - EMIT_INTERVAL;

    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;

        if last_emit.elapsed() >= EMIT_INTERVAL {
            let elapsed = started.elapsed().as_secs_f64().max(0.001);
            let speed = (downloaded as f64 / elapsed) as u64;

            emit_java_progress(
                app,
                JavaInstallProgress {
                    task_id: task_id.to_string(),
                    major_version: major,
                    stage: JavaInstallStage::Downloading,
                    file_name: file_name.to_string(),
                    downloaded_bytes: downloaded,
                    total_bytes,
                    percent: percent_of(downloaded, total_bytes),
                    finished: false,
                    message: format!("JRE indiriliyor... ({}/sn)", format_bytes(speed)),
                    message_key: "java.stage.downloading".to_string(),
                },
            );

            last_emit = Instant::now();
        }
    }

    file.flush().await?;
    drop(file);

    let actual_sha256 = hex::encode(hasher.finalize());

    // --- SHA-256 doğrulama ---
    if let Some(expected) = expected_sha256 {
        if !expected.is_empty() && !actual_sha256.eq_ignore_ascii_case(expected) {
            let _ = tokio::fs::remove_file(&part_path).await;

            return Err(AppError::Other(format!(
                "JRE arşivi doğrulanamadı (SHA-256 uyuşmuyor). Beklenen: {expected}, gerçek: {actual_sha256}"
            )));
        }
    }

    tokio::fs::rename(&part_path, dest).await?;

    emit_java_progress(
        app,
        JavaInstallProgress {
            task_id: task_id.to_string(),
            major_version: major,
            stage: JavaInstallStage::Downloading,
            file_name: file_name.to_string(),
            downloaded_bytes: downloaded,
            total_bytes: total_bytes.max(downloaded),
            percent: 100.0,
            finished: false,
            message: "JRE indirildi.".to_string(),
            message_key: "java.stage.downloaded".to_string(),
        },
    );

    Ok(())
}

fn percent_of(done: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        (done as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
    }
}

/// İnsan okunur bayt biçimi (UI'daki `formatBytes` ile aynı mantık).
fn format_bytes(bytes: u64) -> String {
    const UNITS: [&str; 4] = ["B", "KB", "MB", "GB"];

    if bytes == 0 {
        return "0 B".to_string();
    }

    let mut value = bytes as f64;
    let mut unit = 0usize;

    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }

    if unit == 0 {
        format!("{} {}", bytes, UNITS[unit])
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/* ---------------------------- Arşiv çıkarma ------------------------------- */

/// Arşivdeki toplam girdi sayısı (çıkarma yüzdesi için).
fn count_archive_entries(archive: &Path) -> AppResult<u64> {
    let name = archive
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_default();

    if is_tar_gz_archive(&name) {
        let file = std::fs::File::open(archive)?;
        let decoder = flate2::read::GzDecoder::new(file);
        let mut tar = tar::Archive::new(decoder);
        let mut total: u64 = 0;

        for entry in tar
            .entries()
            .map_err(|err| AppError::Other(format!("JRE arşivi okunamadı: {err}")))?
        {
            // Başlıkları sayarken içerik atlanır (tar akışı sıralıdır).
            let mut entry =
                entry.map_err(|err| AppError::Other(format!("JRE arşivi okunamadı: {err}")))?;
            let _ = std::io::copy(&mut entry, &mut std::io::sink());
            total += 1;
        }

        Ok(total)
    } else {
        let file = std::fs::File::open(archive)?;
        let zip = zip::ZipArchive::new(file)
            .map_err(|err| AppError::Other(format!("JRE arşivi açılamadı: {err}")))?;

        Ok(zip.len() as u64)
    }
}

/// `.zip` arşivini hedefe çıkarır; her girdiden sonra `on_progress` çağrılır.
fn extract_zip_into(
    archive: &Path,
    dest: &Path,
    on_progress: &mut dyn FnMut(u64),
) -> AppResult<()> {
    use std::io::copy;

    let file = std::fs::File::open(archive)?;
    let mut zip = zip::ZipArchive::new(file)
        .map_err(|err| AppError::Other(format!("JRE arşivi açılamadı: {err}")))?;

    for index in 0..zip.len() {
        let mut entry = zip
            .by_index(index)
            .map_err(|err| AppError::Other(format!("JRE arşivi girdisi okunamadı: {err}")))?;

        // Güvenlik: yol geçişi (`../`) engellenir.
        if let Some(enclosed) = entry.enclosed_name() {
            let out_path: PathBuf = dest.join(&enclosed);

            if entry.is_dir() {
                std::fs::create_dir_all(&out_path)?;
            } else {
                if let Some(parent) = out_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }

                let mut out = std::fs::File::create(&out_path)?;
                copy(&mut entry, &mut out)?;

                // Unix'te çalıştırılabilir izinleri korunur (bin/java için kritik).
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;

                    if let Some(mode) = entry.unix_mode() {
                        let _ = std::fs::set_permissions(
                            &out_path,
                            std::fs::Permissions::from_mode(mode),
                        );
                    }
                }
            }
        }

        on_progress((index + 1) as u64);
    }

    Ok(())
}

/// `.tar.gz` / `.tgz` arşivini hedefe çıkarır (izinler `unpack_in` ile korunur).
fn extract_tar_gz_into(
    archive: &Path,
    dest: &Path,
    on_progress: &mut dyn FnMut(u64),
) -> AppResult<()> {
    let file = std::fs::File::open(archive)?;
    let decoder = flate2::read::GzDecoder::new(file);
    let mut tar = tar::Archive::new(decoder);
    let entries = tar
        .entries()
        .map_err(|err| AppError::Other(format!("JRE arşivi okunamadı: {err}")))?;

    let mut done: u64 = 0;

    for entry in entries {
        let mut entry =
            entry.map_err(|err| AppError::Other(format!("JRE arşivi girdisi okunamadı: {err}")))?;

        // `unpack_in` yol geçişini reddeder (güvenli çıkarma).
        entry
            .unpack_in(dest)
            .map_err(|err| AppError::Other(format!("JRE arşivi çıkarılamadı: {err}")))?;

        done += 1;
        on_progress(done);
    }

    Ok(())
}

/// Çıkarılan klasördeki gerçek JRE kökünü bulur.
///
/// Arşivler genelde tek bir üst klasör içerir (`jdk-21.0.13.1+2-jre/`).
/// Bu durumda iç içe kök klasör döndürülür; `bin/java` doğrulanır.
fn resolve_extracted_root(staging: &Path) -> AppResult<PathBuf> {
    if has_java_binary(staging) {
        return Ok(staging.to_path_buf());
    }

    let mut subdirs: Vec<PathBuf> = std::fs::read_dir(staging)?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect();

    if subdirs.len() == 1 && has_java_binary(&subdirs[0]) {
        return Ok(subdirs.remove(0));
    }

    Err(AppError::Other(
        "JRE arşivi beklenen yapıda değil: `bin/javaw.exe` veya `bin/java` bulunamadı.".to_string(),
    ))
}

/* --------------------------- Otomatik kurulum ---------------------------- */

/// `runtimes/java-<major>` klasöründeki kurulu JRE'yi doğrular (ağa çıkmaz).
async fn probe_managed_runtime(dir: &Path) -> Option<JavaInstallation> {
    if !has_java_binary(dir) {
        return None;
    }

    let bin = dir.join("bin");
    // Probe için konsol ikilisi tercih edilir (javaw çıktı vermeyebilir);
    // `probe_java` başlatma yolu olarak yine javaw.exe'yi seçer.
    let java_exe = if bin.join(java_executable_name()).exists() {
        bin.join(java_executable_name())
    } else {
        bin.join(javaw_executable_name())
    };

    let mut java = probe_java(&java_exe).await?;
    java.is_managed = true;

    (java.version_major > 0).then_some(java)
}

/// JRE kurulumu bittiğinde yayınlanan "tamamlandı" bildirimi.
fn emit_finished(app: &AppHandle, task_id: &str, major: u32, message: &str, message_key: &str) {
    emit_java_progress(
        app,
        JavaInstallProgress {
            task_id: task_id.to_string(),
            major_version: major,
            stage: JavaInstallStage::Finished,
            file_name: String::new(),
            downloaded_bytes: 0,
            total_bytes: 0,
            percent: 100.0,
            finished: true,
            message: message.to_string(),
            message_key: message_key.to_string(),
        },
    );
}

/// JRE'yi indirir, doğrular ve `runtimes/java-<major>` altına kurar.
///
/// Akış: zaten kurulu mu? → Adoptium API → arşiv indir (önbellekli, SHA-256)
/// → geçici klasöre çıkar → atomik taşı → probe ile doğrula.
pub async fn install_runtime(
    app: &AppHandle,
    http: &reqwest::Client,
    major: u32,
) -> AppResult<JavaInstallResult> {
    validate_major(major)?;

    let task_id = format!("java-{major}");
    let final_dir = runtime_dir(app, major)?;
    let downloads = downloads_dir(app)?;

    // 1) Daha önce kurulmuş ve çalışıyorsa ağa hiç çıkma.
    if let Some(existing) = probe_managed_runtime(&final_dir).await {
        if existing.version_major == major {
            emit_finished(
                app,
                &task_id,
                major,
                &format!("Java {major} zaten kurulu."),
                "java.stage.alreadyInstalled",
            );

            return Ok(JavaInstallResult {
                major_version: major,
                path: existing.path,
                home: final_dir.to_string_lossy().to_string(),
                version_string: existing.version_string,
                vendor: existing.vendor,
                downloaded: false,
            });
        }
    }

    // 2) Adoptium'dan uygun arşivi bul.
    emit_stage(
        app,
        &task_id,
        major,
        JavaInstallStage::Resolving,
        0.0,
        "Adoptium'da uygun JRE aranıyor...",
    );

    let asset = fetch_adoptium_asset(http, major).await?;
    let archive_name = sanitize_archive_name(&asset.binary.package.name)?;

    tokio::fs::create_dir_all(&downloads).await?;
    let archive_path = downloads.join(&archive_name);

    let expected_sha = (!asset.binary.package.checksum.is_empty())
        .then_some(asset.binary.package.checksum.as_str());

    // 3) Önbellekteki arşiv hâlâ geçerli mi?
    let mut reused = false;

    if let Some(expected) = expected_sha {
        if tokio::fs::try_exists(&archive_path).await.unwrap_or(false) {
            emit_stage(
                app,
                &task_id,
                major,
                JavaInstallStage::Verifying,
                100.0,
                "Önbellekteki arşiv doğrulanıyor...",
            );

            if let Ok(actual) = hash_file_sha256(&archive_path).await {
                reused = actual.eq_ignore_ascii_case(expected);
            }
        }
    }

    if reused {
        emit_java_progress(
            app,
            JavaInstallProgress {
                task_id: task_id.clone(),
                major_version: major,
                stage: JavaInstallStage::Downloading,
                file_name: archive_name.clone(),
                downloaded_bytes: asset.binary.package.size,
                total_bytes: asset.binary.package.size,
                percent: 100.0,
                finished: false,
                message: "Arşiv önbellekten kullanılıyor.".to_string(),
                message_key: "java.stage.cached".to_string(),
            },
        );
    } else {
        download_archive(
            app,
            http,
            &asset.binary.package.link,
            &archive_path,
            asset.binary.package.size,
            expected_sha,
            major,
            &task_id,
            &archive_name,
        )
        .await?;
    }

    // 4) Geçici klasöre çıkar (bloke etmeyen blocking görev + ilerleme).
    emit_stage(
        app,
        &task_id,
        major,
        JavaInstallStage::Extracting,
        0.0,
        "Arşiv çıkarılıyor...",
    );

    let staging = downloads.join(format!(".extract-{major}-{}", uuid::Uuid::new_v4()));

    let archive_for_count = archive_path.clone();
    let total_entries =
        tokio::task::spawn_blocking(move || count_archive_entries(&archive_for_count))
            .await
            .map_err(|err| AppError::Other(format!("Arşiv sayım görevi iptal edildi: {err}")))??;

    let extract_app = app.clone();
    let extract_task_id = task_id.clone();
    let extract_archive = archive_path.clone();
    let extract_staging = staging.clone();
    let extract_name = archive_name.clone();

    let root = tokio::task::spawn_blocking(move || -> AppResult<PathBuf> {
        std::fs::create_dir_all(&extract_staging)?;

        let mut last_emit = Instant::now() - EMIT_INTERVAL;

        let mut on_progress = |done: u64| {
            let is_last = total_entries > 0 && done >= total_entries;

            if !is_last && last_emit.elapsed() < EMIT_INTERVAL {
                return;
            }

            last_emit = Instant::now();

            emit_java_progress(
                &extract_app,
                JavaInstallProgress {
                    task_id: extract_task_id.clone(),
                    major_version: major,
                    stage: JavaInstallStage::Extracting,
                    file_name: extract_name.clone(),
                    downloaded_bytes: 0,
                    total_bytes: 0,
                    percent: percent_of(done, total_entries),
                    finished: false,
                    message: format!("Arşiv çıkarılıyor... ({done}/{total_entries})"),
                    message_key: "java.stage.extracting".to_string(),
                },
            );
        };

        if is_tar_gz_archive(&extract_name) {
            extract_tar_gz_into(&extract_archive, &extract_staging, &mut on_progress)?;
        } else {
            extract_zip_into(&extract_archive, &extract_staging, &mut on_progress)?;
        }

        resolve_extracted_root(&extract_staging)
    })
    .await
    .map_err(|err| AppError::Other(format!("Arşiv çıkarma görevi iptal edildi: {err}")))??;

    // 5) Atomik yerleştirme: eski sürümü kaldır → kökü hedefe taşı.
    if tokio::fs::try_exists(&final_dir).await.unwrap_or(false) {
        tokio::fs::remove_dir_all(&final_dir).await?;
    }

    tokio::fs::rename(&root, &final_dir).await?;

    if root != staging {
        let _ = tokio::fs::remove_dir_all(&staging).await;
    }

    // 6) Kurulumu doğrula (bin/java çalışıyor mu?).
    let installed = probe_managed_runtime(&final_dir).await.ok_or_else(|| {
        AppError::Other(format!(
            "JRE çıkarıldı ama çalıştırılabilir dosya doğrulanamadı: {}",
            final_dir.display()
        ))
    })?;

    emit_finished(
        app,
        &task_id,
        major,
        &format!("Java {major} hazır ({}).", installed.version_string),
        "java.stage.finished",
    );

    Ok(JavaInstallResult {
        major_version: major,
        path: installed.path,
        home: final_dir.to_string_lossy().to_string(),
        version_string: installed.version_string,
        vendor: installed.vendor,
        downloaded: !reused,
    })
}

/// İstenen Java ana sürümü için JRE indirir ve kurar.
///
/// Frontend: `invoke("java_install_runtime", { majorVersion })`
#[tauri::command]
pub async fn java_install_runtime(
    app: AppHandle,
    state: State<'_, AppState>,
    major_version: u32,
) -> AppResult<JavaInstallResult> {
    install_runtime(&app, &state.http, major_version).await
}

/// Kurulu yönetilen runtime'ı döndürür (yoksa `None`, ağa çıkmaz).
///
/// Frontend: `invoke("java_get_runtime", { majorVersion })`
#[tauri::command]
pub async fn java_get_runtime(
    app: AppHandle,
    major_version: u32,
) -> AppResult<Option<JavaInstallation>> {
    validate_major(major_version)?;

    let dir = runtime_dir(&app, major_version)?;

    Ok(probe_managed_runtime(&dir)
        .await
        .filter(|java| java.version_major == major_version))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbatim_yol_oneki_temizlenir() {
        // Windows canonicalize çıktısı: `\\?\C:\...` → `C:\...`
        let verbatim =
            PathBuf::from(r"\\?\C:\Users\arda1\AppData\Roaming\.minecraft\runtime\bin\javaw.exe");
        assert_eq!(
            strip_verbatim_prefix(verbatim),
            PathBuf::from(r"C:\Users\arda1\AppData\Roaming\.minecraft\runtime\bin\javaw.exe")
        );

        // Ağ yolu: `\\?\UNC\server\share` → `\\server\share`
        let unc = PathBuf::from(r"\\?\UNC\server\share\java\bin\java.exe");
        assert_eq!(
            strip_verbatim_prefix(unc),
            PathBuf::from(r"\\server\share\java\bin\java.exe")
        );

        // Sade yollar değişmez.
        let plain = PathBuf::from(r"C:\Java\bin\javaw.exe");
        assert_eq!(strip_verbatim_prefix(plain.clone()), plain);
    }

    #[test]
    fn gecerli_ana_surum_kontrolu() {
        assert!(validate_major(8).is_ok());
        assert!(validate_major(17).is_ok());
        assert!(validate_major(21).is_ok());
        assert!(validate_major(25).is_ok());

        assert!(validate_major(0).is_err());
        assert!(validate_major(7).is_err());
        assert!(validate_major(100).is_err());
    }

    #[test]
    fn adoptium_platform_adlari_gecerli() {
        assert!(matches!(adoptium_os(), "windows" | "linux" | "mac"));
        assert!(matches!(adoptium_arch(), "x64" | "aarch64" | "x32" | "arm"));
    }

    #[test]
    fn arsiv_turu_uzantidan_anlasiyor() {
        assert!(is_tar_gz_archive(
            "OpenJDK21U-jre_x64_linux_hotspot_21.0.13.1_2.tar.gz"
        ));
        assert!(is_tar_gz_archive("jre.tgz"));
        assert!(!is_tar_gz_archive(
            "OpenJDK21U-jre_x64_windows_hotspot_21.0.13.1_2.zip"
        ));
    }

    #[test]
    fn arsiv_adi_guvenli_hale_getiriliyor() {
        assert_eq!(
            sanitize_archive_name("OpenJDK21U-jre.zip").unwrap(),
            "OpenJDK21U-jre.zip"
        );
        // Yol ayırıcılar ayıklanır (API'den gelen ad güvenilmezdir).
        assert_eq!(
            sanitize_archive_name("../../evil/jre.zip").unwrap(),
            "jre.zip"
        );
        assert!(sanitize_archive_name("..").is_err());
        assert!(sanitize_archive_name("").is_err());
    }

    #[test]
    fn bayt_bicimi_okunabilir() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(49_108_427), "46.8 MB");
    }

    #[test]
    fn yuzde_hesabi_sinirlaniyor() {
        assert_eq!(percent_of(0, 100), 0.0);
        assert_eq!(percent_of(50, 100), 50.0);
        assert_eq!(percent_of(100, 100), 100.0);
        // Toplam bilinmiyorsa 0 (UI belirsiz gösterir).
        assert_eq!(percent_of(10, 0), 0.0);
    }

    #[test]
    fn zip_arsivi_cikariliyor_ve_kok_klasor_bulunuyor() {
        use std::io::Write;

        let base =
            std::env::temp_dir().join(format!("mineforge-java-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&base).expect("geçici dizin oluşturulamadı");

        // İç içe kök klasörlü küçük bir JRE benzeri zip üret.
        let archive_path = base.join("jre.zip");
        {
            let file = std::fs::File::create(&archive_path).expect("zip oluşturulamadı");
            let mut writer = zip::ZipWriter::new(file);
            let options: zip::write::SimpleFileOptions = Default::default();

            writer
                .start_file("jdk-21.0.13-jre/bin/java.exe", options)
                .expect("girdi yazılamadı");
            writer.write_all(b"fake-java").expect("içerik yazılamadı");

            writer
                .start_file("jdk-21.0.13-jre/release", options)
                .expect("girdi yazılamadı");
            writer
                .write_all(b"JAVA_VERSION=21")
                .expect("içerik yazılamadı");

            writer.finish().expect("zip kapatılamadı");
        }

        let total = count_archive_entries(&archive_path).expect("girdi sayılamadı");
        assert_eq!(total, 2);

        let dest = base.join("out");
        std::fs::create_dir_all(&dest).expect("çıkarma dizini oluşturulamadı");

        let mut progressed = 0u64;
        extract_zip_into(&archive_path, &dest, &mut |done| progressed = done)
            .expect("zip çıkarılamadı");

        assert_eq!(progressed, 2);

        // İç içe kök klasör düzgünce bulunmalı ve bin/java doğrulanmalı.
        let root = resolve_extracted_root(&dest).expect("JRE kökü bulunamadı");
        assert!(root.ends_with("jdk-21.0.13-jre"));
        assert!(has_java_binary(&root));

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn binsiz_klasor_jre_koku_sayilmiyor() {
        let base =
            std::env::temp_dir().join(format!("mineforge-java-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(base.join("bos-klasor")).expect("dizin oluşturulamadı");

        assert!(resolve_extracted_root(&base).is_err());

        let _ = std::fs::remove_dir_all(&base);
    }

    /// Canlı doğrulama: gerçek Adoptium API'si bu platform için JRE döndürüyor mu?
    /// `cargo test --lib -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "ağ erişimi gerektirir"]
    async fn canli_adoptium_jre_bulunuyor() {
        let http = reqwest::Client::new();
        let asset = fetch_adoptium_asset(&http, 21)
            .await
            .expect("Adoptium'dan Java 21 JRE bilgisi alınamadı");

        assert!(
            !asset.binary.package.name.is_empty(),
            "arşiv adı boş olamaz"
        );
        assert!(
            asset.binary.package.link.starts_with("https://"),
            "indirme bağlantısı https olmalı: {}",
            asset.binary.package.link
        );
        assert!(asset.binary.package.size > 0, "arşiv boyutu bilinmiyor");
        assert!(
            !asset.binary.package.checksum.is_empty(),
            "SHA-256 sağlama değeri yok"
        );

        // Arşiv adı platforma uygun mu? (zip → windows, tar.gz → linux/mac)
        let name = asset.binary.package.name.to_ascii_lowercase();

        if adoptium_os() == "windows" {
            assert!(name.ends_with(".zip"), "windows arşivi .zip olmalı: {name}");
        } else {
            assert!(
                is_tar_gz_archive(&name),
                "linux/mac arşivi .tar.gz olmalı: {name}"
            );
        }
    }
}
