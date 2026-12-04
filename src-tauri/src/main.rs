//! OSCAR Desktop: a window onto oscar-core. No product logic lives here.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod browser;
mod float;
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
    webview: tauri::Webview,
) -> Result<Value, String> {
    // Only OSCAR's own window talks to the core; the panel's browser never does.
    if webview.label() != "main" {
        return Err("Not allowed here.".into());
    }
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

const MAX_DOWNLOAD: usize = 20 * 1024 * 1024;
const SAVED_KINDS: &[&str] = &[
    "md", "txt", "py", "js", "ts", "html", "css", "json", "rs", "csv", "svg", "xml", "yaml", "yml",
    "toml", "sql",
];

/// The owner picks a folder in Windows' own dialog; None when they cancel.
#[tauri::command]
async fn pick_folder(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    // Desktop tests can't click a system dialog: in development builds a test names a file
    // that holds the folder to answer with. Release builds always show the dialog.
    #[cfg(debug_assertions)]
    if let Ok(file) = std::env::var("OSCAR_TEST_PICK_FOLDER_FILE") {
        return std::fs::read_to_string(file).ok().map(|f| f.trim().to_string());
    }
    tauri::async_runtime::spawn_blocking(move || app.dialog().file().blocking_pick_folder())
        .await
        .ok()
        .flatten()
        .and_then(|p| p.into_path().ok())
        .map(|p| p.display().to_string())
}

/// Saves a file the owner asked for (an export, a canvas download) into Downloads, never
/// over an existing file, and shows it in Explorer. Returns the saved path.
#[tauri::command]
fn save_download(name: String, content: String, app: AppHandle) -> Result<String, String> {
    use tauri_plugin_opener::OpenerExt;
    let dir = app
        .path()
        .download_dir()
        .map_err(|_| "No Downloads folder.")?;
    let clean: String = name
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || " ._-()".contains(c) {
                c
            } else {
                '_'
            }
        })
        .take(80)
        .collect();
    if content.len() > MAX_DOWNLOAD {
        return Err("That is too large to save (over 20 MB).".into());
    }
    let clean = clean.trim_start_matches('.').trim();
    let clean = if clean.is_empty() { "oscar.txt" } else { clean };
    let (stem, ext) = clean.rsplit_once('.').unwrap_or((clean, "txt"));
    // Only text kinds OSCAR writes; anything else is saved as text, never as a program.
    let ext = ext.to_ascii_lowercase();
    let ext = if SAVED_KINDS.contains(&ext.as_str()) {
        ext
    } else {
        "txt".into()
    };
    // Windows device names (con, nul, com1…) can't be files.
    let device = stem
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&device.as_str())
        || ((device.starts_with("COM") || device.starts_with("LPT"))
            && device.len() == 4
            && device.as_bytes()[3].is_ascii_digit());
    let stem = if reserved || stem.trim().is_empty() {
        format!("oscar {stem}")
    } else {
        stem.trim().to_owned()
    };
    use std::io::Write;
    let mut n = 1;
    let path = loop {
        let path = if n == 1 {
            dir.join(format!("{stem}.{ext}"))
        } else {
            dir.join(format!("{stem} ({n}).{ext}"))
        };
        // create_new: never over a file, even one that appeared a moment ago.
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut f) => {
                f.write_all(content.as_bytes())
                    .map_err(|e| format!("Could not save: {e}"))?;
                break path;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists && n < 1000 => n += 1,
            Err(e) => return Err(format!("Could not save: {e}")),
        }
    };
    let _ = app.opener().reveal_item_in_dir(&path);
    Ok(path.display().to_string())
}

/// A file OSCAR made: open it in its app, show it in Explorer, or save a copy elsewhere.
/// Only files of a version OSCAR recorded; the version itself is never changed.
#[tauri::command]
async fn artifact_file(
    artifact: i64,
    version: i64,
    file: String,
    how: String,
    app: AppHandle,
    runtime: tauri::State<'_, Arc<Runtime>>,
) -> Result<String, String> {
    use tauri_plugin_opener::OpenerExt;
    let path = runtime
        .artifact_file(artifact, version, &file)
        .await
        .map_err(|e| e.to_string())?;
    match how.as_str() {
        "open" => app
            .opener()
            .open_path(path.display().to_string(), None::<&str>)
            .map(|_| path.display().to_string())
            .map_err(|_| "Windows has no app to open this file.".into()),
        "reveal" => {
            // The owner's copy in Creations when there is one, else the kept version.
            let copy = runtime.creation_of(artifact, &file).await.filter(|p| p.is_file());
            let shown = copy.unwrap_or(path);
            app.opener()
                .reveal_item_in_dir(&shown)
                .map(|_| shown.display().to_string())
                .map_err(|_| "Could not show it in Explorer.".into())
        }
        "save" => {
            use tauri_plugin_dialog::DialogExt;
            #[cfg(debug_assertions)]
            let chosen = std::env::var("OSCAR_TEST_SAVE_AS_FILE")
                .ok()
                .and_then(|f| std::fs::read_to_string(f).ok())
                .map(|f| PathBuf::from(f.trim()));
            #[cfg(not(debug_assertions))]
            let chosen: Option<PathBuf> = None;
            let chosen = match chosen {
                Some(c) => Some(c),
                None => {
                    let name = file.clone();
                    tauri::async_runtime::spawn_blocking(move || {
                        app.dialog().file().set_file_name(&name).blocking_save_file()
                    })
                    .await
                    .ok()
                    .flatten()
                    .and_then(|p| p.into_path().ok())
                }
            };
            let Some(to) = chosen else { return Ok(String::new()) };
            std::fs::copy(&path, &to).map_err(|e| format!("Could not save: {e}"))?;
            Ok(to.display().to_string())
        }
        _ => Err("Open, show or save.".into()),
    }
}

/// One of OSCAR's places (the OSCAR folder, the box, the insides), opened in Explorer.
#[tauri::command]
fn open_place(which: String, app: AppHandle, runtime: tauri::State<'_, Arc<Runtime>>) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let homes = runtime.homes();
    let path = match which.as_str() {
        "folder" => homes.folder,
        "box" => homes.r#box,
        "insides" => homes.insides,
        _ => return Err("There is no such place.".into()),
    };
    std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    app.opener()
        .open_path(path.display().to_string(), None::<&str>)
        .map_err(|_| "Could not open it in Explorer.".into())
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

pub(crate) fn show(app: &AppHandle) {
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


/// What an MCP App page may do: run its own inline code and styles, show inline images.
/// Nothing reaches the network, and no other page may frame it but OSCAR's window.
const APP_CSP: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data:; media-src data:; font-src data:; connect-src 'none'; form-action 'none'; base-uri 'none'";

/// Serves an MCP App page at `mcpapp://localhost/page?server=…&uri=…` (on Windows
/// `http://mcpapp.localhost/…`). The window shows it in an iframe sandboxed without
/// same-origin, so the page has an opaque origin and no access to OSCAR.
fn app_page(
    ctx: tauri::UriSchemeContext<'_, tauri::Wry>,
    request: tauri::http::Request<Vec<u8>>,
    responder: tauri::UriSchemeResponder,
) {
    use tauri::http::Response;
    let answer = |status: u16, body: String| {
        Response::builder()
            .status(status)
            .header("Content-Type", "text/html; charset=utf-8")
            .header("Content-Security-Policy", APP_CSP)
            .header("X-Content-Type-Options", "nosniff")
            .header("Cache-Control", "no-store")
            .body(body.into_bytes())
            .unwrap()
    };
    let query = url::Url::parse(&request.uri().to_string()).ok().map(|u| {
        u.query_pairs()
            .map(|(k, v)| (k.into_owned(), v.into_owned()))
            .collect::<std::collections::HashMap<_, _>>()
    });
    let get = |k: &str| query.as_ref().and_then(|q| q.get(k).cloned());
    // Only ever loaded as a frame; a top-level load or a fetch is refused where the webview says
    // which it is.
    if let Some(dest) = request.headers().get("sec-fetch-dest") {
        if dest.as_bytes() != b"iframe" {
            return responder.respond(answer(403, "Not a page.".into()));
        }
    }
    // Two kinds of page, both untrusted and under the same policy: an MCP App's page, and the
    // preview of an HTML canvas.
    let action = match request.uri().path() {
        "/preview" => {
            let Some(canvas) = get("canvas").and_then(|c| c.parse::<i64>().ok()) else {
                return responder.respond(answer(400, "Missing page.".into()));
            };
            let version = match get("version").filter(|v| !v.is_empty()) {
                None => None,
                Some(v) => match v.parse::<i64>() {
                    Ok(v) => Some(v),
                    Err(_) => return responder.respond(answer(400, "Missing page.".into())),
                },
            };
            Action::decode("canvasPage", json!({"canvas": canvas, "version": version}))
        }
        "/page" => {
            let (Some(server), Some(uri)) = (get("server"), get("uri")) else {
                return responder.respond(answer(400, "Missing page.".into()));
            };
            Action::decode("appPage", json!({"server": server, "uri": uri}))
        }
        _ => return responder.respond(answer(404, "No page.".into())),
    };
    let runtime = ctx.app_handle().state::<Arc<Runtime>>().inner().clone();
    tauri::async_runtime::spawn(async move {
        let page = match action {
            Ok(a) => runtime.act(a).await,
            Err(e) => Err(e),
        };
        responder.respond(match page {
            Ok(Value::String(html)) => answer(200, html),
            Ok(_) => answer(500, "No page.".into()),
            Err(e) => answer(
                502,
                format!("<p>{}</p>", e.to_string().replace('<', "&lt;")),
            ),
        });
    });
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
        .plugin(tauri_plugin_dialog::init())
        .register_asynchronous_uri_scheme_protocol("mcpapp", app_page)
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![BACKGROUND]),
        ))
        .setup(|app| {
            let handle = app.handle().clone();
            // OSCAR's insides live in ~/.oscar; the first run of this build moves them out of
            // %APPDATA%\oscar once, after a full backup.
            let (homes, _moved) = oscar_core::home::settle()?;
            let file = homes.database();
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
            // The window starts hidden (tauri.conf), so a sign-in start never flashes it.
            if !std::env::args().any(|a| a == BACKGROUND) {
                if let Some(w) = app.get_webview_window("main") {
                    let _ = w.show();
                }
            }
            // Recall by meaning, from the model kept beside the data; words alone without it.
            let model = homes.models().join("potion-base-8M");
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
                if window.label() != "main" {
                    return;
                }
                let runtime = window.state::<Arc<Runtime>>();
                if runtime.has_active_automations() {
                    api.prevent_close();
                    let _ = window.hide();
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            oscar,
            open_link,
            autostart,
            save_download,
            pick_folder,
            artifact_file,
            open_place,
            browser::browser_open,
            browser::browser_place,
            browser::browser_go,
            browser::browser_read,
            float::float_orb,
            float::orb_click
        ])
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
