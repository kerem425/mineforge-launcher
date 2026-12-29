//! Kullanıcıya gösterilen uyarı notu (i18n).
//!
//! Rust, uyarı metnini sabit Türkçe üretmek yerine **anahtar + yer tutucu**
//! gönderir; arayüz kendi dilindeki metni üretir (bkz. `src/i18n/notice.ts`).

use serde::{Deserialize, Serialize};

/// Tek bir uyarı: çeviri anahtarı + parametreler + Türkçe yedek metin.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    /// Arayüz çeviri anahtarı (örn. `mods.warn.depNoCompatible`).
    pub key: String,
    /// Yer tutucu değerleri — anahtarda sırayla `{0}`, `{1}` olarak kullanılır.
    #[serde(default)]
    pub params: Vec<String>,
    /// Türkçe yedek metin (anahtar sözlükte yoksa gösterilir).
    pub message: String,
}

impl Notice {
    /// `params`: anahtardaki `{0}`, `{1}` … yer tutucularının değerleri.
    pub fn new(key: &str, params: &[&str], message: impl Into<String>) -> Self {
        Self {
            key: key.to_string(),
            params: params.iter().map(|value| (*value).to_string()).collect(),
            message: message.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notice_camelcase_alanlarla_serilesir() {
        let notice = Notice::new(
            "mods.warn.depNoCompatible",
            &["Sodium"],
            "Sodium için bu profille uyumlu sürüm bulunamadı.",
        );

        let json = serde_json::to_string(&notice).expect("serileştirme");
        assert!(json.contains("\"key\":\"mods.warn.depNoCompatible\""));
        assert!(json.contains("\"params\":[\"Sodium\"]"));
        assert!(json.contains("\"message\":"));

        let parsed: Notice = serde_json::from_str(&json).expect("ayrıştırma");
        assert_eq!(parsed, notice);
    }

    #[test]
    fn params_varsayilan_bos_listedir() {
        let parsed: Notice =
            serde_json::from_str(r#"{"key":"x","message":"y"}"#).expect("ayrıştırma");

        assert!(parsed.params.is_empty());
        assert_eq!(parsed.key, "x");
    }
}
