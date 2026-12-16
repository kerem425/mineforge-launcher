//! Kurulu mod modeli (`mods/` klasörü) ve dosya adı yardımcıları.

use serde::{Deserialize, Serialize};

/// `mods/` klasöründeki tek bir mod dosyası (`.jar` veya `.jar.disabled`).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    /// Diskteki gerçek dosya adı: `sodium-0.9.4.jar` ya da `sodium-0.9.4.jar.disabled`.
    pub file_name: String,
    /// `.disabled` uzantısı atılmış temel ad.
    pub base_name: String,
    /// Kullanıcıya gösterilen okunaklı mod adı (dosya adından türetilir).
    pub mod_name: String,
    pub size: u64,
    /// `true` ise mod etkin (`.jar`), `false` ise devre dışı (`.jar.disabled`).
    pub enabled: bool,
    /// Son değiştirilme zamanı (RFC3339) — bilinmiyorsa `null`.
    pub modified_at: Option<String>,
}

/// `.jar` / `.jar.disabled` uzantılarını ele alan yardımcılar.
pub const DISABLED_SUFFIX: &str = ".disabled";

/// Diskteki dosya adı etkin bir mod mu? (`.jar` ile bitiyor ve `.disabled` değil)
pub fn is_enabled_jar(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    lower.ends_with(".jar")
}

/// Diskteki dosya adı devre dışı bir mod mu? (`.jar.disabled`)
pub fn is_disabled_jar(file_name: &str) -> bool {
    let lower = file_name.to_ascii_lowercase();
    lower.ends_with(".jar.disabled")
}

/// Bir mod dosyası mı? (`.jar` ya da `.jar.disabled`)
pub fn is_mod_file(file_name: &str) -> bool {
    is_enabled_jar(file_name) || is_disabled_jar(file_name)
}

/// `.disabled` uzantısını atıp temel dosya adını döndürür.
pub fn base_mod_name(file_name: &str) -> &str {
    if let Some(stripped) = file_name.strip_suffix(DISABLED_SUFFIX) {
        stripped
    } else if let Some(stripped) = file_name.strip_suffix(".DISABLED") {
        stripped
    } else {
        file_name
    }
}

/// Dosya adından okunaklı mod adı üretir: `sodium-fabric-0.9.4.jar` → `sodium fabric`.
///
/// İlk sürüm-benzeri parçada (rakamla başlayan) durur; böylece sürüm/MC bilgisi
/// gösterim adına karışmaz.
pub fn display_mod_name(base_name: &str) -> String {
    let stem = base_mod_name(base_name);
    let stem = stem
        .strip_suffix(".jar")
        .or_else(|| stem.strip_suffix(".JAR"))
        .unwrap_or(stem)
        .trim();

    let mut parts: Vec<&str> = Vec::new();

    for part in stem.split(['-', '_']) {
        if part.is_empty() {
            continue;
        }

        let starts_with_digit = part
            .chars()
            .next()
            .map(|c| c.is_ascii_digit())
            .unwrap_or(false);

        if starts_with_digit && !parts.is_empty() {
            break;
        }

        parts.push(part);
    }

    if parts.is_empty() {
        return stem.to_string();
    }

    parts.join(" ")
}
