//! Faz 5 — Tauri Updater köprüsü (otomatik güncelleme).
//!
//! Yapılandırma `tauri.conf.json → plugins.updater` altında tutulur:
//! `pubkey` (minisign açık anahtarı) ve `endpoints` (güncelleme manifesti URL'leri).
//! Depoda gerçek anahtar/adres bulunmadığı için **yer tutucu** değerler
//! (`REPLACE_WITH_...`, `OWNER/repo`, `example.com`) kontrol edilir; yapılandırma
//! tamamlanmamışsa ağa çıkılmaz ve UI'a Türkçe bilgilendirme döner.
//!
//! İmzalama anahtarı üretimi (bir kez):
//! ```text
//! npx tauri signer generate -w ~/.tauri/mineforge.key
//! ```
//! Üretilen `.key.pub` içeriği `plugins.updater.pubkey` alanına, özel anahtar ise
//! `TAURI_SIGNING_PRIVATE_KEY` ortam değişkenine (CI secret) yazılır.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter};
use tauri_plugin_updater::UpdaterExt;

use crate::error::{AppError, AppResult};

/// Güncelleme ilerleme event'i (`updater://progress`).
pub const UPDATER_PROGRESS_EVENT: &str = "updater://progress";

/// Yapılandırmadaki yer tutucu işaretleri (depoya gerçek anahtar yazılmaz).
///
/// `owner/` işareti `OWNER/repo`, `OWNER/mineforge-launcher` gibi GitHub
/// adreslerinin tamamını kapsar (release commit'inde `pubkey` gerçek anahtarla
/// değiştirildikten sonra endpoint hâlâ `OWNER/...` taşıyor).
const PLACEHOLDER_MARKERS: [&str; 5] = ["replace", "<", "owner/", "example.com", "your-"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterStatus {
    /// `plugins.updater` gerçek bir anahtar/adresle doldurulmuş mu?
    pub configured: bool,
    pub current_version: String,
    pub endpoint: Option<String>,
    pub available: bool,
    pub version: Option<String>,
    pub notes: Option<String>,
    pub pub_date: Option<String>,
    /// Kullanıcıya gösterilen Türkçe özet.
    pub message: String,
}

impl UpdaterStatus {
    fn unconfigured(current_version: String) -> Self {
        Self {
            configured: false,
            current_version,
            endpoint: None,
            available: false,
            version: None,
            notes: None,
            pub_date: None,
            message: "Otomatik güncelleme henüz yapılandırılmadı (updater endpoint ve imza anahtarı gerekli)."
                .to_string(),
        }
    }

    fn up_to_date(current_version: String, endpoint: Option<String>) -> Self {
        Self {
            configured: true,
            current_version: current_version.clone(),
            endpoint,
            available: false,
            version: None,
            notes: None,
            pub_date: None,
            message: format!("Uygulama güncel (v{current_version})."),
        }
    }
}

/* ------------------------------ Yapılandırma ----------------------------- */

#[derive(Debug, Clone, Default, PartialEq)]
struct UpdaterConfig {
    pubkey: String,
    endpoints: Vec<String>,
}

impl UpdaterConfig {
    fn is_configured(&self) -> bool {
        !is_placeholder(&self.pubkey)
            && self
                .endpoints
                .iter()
                .any(|endpoint| !is_placeholder(endpoint))
    }
}

/// Değerin yer tutucu olup olmadığını döner.
fn is_placeholder(value: &str) -> bool {
    let normalized = value.trim().to_ascii_lowercase();

    if normalized.is_empty() {
        return true;
    }

    PLACEHOLDER_MARKERS
        .iter()
        .any(|marker| normalized.contains(marker))
}

/// `plugins.updater` JSON değerini okur (saf fonksiyon — test edilebilir).
fn parse_updater_config(root: Option<&serde_json::Value>) -> UpdaterConfig {
    let Some(root) = root else {
        return UpdaterConfig::default();
    };

    let pubkey = root
        .get("pubkey")
        .and_then(|value| value.as_str())
        .unwrap_or_default()
        .trim()
        .to_string();

    let endpoints = match root.get("endpoints") {
        Some(serde_json::Value::String(single)) => vec![single.trim().to_string()],
        Some(serde_json::Value::Array(items)) => items
            .iter()
            .filter_map(|item| item.as_str())
            .map(|item| item.trim().to_string())
            .collect(),
        _ => Vec::new(),
    };

    UpdaterConfig { pubkey, endpoints }
}

fn updater_config(app: &AppHandle) -> UpdaterConfig {
    parse_updater_config(app.config().plugins.0.get("updater"))
}

/* -------------------------------- Komutlar ------------------------------- */

/// Güncelleme kontrolü: yapılandırılmamışsa ağa çıkmadan Türkçe bilgi döner.
#[tauri::command]
pub async fn updater_check(app: AppHandle) -> AppResult<UpdaterStatus> {
    let current_version = app.package_info().version.to_string();
    let config = updater_config(&app);
    let endpoint = config.endpoints.first().cloned();

    if !config.is_configured() {
        return Ok(UpdaterStatus::unconfigured(current_version));
    }

    let updater = app.updater().map_err(|err| {
        AppError::Updater(format!("Güncelleme denetleyicisi başlatılamadı: {err}"))
    })?;

    let release = updater
        .check()
        .await
        .map_err(|err| AppError::Updater(format!("Güncelleme kontrolü başarısız oldu: {err}")))?;

    Ok(match release {
        None => UpdaterStatus::up_to_date(current_version, endpoint),
        Some(update) => UpdaterStatus {
            configured: true,
            current_version,
            endpoint,
            available: true,
            version: Some(update.version.clone()),
            notes: update.body.clone(),
            pub_date: update.date.map(|date| date.to_string()),
            message: format!("Yeni sürüm mevcut: v{}", update.version),
        },
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdaterProgress {
    /// `downloading` | `installing` | `finished`
    pub stage: String,
    pub downloaded: u64,
    pub total: Option<u64>,
    pub percent: f64,
    /// Türkçe durum mesajı (yedek).
    pub message: String,
    /// Arayüz çeviri anahtarı (`updater.stage.<aşama>`).
    pub message_key: String,
}

/// Güncellemeyi indirir, imzasını doğrular ve kurar.
///
/// Windows'ta kurulum NSIS/MSI paketini `passive` modda başlatır ve uygulamayı
/// kapatır; macOS/Linux'ta yeni sürümün etkin olması için yeniden başlatma gerekir.
#[tauri::command]
pub async fn updater_install(app: AppHandle) -> AppResult<UpdaterStatus> {
    let current_version = app.package_info().version.to_string();
    let config = updater_config(&app);
    let endpoint = config.endpoints.first().cloned();

    if !config.is_configured() {
        return Ok(UpdaterStatus::unconfigured(current_version));
    }

    let updater = app.updater().map_err(|err| {
        AppError::Updater(format!("Güncelleme denetleyicisi başlatılamadı: {err}"))
    })?;

    let release = updater
        .check()
        .await
        .map_err(|err| AppError::Updater(format!("Güncelleme kontrolü başarısız oldu: {err}")))?;

    let Some(update) = release else {
        return Ok(UpdaterStatus::up_to_date(current_version, endpoint));
    };

    let target_version = update.version.clone();
    let notes = update.body.clone();
    let pub_date = update.date.map(|date| date.to_string());

    let downloading_emitter = app.clone();
    let installing_emitter = app.clone();
    let downloaded = Arc::new(AtomicU64::new(0));
    let chunk_counter = Arc::clone(&downloaded);
    let finish_counter = Arc::clone(&downloaded);

    update
        .download_and_install(
            move |chunk_len, total| {
                let current =
                    chunk_counter.fetch_add(chunk_len as u64, Ordering::Relaxed) + chunk_len as u64;
                let percent = match total {
                    Some(total) if total > 0 => (current as f64 / total as f64) * 100.0,
                    _ => 0.0,
                };

                let _ = downloading_emitter.emit(
                    UPDATER_PROGRESS_EVENT,
                    UpdaterProgress {
                        stage: "downloading".to_string(),
                        downloaded: current,
                        total,
                        percent,
                        message: format!("Güncelleme indiriliyor... %{percent:.0}"),
                        message_key: "updater.stage.downloading".to_string(),
                    },
                );
            },
            move || {
                let _ = installing_emitter.emit(
                    UPDATER_PROGRESS_EVENT,
                    UpdaterProgress {
                        stage: "installing".to_string(),
                        downloaded: finish_counter.load(Ordering::Relaxed),
                        total: None,
                        percent: 100.0,
                        message: "Güncelleme doğrulandı, kurulum başlatılıyor...".to_string(),
                        message_key: "updater.stage.installing".to_string(),
                    },
                );
            },
        )
        .await
        .map_err(|err| {
            AppError::Updater(format!("Güncelleme indirilemedi veya kurulamadı: {err}"))
        })?;

    let _ = app.emit(
        UPDATER_PROGRESS_EVENT,
        UpdaterProgress {
            stage: "finished".to_string(),
            downloaded: downloaded.load(Ordering::Relaxed),
            total: None,
            percent: 100.0,
            message: format!("Güncelleme v{target_version} kuruldu."),
            message_key: "updater.stage.finished".to_string(),
        },
    );

    Ok(UpdaterStatus {
        configured: true,
        current_version,
        endpoint,
        available: true,
        version: Some(target_version.clone()),
        notes,
        pub_date,
        message: format!(
            "Güncelleme v{target_version} kuruldu; uygulama yeniden başlatıldığında etkin olacak."
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn yer_tutucu_degerler_yapilandirilmamis_sayilir() {
        assert!(is_placeholder(""));
        assert!(is_placeholder("   "));
        assert!(is_placeholder("REPLACE_WITH_MINISIGN_PUBLIC_KEY"));
        assert!(is_placeholder(
            "https://github.com/OWNER/repo/releases/latest/download/latest.json"
        ));
        assert!(is_placeholder("https://example.com/update.json"));
        assert!(is_placeholder("https://your-domain.dev/latest.json"));
    }

    #[test]
    fn gercek_anahtar_ve_owner_endpointi_yapilandirilmamis_sayilir() {
        // E2E'de bulunan regresyon: release commit'inden sonra `pubkey` gerçek
        // anahtardır, ama endpoint hâlâ `OWNER/mineforge-launcher` yer tutucusu
        // içerir → yapılandırılmamış sayılmalı, ağa çıkılmamalı.
        let config = parse_updater_config(Some(&json!({
            "pubkey": "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IERCNUFGNkIzMkExQUI1RDEKUldUUnRSb3FzL1phMjVtdXByK3VXcHBvRXp2UzdEa2tpZEpBeEgxWjZ5UVBjR3N6MW10Y3ZFYVMK",
            "endpoints": ["https://github.com/OWNER/mineforge-launcher/releases/latest/download/latest.json"]
        })));

        assert!(!config.is_configured());
    }

    #[test]
    fn gercek_anahtar_ve_adres_yapilandirilmis_sayilir() {
        let config = parse_updater_config(Some(&json!({
            "pubkey": "RWQ+AbCdEfGhIjKlMnOpQrStUvWxYz0123456789abcdef",
            "endpoints": ["https://github.com/ardagitar/mineforge-launcher/releases/latest/download/latest.json"]
        })));

        assert!(config.is_configured());
        assert_eq!(config.endpoints.len(), 1);
        assert!(config.endpoints[0].ends_with("/latest.json"));
        assert!(config.pubkey.starts_with("RWQ+"));
    }

    #[test]
    fn eksik_anahtar_yapilandirilmamis_sayilir() {
        let config = parse_updater_config(Some(&json!({
            "pubkey": "REPLACE_WITH_MINISIGN_PUBLIC_KEY",
            "endpoints": ["https://github.com/ardagitar/mineforge-launcher/releases/latest/download/latest.json"]
        })));

        assert!(!config.is_configured());
    }

    #[test]
    fn tek_string_endpoint_de_okunur() {
        let config = parse_updater_config(Some(&json!({
            "pubkey": "RWQ+validpublickey",
            "endpoints": "https://updates.mineforge.dev/latest.json"
        })));

        assert_eq!(
            config.endpoints,
            vec!["https://updates.mineforge.dev/latest.json".to_string()]
        );
        assert!(config.is_configured());
    }

    #[test]
    fn bos_yapilandirma_guvenli_doner() {
        assert_eq!(parse_updater_config(None), UpdaterConfig::default());
        assert!(!parse_updater_config(None).is_configured());
        assert!(!parse_updater_config(Some(&json!({}))).is_configured());
    }

    #[test]
    fn yapilandirilmamis_durum_turkce_mesaj_icerir() {
        let status = UpdaterStatus::unconfigured("0.1.0".to_string());

        assert!(!status.configured);
        assert!(!status.available);
        assert!(status.endpoint.is_none());
        assert!(status.message.contains("yapılandırılmadı"));
    }

    #[test]
    fn guncel_durum_surumu_mesaja_yazar() {
        let status = UpdaterStatus::up_to_date(
            "0.1.0".to_string(),
            Some("https://updates.mineforge.dev/latest.json".to_string()),
        );

        assert!(status.configured);
        assert!(!status.available);
        assert!(status.message.contains("0.1.0"));
    }
}
