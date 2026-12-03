//! The side panel's browser: a real webview laid over the panel, not an iframe (sites that
//! refuse framing, most of them, showed a blank error page). It never gets OSCAR's bridge:
//! it only ever shows http(s) pages that aren't OSCAR's own `*.localhost` origins, and Tauri
//! refuses app commands from remote origins. OSCAR reads a page only when the owner asks.
use serde::Serialize;
use serde_json::Value;
use std::time::Duration;
use tauri::{
    webview::{NewWindowResponse, PageLoadEvent, WebviewBuilder},
    AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, Rect, Url, Webview, WebviewUrl,
};

const LABEL: &str = "browser";
/// About 7,500 tokens of page text: enough for an article, not a whole site.
const BUDGET: usize = 30_000;

/// What the panel shows above the page.
#[derive(Clone, Serialize, Default)]
struct State {
    url: String,
    title: String,
    loading: bool,
    error: String,
}

/// A page the panel may show: http(s), no userinfo, not one of OSCAR's own `*.localhost`
/// origins (those would hand the page OSCAR's bridge). Plain `localhost` is the owner's dev server.
pub fn allowed(url: &Url) -> bool {
    let host = url.host_str().unwrap_or_default().to_ascii_lowercase();
    matches!(url.scheme(), "http" | "https")
        && !host.is_empty()
        && !host.ends_with(".localhost")
        && url.username().is_empty()
        && url.password().is_none()
}

/// Only the app's own window may drive the browser.
fn from_main(webview: &Webview) -> Result<(), String> {
    if webview.label() == "main" {
        Ok(())
    } else {
        Err("Not allowed here.".into())
    }
}

fn emit(app: &AppHandle, state: &State) {
    let _ = app.emit_to("main", "oscar:browser", state.clone());
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> Rect {
    Rect {
        position: LogicalPosition::new(x, y).into(),
        size: LogicalSize::new(w.max(1.0), h.max(1.0)).into(),
    }
}

fn child(app: &AppHandle, url: Url, at: Rect) -> Result<Webview, String> {
    if let Some(w) = app.get_webview(LABEL) {
        return Ok(w);
    }
    let window = app.get_window("main").ok_or("No window.")?;
    let loads = app.clone();
    let titles = app.clone();
    let opens = app.clone();
    let builder = WebviewBuilder::new(LABEL, WebviewUrl::External(url))
        .on_navigation(|url| allowed(url))
        .on_new_window(move |url, _| {
            // A link that wants a new window opens here instead.
            if allowed(&url) {
                if let Some(w) = opens.get_webview(LABEL) {
                    let _ = w.navigate(url);
                }
            }
            NewWindowResponse::Deny
        })
        .on_document_title_changed(move |w, title| {
            let url = w.url().map(|u| u.to_string()).unwrap_or_default();
            emit(&titles, &State { url, title, loading: false, error: String::new() });
        })
        .on_page_load(move |w, load| {
            let url = load.url().to_string();
            match load.event() {
                PageLoadEvent::Started => emit(&loads, &State { url, loading: true, ..State::default() }),
                PageLoadEvent::Finished => {
                    // WebView2 shows its own page when a site can't be reached; say so instead.
                    let app = loads.clone();
                    let _ = w.clone().eval_with_callback(
                        "[location.protocol, document.title]",
                        move |out| {
                            let v: Value = serde_json::from_str(&out).unwrap_or_default();
                            let failed = v[0].as_str() == Some("chrome-error:");
                            emit(&app, &State {
                                url: url.clone(),
                                title: if failed { String::new() } else { v[1].as_str().unwrap_or_default().into() },
                                loading: false,
                                error: if failed { "This page couldn't be reached.".into() } else { String::new() },
                            });
                        },
                    );
                }
            }
        });
    window
        .add_child(builder, at.position, at.size)
        .map_err(|e| e.to_string())
}

/// Opens a page in the panel's browser, at the panel's place. Async: a sync command runs on
/// the main thread, and making the child webview waits for the main thread (a deadlock).
#[tauri::command]
pub async fn browser_open(url: String, x: f64, y: f64, w: f64, h: f64, app: AppHandle, webview: Webview) -> Result<(), String> {
    from_main(&webview)?;
    let url = Url::parse(&url).map_err(|_| "That isn't a web address.")?;
    if !allowed(&url) {
        return Err("Only web pages open here.".into());
    }
    let existed = app.get_webview(LABEL).is_some();
    let view = child(&app, url.clone(), rect(x, y, w, h))?;
    if existed {
        view.navigate(url).map_err(|e| e.to_string())?;
    }
    view.set_bounds(rect(x, y, w, h)).map_err(|e| e.to_string())?;
    view.show().map_err(|e| e.to_string())
}

/// Moves the browser with the panel, or hides it (another tab, the panel closed, a dialog over it).
#[tauri::command]
pub async fn browser_place(x: f64, y: f64, w: f64, h: f64, shown: bool, app: AppHandle, webview: Webview) -> Result<(), String> {
    from_main(&webview)?;
    let Some(view) = app.get_webview(LABEL) else { return Ok(()) };
    if !shown {
        return view.hide().map_err(|e| e.to_string());
    }
    view.set_bounds(rect(x, y, w, h)).map_err(|e| e.to_string())?;
    view.show().map_err(|e| e.to_string())
}

/// Back, forward, reload or stop.
#[tauri::command]
pub async fn browser_go(to: String, app: AppHandle, webview: Webview) -> Result<(), String> {
    from_main(&webview)?;
    let Some(view) = app.get_webview(LABEL) else { return Ok(()) };
    match to.as_str() {
        "back" => view.eval("history.back()"),
        "forward" => view.eval("history.forward()"),
        "reload" => view.reload(),
        "stop" => view.eval("window.stop()"),
        _ => return Err("Unknown move.".into()),
    }
    .map_err(|e| e.to_string())
}

/// The open page's readable text, read now because the owner asked: title, address, and the
/// main content (article or main, else the body), trimmed to a budget. The page's own words,
/// so OSCAR treats them like any attached file: untrusted.
#[tauri::command]
pub async fn browser_read(app: AppHandle, webview: Webview) -> Result<Value, String> {
    from_main(&webview)?;
    let view = app.get_webview(LABEL).ok_or("No page is open.")?;
    // The address comes from the webview, not from the page, which could say anything.
    let url = view.url().map_err(|e| e.to_string())?;
    if !allowed(&url) {
        return Err("No page is open.".into());
    }
    let script = format!(
        r#"(() => {{ try {{
  const main = document.querySelector("article, main, [role=main]");
  const root = main && main.innerText.trim().length > 400 ? main : document.body;
  const text = (root ? root.innerText : "").replace(/[ \t]+\n/g, "\n").replace(/\n{{3,}}/g, "\n\n").trim();
  return {{ title: String(document.title || ""), text: text.slice(0, {BUDGET}), cut: text.length > {BUDGET} }};
}} catch (e) {{ return {{ error: String(e) }}; }} }})()"#
    );
    let (tx, rx) = tokio::sync::oneshot::channel();
    let tx = std::sync::Mutex::new(Some(tx));
    view.eval_with_callback(script, move |out| {
        if let Some(tx) = tx.lock().unwrap().take() {
            let _ = tx.send(out);
        }
    })
    .map_err(|e| e.to_string())?;
    let out = tokio::time::timeout(Duration::from_secs(8), rx)
        .await
        .map_err(|_| "The page didn't answer in time.")?
        .map_err(|_| "The page didn't answer.")?;
    let v: Value = serde_json::from_str(&out).map_err(|_| "The page couldn't be read.")?;
    if v["error"].is_string() || !v["text"].is_string() {
        return Err("The page couldn't be read.".into());
    }
    let text: String = v["text"].as_str().unwrap_or_default().chars().take(BUDGET).collect();
    if text.trim().is_empty() {
        return Err("This page has no text to read.".into());
    }
    Ok(serde_json::json!({
        "url": url.to_string(),
        "title": v["title"].as_str().unwrap_or_default().chars().take(200).collect::<String>(),
        "text": text,
        "cut": v["cut"].as_bool().unwrap_or(false),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_web_pages_outside_oscar() {
        let ok = |s: &str| allowed(&Url::parse(s).unwrap());
        assert!(ok("https://example.com/a"));
        assert!(ok("http://localhost:5173/"));
        assert!(ok("http://127.0.0.1:8080/"));
        assert!(!ok("http://tauri.localhost/"));
        assert!(!ok("https://ipc.localhost/"));
        assert!(!ok("http://mcpapp.localhost/page"));
        assert!(!ok("file:///C:/Windows/win.ini"));
        assert!(!ok("javascript:alert(1)"));
        assert!(!ok("https://user:pw@example.com/"));
        assert!(!ok("tauri://localhost/"));
    }
}
