//! Mojang sürüm manifesti (`version_manifest_v2.json`) çekme ve önbellekleme.
//!
//! Kurallar (`.clinerules`):
//! - Ağ ve disk I/O tamamen async (`reqwest`, `tokio::fs`) — UI bloke olmaz.
//! - Önbellek `app_cache_dir` altında tutulur; TTL dolmadıysa ağa çıkılmaz.
//! - Ağ/ayrıştırma hatasında (çevrimdışı) son geçerli önbelleğe düşülür.
//! - `force_refresh = true` TTL'i yok sayıp ağdan taze veri ister.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;
use tauri::{AppHandle, Manager, State};

use crate::commands::downloader;
use crate::error::{AppError, AppResult};
use crate::launch_plan::{build_launch_plan, LaunchIdentity, LaunchPaths, LaunchPlan, RuleContext};
use crate::models::version::{ManifestSource, RawManifest, VersionManifestResponse};
use crate::models::VersionDetail;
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

/// Manifest yükleme sonucu: veri + kaynak bilgisi.
struct ManifestSnapshot {
    manifest: RawManifest,
    source: ManifestSource,
    cache_age_seconds: Option<u64>,
}

impl ManifestSnapshot {
    /// Önbellekten gelen anlık görüntü (yaş bilgisiyle).
    fn from_cache(cached: CachedManifest) -> Self {
        Self {
            manifest: cached.manifest,
            source: ManifestSource::Cache,
            cache_age_seconds: Some(cached.age_seconds),
        }
    }
}

/// Manifesti önbellek/ağ akışıyla yükler.
///
/// `versions_fetch_manifest` ve `versions_fetch_detail` **aynı** akışı kullanır:
/// 1. `force_refresh` false ve önbellek TTL içindeyse → ağa çıkmadan önbellek.
/// 2. Aksi halde ağdan çekilir, ayrıştırılır, önbellek tazelenir.
/// 3. Ağ/ayrıştırma hatasında bayat önbellek; hiç önbellek yoksa Türkçe hata.
async fn load_manifest(
    app: &AppHandle,
    http: &reqwest::Client,
    force_refresh: bool,
) -> AppResult<ManifestSnapshot> {
    let cache_path = cache_file_path(app)?;

    if !force_refresh {
        if let Some(cached) = read_cache(&cache_path).await {
            if cached.age_seconds <= CACHE_TTL.as_secs() {
                return Ok(ManifestSnapshot::from_cache(cached));
            }
        }
    }

    let bytes = match fetch_network(http).await {
        Ok(bytes) => bytes,
        Err(network_error) => {
            // Çevrimdışı senaryo: bayat önbellek, ağ hatasından iyidir.
            if let Some(cached) = read_cache(&cache_path).await {
                return Ok(ManifestSnapshot::from_cache(cached));
            }

            return Err(AppError::Manifest(format!(
                "{network_error} Önbellekte kayıtlı manifest de bulunamadı; \
                 internet bağlantınızı kontrol edip tekrar deneyin."
            )));
        }
    };

    // Bozuk yanıt asla önbelleğe yazılmaz.
    let manifest = match serde_json::from_slice::<RawManifest>(&bytes) {
        Ok(manifest) => manifest,
        Err(parse_error) => {
            if let Some(cached) = read_cache(&cache_path).await {
                return Ok(ManifestSnapshot::from_cache(cached));
            }

            return Err(AppError::Manifest(format!(
                "Mojang manifesti okunamadı (beklenmeyen biçim): {parse_error}"
            )));
        }
    };

    // Önbelleği tazele. Yazma başarısız olsa da ağdan gelen veri döner.
    let _ = write_cache(&cache_path, &bytes).await;

    Ok(ManifestSnapshot {
        manifest,
        source: ManifestSource::Network,
        cache_age_seconds: None,
    })
}

/// Mojang sürüm manifestini döndürür.
///
/// Frontend: `invoke("versions_fetch_manifest", { forceRefresh })`
#[tauri::command]
pub async fn versions_fetch_manifest(
    app: AppHandle,
    state: State<'_, AppState>,
    force_refresh: Option<bool>,
) -> AppResult<VersionManifestResponse> {
    let snapshot = load_manifest(&app, &state.http, force_refresh.unwrap_or(false)).await?;

    Ok(VersionManifestResponse {
        latest: snapshot.manifest.latest,
        versions: snapshot.manifest.versions,
        source: snapshot.source,
        cache_age_seconds: snapshot.cache_age_seconds,
    })
}

/* --------------------------- Sürüm detayı (version.json) ----------------- */

/// Sürüm kimliği güvenli mi? (yol geçişi / dosya adı enjeksiyonu koruması)
fn is_safe_version_id(version_id: &str) -> bool {
    !version_id.is_empty()
        && version_id.len() <= 64
        && !version_id.contains("..")
        && version_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

/// `<app_cache_dir>/versions` dizini.
fn versions_dir(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_cache_dir()
        .map_err(|err| AppError::Config(format!("Önbellek dizini bulunamadı: {err}")))?;

    Ok(dir.join("versions"))
}

/// `<app_cache_dir>/versions/<id>.json`
fn detail_cache_path(app: &AppHandle, version_id: &str) -> AppResult<PathBuf> {
    Ok(versions_dir(app)?.join(format!("{version_id}.json")))
}

/// Önbellekteki sürüm detayını okur (ağa çıkmaz).
///
/// Dosya yoksa veya bozuksa `None` döner; çağıran taraf `versions_fetch_detail`
/// ile indirmeyi tetikleyebilir.
pub(crate) async fn read_cached_detail(
    app: &AppHandle,
    version_id: &str,
) -> AppResult<Option<VersionDetail>> {
    if !is_safe_version_id(version_id) {
        return Err(AppError::Manifest(format!(
            "Geçersiz sürüm kimliği: {version_id}"
        )));
    }

    let path = detail_cache_path(app, version_id)?;

    let Ok(bytes) = tokio::fs::read(&path).await else {
        return Ok(None);
    };

    Ok(serde_json::from_slice::<VersionDetail>(&bytes).ok())
}

/// Önbellekteki sürüm detayının **ham** (Mojang biçimi) JSON baytlarını okur.
///
/// `read_cached_detail` ayrıştırılmış `VersionDetail` döner; bu fonksiyon ise
/// `minecraft/versions/<id>/<id>.json` dosyasına olduğu gibi kopyalanabilecek
/// orijinal JSON'u verir (Forge/NeoForge yükleyicileri ve resmî launcher bu
/// biçimi bekler).
pub(crate) async fn read_cached_detail_raw(
    app: &AppHandle,
    version_id: &str,
) -> AppResult<Option<Vec<u8>>> {
    if !is_safe_version_id(version_id) {
        return Err(AppError::Manifest(format!(
            "Geçersiz sürüm kimliği: {version_id}"
        )));
    }

    let path = detail_cache_path(app, version_id)?;

    Ok(tokio::fs::read(&path).await.ok())
}

/// Sürüm detayını (`version.json`) indirir ve ayrıştırır.
///
/// Akış:
/// 1. Önbellekte geçerli JSON varsa ve `force_refresh` false ise doğrudan döner.
/// 2. Manifestten sürümün `url` + `sha1` bilgisi alınır.
/// 3. **SHA1 doğrulamalı** indirme altyapısı (`download_file_verified`) kullanılır.
/// 4. JSON ayrıştırılır ve frontend'e camelCase alanlarla döner.
///
/// Frontend: `invoke("versions_fetch_detail", { versionId, forceRefresh })`
#[tauri::command]
pub async fn versions_fetch_detail(
    app: AppHandle,
    state: State<'_, AppState>,
    version_id: String,
    force_refresh: Option<bool>,
) -> AppResult<VersionDetail> {
    fetch_detail_inner(
        &app,
        &state.http,
        &version_id,
        force_refresh.unwrap_or(false),
    )
    .await
}

/// Sürüm detayını indirir/önbellekten okur (komut dışından da kullanılır:
/// yükleyici kurulumu temel sürümün detayına ihtiyaç duyar).
pub async fn fetch_detail_inner(
    app: &AppHandle,
    http: &reqwest::Client,
    version_id: &str,
    force_refresh: bool,
) -> AppResult<VersionDetail> {
    if !is_safe_version_id(version_id) {
        return Err(AppError::Manifest(format!(
            "Geçersiz sürüm kimliği: {version_id}"
        )));
    }

    let detail_path = detail_cache_path(app, version_id)?;

    if force_refresh {
        // Doğrulamalı indirme, hash tutuyorsa ağa çıkmaz; zorlamak için silinir.
        let _ = tokio::fs::remove_file(&detail_path).await;
    } else if let Ok(bytes) = tokio::fs::read(&detail_path).await {
        match serde_json::from_slice::<VersionDetail>(&bytes) {
            Ok(detail) => return Ok(detail),
            // Bozuk önbellek: sil, ağdan yeniden çek.
            Err(_) => {
                let _ = tokio::fs::remove_file(&detail_path).await;
            }
        }
    }

    // Manifestten sürümün indirme bilgisini bul.
    let snapshot = load_manifest(app, http, false).await?;
    let summary = snapshot
        .manifest
        .versions
        .into_iter()
        .find(|version| version.id == version_id)
        .ok_or_else(|| AppError::Manifest(format!("Sürüm manifestte bulunamadı: {version_id}")))?;

    let task_id = format!("version-json-{version_id}");
    let downloaded = downloader::download_file_verified(
        app,
        http,
        &summary.url,
        &detail_path,
        summary.sha1.as_deref(),
        &task_id,
    )
    .await?;

    let bytes = tokio::fs::read(&downloaded.path).await?;

    serde_json::from_slice::<VersionDetail>(&bytes).map_err(|parse_error| {
        AppError::Manifest(format!(
            "Sürüm detayı okunamadı ({version_id}): {parse_error}"
        ))
    })
}

/* ---------------------------- Başlatma planı ----------------------------- */

/// `versions_build_launch_plan` parametreleri.
///
/// Frontend: `invoke("versions_build_launch_plan", { args: { ... } })`
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BuildLaunchPlanArgs {
    pub version_id: String,
    pub libraries_dir: String,
    pub natives_dir: String,
    pub assets_dir: String,
    pub game_dir: String,
    /// Client jar yolu (`versions/<id>/<id>.jar`); opsiyonel.
    #[serde(default)]
    pub client_jar: Option<String>,
}

/// Sürüm detayından classpath + JVM/oyun argümanlarını üretir.
///
/// Önbellekteki `version.json` kullanılır (önce `versions_fetch_detail`).
#[tauri::command]
pub async fn versions_build_launch_plan(
    app: AppHandle,
    args: BuildLaunchPlanArgs,
) -> AppResult<LaunchPlan> {
    let detail = read_cached_detail(&app, &args.version_id)
        .await?
        .ok_or_else(|| {
            AppError::NotFound(format!(
                "Sürüm detayı önbellekte yok: {}. Önce `versions_fetch_detail` çağırın.",
                args.version_id
            ))
        })?;

    let mut paths = LaunchPaths::new(
        &args.libraries_dir,
        &args.natives_dir,
        &args.assets_dir,
        &args.game_dir,
    );

    if let Some(client_jar) = args.client_jar.as_ref() {
        paths = paths.with_client_jar(client_jar);
    }

    build_launch_plan(
        &detail,
        &RuleContext::current(),
        &paths,
        &LaunchIdentity::default(),
    )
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

    /// Canlı doğrulama: gerçek bir sürümün `version.json` dosyası modelimize
    /// ve plan üretimine uyuyor mu?
    /// `cargo test --lib -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "ağ erişimi gerektirir"]
    async fn canli_surum_detayi_ayristiriliyor() {
        let http = reqwest::Client::new();
        let manifest_bytes = fetch_network(&http).await.expect("manifest indirilemedi");
        let manifest: RawManifest =
            serde_json::from_slice(&manifest_bytes).expect("manifest ayrıştırılamadı");

        let latest = manifest
            .versions
            .iter()
            .find(|version| version.version_type.is_release())
            .expect("release sürümü bulunamadı");

        let body = http
            .get(&latest.url)
            .timeout(REQUEST_TIMEOUT)
            .send()
            .await
            .expect("sürüm detayı istenemedi")
            .bytes()
            .await
            .expect("sürüm detayı okunamadı");

        let detail: VersionDetail =
            serde_json::from_slice(&body).expect("sürüm detayı ayrıştırılamadı");

        assert_eq!(detail.id, latest.id);
        assert!(!detail.main_class.is_empty(), "mainClass boş");
        assert!(!detail.libraries.is_empty(), "kütüphane listesi boş");
        assert!(detail.downloads.client.is_some(), "client jar bilgisi yok");
        assert!(detail.required_java_major().unwrap_or(0) >= 8);

        if let Some(arguments) = detail.arguments.as_ref() {
            assert!(!arguments.game.is_empty(), "oyun argümanları boş");
        }

        // Plan üretimi gerçek veriyle de çalışmalı.
        let paths = crate::launch_plan::LaunchPaths::new(
            "/mc/libraries",
            "/mc/natives",
            "/mc/assets",
            "/mc/game",
        );

        let plan = crate::launch_plan::build_launch_plan(
            &detail,
            &crate::launch_plan::RuleContext::current(),
            &paths,
            &crate::launch_plan::LaunchIdentity::default(),
        )
        .expect("plan üretilemedi");

        assert!(!plan.classpath.is_empty(), "classpath boş");
        assert!(!plan.jvm_args.is_empty(), "JVM argümanları boş");
        assert!(!plan.game_args.is_empty(), "oyun argümanları boş");
    }
}
