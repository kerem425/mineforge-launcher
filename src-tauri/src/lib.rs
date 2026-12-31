//! MineForge Launcher — Tauri giriş noktası.
//!
//! Mimari kural (bkz. `.clinerules`): tüm dosya sistemi, indirme, SHA1 doğrulama,
//! Java tespiti ve süreç başlatma işlemleri burada (Rust, `tokio` ile async)
//! yapılır. Arayüz yalnızca `invoke` çağırır ve `app.emit` event'lerini dinler.

pub mod commands;
pub mod error;
pub mod launch_plan;
pub mod models;
pub mod tray;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use tauri::Manager;

use crate::models::WindowState;
use commands::{
    auth, installer, instances, java, launcher, loader, modrinth, settings, updater, versions,
};

/// Uygulama durumu: paylaşılan HTTP istemcisi + aktif kurulum iptal bayrakları.
pub struct AppState {
    pub http: reqwest::Client,
    /// `task_id` → iptal bayrağı (`installer::installer_cancel_install`).
    pub installs: Mutex<HashMap<String, Arc<AtomicBool>>>,
    /// Pencere durumu yazımı için debounce bayrağı (`save_window_state_debounced`).
    pub window_save_pending: AtomicBool,
    /// Sistem tepsisi açık mı? (`settings.json` → `trayEnabled`)
    ///
    /// Kapatma olayı senkron çalıştığı için dosyadan okuyamayız; ayar her
    /// değiştiğinde bu bayrak güncellenir (bkz. `tray::apply` çağrıları).
    pub tray_enabled: AtomicBool,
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
            window_save_pending: AtomicBool::new(false),
            tray_enabled: AtomicBool::new(models::settings::DEFAULT_TRAY_ENABLED),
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
///
/// Kayıtlı pencere durumu (`settings.json` → `window`) varsa pencere önce
/// **gizli** açılır; boyut/konum uygulandıktan sonra gösterilir (zıplama yok).
fn create_main_window(app: &tauri::App) -> tauri::Result<()> {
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

    let window = builder.visible(false).build()?;
    let handle = app.handle().clone();

    // Kayıtlı boyut/konum asenkron okunur: `setup` içinde bloklamıyoruz.
    tauri::async_runtime::spawn(async move {
        let loaded = settings::load_settings(&handle).await.unwrap_or_default();

        if let Some(state) = loaded.window.clone() {
            apply_window_state(&window, &state);
        }

        // Sistem tepsisi (ayar: `trayEnabled`) — pencere gösterilmeden önce
        // kurulur ki "kapatınca tepside kalsın" davranışı ilk andan itibaren
        // çalışsın.
        handle
            .state::<AppState>()
            .tray_enabled
            .store(loaded.tray_enabled, Ordering::SeqCst);
        tray::apply(&handle, &loaded);

        let _ = window.show();
    });

    Ok(())
}

/// Kayıtlı pencere durumunu uygular (değerler mantıksal piksel).
fn apply_window_state(window: &tauri::WebviewWindow, state: &WindowState) {
    if let (Some(width), Some(height)) = (state.width, state.height) {
        let _ = window.set_size(tauri::LogicalSize::new(width as f64, height as f64));
    }

    if let (Some(x), Some(y)) = (state.x, state.y) {
        let _ = window.set_position(tauri::LogicalPosition::new(x as f64, y as f64));
    }

    if state.maximized {
        let _ = window.maximize();
    }
}

/// Pencere durumunu (o anki haliyle) `settings.json`'a yazar.
///
/// Değerler **mantıksal piksele** çevrilir (`fiziksel / scale_factor`) —
/// farklı DPI'lı ekranlarda pencere doğru boyutta/konumda açılır.
async fn save_window_state(window: &tauri::WebviewWindow) {
    let Ok(size) = window.inner_size() else {
        return;
    };

    let scale = window.scale_factor().unwrap_or(1.0);
    let position = window.outer_position().ok();

    let state = WindowState {
        width: Some((size.width as f64 / scale).round().max(1.0) as u32),
        height: Some((size.height as f64 / scale).round().max(1.0) as u32),
        x: position.map(|p| (p.x as f64 / scale).round() as i32),
        y: position.map(|p| (p.y as f64 / scale).round() as i32),
        maximized: window.is_maximized().unwrap_or(false),
    };

    if let Err(err) = settings::save_window_state(window.app_handle(), &state).await {
        // Pencere durumu kaydı kritik değil; bir sonraki kapanışta yeniden denenir.
        eprintln!("Pencere durumu kaydedilemedi: {err}");
    }
}

/// `Resized`/`Moved` olayları çok sık gelir: son değişiklikten 800 ms sonra tek
/// bir yazma yapılır (`AppState::window_save_pending` ile ikinci görev açılmaz).
fn save_window_state_debounced(app: tauri::AppHandle) {
    if app
        .state::<AppState>()
        .window_save_pending
        .swap(true, Ordering::SeqCst)
    {
        return;
    }

    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(800)).await;

        if let Some(window) = app.get_webview_window("main") {
            save_window_state(&window).await;
        }

        app.state::<AppState>()
            .window_save_pending
            .store(false, Ordering::SeqCst);
    });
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
        // Pencere boyutu/konumu hatırlama (ADIM 12): taşıma/boyutlandırma
        // olayları 800 ms debounce ile, kapanış anında ise hemen kaydedilir.
        .on_window_event(|window, event| match event {
            tauri::WindowEvent::Resized(_) | tauri::WindowEvent::Moved(_) => {
                save_window_state_debounced(window.app_handle().clone());
            }
            tauri::WindowEvent::CloseRequested { api, .. } => {
                // Sistem tepsisi açıksa pencere kapatılmaz: gizlenir, uygulama
                // tepside çalışmaya devam eder (Ayarlar → Sistem tepsisi).
                let tray_enabled = window
                    .app_handle()
                    .state::<AppState>()
                    .tray_enabled
                    .load(Ordering::SeqCst);

                if tray_enabled {
                    api.prevent_close();
                    let _ = window.hide();
                }

                // `on_window_event` `&Window` verir; durumu kaydetmek için
                // `WebviewWindow` elde edilir (`get_window` unstable feature'da).
                let app = window.app_handle().clone();
                let label = window.label().to_string();

                tauri::async_runtime::spawn(async move {
                    if let Some(webview_window) = app.get_webview_window(&label) {
                        save_window_state(&webview_window).await;
                    }
                });
            }
            _ => {}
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
            // downloader — JS'e açık genel indirme/doğrulama komutu YOK (0.1.10);
            // indirmeler yalnızca Rust içinden `download_file_verified*` ile yapılır.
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
