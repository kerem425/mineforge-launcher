//! Hesap modeli (çevrimdışı + ileride Microsoft OAuth).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum AccountType {
    Offline,
    Microsoft,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub username: String,
    pub uuid: String,
    pub account_type: AccountType,
    pub access_token: Option<String>,
    pub skin_url: Option<String>,
    pub created_at: String,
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
