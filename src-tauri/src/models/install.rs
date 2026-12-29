//! Kurulum (indirme kuyruğu) modelleri.

use serde::{Deserialize, Serialize};

/// Kurulum aşaması — UI'da ilerleme adımı olarak gösterilir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InstallStage {
    /// Hazırlık: detay, plan ve dizinler.
    Preparing,
    /// Kütüphane (library) jar'ları.
    Libraries,
    /// Client jar.
    Client,
    /// Asset indeksi + asset nesneleri.
    Assets,
    /// Natives çıkarma.
    Natives,
    /// Bitti.
    Finished,
}

impl InstallStage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Preparing => "preparing",
            Self::Libraries => "libraries",
            Self::Client => "client",
            Self::Assets => "assets",
            Self::Natives => "natives",
            Self::Finished => "finished",
        }
    }
}

/// `install://progress` event'i ile UI'a taşınan kurulum ilerlemesi.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallProgress {
    pub task_id: String,
    pub version_id: String,
    pub stage: InstallStage,
    /// O an işlenen dosyanın adı.
    pub file_name: String,
    pub completed_files: u64,
    pub total_files: u64,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub finished: bool,
    /// Aşama açıklaması (Türkçe — yedek).
    pub message: String,
    /// Arayüz çeviri anahtarı (`install.stage.<aşama>`); `message` yerine bu
    /// kullanılır (bkz. `src/i18n/progress.ts`).
    pub message_key: String,
}

/// Kurulum tamamlandığında frontend'e dönen özet.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallResult {
    pub task_id: String,
    pub version_id: String,
    /// Kurulumun yapıldığı profil (varsa).
    pub instance_id: Option<String>,
    /// Ağdan indirilen dosya sayısı (önbellekten gelenler hariç).
    pub downloaded_files: u64,
    /// Önbellekte hazır bulunan dosya sayısı.
    pub cached_files: u64,
    pub downloaded_bytes: u64,
    pub client_jar: String,
    pub libraries_dir: String,
    pub assets_dir: String,
    pub natives_dir: String,
    /// Natives jar'larından çıkarılan dosya sayısı.
    pub extracted_natives: u64,
}
