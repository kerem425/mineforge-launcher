//! Mojang `version.json` (sürüm detayı) modeli.
//!
//! Faz 1 / adım 2: manifestteki `url` adresinden indirilen dosya bu yapıyla
//! ayrıştırılır. Kural değerlendirme (`evaluate_rules`) ve başlatma planı
//! üretimi `crate::launch_plan` modülündedir.
//!
//! Not: Mojang JSON'unda bazı alanlar `type` gibi Rust anahtar kelimeleriyle
//! çakışır; bu alanlar `rename(deserialize = ...)` ile okunur ve frontend'e
//! her zaman camelCase adla (`versionType`) gönderilir.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::version::VersionType;

/* ------------------------------- Kurallar -------------------------------- */

/// Kuralın sonucu: izin ver (`allow`) veya yasakla (`disallow`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RuleAction {
    #[default]
    Allow,
    Disallow,
}

/// Kuralın işletim sistemi koşulu.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OsRule {
    /// `windows` | `linux` | `osx`
    #[serde(default)]
    pub name: Option<String>,
    /// `x86` | `x86_64` | `arm64`
    #[serde(default)]
    pub arch: Option<String>,
    /// Sürüm regex'i (Mojang'ın kullandığı biçim). Ayrıntı: `launch_plan`.
    #[serde(default)]
    pub version: Option<String>,
}

/// Tek bir kural: `action` + eşleşme koşulları.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    #[serde(default)]
    pub action: RuleAction,
    #[serde(default)]
    pub os: Option<OsRule>,
    /// `{ "is_demo_user": true }` gibi özellik koşulları.
    #[serde(default)]
    pub features: Option<HashMap<String, bool>>,
}

/* ------------------------------- İndirmeler ------------------------------ */

/// Tek bir dosya indirme bilgisi (kütüphane, client jar, asset index...).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadInfo {
    /// Kütüphane dizinine göre göreli yol (yalnızca `artifact`'ta bulunur).
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub sha1: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub url: String,
}

/// Kütüphanenin indirme girdileri: ana jar + platforma özel `natives`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<DownloadInfo>,
    #[serde(default)]
    pub classifiers: Option<HashMap<String, DownloadInfo>>,
}

/// Jar içinden çıkarılacakları sınırlayan kurallar (natives).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractRules {
    #[serde(default)]
    pub exclude: Vec<String>,
}

/// Sürümün bağımlı olduğu tek bir kütüphane.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Library {
    /// Maven koordinatı: `org.lwjgl:lwjgl:3.3.3`.
    pub name: String,
    #[serde(default)]
    pub downloads: LibraryDownloads,
    /// Platform → classifier eşlemesi: `{ "windows": "natives-windows" }`.
    #[serde(default)]
    pub natives: Option<HashMap<String, String>>,
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub extract: Option<ExtractRules>,
    /// **Fabric / Quilt profilleri:** maven deposu tabanı
    /// (örn. `https://maven.fabricmc.net/`). Mojang `downloads.artifact`
    /// vermez; jar bu taban + maven yolu ile indirilir.
    #[serde(default)]
    pub url: Option<String>,
    /// Bazı yükleyici profillerinde doğrudan verilen SHA1 (Mojang'da boştur).
    #[serde(default)]
    pub sha1: Option<String>,
    /// Bazı yükleyici profillerinde doğrudan verilen dosya boyutu.
    #[serde(default)]
    pub size: Option<u64>,
}

/* ------------------------------- Argümanlar ------------------------------ */

/// Argüman değeri: tek metin veya metin dizisi (`value` alanı).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArgumentValue {
    Single(String),
    Multiple(Vec<String>),
}

impl ArgumentValue {
    /// Değeri her zaman bir dizi olarak döndürür.
    pub fn as_slice(&self) -> Vec<&str> {
        match self {
            Self::Single(single) => vec![single.as_str()],
            Self::Multiple(items) => items.iter().map(String::as_str).collect(),
        }
    }
}

/// Kurallı argüman: yalnızca kurallar eşleşirse uygulanır.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConditionalArgument {
    #[serde(default)]
    pub rules: Vec<Rule>,
    pub value: ArgumentValue,
}

/// Tek bir argüman girdisi: düz metin ya da kurallı nesne.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ArgumentEntry {
    Plain(String),
    Conditional(ConditionalArgument),
}

/// JVM ve oyun argüman listeleri (1.13+ sürümlerde bulunur).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Arguments {
    #[serde(default)]
    pub game: Vec<ArgumentEntry>,
    #[serde(default)]
    pub jvm: Vec<ArgumentEntry>,
}

/* ---------------------------- Varlık ve Java ----------------------------- */

/// Sürümün kullandığı asset (ses/dil/doku) endeksi.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AssetIndexRef {
    pub id: String,
    #[serde(default)]
    pub sha1: String,
    #[serde(default)]
    pub size: u64,
    /// Tüm asset dosyalarının toplam boyutu (indirme tahmini için).
    #[serde(default)]
    pub total_size: u64,
    #[serde(default)]
    pub url: String,
}

/// Sürümün gerektirdiği Java çalışma zamanı.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JavaVersionRef {
    /// `java-runtime-gamma` gibi Mojang bileşen adı.
    #[serde(default)]
    pub component: String,
    /// Ana sürüm: 8, 17, 21, 25...
    #[serde(default)]
    pub major_version: u32,
}

/// Sürümün doğrudan indirilebilir dosyaları.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionDownloads {
    #[serde(default)]
    pub client: Option<DownloadInfo>,
    #[serde(default)]
    pub server: Option<DownloadInfo>,
    #[serde(default)]
    pub client_mappings: Option<DownloadInfo>,
    #[serde(default)]
    pub server_mappings: Option<DownloadInfo>,
}

/* ------------------------------ Sürüm detayı ----------------------------- */

/// `version.json` dosyasının ayrıştırılmış hali.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VersionDetail {
    /// Sürüm kimliği: `1.21.4`.
    pub id: String,
    /// Mojang JSON'unda `type`; frontend'e `versionType` olarak gider.
    #[serde(default, rename(deserialize = "type", serialize = "versionType"))]
    pub version_type: Option<VersionType>,
    /// Ana sınıf: `net.minecraft.client.main.Main`.
    #[serde(default)]
    pub main_class: String,
    /// Asset dizini adı (`assets` alanı, genelde asset index id'siyle aynı).
    #[serde(default)]
    pub assets: Option<String>,
    #[serde(default)]
    pub asset_index: Option<AssetIndexRef>,
    #[serde(default)]
    pub java_version: Option<JavaVersionRef>,
    #[serde(default)]
    pub downloads: VersionDownloads,
    #[serde(default)]
    pub libraries: Vec<Library>,
    /// 1.13+ sürümlerde JVM/oyun argümanları.
    #[serde(default)]
    pub arguments: Option<Arguments>,
    /// 1.12 ve öncesi sürümlerde tek satırlık argüman şablonu.
    #[serde(default)]
    pub minecraft_arguments: Option<String>,
    /// Forge/Fabric gibi yükleyicilerde temel sürüm kimliği.
    #[serde(default)]
    pub inherits_from: Option<String>,
}

impl VersionDetail {
    /// Sürümün istediği Java ana sürümü (yoksa `None`).
    pub fn required_java_major(&self) -> Option<u32> {
        self.java_version
            .as_ref()
            .map(|java| java.major_version)
            .filter(|major| *major > 0)
    }

    /// Legacy (`minecraftArguments`) biçimini mi kullanıyor?
    pub fn is_legacy_arguments(&self) -> bool {
        self.arguments.is_none() && self.minecraft_arguments.is_some()
    }
}
