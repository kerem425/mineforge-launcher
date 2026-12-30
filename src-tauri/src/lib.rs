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

/// wry'nin WebView2'ye varsayılan olarak geçirdiği argümanlar.
///
/// `additional_browser_args` çağrıldığında wry bu varsayılanları **ezdiği** için
/// (bkz. `WebviewWindowBuilder::additional_browser_args` dokümanı) E2E modunda
/// bunları elle eklemek gerekir.
const DEFAULT_BROWSER_ARGS: &str = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection";

/// WebView2 uzak hata ayıklama (CDP) portunu açan ortam değişkeni.
///
/// Yalnızca E2E smoke testleri içindir: değişken tanımlı değilse (normal
/// kullanım) hiçbir ek tarayıcı argümanı geçirilmez.
const CDP_PORT_ENV: &str = "MINEFORGE_CDP_PORT";

/// Ham metni geçerli bir TCP portuna çevirir (0 ve sayı olmayanlar `None`).
fn parse_cdp_port(raw: &str) -> Option<u16> {
    let port: u16 = raw.trim().parse().ok()?;
    (port > 0).then_some(port)
}

/// `MINEFORGE_CDP_PORT` geçerli bir TCP portuysa döner (aksi halde `None`).
fn cdp_port_from_env() -> Option<u16> {
    parse_cdp_port(&std::env::var(CDP_PORT_ENV).ok()?)
}

/// Ana pencereyi `tauri.conf.json` yapılandırmasından oluşturur.
///
/// Pencere config'te `"create": false` ile tanımlıdır; böylece tüm görsel
/// özellikler tek kaynakta (JSON) kalırken, `additional_browser_args` gibi
/// çalışma zamanına özel ayarları burada ekleyebiliyoruz (E2E CDP portu).
fn create_main_window<R: tauri::Runtime>(app: &tauri::App<R>) -> tauri::Result<()> {
    let Some(window_config) = app.config().app.windows.first().cloned() else {
        return Ok(());
    };

    let builder = tauri::WebviewWindowBuilder::from_config(app.handle(), &window_config)?;

    let builder = match cdp_port_from_env() {
        Some(port) => builder.additional_browser_args(&format!(
            "{DEFAULT_BROWSER_ARGS} --remote-debugging-port={port}"
        )),
        None => builder,
    };

    builder.build()?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState::new())
        .setup(|app| {
            create_main_window(app)?;
            Ok(())
        })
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
            instances::instances_read_crash_report,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cdp_port_gecerli_sayi_kabul_edilir() {
        assert_eq!(parse_cdp_port("9222"), Some(9222));
        assert_eq!(parse_cdp_port("  9333  "), Some(9333));
        assert_eq!(parse_cdp_port("1"), Some(1));
    }

    #[test]
    fn cdp_port_gecersiz_degerler_reddedilir() {
        // 0 portu WebView2 tarafından "rastgele port" anlamına gelir; kabul edilmez.
        assert_eq!(parse_cdp_port("0"), None);
        assert_eq!(parse_cdp_port("abc"), None);
        assert_eq!(parse_cdp_port(""), None);
        // u16 aralığı dışı.
        assert_eq!(parse_cdp_port("70000"), None);
        // Komut satırı enjeksiyonu denemesi sayısal olmadığı için reddedilir.
        assert_eq!(parse_cdp_port("9222 --headless"), None);
    }
}
