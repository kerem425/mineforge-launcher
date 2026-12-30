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

/// Birden çok hesabın kalıcı listesi (`accounts.json`).
///
/// Token'lar burada **tutulmaz** — yalnızca `Account::redacted()` kopyaları
/// yazılır; asıl token'lar OS keyring'de hesap başına ayrı girdide durur
/// (`microsoft-tokens-<account.id>`).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountStore {
    /// Şu an etkin hesabın kimliği (`None` → hesap yok).
    #[serde(default)]
    pub active_id: Option<String>,
    #[serde(default)]
    pub accounts: Vec<Account>,
}

impl AccountStore {
    /// Hesabı ekler; aynı `id` varsa yerine geçer.
    pub fn upsert(&mut self, account: Account) {
        match self
            .accounts
            .iter_mut()
            .find(|existing| existing.id == account.id)
        {
            Some(existing) => *existing = account,
            None => self.accounts.push(account),
        }
    }

    /// Etkin hesabı döndürür: `active_id` yoksa/geçersizse ilk hesaba düşer.
    pub fn active(&self) -> Option<&Account> {
        self.active_id
            .as_deref()
            .and_then(|id| self.accounts.iter().find(|account| account.id == id))
            .or_else(|| self.accounts.first())
    }

    /// Hesabı kaldırır; etkin hesap kaldırıldıysa ilk hesaba geçer.
    /// Yeni etkin hesabı (yoksa `None`) döndürür.
    pub fn remove(&mut self, account_id: &str) -> Option<Account> {
        self.accounts.retain(|account| account.id != account_id);

        if self.active_id.as_deref() == Some(account_id) {
            self.active_id = self.accounts.first().map(|account| account.id.clone());
        }

        self.active().cloned()
    }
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

    /* ------------------------ Çoklu hesap (store) ------------------------ */

    fn account(id: &str, username: &str, account_type: AccountType) -> Account {
        Account {
            id: id.to_string(),
            username: username.to_string(),
            uuid: "00000000-0000-0000-0000-000000000000".to_string(),
            account_type,
            access_token: None,
            skin_url: None,
            created_at: "2026-01-01T00:00:00Z".to_string(),
            expires_at: None,
            token_storage: None,
        }
    }

    #[test]
    fn upsert_ayni_kimligi_gunceller_yenisini_ekler() {
        let mut store = AccountStore::default();

        store.upsert(account("a1", "Birinci", AccountType::Microsoft));
        store.upsert(account("a2", "İkinci", AccountType::Offline));
        assert_eq!(store.accounts.len(), 2);

        // Aynı kimlik → yerine geçer.
        store.upsert(account("a1", "BirinciYeni", AccountType::Microsoft));
        assert_eq!(store.accounts.len(), 2);
        assert_eq!(
            store
                .accounts
                .iter()
                .find(|item| item.id == "a1")
                .map(|item| item.username.as_str()),
            Some("BirinciYeni")
        );
    }

    #[test]
    fn etkin_hesap_yoksa_veya_gecersizse_ilk_hesaba_duser() {
        let mut store = AccountStore {
            active_id: None,
            accounts: vec![
                account("a1", "Birinci", AccountType::Microsoft),
                account("a2", "İkinci", AccountType::Offline),
            ],
        };

        assert_eq!(store.active().map(|item| item.id.as_str()), Some("a1"));

        store.active_id = Some("a2".to_string());
        assert_eq!(store.active().map(|item| item.id.as_str()), Some("a2"));

        // Var olmayan kimlik → ilk hesap.
        store.active_id = Some("yok".to_string());
        assert_eq!(store.active().map(|item| item.id.as_str()), Some("a1"));
    }

    #[test]
    fn hesap_kaldirma_etkinligi_yeni_hesaba_tasir() {
        let mut store = AccountStore {
            active_id: Some("a1".to_string()),
            accounts: vec![
                account("a1", "Birinci", AccountType::Microsoft),
                account("a2", "İkinci", AccountType::Offline),
            ],
        };

        // Etkin olmayan hesabı kaldır → etkin değişmez.
        let next = store.remove("a2").expect("etkin hesap kalmalı");
        assert_eq!(next.id, "a1");
        assert_eq!(store.accounts.len(), 1);

        // Etkin hesabı kaldır → hiç hesap kalmaz.
        assert!(store.remove("a1").is_none());
        assert!(store.accounts.is_empty());
        assert!(store.active().is_none());
    }

    #[test]
    fn hesap_listesi_json_camelcase_ile_yazilip_okunur() {
        let store = AccountStore {
            active_id: Some("a1".to_string()),
            accounts: vec![
                account("a1", "Birinci", AccountType::Microsoft),
                account("a2", "İkinci", AccountType::Offline),
            ],
        };

        let json = serde_json::to_string(&store).expect("serileştirme");
        assert!(json.contains("\"activeId\":\"a1\""));
        assert!(json.contains("\"accountType\":\"microsoft\""));

        let parsed: AccountStore = serde_json::from_str(&json).expect("ayrıştırma");
        assert_eq!(parsed.active_id.as_deref(), Some("a1"));
        assert_eq!(parsed.accounts.len(), 2);
    }
}
