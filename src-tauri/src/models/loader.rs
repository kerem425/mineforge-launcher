//! Mod yükleyicisi (Fabric / Quilt / Forge / NeoForge) kurulum modelleri.
//!
//! Akışın tamamı `commands::loader` içindedir: yükleyici profili (Fabric/Quilt
//! için meta API JSON'u, Forge/NeoForge için resmî installer jar) indirilir,
//! kütüphaneler SHA1 doğrulamalı kuyrukla indirilir ve `versions/<id>/<id>.json`
//! altına yazılır. İlerleme `loader://progress` event'i ile UI'a taşınır.

use serde::{Deserialize, Serialize};

/// Yükleyici kurulumu ilerleme event'i.
pub const LOADER_PROGRESS_EVENT: &str = "loader://progress";

/// Kurulum aşaması — UI'da Türkçe mesajla gösterilir.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoaderStage {
    /// Hazırlık: doğrulama, temel sürüm denetimi.
    Preparing,
    /// Yükleyici profili (JSON) alınıyor.
    Profile,
    /// Yükleyici kütüphaneleri indiriliyor.
    Libraries,
    /// Resmî installer jar çalıştırılıyor (Forge / NeoForge).
    Installing,
    /// Bitti.
    Finished,
}

impl LoaderStage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Preparing => "preparing",
            Self::Profile => "profile",
            Self::Libraries => "libraries",
            Self::Installing => "installing",
            Self::Finished => "finished",
        }
    }
}

/// `loader://progress` event yükü.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderInstallProgress {
    pub task_id: String,
    /// Minecraft sürümü (örn. `1.21.4`).
    pub version_id: String,
    /// `fabric` | `quilt` | `forge` | `neoforge`
    pub loader: String,
    pub loader_version: String,
    pub stage: LoaderStage,
    /// O an işlenen dosya / satır.
    pub file_name: String,
    pub completed_files: u64,
    pub total_files: u64,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub finished: bool,
    /// Aşama açıklaması (Türkçe — yedek).
    pub message: String,
    /// Arayüz çeviri anahtarı (`loader.stage.<aşama>`).
    pub message_key: String,
}

/// Yükleyici kurulumu tamamlandığında frontend'e dönen özet.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderInstallResult {
    pub task_id: String,
    /// Minecraft sürümü.
    pub version_id: String,
    pub loader: String,
    pub loader_version: String,
    /// `versions/<id>/<id>.json` profil kimliği
    /// (örn. `fabric-loader-0.16.9-1.21.4`).
    pub loader_version_id: String,
    /// Profil JSON dosyasının tam yolu.
    pub profile_path: String,
    pub downloaded_files: u64,
    pub cached_files: u64,
    pub downloaded_bytes: u64,
    /// Kurulum notları / uyarılar (Türkçe).
    pub notes: Vec<String>,
}

/// `installer_list_loader_versions` yanıtındaki tek sürüm.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LoaderVersionSummary {
    /// Yükleyici sürümü (örn. `0.16.9`, `54.1.22`, `21.4.123`).
    pub version: String,
    pub mc_version: String,
    pub loader: String,
    /// Fabric / Quilt meta API'sindeki `stable` alanı.
    pub stable: Option<bool>,
    /// Forge `promotions_slim` içindeki önerilen sürüm mü?
    pub recommended: Option<bool>,
}
