//! SHA1 doğrulamalı, akış (stream) tabanlı indirme motoru.
//!
//! Kurallar (`.clinerules`):
//! - Ağ ve disk I/O tamamen async (`tokio::fs`, `reqwest` stream).
//! - Hash hesaplama **chunk bazlı** yapılır → büyük JAR dosyalarında OOM yok.
//! - İlerleme UI'a `download://progress` event'i ile taşınır (throttle: ~120 ms).
//! - İndirme `.part` dosyasına yazılır, doğrulanınca atomik olarak taşınır.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use futures_util::StreamExt;
use sha1::{Digest, Sha1};
use tauri::{AppHandle, Emitter};
use tokio::io::AsyncWriteExt;

use crate::error::{AppError, AppResult};
use crate::models::{DownloadProgress, DownloadResult};

const PROGRESS_EVENT: &str = "download://progress";
const EMIT_INTERVAL: Duration = Duration::from_millis(120);
/// Hash okuma parçası: 1 MiB (bellek dostu).
const HASH_CHUNK: usize = 1024 * 1024;

/// `.part` dosyası için RAII koruyucu.
///
/// İndirme hata ile sonlanır, görev iptal edilir ya da işlev erken dönerse
/// `Drop` yarım kalan `.part` dosyasını siler → diskte çöp dosya kalmaz.
/// Hedefe taşıma (`rename`) başarılı olduğunda `keep()` çağrılır ve dosya
/// korunur.
struct PartFile {
    path: PathBuf,
    keep: bool,
}

impl PartFile {
    fn new(path: PathBuf) -> Self {
        Self { path, keep: false }
    }

    /// Dosya hedefe taşındı; `Drop` silmemeli.
    fn keep(mut self) {
        self.keep = true;
    }
}

impl Drop for PartFile {
    fn drop(&mut self) {
        if !self.keep {
            // `Drop` senkron: silme tek syscall, async ctx gerektirmez.
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn file_name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "bilinmeyen".to_string())
}

fn emit(app: &AppHandle, progress: DownloadProgress) {
    // Event gönderimi başarısız olsa da indirme devam etmeli.
    let _ = app.emit(PROGRESS_EVENT, progress);
}

fn build_progress(
    task_id: &str,
    file_name: &str,
    downloaded: u64,
    total: u64,
    bytes_per_second: u64,
    finished: bool,
) -> DownloadProgress {
    let percent = if total > 0 {
        (downloaded as f64 / total as f64 * 100.0).clamp(0.0, 100.0)
    } else if finished {
        100.0
    } else {
        0.0
    };

    DownloadProgress {
        task_id: task_id.to_string(),
        file_name: file_name.to_string(),
        downloaded_bytes: downloaded,
        total_bytes: total,
        bytes_per_second,
        percent,
        finished,
    }
}

/// Dosyanın SHA1 özetini chunk bazlı hesaplar (CPU yoğun → `spawn_blocking`).
pub(crate) async fn hash_file_sha1(path: &Path) -> AppResult<String> {
    let path = path.to_path_buf();

    let hash = tokio::task::spawn_blocking(move || -> std::io::Result<String> {
        use std::io::Read;

        let mut file = std::fs::File::open(&path)?;
        let mut hasher = Sha1::new();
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

/// Tek dosya indirir; `expected_sha1` verilirse doğrular.
///
/// Zaten indirilmiş ve SHA1'i tutan dosya **yeniden indirilmez** (cache).
///
/// `pub`dir: `versions_fetch_detail` gibi diğer komutlar da **aynı** SHA1
/// doğrulamalı akışı yeniden kullanır (tek kaynak, kod tekrarı yok).
pub async fn download_file_verified(
    app: &AppHandle,
    http: &reqwest::Client,
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
    task_id: &str,
) -> AppResult<DownloadResult> {
    download_internal(app, http, url, dest, expected_sha1, task_id, true).await
}

/// İlerleme event'i **göndermeyen** indirme.
///
/// Binlerce asset dosyası indiren kurulum kuyruğu bunu kullanır: UI'a yalnızca
/// toplu `install://progress` yayınlanır, `download://progress` spam'i olmaz.
pub async fn download_file_verified_quiet(
    app: &AppHandle,
    http: &reqwest::Client,
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
) -> AppResult<DownloadResult> {
    let task_id = format!("quiet-{}", uuid::Uuid::new_v4());
    download_internal(app, http, url, dest, expected_sha1, &task_id, false).await
}

/// Dosya diskte mi ve SHA1'i beklenenle aynı mı? (önbellek kontrolü)
pub async fn file_sha1_matches(path: &Path, expected: &str) -> bool {
    if !tokio::fs::try_exists(path).await.unwrap_or(false) {
        return false;
    }

    match hash_file_sha1(path).await {
        Ok(actual) => actual.eq_ignore_ascii_case(expected),
        Err(_) => false,
    }
}

async fn download_internal(
    app: &AppHandle,
    http: &reqwest::Client,
    url: &str,
    dest: &Path,
    expected_sha1: Option<&str>,
    task_id: &str,
    emit_progress: bool,
) -> AppResult<DownloadResult> {
    let file_name = file_name_of(dest);

    if let Some(parent) = dest.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    // --- Cache: dosya varsa ve hash tutuyorsa ağa hiç çıkmayız. ---
    if let Some(expected) = expected_sha1 {
        if tokio::fs::try_exists(dest).await.unwrap_or(false) {
            if let Ok(actual) = hash_file_sha1(dest).await {
                if actual.eq_ignore_ascii_case(expected) {
                    let bytes = tokio::fs::metadata(dest).await?.len();
                    if emit_progress {
                        emit(
                            app,
                            build_progress(task_id, &file_name, bytes, bytes, 0, true),
                        );
                    }

                    return Ok(DownloadResult {
                        task_id: task_id.to_string(),
                        path: dest.to_string_lossy().to_string(),
                        bytes,
                        sha1: actual,
                    });
                }
            }
        }
    }

    // --- İndirme ---
    let response = http.get(url).send().await?;

    if !response.status().is_success() {
        return Err(AppError::Other(format!(
            "İndirme başarısız (HTTP {}): {url}",
            response.status()
        )));
    }

    let total_bytes = response.content_length().unwrap_or(0);
    let part_path = {
        let mut os = dest.as_os_str().to_os_string();
        os.push(".part");
        PathBuf::from(os)
    };

    // Hata / iptal / erken dönüş durumunda `.part` dosyası `Drop` ile silinir.
    // Başarılı `rename` sonrası `keep()` çağrılarak korunur.
    let part = PartFile::new(part_path.clone());

    let mut file = tokio::fs::File::create(&part.path).await?;
    let mut stream = response.bytes_stream();
    let mut hasher = Sha1::new();

    let mut downloaded: u64 = 0;
    let started = Instant::now();
    let mut last_emit = Instant::now();

    if emit_progress {
        emit(
            app,
            build_progress(task_id, &file_name, 0, total_bytes, 0, false),
        );
    }

    while let Some(chunk) = stream.next().await {
        let chunk = chunk?;
        file.write_all(&chunk).await?;
        hasher.update(&chunk);
        downloaded += chunk.len() as u64;

        if emit_progress && last_emit.elapsed() >= EMIT_INTERVAL {
            let elapsed = started.elapsed().as_secs_f64().max(0.001);
            let speed = (downloaded as f64 / elapsed) as u64;
            emit(
                app,
                build_progress(task_id, &file_name, downloaded, total_bytes, speed, false),
            );
            last_emit = Instant::now();
        }
    }

    file.flush().await?;
    drop(file);

    let actual_sha1 = hex::encode(hasher.finalize());

    // --- Doğrulama ---
    if let Some(expected) = expected_sha1 {
        if !actual_sha1.eq_ignore_ascii_case(expected) {
            // `.part` dosyası `PartFile` guard'ı tarafından silinir (Drop).
            return Err(AppError::Sha1Mismatch {
                path: dest.to_string_lossy().to_string(),
                expected: expected.to_string(),
                actual: actual_sha1,
            });
        }
    }

    tokio::fs::rename(&part.path, dest).await?;
    part.keep();

    if emit_progress {
        emit(
            app,
            build_progress(
                task_id,
                &file_name,
                downloaded,
                downloaded.max(total_bytes),
                0,
                true,
            ),
        );
    }

    Ok(DownloadResult {
        task_id: task_id.to_string(),
        path: dest.to_string_lossy().to_string(),
        bytes: downloaded,
        sha1: actual_sha1,
    })
}

/* ------------------------------- Güvenlik -------------------------------- */
//
// Not: Bu modül **JS'e açık genel amaçlı indirme/doğrulama komutu sunmaz**
// (`downloader_download_file` / `downloader_verify_sha1` kaldırıldı — 0.1.10).
// WebView tarafından çağrılabilen bir komut, URL ve hedef yolu serbestçe kabul
// ettiğinde (host allowlist yok, `app_data_dir` hapsi yok) rastgele dosya
// yazma/okuma yüzeyi oluşturur. Tüm indirmeler artık komut katmanından değil,
// Rust içindeki `download_file_verified` / `download_file_verified_quiet`
// çağrılarından geçer (installer, loader, modrinth, versions detail).

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir() -> PathBuf {
        std::env::temp_dir().join(format!(
            "mineforge-downloader-test-{}",
            uuid::Uuid::new_v4()
        ))
    }

    #[test]
    fn part_dosyasi_drop_ile_silinir() {
        let dir = temp_dir();
        std::fs::create_dir_all(&dir).expect("dizin");
        let path = dir.join("yarim.bin.part");
        std::fs::write(&path, b"yarim icerik").expect("yazma");
        assert!(path.exists());

        {
            let _guard = PartFile::new(path.clone());
            // Guard kapsamından çıkınca (Drop) dosya silinir.
        }

        assert!(!path.exists(), "hata yolunda .part dosyasi kalmamali");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn part_dosyasi_keep_sonrasi_korunur() {
        let dir = temp_dir();
        std::fs::create_dir_all(&dir).expect("dizin");
        let path = dir.join("tamam.bin.part");
        std::fs::write(&path, b"tamam").expect("yazma");

        let guard = PartFile::new(path.clone());
        guard.keep();

        assert!(path.exists(), "keep() sonrasi dosya korunmali");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn hash_file_sha1_dosyayi_dogru_ozetler() {
        let dir = temp_dir();
        tokio::fs::create_dir_all(&dir).await.expect("dizin");
        let path = dir.join("abc.txt");
        tokio::fs::write(&path, b"abc").await.expect("yazma");

        let hash = hash_file_sha1(&path).await.expect("hash");

        // "abc" içeriğinin bilinen SHA1 değeri.
        assert_eq!(hash, "a9993e364706816aba3e25717850c26c9cd0d89d");
        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn file_sha1_matches_eslesmeyi_ve_dosya_yoklugunu_raporlar() {
        let dir = temp_dir();
        tokio::fs::create_dir_all(&dir).await.expect("dizin");
        let path = dir.join("abc.txt");
        tokio::fs::write(&path, b"abc").await.expect("yazma");

        assert!(file_sha1_matches(&path, "a9993e364706816aba3e25717850c26c9cd0d89d").await);
        // Büyük harfli/yanlış özet eşleşmemeli.
        assert!(!file_sha1_matches(&path, "0000000000000000000000000000000000000000").await);
        // Dosya yoksa eşleşme yok.
        assert!(
            !file_sha1_matches(
                &dir.join("yok.txt"),
                "a9993e364706816aba3e25717850c26c9cd0d89d"
            )
            .await
        );

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
