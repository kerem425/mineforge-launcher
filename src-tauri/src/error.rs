//! Uygulama genelinde kullanılan hata tipi.
//!
//! Kural: kullanıcıya ham panic/stacktrace gösterilmez; `AppError`, `Serialize`
//! edilerek frontend'e Türkçe, anlaşılır mesajla döner.

use serde::{Serialize, Serializer};

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("Dosya işlemi başarısız: {0}")]
    Io(#[from] std::io::Error),

    #[error("Ağ isteği başarısız: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON verisi okunamadı: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Geçersiz Turing (UUID) değeri: {0}")]
    Uuid(#[from] uuid::Error),

    #[error("Geçersiz kullanıcı adı: {0}")]
    InvalidUsername(String),

    #[error("Dosya bulunamadı: {0}")]
    NotFound(String),

    #[error("SHA1 doğrulaması başarısız: {path} (beklenen: {expected}, gerçek: {actual})")]
    Sha1Mismatch {
        path: String,
        expected: String,
        actual: String,
    },

    #[error("Süreç başlatılamadı: {0}")]
    Process(String),

    #[error("Yapılandırma hatası: {0}")]
    Config(String),

    #[error("Sürüm manifesti alınamadı: {0}")]
    Manifest(String),

    #[error("Güncelleme hatası: {0}")]
    Updater(String),

    #[error("{0}")]
    Other(String),
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

pub type AppResult<T> = Result<T, AppError>;
