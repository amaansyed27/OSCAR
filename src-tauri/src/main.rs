//! OSCAR Desktop: a window onto oscar-core. No product logic lives here.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
use oscar_core::{action::Action, documents, runtime::Runtime};
use serde_json::Value;
use std::{path::PathBuf, sync::Arc};
use tauri::{Emitter, Manager};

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
        .setup(|app| {
            let handle = app.handle().clone();
            let file = data_root().join("oscar.sqlite");
            let runtime = Runtime::open(&configuration_root(), &file, move |event| {
                let _ = handle.emit("oscar:event", event);
            })?;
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
        .invoke_handler(tauri::generate_handler![oscar, open_link])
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
