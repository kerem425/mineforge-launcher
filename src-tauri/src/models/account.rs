//! Hesap modeli: çevrimdışı (offline) giriş.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub username: String,
    pub uuid: String,
    /// Çevrimdışı hesaplarda `None` (özel cilt dosyası yok).
    #[serde(default)]
    pub skin_url: Option<String>,
    pub created_at: String,
}

/// Birden çok hesabın kalıcı listesi (`accounts.json`).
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cevrimdisi_uuid_kararli_ve_mojang_uyumlu() {
        // Aynı kullanıcı adı her zaman aynı (v3 biçimli) UUID'yi üretir.
        let notch = Account::offline_uuid("Notch");
        assert_eq!(notch, Account::offline_uuid("Notch"));
        assert_eq!(notch, "b50ad385-829d-3141-a216-7e7d7539ba7f");
        assert_ne!(notch, Account::offline_uuid("Steve"));
    }

    /* ------------------------ Çoklu hesap (store) ------------------------ */

    fn account(id: &str, username: &str) -> Account {
        Account {
            id: id.to_string(),
            username: username.to_string(),
            uuid: "00000000-0000-0000-0000-000000000000".to_string(),
            skin_url: None,
            created_at: "2026-01-01T00:00:00Z".to_string(),
        }
    }

    #[test]
    fn upsert_ayni_kimligi_gunceller_yenisini_ekler() {
        let mut store = AccountStore::default();

        store.upsert(account("a1", "Birinci"));
        store.upsert(account("a2", "İkinci"));
        assert_eq!(store.accounts.len(), 2);

        // Aynı kimlik → yerine geçer.
        store.upsert(account("a1", "BirinciYeni"));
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
            accounts: vec![account("a1", "Birinci"), account("a2", "İkinci")],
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
            accounts: vec![account("a1", "Birinci"), account("a2", "İkinci")],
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
            accounts: vec![account("a1", "Birinci"), account("a2", "İkinci")],
        };

        let json = serde_json::to_string(&store).expect("serileştirme");
        assert!(json.contains("\"activeId\":\"a1\""));

        let parsed: AccountStore = serde_json::from_str(&json).expect("ayrıştırma");
        assert_eq!(parsed.active_id.as_deref(), Some("a1"));
        assert_eq!(parsed.accounts.len(), 2);
    }
}
