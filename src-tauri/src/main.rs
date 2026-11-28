//! OSCAR Desktop: a window onto oscar-core. No product logic lives here.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use oscar_core::{action::Action, documents, event::Event, runtime::Runtime};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Arc};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager,
};
use tauri_plugin_autostart::ManagerExt;

/// Started by Windows at sign-in: stay in the tray until the owner opens the window.
const BACKGROUND: &str = "--background";

#[tauri::command]
async fn oscar(
    action: String,
    arg: Option<Value>,
    runtime: tauri::State<'_, Arc<Runtime>>,
) -> Result<Value, String> {
    let action = Action::decode(&action, arg.unwrap_or(Value::Null)).map_err(|e| e.to_string())?;
    runtime.act(action).await.map_err(|e| e.to_string())
}

#[tauri::command]
fn open_link(url: String, app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let parsed = url::Url::parse(&url).map_err(|_| "Invalid link")?;
    if !["http", "https"].contains(&parsed.scheme()) {
        return Err("Only web links can be opened.".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| "Could not open link.".into())
}

/// Launch at login: read it, or set it. Off unless the owner turns it on.
#[tauri::command]
fn autostart(enabled: Option<bool>, app: AppHandle) -> Result<bool, String> {
    let launcher = app.autolaunch();
    match enabled {
        Some(true) => launcher.enable().map_err(|e| e.to_string())?,
        Some(false) => launcher.disable().map_err(|e| e.to_string())?,
        None => {}
    }
    launcher.is_enabled().map_err(|e| e.to_string())
}

fn show(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// A Windows notification. Clicking it opens OSCAR at the run it is about.
#[cfg(windows)]
fn toast(app: &AppHandle, title: String, body: String, automation: i64, run: i64) {
    use tauri_winrt_notification::Toast;
    // An installed OSCAR has its own name in Windows; a development build borrows PowerShell's.
    let id = if cfg!(debug_assertions) {
        Toast::POWERSHELL_APP_ID.to_owned()
    } else {
        app.config().identifier.clone()
    };
    let handle = app.clone();
    std::thread::spawn(move || {
        let _ = Toast::new(&id)
            .title(&title)
            .text1(&body)
            .on_activated(move |_| {
                show(&handle);
                let _ = handle.emit(
                    "oscar:event",
                    json!({"type": "open-run", "automation": automation, "run": run}),
                );
                Ok(())
            })
            .show();
        // The click handler lives as long as this thread; a toast stays clickable for a while.
        std::thread::sleep(std::time::Duration::from_secs(25));
    });
}
#[cfg(not(windows))]
fn toast(_: &AppHandle, _: String, _: String, _: i64, _: i64) {}

fn tray(app: &tauri::App) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open OSCAR", true, None::<&str>)?;
    let automations = MenuItem::with_id(app, "automations", "Automations", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit OSCAR", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &automations, &quit])?;
    let mut tray = TrayIconBuilder::with_id("oscar")
        .tooltip("OSCAR · automations run while OSCAR is running")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => show(app),
            "automations" => {
                show(app);
                let _ = app.emit(
                    "oscar:event",
                    json!({"type": "open-run", "automation": 0, "run": 0}),
                );
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            } = event
            {
                show(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
}

/// Local configuration sits beside the checkout in development and the executable after install.
fn configuration_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("OSCAR_CONFIG_DIR") {
        return dir.into();
    }
    let cwd = std::env::current_dir().unwrap_or_default();
    if cwd.join(".env.local").exists() || cwd.join(".env").exists() {
        return cwd;
    }
    let beside = if cfg!(debug_assertions) {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
    } else {
        std::env::current_exe().unwrap_or_default()
    };
    beside.parent().map_or(cwd, Into::into)
}

/// The same location since the first release. There is only ever one memory.
fn data_root() -> PathBuf {
    std::env::var_os("OSCAR_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("oscar")
        })
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(code) = documents::run_extract_helper(&args) {
        std::process::exit(code);
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![BACKGROUND]),
        ))
        .setup(|app| {
            let handle = app.handle().clone();
            let file = data_root().join("oscar.sqlite");
            let runtime = Runtime::open(&configuration_root(), &file, move |event| {
                if let Event::Notify {
                    title,
                    body,
                    automation,
                    run,
                } = &event
                {
                    toast(&handle, title.clone(), body.clone(), *automation, *run);
                }
                let _ = handle.emit("oscar:event", event);
            })?;
            tray(app)?;
            if std::env::args().any(|a| a == BACKGROUND) {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.hide();
                }
            }
            // Recall by meaning, from the model kept beside the data; words alone without it.
            let model = data_root().join("models").join("potion-base-8M");
            let loading = runtime.clone();
            tauri::async_runtime::spawn(async move { loading.load_local_model(model).await });
            // Skills shipped with the app, if a build includes any.
            if let Ok(dir) = app.path().resource_dir() {
                runtime.set_app_skills(dir.join("skills"));
            }
            let connecting = runtime.clone();
            tauri::async_runtime::spawn(async move { connecting.start_mcp().await });
            tauri::async_runtime::spawn(runtime.clone().run());
            app.manage(runtime);
            Ok(())
        })
        .on_window_event(|window, event| {
            // With automations on, closing the window keeps OSCAR in the tray so they still run.
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let runtime = window.state::<Arc<Runtime>>();
                if runtime.has_active_automations() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![oscar, open_link, autostart])
        .build(tauri::generate_context!())
        .expect("OSCAR could not open. Your local data has not been reset.")
        .run(|app, event| {
            if let tauri::RunEvent::ExitRequested { api, code, .. } = event {
                if code.is_none() {
                    api.prevent_exit();
                    let runtime = app.state::<Arc<Runtime>>().inner().clone();
                    let handle = app.clone();
                    tauri::async_runtime::spawn(async move {
                        runtime.close().await;
                        handle.exit(0);
                    });
                }
            }
        });
}
