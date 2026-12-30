//! Sistem tepsisi (tray) — ADIM 12 (kullanıcı onayıyla).
//!
//! Ayar: `settings.json` → `trayEnabled` (varsayılan `true`).
//!
//! * **Açık:** Uygulama tepside simge gösterir; pencere kapatıldığında (`X`)
//!   süreç sonlanmaz, pencere gizlenir. Simgeye sol tıklama veya menüdeki
//!   "MineForge'u Aç" pencereyi geri getirir; "Çıkış" uygulamayı kapatır.
//! * **Kapalı:** Tray simgesi oluşturulmaz ve `X` uygulamayı sonlandırır
//!   (tray öncesi davranış).
//!
//! Menü etiketleri arayüz diline göre üretilir; `apply` her çağrıda mevcut
//! tray'i kaldırıp yeniden kurduğu için dil değişimi de anında yansır.

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager};

use crate::models::LauncherSettings;

/// Tray simgesinin kimliği (yeniden kurulumda eski simgeyi kaldırmak için).
pub const TRAY_ID: &str = "mineforge-tray";

const MENU_SHOW: &str = "tray-show";
const MENU_QUIT: &str = "tray-quit";

/// Ayarlara göre tray'i kurar / kaldırır / yeniden kurar.
///
/// Hata durumunda uygulama çökmez: tray olmadan çalışmaya devam eder
/// (stderr'e yazılır). Pencere kapatma davranışı ayrıca `AppState::tray_enabled`
/// bayrağına bakar (bkz. `lib.rs` → `on_window_event`).
pub fn apply(app: &AppHandle, settings: &LauncherSettings) {
    // Önce eski simge kaldırılır: ayar kapatıldıysa simge kalmasın, dil
    // değiştiyse menü etiketleri yenilensin (yinelenen simge oluşmaz).
    let _ = app.remove_tray_by_id(TRAY_ID);

    if !settings.tray_enabled {
        return;
    }

    let turkish = settings.language.eq_ignore_ascii_case("tr");
    let (show_label, quit_label) = if turkish {
        ("MineForge'u Aç", "Çıkış")
    } else {
        ("Open MineForge", "Quit")
    };

    if let Err(err) = build(app, show_label, quit_label) {
        eprintln!("Tray simgesi olusturulamadi: {err}");
    }
}

/// Tray simgesini ve menüsünü oluşturur.
fn build(app: &AppHandle, show_label: &str, quit_label: &str) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, MENU_SHOW, show_label, true, None::<&str>)?;
    let quit = MenuItem::with_id(app, MENU_QUIT, quit_label, true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&show, &quit])?;

    let mut builder = TrayIconBuilder::with_id(TRAY_ID)
        .tooltip("MineForge Launcher")
        .menu(&menu)
        // Sol tıklama menüyü açmasın: pencereyi öne getirir (Windows'ta beklenen davranış).
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            MENU_SHOW => show_main_window(app),
            MENU_QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main_window(tray.app_handle());
            }
        });

    // Uygulama ikonu (tauri.conf.json → bundle.icon) tepside de kullanılır.
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }

    builder.build(app)?;

    Ok(())
}

/// Ana pencereyi görünür yapar, küçültülmüşse geri getirir ve öne alır.
pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}
