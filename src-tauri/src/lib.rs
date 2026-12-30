//! MineForge Launcher — Tauri giriş noktası.
//!
//! Mimari kural (bkz. `.clinerules`): tüm dosya sistemi, indirme, SHA1 doğrulama,
//! Java tespiti ve süreç başlatma işlemleri burada (Rust, `tokio` ile async)
//! yapılır. Arayüz yalnızca `invoke` çağırır ve `app.emit` event'lerini dinler.

pub mod commands;
pub mod error;
pub mod launch_plan;
pub mod models;

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use commands::{
    auth, downloader, installer, instances, java, launcher, loader, modrinth, settings, updater,
    versions,
};

/// Uygulama durumu: paylaşılan HTTP istemcisi + aktif kurulum iptal bayrakları.
pub struct AppState {
    pub http: reqwest::Client,
    /// `task_id` → iptal bayrağı (`installer::installer_cancel_install`).
    pub installs: Mutex<HashMap<String, Arc<AtomicBool>>>,
}

impl AppState {
    fn new() -> Self {
        let http = reqwest::Client::builder()
            .user_agent(concat!("MineForge/", env!("CARGO_PKG_VERSION")))
            .pool_max_idle_per_host(16)
            .build()
            .expect("HTTP istemcisi oluşturulamadı");

        Self {
            http,
            installs: Mutex::new(HashMap::new()),
        }
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::new())
        .invoke_handler(tauri::generate_handler![
            // auth
            auth::auth_login_offline,
            auth::auth_logout,
            auth::auth_get_saved_account,
            auth::auth_microsoft_start,
            auth::auth_microsoft_poll,
            auth::auth_microsoft_refresh,
            auth::auth_list_accounts,
            auth::auth_switch_account,
            auth::auth_remove_account,
            // downloader
            downloader::downloader_download_file,
            downloader::downloader_verify_sha1,
            // java
            java::java_detect_installations,
            java::java_install_runtime,
            java::java_get_runtime,
            // launcher
            launcher::launcher_build_command,
            launcher::launcher_launch_instance,
            // modrinth
            modrinth::modrinth_search_mods,
            modrinth::modrinth_get_project,
            modrinth::modrinth_list_versions,
            modrinth::modrinth_install_mod,
            modrinth::mods_check_updates,
            // versions
            versions::versions_fetch_manifest,
            versions::versions_fetch_detail,
            versions::versions_build_launch_plan,
            // installer
            installer::installer_install_version,
            installer::installer_cancel_install,
            installer::installer_inspect_mrpack,
            installer::installer_import_mrpack,
            installer::installer_install_modpack_version,
            installer::installer_export_mrpack,
            // loader (Fabric / Quilt / Forge / NeoForge)
            loader::installer_list_loader_versions,
            loader::installer_install_loader,
            // instances
            instances::instances_list,
            instances::instances_create,
            instances::instances_delete,
            instances::instances_update_settings,
            instances::instances_open_folder,
            instances::instances_sub_dirs,
            instances::instances_list_mods,
            instances::mods_toggle_mod,
            instances::mods_delete_mod,
            // updater (Faz 5)
            updater::updater_check,
            updater::updater_install,
            // ayarlar (app_data_dir/settings.json)
            settings::settings_get,
            settings::settings_update,
        ])
        .run(tauri::generate_context!())
        .expect("MineForge başlatılırken hata oluştu");
}
