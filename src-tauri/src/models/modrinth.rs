//! Modrinth API modelleri.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthProject {
    #[serde(rename = "projectId", alias = "project_id")]
    pub project_id: String,
    #[serde(default)]
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub follows: u64,
    #[serde(default, rename = "iconUrl", alias = "icon_url")]
    pub icon_url: Option<String>,
    #[serde(default)]
    pub author: Option<String>,
    #[serde(default, rename = "projectType", alias = "project_type")]
    pub project_type: String,
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub versions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthSearchResponse {
    pub hits: Vec<ModrinthProject>,
    pub offset: u32,
    pub limit: u32,
    pub total_hits: u32,
}

/// Modrinth `/v2/search` ham yanıtı.
#[derive(Debug, Deserialize)]
pub(crate) struct RawSearchResponse {
    pub hits: Vec<ModrinthProject>,
    pub offset: u32,
    pub limit: u32,
    pub total_hits: u32,
}

/* ------------------------------ Proje detayı ----------------------------- */

/// Proje lisansı (`license` nesnesi).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthLicense {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
}

/// `GET /v2/project/{id}` yanıtı (detay sayfası için).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthProjectDetail {
    pub id: String,
    #[serde(default)]
    pub slug: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub body: String,
    #[serde(default, alias = "project_type")]
    pub project_type: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default)]
    pub followers: u64,
    #[serde(default)]
    pub categories: Vec<String>,
    /// Desteklenen mod yükleyicileri: `fabric`, `forge`, `quilt`, `neoforge`.
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default, alias = "game_versions")]
    pub game_versions: Vec<String>,
    #[serde(default, alias = "icon_url")]
    pub icon_url: Option<String>,
    #[serde(default, alias = "source_url")]
    pub source_url: Option<String>,
    #[serde(default, alias = "issues_url")]
    pub issues_url: Option<String>,
    #[serde(default)]
    pub published: String,
    #[serde(default)]
    pub updated: String,
    #[serde(default)]
    pub license: Option<ModrinthLicense>,
}

/* ------------------------------- Sürümler -------------------------------- */

/// Dosya hash'leri (`hashes` nesnesi).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthHashes {
    #[serde(default)]
    pub sha1: String,
    #[serde(default)]
    pub sha512: String,
}

/// Sürüme ait tek bir indirilebilir dosya.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthFile {
    #[serde(default)]
    pub filename: String,
    /// Modrinth'in "ana" olarak işaretlediği dosya (genelde tek dosya).
    #[serde(default)]
    pub primary: bool,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub hashes: ModrinthHashes,
}

/// Sürümün bağımlılık kaydı.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthDependency {
    #[serde(default, alias = "version_id")]
    pub version_id: Option<String>,
    #[serde(default, alias = "project_id")]
    pub project_id: Option<String>,
    #[serde(default, alias = "file_name")]
    pub file_name: Option<String>,
    /// `required` | `optional` | `incompatible`
    #[serde(default, alias = "dependency_type")]
    pub dependency_type: String,
}

/// `GET /v2/project/{id}/version` dizisinin tek elemanı.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModrinthVersion {
    pub id: String,
    #[serde(default, alias = "project_id")]
    pub project_id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default, alias = "version_number")]
    pub version_number: String,
    /// `release` | `beta` | `alpha`
    #[serde(default, alias = "version_type")]
    pub version_type: String,
    #[serde(default, alias = "date_published")]
    pub date_published: String,
    #[serde(default)]
    pub downloads: u64,
    #[serde(default, alias = "game_versions")]
    pub game_versions: Vec<String>,
    #[serde(default)]
    pub loaders: Vec<String>,
    #[serde(default)]
    pub files: Vec<ModrinthFile>,
    #[serde(default)]
    pub dependencies: Vec<ModrinthDependency>,
}

/* --------------------------- Kurulum ve ilerleme -------------------------- */

/// `mods://progress` event adı.
pub const MODS_PROGRESS_EVENT: &str = "mods://progress";

/// Mod kurulumu ilerlemesi (`mods://progress` yükü).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInstallProgress {
    pub task_id: String,
    pub instance_id: String,
    pub project_id: String,
    /// O an işlenen dosyanın adı.
    pub file_name: String,
    pub completed_files: u64,
    pub total_files: u64,
    pub downloaded_bytes: u64,
    pub total_bytes: u64,
    pub percent: f64,
    pub finished: bool,
    /// Türkçe durum mesajı.
    pub message: String,
}

/// Kurulumu yapılan tek bir mod dosyası.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledModFile {
    pub project_id: String,
    pub version_id: String,
    /// Modrinth sürüm adı (örn. "Sodium 0.9.4 for Fabric 1.21.4").
    pub name: String,
    pub file_name: String,
    pub path: String,
    pub sha1: String,
    pub size: u64,
    /// `true` ise bu dosya bir bağımlılık olarak eklendi.
    pub is_dependency: bool,
    /// `true` ise dosya zaten diskteydi (SHA1 tutuyordu), indirilmedi.
    pub cached: bool,
}

/// `modrinth_install_mod` yanıtı.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInstallResult {
    pub task_id: String,
    pub instance_id: String,
    pub project_id: String,
    pub installed: Vec<InstalledModFile>,
    /// Uyumlu sürüm bulunamayan / alınamayan bağımlılıklar vb.
    pub warnings: Vec<String>,
    pub downloaded_files: u64,
    pub cached_files: u64,
    pub total_bytes: u64,
}


