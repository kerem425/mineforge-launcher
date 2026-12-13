//! Oyun başlatma (JVM süreç) modelleri.

use serde::{Deserialize, Serialize};

/// Frontend'den gelen başlatma isteği.
///
/// Faz 2'de bu istek doğrudan `version.json` içeriğinden türetilecek;
/// şimdilik komut satırı kurulumunu doğrulamak için kullanılır.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchRequest {
    pub instance_dir: String,
    pub java_path: String,
    pub main_class: String,
    pub classpath: Vec<String>,
    pub game_dir: String,
    pub assets_dir: Option<String>,
    pub asset_index: Option<String>,
    pub version_id: String,
    pub username: String,
    pub uuid: String,
    pub access_token: String,
    pub user_type: String,
    pub memory_mb: u32,
    pub extra_jvm_args: Option<Vec<String>>,
    pub extra_game_args: Option<Vec<String>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub pid: u32,
    /// Hata ayıklama ve log amaçlı, maskelenmiş komut satırı.
    pub command: String,
    pub started_at: String,
}
