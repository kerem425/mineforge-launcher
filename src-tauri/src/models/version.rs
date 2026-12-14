//! Mojang sürüm manifesti (`version_manifest_v2.json`) modelleri.
//!
//! Manifest, <https://piston-meta.mojang.com/mc/game/version_manifest_v2.json>
//! adresinden çekilir ve `app_cache_dir` altında önbelleklenir. Her sürüm
//! özeti kendi `version.json` adresini (`url`) taşır; Faz 1 / adım 2'de bu
//! adresler indirilip çözümlenecek.

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Mojang sürüm türleri.
///
/// Bilinmeyen yeni türler `Other` ile korunur: Mojang ileride yeni bir tür
/// eklerse manifest ayrıştırması bozulmaz, değer olduğu gibi iletilir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VersionType {
    Release,
    Snapshot,
    OldBeta,
    OldAlpha,
    Other(String),
}

impl VersionType {
    /// Mojang'ın kullandığı metin karşılığı (`release`, `old_beta`, ...).
    pub fn as_str(&self) -> &str {
        match self {
            Self::Release => "release",
            Self::Snapshot => "snapshot",
            Self::OldBeta => "old_beta",
            Self::OldAlpha => "old_alpha",
            Self::Other(value) => value,
        }
    }

    /// Kararlı (release) sürüm mü?
    pub fn is_release(&self) -> bool {
        matches!(self, Self::Release)
    }
}

impl Serialize for VersionType {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.serialize_str(self.as_str())
    }
}

impl<'de> Deserialize<'de> for VersionType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let raw = String::deserialize(deserializer)?;

        Ok(match raw.as_str() {
            "release" => Self::Release,
            "snapshot" => Self::Snapshot,
            "old_beta" => Self::OldBeta,
            "old_alpha" => Self::OldAlpha,
            _ => Self::Other(raw),
        })
    }
}

/// Manifestin `latest` alanı: son kararlı ve son snapshot sürüm kimlikleri.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LatestVersions {
    pub release: String,
    pub snapshot: String,
}

/// Manifestteki tek bir sürüm özeti.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionSummary {
    /// Sürüm kimliği: `1.21.4`, `24w45a` gibi.
    pub id: String,
    /// Mojang JSON'unda alan adı `type`; frontend'e `versionType` olarak gider.
    #[serde(rename(deserialize = "type", serialize = "versionType"))]
    pub version_type: VersionType,
    /// Sürümün `version.json` adresi (sonraki adımda indirilecek).
    pub url: String,
    /// Son değişiklik zamanı (ISO 8601).
    pub time: String,
    /// Yayınlanma zamanı (ISO 8601) → TS: `releaseTime`.
    pub release_time: String,
    /// `version.json` dosyasının SHA1 özeti (çok eski sürümlerde yok).
    #[serde(default)]
    pub sha1: Option<String>,
    /// Mojang uyumluluk seviyesi (opsiyonel) → TS: `complianceLevel`.
    #[serde(default)]
    pub compliance_level: Option<u32>,
}

/// Manifest verisinin kaynağı: ağdan mı, önbellekten mi geldi?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ManifestSource {
    Network,
    Cache,
}

/// Frontend'e dönen manifest yanıtı (önbellek meta verisiyle birlikte).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionManifestResponse {
    pub latest: LatestVersions,
    pub versions: Vec<VersionSummary>,
    /// Verinin kaynağı: `network` veya `cache`.
    pub source: ManifestSource,
    /// Önbellekten geldiyse dosyanın yaşı (saniye); ağdan geldiyse `null`.
    pub cache_age_seconds: Option<u64>,
}

/// Mojang'ın ham manifest yanıtı (ağ ve önbellek ayrıştırması için).
///
/// Frontend'e doğrudan dönmez; yalnızca `VersionManifestResponse` üretmek için
/// kullanılır. Önbellek dosyası da bu yapıyla ayrıştırılır.
#[derive(Debug, Clone, Deserialize)]
pub(crate) struct RawManifest {
    pub latest: LatestVersions,
    pub versions: Vec<VersionSummary>,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Mojang'ın gerçek `version_manifest_v2.json` biçiminden alınmış örnek kayıt.
    const SAMPLE: &str = r#"{
        "latest": { "release": "1.21.4", "snapshot": "24w45a" },
        "versions": [
            {
                "id": "1.21.4",
                "type": "release",
                "url": "https://piston-meta.mojang.com/v1/packages/abc123/1.21.4.json",
                "time": "2024-12-03T10:12:26+00:00",
                "releaseTime": "2024-12-03T10:12:26+00:00",
                "sha1": "d1f2c0e2f7c3c1d9c9a2f2b1e7d4c3b2a1f0e9d8",
                "complianceLevel": 1
            },
            {
                "id": "24w45a",
                "type": "snapshot",
                "url": "https://piston-meta.mojang.com/v1/packages/def456/24w45a.json",
                "time": "2024-11-06T12:00:00+00:00",
                "releaseTime": "2024-11-06T12:00:00+00:00"
            }
        ]
    }"#;

    #[test]
    fn manifest_mojang_bicimiyle_ayristiriliyor() {
        let manifest: RawManifest = serde_json::from_str(SAMPLE).expect("manifest ayrıştırılamadı");

        assert_eq!(manifest.latest.release, "1.21.4");
        assert_eq!(manifest.latest.snapshot, "24w45a");
        assert_eq!(manifest.versions.len(), 2);

        let release = &manifest.versions[0];
        assert_eq!(release.id, "1.21.4");
        assert!(release.version_type.is_release());
        assert_eq!(release.version_type.as_str(), "release");
        assert_eq!(release.compliance_level, Some(1));

        // Eksik opsiyonel alanlar `None` olmalı (eski sürümlerde sha1 yok).
        let snapshot = &manifest.versions[1];
        assert_eq!(snapshot.version_type.as_str(), "snapshot");
        assert!(snapshot.sha1.is_none());
        assert!(snapshot.compliance_level.is_none());
    }

    #[test]
    fn bilinmeyen_surum_turu_korunuyor() {
        let raw = r#"{ "latest": { "release": "1.0", "snapshot": "1.0" },
            "versions": [ { "id": "x", "type": "gelecek_tur",
                "url": "https://example.com/x.json",
                "time": "2026-01-01T00:00:00+00:00",
                "releaseTime": "2026-01-01T00:00:00+00:00" } ] }"#;

        let manifest: RawManifest = serde_json::from_str(raw).expect("manifest ayrıştırılamadı");

        assert_eq!(
            manifest.versions[0].version_type,
            VersionType::Other("gelecek_tur".to_string())
        );
    }

    #[test]
    fn frontend_alanlari_camelcase_olarak_serilesiyor() {
        let manifest: RawManifest = serde_json::from_str(SAMPLE).expect("manifest ayrıştırılamadı");
        let json = serde_json::to_value(&manifest.versions[0]).expect("serileştirilemedi");

        // TS tipleriyle birebir eşleşme kontrolü.
        assert!(json.get("versionType").is_some());
        assert!(json.get("releaseTime").is_some());
        assert!(json.get("complianceLevel").is_some());
        assert!(json.get("type").is_none());
    }
}
