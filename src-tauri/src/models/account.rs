//! Hesap modeli: çevrimdışı (crack) + Microsoft OAuth (cihaz kodu akışı).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AccountType {
    Offline,
    Microsoft,
}

/// Hassas token'ların nerede saklandığı.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TokenStorage {
    /// OS keyring (Windows Credential Manager / macOS Keychain / Secret Service).
    Keyring,
    /// Keyring kullanılamadı; kısıtlı izinli dosyaya yazıldı (geri dönüş).
    File,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub account_type: AccountType,
    /// **Yalnızca bellekte** tutulur; `account.json` dosyasına yazılmaz.
    /// Gerçek token OS keyring'inde (veya geri dönüş dosyasında) saklanır.
    pub access_token: Option<String>,
    pub skin_url: Option<String>,
    pub created_at: String,
    /// Erişim token'ının son kullanma zamanı (RFC3339).
    #[serde(default)]
    pub expires_at: Option<String>,
    /// Token'ların saklandığı yer (keyring / dosya geri dönüşü).
    #[serde(default)]
    pub token_storage: Option<TokenStorage>,
}

impl Account {
    /// Minecraft ile uyumlu çevrimdışı UUID üretir.
    ///
    /// Mojang, çevrimdışı oyuncularda `OfflinePlayer:<kullanıcı adı>` metninin
    /// MD5 özetini (UUID v3 biçiminde) kullanır. Bu sayede aynı kullanıcı adı
    /// her zaman aynı UUID'yi üretir ve dünyalar/istatistikler bozulmaz.
    pub fn offline_uuid(username: &str) -> String {
        use md5::{Digest, Md5};

        let mut hasher = Md5::new();
        hasher.update(format!("OfflinePlayer:{username}").as_bytes());
        let mut bytes: [u8; 16] = hasher.finalize().into();

        // Sürüm 3 (MD5 tabanlı isim UUID'si) ve RFC 4122 varyantı
        bytes[6] = (bytes[6] & 0x0f) | 0x30;
        bytes[8] = (bytes[8] & 0x3f) | 0x80;

        uuid::Uuid::from_bytes(bytes).to_string()
    }

    /// Frontend'e gönderilecek kopya: token alanı temizlenir.
    pub fn redacted(&self) -> Self {
        let mut copy = self.clone();
        copy.access_token = None;
        copy
    }

    /// 32 haneli (tiresiz) Minecraft kimliğini `8-4-4-4-12` biçimine çevirir.
    pub fn dashed_uuid(value: &str) -> String {
        let hex = value.trim().replace('-', "").to_ascii_lowercase();

        if hex.len() == 32 && hex.chars().all(|c| c.is_ascii_hexdigit()) {
            format!(
                "{}-{}-{}-{}-{}",
                &hex[0..8],
                &hex[8..12],
                &hex[12..16],
                &hex[16..20],
                &hex[20..32]
            )
        } else {
            value.trim().to_string()
        }
    }
}

/* ------------------------ Microsoft cihaz kodu akışı --------------------- */

/// `auth_microsoft_start` yanıtı: kullanıcıya gösterilecek kod ve bilgiler.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MsDeviceCode {
    /// Yoklama (`auth_microsoft_poll`) için gereken cihaz kodu.
    pub device_code: String,
    /// Kullanıcının Microsoft sayfasına gireceği kısa kod (örn. `AB12CD34`).
    pub user_code: String,
    /// Doğrulama adresi (örn. `https://www.microsoft.com/link`).
    pub verification_uri: String,
    /// Kodun geçerlilik süresi (saniye).
    pub expires_in: u64,
    /// Yoklama aralığı (saniye).
    pub interval: u64,
    /// Microsoft'un hazır Türkçe/İngilizce yönlendirme metni.
    pub message: String,
}

/// `auth_microsoft_poll` yanıtı: JSON'da `status` alanı ile ayrılır.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "camelCase")]
pub enum MsPollStatus {
    /// Kullanıcı henüz onaylamadı; `interval` saniye sonra tekrar yokla.
    Pending { interval: u64 },
    /// Giriş tamamlandı; hesap hazır (token alanı temizlenmiş kopya).
    Complete { account: Account },
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_account() -> Account {
        Account {
            id: "id-1".to_string(),
            username: "Notch".to_string(),
            uuid: "069a79f4-44e9-4726-a5be-fca90e38aaf5".to_string(),
            account_type: AccountType::Microsoft,
            access_token: Some("gizli-token".to_string()),
            skin_url: None,
            created_at: "2026-01-01T00:00:00+00:00".to_string(),
            expires_at: None,
            token_storage: Some(TokenStorage::Keyring),
        }
    }

    #[test]
    fn cevrimdisi_uuid_kararli_ve_mojang_uyumlu() {
        // Aynı kullanıcı adı her zaman aynı (v3 biçimli) UUID'yi üretir.
        let notch = Account::offline_uuid("Notch");
        assert_eq!(notch, Account::offline_uuid("Notch"));
        assert_eq!(notch, "b50ad385-829d-3141-a216-7e7d7539ba7f");
        assert_ne!(notch, Account::offline_uuid("Steve"));
    }

    #[test]
    fn redacted_token_alanini_temizler() {
        let account = sample_account();
        let safe = account.redacted();

        assert!(safe.access_token.is_none());
        assert_eq!(safe.username, account.username);
        assert_eq!(safe.token_storage, account.token_storage);
    }

    #[test]
    fn hesap_jsonu_token_icermez() {
        let value = serde_json::to_value(sample_account().redacted()).unwrap();

        assert!(value["accessToken"].is_null());
        assert_eq!(value["accountType"], "microsoft");
        assert_eq!(value["tokenStorage"], "keyring");
        // Ham token JSON'da hiçbir yerde geçmez.
        assert!(!value.to_string().contains("gizli-token"));
    }

    #[test]
    fn dashed_uuid_32_haneyi_bicimlendirir() {
        assert_eq!(
            Account::dashed_uuid("069a79f444e94726a5befca90e38aaf5"),
            "069a79f4-44e9-4726-a5be-fca90e38aaf5"
        );
        // Zaten tiresiz/tireli karışık girdiler normalize edilir.
        assert_eq!(
            Account::dashed_uuid("069A79F4-44E9-4726-A5BE-FCA90E38AAF5"),
            "069a79f4-44e9-4726-a5be-fca90e38aaf5"
        );
        // Beklenmeyen biçim olduğu gibi döner.
        assert_eq!(Account::dashed_uuid("bozuk"), "bozuk");
    }
}


