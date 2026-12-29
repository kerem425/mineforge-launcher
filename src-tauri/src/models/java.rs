//! Java çalışma zamanı modeli.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaInstallation {
    /// `java` yürütülebilir dosyasının tam yolu (javaw.exe tercih edilir).
    pub path: String,
    /// Sürümün ana numarası: 8, 17, 21, 25...
    pub version_major: u32,
    /// Tam sürüm metni: "21.0.5", "1.8.0_402" gibi.
    pub version_string: String,
    /// Üretici: "Eclipse Adoptium", "Microsoft", "Oracle"...
    pub vendor: String,
    pub is64_bit: bool,
    /// `app_data_dir/runtimes/` altında MineForge tarafından kuruldu mu?
    #[serde(default)]
    pub is_managed: bool,
}

/* --------------------- Otomatik JRE kurulumu (Adoptium) ------------------- */

/// JRE indirme/kurulum aşaması.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum JavaInstallStage {
    /// Adoptium API'sinden uygun arşiv aranıyor.
    Resolving,
    /// Arşiv indiriliyor.
    Downloading,
    /// SHA-256 bütünlük kontrolü.
    Verifying,
    /// Arşiv hedef klasöre çıkarılıyor.
    Extracting,
    /// Bitti.
    Finished,
}

impl JavaInstallStage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Resolving => "resolving",
            Self::Downloading => "downloading",
            Self::Verifying => "verifying",
            Self::Extracting => "extracting",
            Self::Finished => "finished",
        }
    }
}

/// `java://progress` event'i ile UI'a taşınan JRE kurulum ilerlemesi.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaInstallProgress {
    pub task_id: String,
    pub major_version: u32,
    pub stage: JavaInstallStage,
    /// İndirilen arşivin adı.
    pub file_name: String,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub finished: bool,
    /// Türkçe aşama açıklaması (yedek).
    pub message: String,
    /// Arayüz çeviri anahtarı (`java.stage.<aşama>`).
    pub message_key: String,
}

/// JRE kurulumu tamamlandığında dönen özet.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaInstallResult {
    pub major_version: u32,
    /// Çalıştırılabilir dosya yolu (`javaw.exe` / `java`).
    pub path: String,
    /// Kurulum dizini: `<app_data_dir>/runtimes/java-<major>`.
    pub home: String,
    pub version_string: String,
    pub vendor: String,
    /// `false` ise zaten kuruluydu, ağa hiç çıkılmadı.
    pub downloaded: bool,
}

impl JavaInstallation {
    /// Belirli bir Minecraft sürümü için ideal Java ana sürümünü döndürür.
    ///
    /// Mojang sürüm gereksinimleri: 1.17+ → 17, 1.20.5+ → 21,
    /// 1.21.9+ → 25; 1.16 ve öncesi → 8.
    pub fn required_major(mc_version: &str) -> u32 {
        let parts: Vec<u32> = mc_version
            .split('.')
            .filter_map(|part| part.parse::<u32>().ok())
            .collect();

        match parts.as_slice() {
            [1, minor, ..] if *minor >= 21 => 21,
            [1, minor, ..] if *minor >= 17 => 17,
            _ => 8,
        }
    }
}
