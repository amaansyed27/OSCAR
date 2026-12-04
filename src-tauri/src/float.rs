//! The floating Orb: a small transparent window, always on top, that the owner can drag
//! anywhere. It shows the same face as the Orb in OSCAR's window (the main window sends it
//! every change) and a click brings OSCAR forward. It never talks to the core.
use tauri::{
    menu::{Menu, MenuEvent, MenuItem},
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder,
};

pub const LABEL: &str = "orb";
/// The companion's window: the Orb, and its toolbar under it.
const W: f64 = 180.0;
const H: f64 = 150.0;

/// Shows or hides the floating Orb. Returns whether it is up. Async on purpose: building a
/// window inside a synchronous command deadlocks the WebView on Windows.
#[tauri::command]
pub async fn float_orb(on: bool, app: AppHandle) -> Result<bool, String> {
    let existing = app.get_webview_window(LABEL);
    if !on {
        if let Some(w) = existing {
            w.destroy().map_err(|e| e.to_string())?;
        }
        crate::tray::floating(&app);
        return Ok(false);
    }
    if existing.is_some() {
        return Ok(true);
    }
    // Bottom right of the screen OSCAR is on, above the taskbar.
    let (x, y) = app
        .get_webview_window("main")
        .and_then(|w| w.current_monitor().ok().flatten())
        .map(|m| {
            let scale = m.scale_factor();
            let size = m.work_area().size.to_logical::<f64>(scale);
            let at = m.work_area().position.to_logical::<f64>(scale);
            (at.x + size.width - W - 20.0, at.y + size.height - H - 12.0)
        })
        .unwrap_or((1200.0, 700.0));
    WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html?float=orb".into()))
        .title("OSCAR")
        .inner_size(W, H)
        .position(x, y)
        .resizable(false)
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .focused(false)
        .build()
        .map_err(|e| e.to_string())?;
    crate::tray::floating(&app);
    Ok(true)
}

/// The floating Orb was clicked: OSCAR comes forward.
#[tauri::command]
pub fn orb_click(app: AppHandle) {
    crate::show(&app);
}

/// Opens a menu at the pointer.
fn popup(win: &tauri::WebviewWindow, menu: &Menu<tauri::Wry>) -> Result<(), String> {
    let _ = win.set_focus();
    win.popup_menu(menu).map_err(|e| e.to_string())
}

/// Right-click on the floating Orb: Open OSCAR, Preferences, Hide Orb.
#[tauri::command]
pub async fn orb_menu(app: AppHandle) -> Result<(), String> {
    let win = app.get_webview_window(LABEL).ok_or("The floating Orb is not up.")?;
    let e = |e: tauri::Error| e.to_string();
    let menu = Menu::new(&app).map_err(e)?;
    menu.append(&MenuItem::with_id(&app, "orb:open", "Open OSCAR", true, None::<&str>).map_err(e)?).map_err(e)?;
    menu.append(&MenuItem::with_id(&app, "orb:prefs", "Preferences", true, None::<&str>).map_err(e)?).map_err(e)?;
    menu.append(&MenuItem::with_id(&app, "orb:hide", "Hide Orb", true, None::<&str>).map_err(e)?).map_err(e)?;
    popup(&win, &menu)
}

/// The companion's menu choices; all of them go through the main window, which owns the
/// settings and remembers the Orb.
pub fn menu_event(app: &AppHandle, event: &MenuEvent) {
    if let Some(id) = event.id.as_ref().strip_prefix("orb-set:") {
        if let Some(act) = crate::tray::act_for(id, true) {
            let _ = app.emit_to("main", "oscar:quick", act);
        }
        return;
    }
    let act = match event.id.as_ref() {
        "orb:open" => return crate::show(app),
        "orb:prefs" => serde_json::json!({ "do": "prefs" }),
        "orb:hide" => serde_json::json!({ "do": "hide" }),
        _ => return,
    };
    let _ = app.emit_to("main", "oscar:quick", act);
}
