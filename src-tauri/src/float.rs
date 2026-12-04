//! The floating Orb: a small transparent window, always on top, that the owner can drag
//! anywhere. It shows the same face as the Orb in OSCAR's window (the main window sends it
//! every change) and a click brings OSCAR forward. It never talks to the core.
use tauri::{AppHandle, Manager, WebviewUrl, WebviewWindowBuilder};

pub const LABEL: &str = "orb";
const SIZE: f64 = 84.0;

/// Shows or hides the floating Orb. Returns whether it is up. Async on purpose: building a
/// window inside a synchronous command deadlocks the WebView on Windows.
#[tauri::command]
pub async fn float_orb(on: bool, app: AppHandle) -> Result<bool, String> {
    let existing = app.get_webview_window(LABEL);
    if !on {
        if let Some(w) = existing {
            w.close().map_err(|e| e.to_string())?;
        }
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
            (at.x + size.width - SIZE - 28.0, at.y + size.height - SIZE - 28.0)
        })
        .unwrap_or((1200.0, 700.0));
    WebviewWindowBuilder::new(&app, LABEL, WebviewUrl::App("index.html?float=orb".into()))
        .title("OSCAR")
        .inner_size(SIZE, SIZE)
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
    Ok(true)
}

/// The floating Orb was clicked: OSCAR comes forward.
#[tauri::command]
pub fn orb_click(app: AppHandle) {
    crate::show(&app);
}
