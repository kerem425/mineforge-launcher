//! MineForge Launcher — Tauri giriş noktası.
//!
//! Mimari kural (bkz. `.clinerules`): tüm dosya sistemi, indirme, SHA1 doğrulama,
//! Java tespiti ve süreç başlatma işlemleri burada (Rust, `tokio` ile async)
//! yapılır. Arayüz yalnızca `invoke` çağırır ve `app.emit` event'lerini dinler.

pub mod commands;
pub mod error;
pub mod launch_plan;
pub mod models;

use commands::{auth, downloader, java, launcher, modrinth, versions};

/// Uygulama durumu: paylaşılan HTTP istemcisi ve aktif indirme sayacı.
pub struct AppState {
    pub http: reqwest::Client,
}

impl AppState {
    fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("MineForge/", env!("CARGO_PKG_VERSION")))
            .pool_max_idle_per_host(16)
            .build()
            .expect("HTTP istemcisi oluşturulamadı");

        Self { http }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            // auth
            auth::auth_login_offline,
            auth::auth_logout,
            auth::auth_get_saved_account,
            // downloader
            downloader::downloader_download_file,
            downloader::downloader_verify_sha1,
            // java
            java::java_detect_installations,
            // launcher
            launcher::launcher_build_command,
            // modrinth
            modrinth::modrinth_search_mods,
            // versions
            versions::versions_fetch_manifest,
            versions::versions_fetch_detail,
            versions::versions_build_launch_plan,
        ])
        .run(tauri::generate_context!())
        .expect("MineForge başlatılırken hata oluştu");
}
