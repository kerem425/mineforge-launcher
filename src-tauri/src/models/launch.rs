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
    /// Başlangıç belleği (`-Xms`). `None` ise `memory_mb / 2` kullanılır.
    #[serde(default)]
    pub min_memory_mb: Option<u32>,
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

/* ------------------------------ Canlı çıktı ------------------------------- */

/// Çıktının hangi akıştan geldiği.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LaunchStream {
    Stdout,
    Stderr,
}

impl LaunchStream {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Stdout => "stdout",
            Self::Stderr => "stderr",
        }
    }
}

/// `launch://output` event'i ile UI'a taşınan tek satır çıktı.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchOutputLine {
    pub instance_id: String,
    pub stream: LaunchStream,
    pub line: String,
    /// ISO 8601 zaman damgası.
    pub timestamp: String,
}

/* ------------------------------ Çökme analizi ----------------------------- */

/// Çökme teşhisinin önem derecesi.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CrashSeverity {
    /// Normal kapanış.
    Info,
    /// Şüpheli / dikkat gerektiren durum.
    Warning,
    /// Hata: oyun çöktü.
    Error,
}

impl CrashSeverity {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Info => "info",
            Self::Warning => "warning",
            Self::Error => "error",
        }
    }
}

/// Türkçe çökme teşhisi.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CrashAnalysis {
    /// Oyun beklenmedik şekilde mi kapandı?
    pub is_crash: bool,
    pub severity: CrashSeverity,
    /// Teşhis kodu — arayüz metni bu koda göre çevrilir (i18n).
    ///
    /// `oom` | `sigkill` | `java_version` | `class_not_found` | `mod_conflict` |
    /// `opengl` | `access_violation` | `stack_overflow` | `normal` | `unknown`
    pub code: String,
    /// Türkçe başlık (yedek / günlük için; arayüz `code` ile kendi metnini üretir).
    pub title: String,
    pub detail: String,
    /// Kullanıcıya Türkçe öneriler (yedek).
    pub suggestions: Vec<String>,
}

impl CrashAnalysis {
    /// Sorunsuz kapanış teşhisi.
    pub fn ok() -> Self {
        Self {
            is_crash: false,
            severity: CrashSeverity::Info,
            code: "normal".to_string(),
            title: "Oyun normal şekilde kapandı".to_string(),
            detail: "Süreç hata kodu olmadan sonlandı.".to_string(),
            suggestions: Vec::new(),
        }
    }
}

/// `launch://exit` event'i: süreç sonlandığında yayınlanır.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchExit {
    pub instance_id: String,
    /// Süreç çıkış kodu (Windows'ta negatif olabilir: -1073741819).
    pub exit_code: Option<i32>,
    /// Unix sinyal numarası (Windows'ta `null`).
    pub signal: Option<i32>,
    /// `exited` | `signalled`
    pub status: String,
    pub duration_ms: u64,
    pub crash_analysis: CrashAnalysis,
}

/// `launch://output` event adı.
pub const LAUNCH_OUTPUT_EVENT: &str = "launch://output";
/// `launch://exit` event adı.
pub const LAUNCH_EXIT_EVENT: &str = "launch://exit";
