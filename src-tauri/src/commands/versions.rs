//! Mojang sürüm manifesti (`version_manifest_v2.json`) çekme ve önbellekleme.
//!
//! Kurallar (`.clinerules`):
//! - Ağ ve disk I/O tamamen async (`reqwest`, `tokio::fs`) — UI bloke olmaz.
//! - Önbellek `app_cache_dir` altında tutulur; TTL dolmadıysa ağa çıkılmaz.
//! - Ağ/ayrıştırma hatasında (çevrimdışı) son geçerli önbelleğe düşülür.
//! - `force_refresh = true` TTL'i yok sayıp ağdan taze veri ister.

use std::path::{Path, PathBuf};
use std::time::Duration;

use tauri::{AppHandle, Manager, State};

use crate::error::{AppError, AppResult};
use crate::models::version::{ManifestSource, RawManifest, VersionManifestResponse};
use crate::AppState;

/// Mojang resmi sürüm manifesti (piston-meta).
const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
/// Önbellek dosyası: `<app_cache_dir>/version_manifest_v2.json`
const CACHE_FILE_NAME: &str = "version_manifest_v2.json";
/// Önbelleğin "taze" sayıldığı süre: 1 saat.
const CACHE_TTL: Duration = Duration::from_secs(60 * 60);
/// Ağ isteği zaman aşımı: 30 saniye.
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Önbellekten okunan manifest ve dosyanın yaşı (saniye).
struct CachedManifest {
    manifest: RawManifest,
    age_seconds: u64,
}

fn cache_file_path(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|err| AppError::Config(format!("Önbellek dizini bulunamadı: {err}")))?;

    Ok(dir.join(CACHE_FILE_NAME))
}

/// Önbellek dosyasını okur; dosya yoksa veya bozuksa `None` döner.
async fn read_cache(path: &Path) -> Option<CachedManifest> {
    let bytes = tokio::fs::read(path).await.ok()?;
    let manifest = serde_json::from_slice::<RawManifest>(&bytes).ok()?;

    // Yaş bilgisi dosyanın değişiklik zamanından türetilir (ek alan gerekmez).
    let age_seconds = tokio::fs::metadata(path)
        .await
        .ok()
        .and_then(|meta| meta.modified().ok())
        .and_then(|modified| modified.elapsed().ok())
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0);

    Some(CachedManifest {
        manifest,
        age_seconds,
    })
}

/// Önbelleğe atomik olarak yazar (`.part` dosyası → `rename`).
///
/// Yarım yazılmış dosya hiçbir zaman geçerli önbellek sayılmaz.
async fn write_cache(path: &Path, bytes: &[u8]) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let part_path = path.with_extension("json.part");
    tokio::fs::write(&part_path, bytes).await?;

    if let Err(err) = tokio::fs::rename(&part_path, path).await {
        let _ = tokio::fs::remove_file(&part_path).await;
        return Err(err.into());
    }

    Ok(())
}

/// Manifest gövdesini ağdan indirir.
async fn fetch_network(http: &reqwest::Client) -> AppResult<Vec<u8>> {
    let response = http
        .get(MANIFEST_URL)
        .timeout(REQUEST_TIMEOUT)
        .send()
        .await?;

    if !response.status().is_success() {
        return Err(AppError::Manifest(format!(
            "Mojang sunucusu beklenmeyen bir yanıt döndü (HTTP {}).",
            response.status()
        )));
    }

    Ok(response.bytes().await?.to_vec())
}

/// Önbellekten üretilen yanıt.
fn cache_response(cached: CachedManifest) -> VersionManifestResponse {
    VersionManifestResponse {
        latest: cached.manifest.latest,
        versions: cached.manifest.versions,
        source: ManifestSource::Cache,
        cache_age_seconds: Some(cached.age_seconds),
    }
}

/// Mojang sürüm manifestini döndürür.
///
/// Akış:
/// 1. `force_refresh` false ve önbellek TTL içindeyse → ağa çıkmadan önbellek döner.
/// 2. Aksi halde ağdan çekilir, ayrıştırılır ve önbellek tazelenir.
/// 3. Ağ veya ayrıştırma hata verirse (çevrimdışı) süresi geçmiş önbellek bile
///    döndürülür; hiç önbellek yoksa Türkçe `AppError` fırlatılır.
///
/// Frontend: `invoke("versions_fetch_manifest", { forceRefresh })`
#[tauri::command]
pub async fn versions_fetch_manifest(
    app: AppHandle,
    state: State<'_, AppState>,
    force_refresh: Option<bool>,
) -> AppResult<VersionManifestResponse> {
    let force_refresh = force_refresh.unwrap_or(false);
    let cache_path = cache_file_path(&app)?;

    // 1) Taze önbellek var mı? (force_refresh yoksa ağa hiç çıkma)
    if !force_refresh {
        if let Some(cached) = read_cache(&cache_path).await {
            if cached.age_seconds <= CACHE_TTL.as_secs() {
                return Ok(cache_response(cached));
            }
        }
    }

    // 2) Ağdan çekmeyi dene.
    let bytes = match fetch_network(&state.http).await {
        Ok(bytes) => bytes,
        Err(network_error) => {
            // Çevrimdışı senaryo: bayat önbellek, ağ hatasından iyidir.
            if let Some(cached) = read_cache(&cache_path).await {
                return Ok(cache_response(cached));
            }

            return Err(AppError::Manifest(format!(
                "{network_error} Önbellekte kayıtlı manifest de bulunamadı; \
                 internet bağlantınızı kontrol edip tekrar deneyin."
            )));
        }
    };

    // 3) Ayrıştır — bozuk yanıt asla önbelleğe yazılmaz.
    let manifest = match serde_json::from_slice::<RawManifest>(&bytes) {
        Ok(manifest) => manifest,
        Err(parse_error) => {
            if let Some(cached) = read_cache(&cache_path).await {
                return Ok(cache_response(cached));
            }

            return Err(AppError::Manifest(format!(
                "Mojang manifesti okunamadı (beklenmeyen biçim): {parse_error}"
            )));
        }
    };

    // 4) Önbelleği tazele. Yazma başarısız olsa da ağdan gelen veri döner.
    let _ = write_cache(&cache_path, &bytes).await;

    Ok(VersionManifestResponse {
        latest: manifest.latest,
        versions: manifest.versions,
        source: ManifestSource::Network,
        cache_age_seconds: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_cache_path(test_name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!(
                "mineforge-test-{test_name}-{}",
                uuid::Uuid::new_v4()
            ))
            .join(CACHE_FILE_NAME)
    }

    #[tokio::test]
    async fn cache_yazilip_ayni_veriyle_okunuyor() {
        let path = unique_cache_path("cache-roundtrip");
        let body = br#"{
            "latest": { "release": "1.21.4", "snapshot": "24w45a" },
            "versions": []
        }"#;

        write_cache(&path, body).await.expect("önbellek yazılamadı");

        let cached = read_cache(&path).await.expect("önbellek okunamadı");
        assert_eq!(cached.manifest.latest.release, "1.21.4");
        assert_eq!(cached.manifest.latest.snapshot, "24w45a");
        assert!(cached.manifest.versions.is_empty());
        // Yeni yazılan dosyanın yaşı TTL'in çok altında olmalı.
        assert!(cached.age_seconds <= CACHE_TTL.as_secs());

        if let Some(dir) = path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    #[tokio::test]
    async fn bozuk_onbellek_okunamiyor() {
        let path = unique_cache_path("cache-corrupt");

        write_cache(&path, b"bu bir json degil")
            .await
            .expect("önbellek yazılamadı");

        // Bozuk dosya None dönmeli: komut ağa düşer, uygulama çökmez.
        assert!(read_cache(&path).await.is_none());

        if let Some(dir) = path.parent() {
            let _ = std::fs::remove_dir_all(dir);
        }
    }

    /// Canlı doğrulama: gerçek Mojang uç noktası ayrıştırılabiliyor mu?
    /// Varsayılan olarak çalışmaz: `cargo test -- --ignored`
    #[tokio::test]
    #[ignore = "ağ erişimi gerektirir"]
    async fn canli_manifest_ayristiriliyor() {
        let http = reqwest::Client::new();
        let bytes = fetch_network(&http).await.expect("manifest indirilemedi");
        let manifest: RawManifest =
            serde_json::from_slice(&bytes).expect("manifest ayrıştırılamadı");

        assert!(!manifest.versions.is_empty(), "sürüm listesi boş");
        assert!(
            !manifest.latest.release.is_empty(),
            "latest.release boş olamaz"
        );
        assert!(
            manifest
                .versions
                .iter()
                .any(|v| v.version_type.is_release()),
            "en az bir release sürümü olmalı"
        );
    }
}
