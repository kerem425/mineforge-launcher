//! Uygulama geneli ayarların kalıcılığı (`<app_data_dir>/settings.json`).
//!
//! Kurallar (`.clinerules`):
//! * Tüm dosya işlemleri async (`tokio::fs`), ana thread bloke edilmez.
//! * Yazma **atomik**: `.tmp` dosyasına yazılır, sonra `rename` ile yerine konur.
//! * Eksik veya bozuk dosya uygulamayı kilitlemez → varsayılanlara düşülür
//!   (bozuk içerik `settings.json.bak` olarak saklanır).

use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

use crate::error::{AppError, AppResult};
use crate::models::{LauncherSettings, SettingsPatch, WindowState};

const SETTINGS_FILE: &str = "settings.json";

/// `settings.json` oku-değiştir-yaz bölümünü sıraya sokan kilit.
///
/// Neden gerekli: UI'dan art arda gelen `settings_update` çağrıları (slider
/// sürükleme, sayfa değişimi) eşzamanlı çalışır. Kilit olmadan iki sorun
/// oluşuyordu (E2E'de yakalandı):
///
/// 1. **Alan kaybı (lost update):** iki çağrı aynı dosyayı okuyup farklı
///    alanları günceller, son yazan diğerinin değişikliğini ezer.
/// 2. **Bozuk dosya:** iki çağrı aynı `.tmp` dosyasına aynı anda yazıp
///    `rename` edince `settings.json` içinde çöp baytlar kalabiliyor.
static SETTINGS_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// `<app_data_dir>/settings.json` (klasör yoksa oluşturulmaz; yazımda oluşturulur).
fn settings_path(app: &AppHandle) -> AppResult<PathBuf> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::Config(format!("Uygulama veri dizini bulunamadı: {err}")))?;

    Ok(dir.join(SETTINGS_FILE))
}

/// Dosyadan ayarları okur (saf, test edilebilir).
///
/// * Dosya yok → varsayılanlar
/// * Bozuk JSON → içerik `.bak` olarak saklanır, varsayılanlar döner
/// * Değerler her durumda `normalized()` ile güvenli aralığa çekilir
pub async fn read_settings_file(path: &Path) -> LauncherSettings {
    if !tokio::fs::try_exists(path).await.unwrap_or(false) {
        return LauncherSettings::default();
    }

    let bytes = match tokio::fs::read(path).await {
        Ok(bytes) => bytes,
        Err(_) => return LauncherSettings::default(),
    };

    match serde_json::from_slice::<LauncherSettings>(&bytes) {
        Ok(settings) => settings.normalized(),
        Err(_) => {
            // Bozuk dosya sessizce kaybolmasın; yedeğe alınıp varsayılanla devam edilir.
            let backup = path.with_extension("json.bak");
            let _ = tokio::fs::rename(path, &backup).await;
            LauncherSettings::default()
        }
    }
}

/// Ayarları dosyaya atomik olarak yazar (saf, test edilebilir).
///
/// `write` → `rename`: yazma sırasında uygulama çökse bile `settings.json`
/// ya eski ya yeni haliyle okunur, yarım dosya oluşmaz. Geçici dosya adı
/// **benzersizdir** (uuid): iki yazma yarışırsa birbirinin dosyasını ezmez.
pub async fn write_settings_file(path: &Path, settings: &LauncherSettings) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let json = serde_json::to_vec_pretty(&settings.normalized())?;
    let tmp = path.with_extension(format!("json.{}.tmp", uuid::Uuid::new_v4()));

    tokio::fs::write(&tmp, json).await?;

    if let Err(err) = tokio::fs::rename(&tmp, path).await {
        let _ = tokio::fs::remove_file(&tmp).await;
        return Err(err.into());
    }

    Ok(())
}

/// Ayarlara yamayı uygular: oku → birleştir → normalize → atomik yaz.
///
/// Okuma ve yazma **aynı kilit** altında yapıldığı için eşzamanlı çağrılar
/// birbirinin değişikliğini ezmez (bkz. `SETTINGS_LOCK`).
pub async fn update_settings_file(
    path: &Path,
    patch: &SettingsPatch,
) -> AppResult<LauncherSettings> {
    let _guard = SETTINGS_LOCK.lock().await;

    let current = read_settings_file(path).await;
    let updated = patch.apply(&current).normalized();

    write_settings_file(path, &updated).await?;

    Ok(updated)
}

/// Kayıtlı ayarları yükler (dosya yoksa/bozuksa varsayılanlar).
pub async fn load_settings(app: &AppHandle) -> AppResult<LauncherSettings> {
    let path = settings_path(app)?;

    Ok(read_settings_file(&path).await)
}

/// Ayarları kaydeder.
pub async fn save_settings(app: &AppHandle, settings: &LauncherSettings) -> AppResult<()> {
    let path = settings_path(app)?;

    write_settings_file(&path, settings).await
}

/// Son pencere durumunu (boyut/konum) `settings.json`'a yazar.
///
/// Pencere olaylarından (`lib.rs` → `on_window_event`) çağrılır;
/// `settings_update` ile aynı kilit (`SETTINGS_LOCK`) altında çalıştığı için
/// eşzamanlı ayar güncellemeleriyle yarışmaz.
pub async fn save_window_state(app: &AppHandle, window: &WindowState) -> AppResult<()> {
    let path = settings_path(app)?;
    let patch = SettingsPatch {
        window: Some(window.clone()),
        ..SettingsPatch::default()
    };

    update_settings_file(&path, &patch).await?;

    Ok(())
}

/// Yeni profil için varsayılan bellek (MB) — `settings.json`'dan okunur.
///
/// Ayar dosyası okunamazsa `DEFAULT_MEMORY_MB` (4096) döner.
pub async fn default_memory_mb(app: &AppHandle) -> u32 {
    load_settings(app)
        .await
        .map(|settings| settings.memory_mb)
        .unwrap_or(crate::models::settings::DEFAULT_MEMORY_MB)
}

/// Kayıtlı ayarları döndürür.
///
/// Frontend: `invoke("settings_get")`
#[tauri::command]
pub async fn settings_get(app: AppHandle) -> AppResult<LauncherSettings> {
    load_settings(&app).await
}

/// Ayarları kısmi olarak günceller ve güncel halini döndürür.
///
/// Yalnızca gönderilen alanlar değişir; değerler `normalized()` ile kırpılır.
/// Oku-değiştir-yaz `SETTINGS_LOCK` altında yapılır → eşzamanlı çağrılar
/// birbirinin değişikliğini ezmez.
///
/// Frontend: `invoke("settings_update", { patch: { memoryMb: 6144 } })`
#[tauri::command]
pub async fn settings_update(app: AppHandle, patch: SettingsPatch) -> AppResult<LauncherSettings> {
    let path = settings_path(&app)?;
    let updated = update_settings_file(&path, &patch).await?;

    // Tray ayarı ve arayüz dili anında uygulanır: simge eklenir/kaldırılır,
    // menü etiketleri yeni dile göre yeniden üretilir (bkz. `tray::apply`).
    app.state::<crate::AppState>()
        .tray_enabled
        .store(updated.tray_enabled, std::sync::atomic::Ordering::SeqCst);
    crate::tray::apply(&app, &updated);

    Ok(updated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::settings::{MAX_MEMORY_MB, MIN_MEMORY_MB};

    fn temp_settings_path() -> PathBuf {
        std::env::temp_dir()
            .join(format!("mineforge-settings-test-{}", uuid::Uuid::new_v4()))
            .join("settings.json")
    }

    #[tokio::test]
    async fn dosya_yokken_varsayilanlar_doner() {
        let path = temp_settings_path();

        let settings = read_settings_file(&path).await;

        assert_eq!(settings, LauncherSettings::default());
        // Okuma dosya/klasör oluşturmamalı.
        assert!(!tokio::fs::try_exists(&path).await.unwrap_or(false));
    }

    #[tokio::test]
    async fn ayarlar_yazilip_geri_okunur() {
        let path = temp_settings_path();
        let settings = LauncherSettings {
            memory_mb: 6144,
            language: "en".to_string(),
            download_concurrency: 4,
            last_page: "mods".to_string(),
            ..LauncherSettings::default()
        };

        write_settings_file(&path, &settings)
            .await
            .expect("yazma basarisiz");
        let read = read_settings_file(&path).await;

        assert_eq!(read, settings);
        // Atomik yazimdan gecici (.tmp) dosya kalmamali.
        let dir = path.parent().expect("klasor");
        let mut leftover = Vec::new();
        if let Ok(mut entries) = tokio::fs::read_dir(dir).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if name.ends_with(".tmp") {
                    leftover.push(name);
                }
            }
        }
        assert!(leftover.is_empty(), "gecici dosya kaldi: {leftover:?}");

        let _ = tokio::fs::remove_dir_all(dir).await;
    }

    #[tokio::test]
    async fn es_zamanli_guncellemeler_alan_kaybetmez_ve_dosyayi_bozmaz() {
        // UI'da ayni anda slider + sayfa degisimi + dil degisimi senaryosu.
        let path = temp_settings_path();

        let patches = [
            SettingsPatch {
                memory_mb: Some(6144),
                ..SettingsPatch::default()
            },
            SettingsPatch {
                language: Some("en".to_string()),
                ..SettingsPatch::default()
            },
            SettingsPatch {
                download_concurrency: Some(4),
                ..SettingsPatch::default()
            },
            SettingsPatch {
                last_page: Some("mods".to_string()),
                ..SettingsPatch::default()
            },
        ];

        let mut handles = Vec::new();
        for patch in patches {
            let path = path.clone();
            handles.push(tokio::spawn(async move {
                update_settings_file(&path, &patch).await
            }));
        }

        for handle in handles {
            handle
                .await
                .expect("gorev panikledi")
                .expect("guncelleme basarisiz");
        }

        let settings = read_settings_file(&path).await;
        assert_eq!(settings.memory_mb, 6144, "bellek kayboldu");
        assert_eq!(settings.language, "en", "dil kayboldu");
        assert_eq!(settings.download_concurrency, 4, "eszamanlilik kayboldu");
        assert_eq!(settings.last_page, "mods", "sayfa kayboldu");

        // Dosya gecerli JSON olmali (es zamanli yazim cop bayt birakmamali).
        let raw = tokio::fs::read_to_string(&path).await.expect("okuma");
        serde_json::from_str::<LauncherSettings>(&raw).expect("gecersiz json");

        let _ = tokio::fs::remove_dir_all(path.parent().expect("klasor")).await;
    }

    #[tokio::test]
    async fn bozuk_json_varsayilana_duser_ve_yedege_alir() {
        let path = temp_settings_path();
        let dir = path.parent().expect("klasor").to_path_buf();
        tokio::fs::create_dir_all(&dir).await.expect("klasor");
        tokio::fs::write(&path, b"{ bu bir json degil ")
            .await
            .expect("yazma");

        let settings = read_settings_file(&path).await;

        assert_eq!(settings, LauncherSettings::default());
        assert!(tokio::fs::try_exists(path.with_extension("json.bak"))
            .await
            .unwrap_or(false));

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn dosyadaki_bellek_degeri_kirpilir() {
        let path = temp_settings_path();
        let dir = path.parent().expect("klasor").to_path_buf();
        tokio::fs::create_dir_all(&dir).await.expect("klasor");
        tokio::fs::write(&path, br#"{"memoryMb": 999999, "language": "xx"}"#)
            .await
            .expect("yazma");

        let settings = read_settings_file(&path).await;

        assert_eq!(settings.memory_mb, MAX_MEMORY_MB);
        assert_eq!(settings.language, "tr");

        tokio::fs::write(&path, br#"{"memoryMb": 16}"#)
            .await
            .expect("yazma");
        assert_eq!(read_settings_file(&path).await.memory_mb, MIN_MEMORY_MB);

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }

    #[tokio::test]
    async fn yazarken_degerler_normalize_edilir() {
        let path = temp_settings_path();
        let dirty = LauncherSettings {
            memory_mb: 512,
            language: "TR".to_string(),
            download_concurrency: 99,
            last_page: "bilinmeyen".to_string(),
            microsoft_client_id: "  abc  ".to_string(),
            window: None,
            tray_enabled: true,
        };

        write_settings_file(&path, &dirty).await.expect("yazma");

        let read = read_settings_file(&path).await;
        assert_eq!(read.memory_mb, MIN_MEMORY_MB);
        assert_eq!(read.language, "tr");
        assert_eq!(read.download_concurrency, 16);
        assert_eq!(read.last_page, "home");
        // Microsoft istemci kimliği kırpılır (geçerlilik giriş anında denetlenir).
        assert_eq!(read.microsoft_client_id, "abc");

        let _ = tokio::fs::remove_dir_all(path.parent().expect("klasor")).await;
    }
}
