//! The floating Orb: a small transparent window, always on top, that the owner can drag
//! anywhere. It shows the same face as the Orb in OSCAR's window (the main window sends it
//! every change) and a click brings OSCAR forward. It never talks to the core.
use tauri::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    AppHandle, Emitter, Manager, WebviewUrl, WebviewWindowBuilder,
};

pub const LABEL: &str = "orb";
/// The companion's window (the Archive companion's size): the Orb, and its toolbar under it.
const W: f64 = 148.0;
const H: f64 = 164.0;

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

/// Makes room around the Orb for its quick controls (or gives it back), keeping the Orb where
/// it is on screen and the window inside the work area. `cx, cy` is the Orb's centre in the
/// window now; returns its centre in the resized window. Sizes are logical pixels.
#[tauri::command]
pub async fn orb_room(w: f64, h: f64, cx: f64, cy: f64, app: AppHandle) -> Result<(f64, f64), String> {
    let win = app.get_webview_window(LABEL).ok_or("The floating Orb is not up.")?;
    let scale = win.scale_factor().map_err(|e| e.to_string())?;
    let at = win.outer_position().map_err(|e| e.to_string())?.to_logical::<f64>(scale);
    let (ox, oy) = (at.x + cx, at.y + cy);
    win.set_size(tauri::LogicalSize::new(w, h)).map_err(|e| e.to_string())?;
    // Windows keeps a minimum width; place the window by the size it really took.
    let real = win.inner_size().map_err(|e| e.to_string())?.to_logical::<f64>(scale);
    let (mut x, mut y) = (ox - real.width / 2.0, oy - real.height / 2.0);
    if let Some(m) = win.current_monitor().ok().flatten() {
        let area = m.work_area();
        let (ax, ay) = (area.position.x as f64 / scale, area.position.y as f64 / scale);
        let (aw, ah) = (area.size.width as f64 / scale, area.size.height as f64 / scale);
        x = x.clamp(ax, (ax + aw - real.width).max(ax));
        y = y.clamp(ay, (ay + ah - real.height).max(ay));
    }
    win.set_position(tauri::LogicalPosition::new(x, y)).map_err(|e| e.to_string())?;
    if w > W || h > H {
        let _ = win.set_focus();
    }
    Ok((ox - x, oy - y))
}

/// The floating Orb was clicked: OSCAR comes forward.
#[tauri::command]
pub fn orb_click(app: AppHandle) {
    crate::show(&app);
}

/// Right-click on the floating Orb: Open OSCAR and Hide Orb (the tray has them too).
#[tauri::command]
pub async fn orb_menu(app: AppHandle) -> Result<(), String> {
    let win = app.get_webview_window(LABEL).ok_or("The floating Orb is not up.")?;
    let open = MenuItem::with_id(&app, "orb:open", "Open OSCAR", true, None::<&str>).map_err(|e| e.to_string())?;
    let hide = MenuItem::with_id(&app, "orb:hide", "Hide Orb", true, None::<&str>).map_err(|e| e.to_string())?;
    let menu = Menu::with_items(&app, &[&open, &hide]).map_err(|e| e.to_string())?;
    win.popup_menu(&menu).map_err(|e| e.to_string())
}

/// A toolbar button's choices (mic, access or quiet) as a native menu at the button, ticked
/// at what is true now. Choosing goes to the main window like a tray choice.
#[tauri::command]
pub async fn orb_choices(kind: String, now: String, title: String, app: AppHandle) -> Result<(), String> {
    let win = app.get_webview_window(LABEL).ok_or("The floating Orb is not up.")?;
    let e = |e: tauri::Error| e.to_string();
    let menu = Menu::new(&app).map_err(e)?;
    // What is true now, in words, as the menu's first line.
    menu.append(&MenuItem::new(&app, title, false, None::<&str>).map_err(e)?).map_err(e)?;
    menu.append(&PredefinedMenuItem::separator(&app).map_err(e)?).map_err(e)?;
    for (id, label) in crate::tray::choices(&kind).ok_or("No such control.")? {
        let item = CheckMenuItem::with_id(&app, format!("orb-set:{kind}:{id}"), *label, true, *id == now, None::<&str>).map_err(e)?;
        menu.append(&item).map_err(e)?;
    }
    if kind == "mic" {
        menu.append(&PredefinedMenuItem::separator(&app).map_err(e)?).map_err(e)?;
        menu.append(&MenuItem::new(&app, "Voice arrives with Voice. Nothing listens yet.", false, None::<&str>).map_err(e)?).map_err(e)?;
    }
    win.popup_menu(&menu).map_err(e)
}

/// The right-click menu's and the toolbar menus' choices; all of them go through the main
/// window, which owns the settings and remembers the Orb.
pub fn menu_event(app: &AppHandle, event: &MenuEvent) {
    if let Some(id) = event.id.as_ref().strip_prefix("orb-set:") {
        if let Some(act) = crate::tray::act_for(id, true) {
            let _ = app.emit_to("main", "oscar:quick", act);
        }
        return;
    }
    match event.id.as_ref() {
        "orb:open" => crate::show(app),
        "orb:hide" => {
            let _ = app.emit_to("main", "oscar:quick", serde_json::json!({ "do": "hide" }));
        }
        _ => {}
    }
}
