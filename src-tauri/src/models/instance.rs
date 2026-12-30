//! Sürüm (instance) profil modeli.

use serde::{Deserialize, Serialize};

/// Profil içinde hazırlanan izole alt klasörler.
///
/// `crash-reports` oyun tarafından oluşturulur; burada yalnızca
/// `instances_open_folder` ile açılabilmesi için listeye dahildir.
pub const INSTANCE_SUB_DIRS: [&str; 6] = [
    "mods",
    "resourcepacks",
    "shaderpacks",
    "config",
    "saves",
    "crash-reports",
];

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LoaderKind {
    Vanilla,
    Fabric,
    Forge,
    Neoforge,
    Quilt,
}

impl Default for LoaderKind {
    fn default() -> Self {
        Self::Vanilla
    }
}

impl LoaderKind {
    /// Küçük harfli yükleyici adı (`fabric`, `forge`, `neoforge`, `quilt`, `vanilla`).
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Vanilla => "vanilla",
            Self::Fabric => "fabric",
            Self::Forge => "forge",
            Self::Neoforge => "neoforge",
            Self::Quilt => "quilt",
        }
    }

    /// Modrinth `loaders` filtresi. Vanilla için filtre yok (`None`).
    pub fn modrinth_loader(&self) -> Option<&'static str> {
        match self {
            Self::Vanilla => None,
            other => Some(other.as_str()),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub loader_version: Option<String>,
    /// Yükleyici profili kimliği: `versions/<id>/<id>.json`
    /// (örn. `fabric-loader-0.16.9-1.21.4`). `None` ise kurulumda türetilir.
    #[serde(default)]
    pub loader_version_id: Option<String>,
    pub java_path: Option<String>,
    pub memory_mb: u32,
    /// Başlangıç belleği (`-Xms`). `None` ise `memory_mb / 2` kullanılır.
    #[serde(default)]
    pub min_memory_mb: Option<u32>,
    pub game_dir: String,
    pub created_at: String,
    pub last_played_at: Option<String>,
}

impl Instance {
    pub fn new(name: impl Into<String>, mc_version: impl Into<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            name: name.into(),
            mc_version: mc_version.into(),
            loader: LoaderKind::Vanilla,
            loader_version: None,
            loader_version_id: None,
            java_path: None,
            memory_mb: 4096,
            min_memory_mb: None,
            game_dir: String::new(),
            created_at: chrono::Utc::now().to_rfc3339(),
            last_played_at: None,
        }
    }
}

/// `instances.json` dosyasının kök yapısı (ileride göç için sürüm alanı).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceStore {
    #[serde(default = "default_schema_version")]
    pub schema_version: u32,
    #[serde(default)]
    pub instances: Vec<Instance>,
}

fn default_schema_version() -> u32 {
    1
}

impl Default for InstanceStore {
    fn default() -> Self {
        Self {
            schema_version: default_schema_version(),
            instances: Vec::new(),
        }
    }
}

/// `crash-reports/*.txt` dosyasından okunan özet (`instances_read_crash_report`).
///
/// Oyun çöktüğünde Minecraft bu klasöre ayrıntılı bir metin raporu yazar;
/// UI çökme kartında ilk satırları gösterip "raporu aç" bağlantısı sunar.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct CrashReport {
    /// Dosya adı (ör. `crash-2026-12-30_21.14.03-client.txt`).
    pub file_name: String,
    /// Dosyanın tam yolu.
    pub path: String,
    /// Son değiştirilme zamanı (RFC 3339).
    pub modified_at: Option<String>,
    /// Dosya boyutu (bayt).
    pub size: u64,
    /// Dosyanın ilk satırları (en fazla `CRASH_PREVIEW_LINES`).
    pub preview: Vec<String>,
    /// Toplam satır sayısı.
    pub line_count: usize,
}
