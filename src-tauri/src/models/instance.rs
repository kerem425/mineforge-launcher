//! Sürüm (instance) profil modeli.

use serde::{Deserialize, Serialize};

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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub mc_version: String,
    pub loader: LoaderKind,
    pub loader_version: Option<String>,
    pub java_path: Option<String>,
    pub memory_mb: u32,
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
            java_path: None,
            memory_mb: 4096,
            game_dir: String::new(),
            created_at: chrono::Utc::now().to_rfc3339(),
            last_played_at: None,
        }
    }
}
