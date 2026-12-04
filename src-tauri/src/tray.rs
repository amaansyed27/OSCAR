//! The tray menu: OSCAR's quick controls (mic, access, quiet, Auto), the window, the floating
//! Orb, and quit. Choices go to the main window, which owns the settings, and it sends the
//! state back (`tray_sync`) so the ticks always say what is true.
use serde_json::json;
use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu},
    tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, Wry,
};

const MIC: [(&str, &str); 4] = [("wake", "Wake word"), ("listen", "Always listening"), ("push", "Push to talk"), ("off", "Off")];
const ACCESS: [(&str, &str); 3] = [("ask", "Ask every time"), ("secure", "Ask for changes"), ("full", "Full access")];
const QUIET: [(&str, &str); 3] = [("hour", "For an hour"), ("tomorrow", "Till tomorrow"), ("off", "Off")];
const AUTO: [(&str, &str); 3] = [("auto:free", "Free"), ("auto:efficient", "Efficient"), ("auto:super", "Super")];

type Checks = Vec<(&'static str, CheckMenuItem<Wry>)>;
pub struct Tray {
    mic: (Submenu<Wry>, Checks),
    access: (Submenu<Wry>, Checks),
    quiet: (Submenu<Wry>, Checks),
    auto: (Submenu<Wry>, Checks),
    floating: CheckMenuItem<Wry>,
}

fn group(app: &tauri::App, key: &str, title: &str, choices: &[(&'static str, &str)], note: Option<&str>) -> tauri::Result<(Submenu<Wry>, Checks)> {
    let checks: Checks = choices
        .iter()
        .map(|(id, label)| Ok((*id, CheckMenuItem::with_id(app, format!("{key}:{id}"), *label, true, false, None::<&str>)?)))
        .collect::<tauri::Result<_>>()?;
    let menu = Submenu::with_id(app, key, title, true)?;
    for (_, c) in &checks {
        menu.append(c)?;
    }
    if let Some(note) = note {
        menu.append(&PredefinedMenuItem::separator(app)?)?;
        menu.append(&MenuItem::new(app, note, false, None::<&str>)?)?;
    }
    Ok((menu, checks))
}

pub fn build(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open OSCAR", true, None::<&str>)?;
    let floating = CheckMenuItem::with_id(app, "floating", "Floating Orb", true, false, None::<&str>)?;
    let mic = group(app, "mic", "Mic", &MIC, Some("Voice arrives with Voice. Nothing listens yet."))?;
    let access = group(app, "access", "Access", &ACCESS, None)?;
    let quiet = group(app, "quiet", "Quiet", &QUIET, None)?;
    let auto = group(app, "model", "Auto", &AUTO, None)?;
    let automations = MenuItem::with_id(app, "automations", "Automations", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit OSCAR", true, None::<&str>)?;
    let line = || PredefinedMenuItem::separator(app);
    let menu = Menu::with_items(app, &[&open, &floating, &line()?, &mic.0, &access.0, &quiet.0, &auto.0, &line()?, &automations, &quit])?;
    let mut tray = TrayIconBuilder::with_id("oscar")
        .tooltip("OSCAR")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| {
            let id = event.id.as_ref();
            let act = match id {
                "open" => return crate::show(app),
                "quit" => return app.exit(0),
                "automations" => {
                    crate::show(app);
                    let _ = app.emit("oscar:event", json!({"type": "open-run", "automation": 0, "run": 0}));
                    return;
                }
                other => match act_for(other, app.get_webview_window(crate::float::LABEL).is_some()) {
                    Some(act) => act,
                    None => return,
                },
            };
            let _ = app.emit_to("main", "oscar:quick", act);
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::DoubleClick { button: MouseButton::Left, .. } = event {
                crate::show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    app.manage(Tray { mic, access, quiet, auto, floating });
    Ok(())
}

/// The choices of one control, for the tray and the floating Orb's menus.
pub fn choices(kind: &str) -> Option<&'static [(&'static str, &'static str)]> {
    match kind {
        "mic" => Some(&MIC),
        "access" => Some(&ACCESS),
        "quiet" => Some(&QUIET),
        "model" => Some(&AUTO),
        _ => None,
    }
}

/// What a tray item asks the main window to do, as the floating Orb would ask it.
pub fn act_for(id: &str, floating: bool) -> Option<serde_json::Value> {
    if id == "floating" {
        return Some(json!({ "do": if floating { "hide" } else { "show" } }));
    }
    let (group, value) = id.split_once(':')?;
    let known = choices(group)?;
    known.iter().any(|(v, _)| *v == value).then(|| json!({ "do": group, "value": value }))
}

#[cfg(test)]
mod tests {
    use super::act_for;
    use serde_json::json;

    #[test]
    fn tray_items_become_the_same_acts_as_the_orb() {
        assert_eq!(act_for("mic:wake", false), Some(json!({"do": "mic", "value": "wake"})));
        assert_eq!(act_for("access:full", false), Some(json!({"do": "access", "value": "full"})));
        assert_eq!(act_for("quiet:hour", false), Some(json!({"do": "quiet", "value": "hour"})));
        assert_eq!(act_for("model:auto:free", false), Some(json!({"do": "model", "value": "auto:free"})));
        assert_eq!(act_for("floating", true), Some(json!({"do": "hide"})));
        assert_eq!(act_for("floating", false), Some(json!({"do": "show"})));
        assert_eq!(act_for("mic:loud", false), None);
        assert_eq!(act_for("open", false), None);
    }
}

fn tick(group: &(Submenu<Wry>, Checks), title: &str, on: &str, labels: &[(&str, &str)]) {
    for (id, c) in &group.1 {
        let _ = c.set_checked(*id == on);
    }
    let label = labels.iter().find(|(id, _)| *id == on).map(|(_, l)| *l);
    let _ = group.0.set_text(match label {
        Some(l) => format!("{title}: {l}"),
        None => title.to_owned(),
    });
}

/// The main window's state, for the ticks and the submenu titles.
#[tauri::command]
pub fn tray_sync(mic: String, access: String, quiet: bool, model: String, app: AppHandle) {
    let Some(t) = app.try_state::<Tray>() else { return };
    tick(&t.mic, "Mic", &mic, &MIC);
    tick(&t.access, "Access", &access, &ACCESS);
    tick(&t.quiet, "Quiet", if quiet { "" } else { "off" }, &[]);
    let _ = t.quiet.0.set_text(if quiet { "Quiet: on" } else { "Quiet: off" });
    tick(&t.auto, "Auto", &model, &AUTO);
    floating(&app);
}

/// The Floating Orb tick follows whether its window is up.
pub fn floating(app: &AppHandle) {
    if let Some(t) = app.try_state::<Tray>() {
        let _ = t.floating.set_checked(app.get_webview_window(crate::float::LABEL).is_some());
    }
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}
