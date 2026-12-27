//! Launcher genel ayarları (`settings.json`).
//!
//! Profil bazlı ayarlardan (`instances.json` → `Instance`) farklıdır: burada
//! tüm uygulamayı etkileyen varsayılanlar tutulur. Yeni profil oluşturulurken
//! `memory_mb` buradan gelir.

use serde::{Deserialize, Serialize};

/// Varsayılan maksimum bellek (MB) — 4 GB.
pub const DEFAULT_MEMORY_MB: u32 = 4096;
/// İzin verilen en düşük bellek (MB).
pub const MIN_MEMORY_MB: u32 = 1024;
/// İzin verilen en yüksek bellek (MB) — 32 GB.
pub const MAX_MEMORY_MB: u32 = 32_768;

/// Varsayılan paralel indirme sayısı.
pub const DEFAULT_DOWNLOAD_CONCURRENCY: u32 = 8;
/// İzin verilen en düşük eşzamanlı indirme sayısı.
pub const MIN_DOWNLOAD_CONCURRENCY: u32 = 1;
/// İzin verilen en yüksek eşzamanlı indirme sayısı.
pub const MAX_DOWNLOAD_CONCURRENCY: u32 = 16;

/// Varsayılan dil (`tr` | `en`).
pub const DEFAULT_LANGUAGE: &str = "tr";
/// Varsayılan açılış sayfası (`home` | `mods` | `settings`).
pub const DEFAULT_LAST_PAGE: &str = "home";

/// Uygulama geneli kalıcı ayarlar.
///
/// `#[serde(default)]` sayesinde dosyada eksik alan bulunursa varsayılan
/// değer kullanılır (ileri/geri uyumluluk).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct LauncherSettings {
    /// Yeni profiller için varsayılan maksimum bellek (MB).
    pub memory_mb: u32,
    /// Arayüz dili: `tr` | `en`.
    pub language: String,
    /// Aynı anda yapılacak indirme sayısı.
    pub download_concurrency: u32,
    /// Uygulama açılışında gösterilecek sayfa.
    pub last_page: String,
    /// Microsoft girişi için Azure uygulama (client) kimliği.
    ///
    /// Boşsa Microsoft ile giriş devre dışıdır (Ayarlar sayfasından girilir).
    /// `MINEFORGE_MS_CLIENT_ID` ortam değişkeni bu değeri geçersiz kılar.
    pub microsoft_client_id: String,
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            memory_mb: DEFAULT_MEMORY_MB,
            language: DEFAULT_LANGUAGE.to_string(),
            download_concurrency: DEFAULT_DOWNLOAD_CONCURRENCY,
            last_page: DEFAULT_LAST_PAGE.to_string(),
            microsoft_client_id: String::new(),
        }
    }
}

impl LauncherSettings {
    /// Değerleri güvenli aralığa çeker.
    ///
    /// * `memoryMb`: `1024..=32768`
    /// * `downloadConcurrency`: `1..=16`
    /// * `language`: yalnızca `tr` | `en` (aksi halde `tr`)
    /// * `lastPage`: yalnızca `home` | `mods` | `settings` (aksi halde `home`)
    ///
    /// Bozuk/elle düzenlenmiş `settings.json` uygulamayı kilitlemez.
    #[must_use]
    pub fn normalized(&self) -> Self {
        let language = match self.language.trim().to_ascii_lowercase().as_str() {
            "en" => "en",
            _ => DEFAULT_LANGUAGE,
        };

        let last_page = match self.last_page.trim().to_ascii_lowercase().as_str() {
            "mods" => "mods",
            "settings" => "settings",
            _ => DEFAULT_LAST_PAGE,
        };

        Self {
            memory_mb: self.memory_mb.clamp(MIN_MEMORY_MB, MAX_MEMORY_MB),
            language: language.to_string(),
            download_concurrency: self
                .download_concurrency
                .clamp(MIN_DOWNLOAD_CONCURRENCY, MAX_DOWNLOAD_CONCURRENCY),
            last_page: last_page.to_string(),
            // Yalnızca kırpılır; geçerlilik denetimi giriş anında `auth` tarafında
            // yapılır (kullanıcıya anlaşılır Türkçe hata verilebilsin).
            microsoft_client_id: self.microsoft_client_id.trim().to_string(),
        }
    }
}

/// `settings_update` için kısmi güncelleme isteği.
///
/// Yalnızca `Some` olan alanlar güncellenir; `None` alanlar korunur.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    pub memory_mb: Option<u32>,
    pub language: Option<String>,
    pub download_concurrency: Option<u32>,
    pub last_page: Option<String>,
    pub microsoft_client_id: Option<String>,
}

impl SettingsPatch {
    /// Mevcut ayarların üzerine yamayı uygular (henüz normalize edilmeden).
    #[must_use]
    pub fn apply(&self, base: &LauncherSettings) -> LauncherSettings {
        LauncherSettings {
            memory_mb: self.memory_mb.unwrap_or(base.memory_mb),
            language: self
                .language
                .clone()
                .unwrap_or_else(|| base.language.clone()),
            download_concurrency: self
                .download_concurrency
                .unwrap_or(base.download_concurrency),
            last_page: self
                .last_page
                .clone()
                .unwrap_or_else(|| base.last_page.clone()),
            microsoft_client_id: self
                .microsoft_client_id
                .clone()
                .unwrap_or_else(|| base.microsoft_client_id.clone()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn varsayilan_ayarlar_beklendigi_gibi() {
        let settings = LauncherSettings::default();

        assert_eq!(settings.memory_mb, 4096);
        assert_eq!(settings.language, "tr");
        assert_eq!(settings.download_concurrency, 8);
        assert_eq!(settings.last_page, "home");
    }

    #[test]
    fn normalize_bellek_ve_eszamanli_degerleri_kirpar() {
        let low = LauncherSettings {
            memory_mb: 128,
            download_concurrency: 0,
            ..LauncherSettings::default()
        }
        .normalized();
        assert_eq!(low.memory_mb, MIN_MEMORY_MB);
        assert_eq!(low.download_concurrency, MIN_DOWNLOAD_CONCURRENCY);

        let high = LauncherSettings {
            memory_mb: 999_999,
            download_concurrency: 64,
            ..LauncherSettings::default()
        }
        .normalized();
        assert_eq!(high.memory_mb, MAX_MEMORY_MB);
        assert_eq!(high.download_concurrency, MAX_DOWNLOAD_CONCURRENCY);
    }

    #[test]
    fn normalize_bilinmeyen_dil_ve_sayfayi_varsayilana_cevirir() {
        let settings = LauncherSettings {
            language: "de".to_string(),
            last_page: "hacker".to_string(),
            ..LauncherSettings::default()
        }
        .normalized();

        assert_eq!(settings.language, "tr");
        assert_eq!(settings.last_page, "home");

        let en = LauncherSettings {
            language: "EN".to_string(),
            last_page: "Mods".to_string(),
            ..LauncherSettings::default()
        }
        .normalized();
        assert_eq!(en.language, "en");
        assert_eq!(en.last_page, "mods");
    }

    #[test]
    fn json_camelcase_alanlarla_yazilip_okunur() {
        let settings = LauncherSettings {
            memory_mb: 6144,
            language: "en".to_string(),
            download_concurrency: 4,
            last_page: "mods".to_string(),
            ..LauncherSettings::default()
        };

        let json = serde_json::to_string(&settings).expect("serilestirme");
        assert!(json.contains("\"memoryMb\":6144"));
        assert!(json.contains("\"downloadConcurrency\":4"));
        assert!(json.contains("\"lastPage\":\"mods\""));

        let parsed: LauncherSettings = serde_json::from_str(&json).expect("ayristirma");
        assert_eq!(parsed, settings);
    }

    #[test]
    fn eksik_alanlar_varsayilanla_tamamlanir() {
        let parsed: LauncherSettings =
            serde_json::from_str("{\"memoryMb\": 2048}").expect("ayristirma");

        assert_eq!(parsed.memory_mb, 2048);
        assert_eq!(parsed.language, "tr");
        assert_eq!(parsed.download_concurrency, 8);
        assert_eq!(parsed.last_page, "home");
    }

    #[test]
    fn yama_yalnizca_dolu_alanlari_degistirir() {
        let base = LauncherSettings {
            memory_mb: 6144,
            language: "en".to_string(),
            download_concurrency: 4,
            last_page: "mods".to_string(),
            ..LauncherSettings::default()
        };

        let patch = SettingsPatch {
            memory_mb: Some(8192),
            ..SettingsPatch::default()
        };

        let merged = patch.apply(&base);
        assert_eq!(merged.memory_mb, 8192);
        assert_eq!(merged.language, "en");
        assert_eq!(merged.download_concurrency, 4);
        assert_eq!(merged.last_page, "mods");

        let language_patch = SettingsPatch {
            language: Some("tr".to_string()),
            ..SettingsPatch::default()
        };
        let merged = language_patch.apply(&base);
        assert_eq!(merged.language, "tr");
        assert_eq!(merged.memory_mb, 6144);
    }

    #[test]
    fn microsoft_client_id_kirpilir_ve_yamayla_guncellenir() {
        let base = LauncherSettings::default();
        assert!(base.microsoft_client_id.is_empty());

        // Boşluklar kırpılır.
        let padded = LauncherSettings {
            microsoft_client_id: "  abc-def-123  ".to_string(),
            ..LauncherSettings::default()
        };
        assert_eq!(padded.normalized().microsoft_client_id, "abc-def-123");

        // Yama ile güncellenir, yamada yoksa korunur.
        let patch = SettingsPatch {
            microsoft_client_id: Some("11111111-2222-3333-4444-555555555555".to_string()),
            ..SettingsPatch::default()
        };
        let merged = patch.apply(&base);
        assert_eq!(
            merged.microsoft_client_id,
            "11111111-2222-3333-4444-555555555555"
        );

        let other = SettingsPatch {
            memory_mb: Some(2048),
            ..SettingsPatch::default()
        };
        assert_eq!(
            other.apply(&merged).microsoft_client_id,
            "11111111-2222-3333-4444-555555555555"
        );

        // JSON alanı camelCase.
        let json = serde_json::to_string(&merged).expect("serilestirme");
        assert!(json.contains("\"microsoftClientId\""));
    }
}
