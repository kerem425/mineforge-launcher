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
