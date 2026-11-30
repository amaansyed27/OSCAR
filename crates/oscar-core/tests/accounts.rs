//! Connections against a local fake (tests/fixtures/fake_oauth_mcp.mjs, needs node): Google
//! through the owner's own client, an MCP server that signs in per the MCP spec, sealed
//! tokens, a lapsed sign-in and revoking. No real Google account is involved.
mod common;
use oscar_core::{action::Action, runtime::Runtime};
use serde_json::{json, Map, Value};
use std::{
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::Arc,
    time::Duration,
};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

struct Fake {
    child: Child,
    base: String,
}
impl Drop for Fake {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}
fn fake() -> Fake {
    let script = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_oauth_mcp.mjs");
    let mut child = Command::new("node")
        .arg(script)
        .stdout(Stdio::piped())
        .spawn()
        .expect("node is needed for this test");
    let mut line = String::new();
    BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
    let port = line.trim().strip_prefix("PORT ").unwrap().to_string();
    Fake { child, base: format!("http://127.0.0.1:{port}") }
}

/// A runtime whose sign-in pages are "opened" by following them, as a browser would.
fn runtime(dir: &tempfile::TempDir, base: &str) -> (Arc<Runtime>, mpsc::UnboundedReceiver<Value>) {
    std::fs::write(dir.path().join(".env.local"), format!("OSCAR_GOOGLE_BASE={base}\n")).unwrap();
    let (tx, rx) = mpsc::unbounded_channel();
    let rt = Runtime::open(dir.path(), &dir.path().join("oscar.sqlite"), move |e| {
        let v = serde_json::to_value(&e).unwrap();
        if v["type"] == "sign-in" {
            if let Some(url) = v["url"].as_str() {
                let url = url.to_string();
                tokio::spawn(async move {
                    let _ = reqwest::get(url).await;
                });
            }
            let _ = tx.send(v);
        }
    })
    .unwrap();
    rt.set_sign_in_wait(Duration::from_secs(20));
    (rt, rx)
}

async fn act(rt: &Runtime, name: &str, arg: Value) -> anyhow::Result<Value> {
    rt.act(Action::decode(name, arg).unwrap()).await
}

/// Waits for the sign-in to end; returns its last event.
async fn signed(rx: &mut mpsc::UnboundedReceiver<Value>) -> Value {
    loop {
        let e = tokio::time::timeout(Duration::from_secs(30), rx.recv()).await.unwrap().unwrap();
        if e["state"] != "waiting" {
            return e;
        }
    }
}

async fn call(rt: &Runtime, name: &str, args: Value) -> String {
    let tool = rt.mcp.tool(name).unwrap_or_else(|| panic!("no tool {name}"));
    let args: Map<String, Value> = args.as_object().cloned().unwrap_or_default();
    let r = rt.mcp.call(&tool, args, &CancellationToken::new()).await.unwrap();
    serde_json::to_string(&r.content).unwrap()
}

fn connection(list: &Value, id: &str) -> Value {
    list["connections"].as_array().unwrap().iter().find(|c| c["id"] == id).cloned().unwrap_or(Value::Null)
}

#[tokio::test]
async fn google_connects_reads_lapses_and_revokes_with_tokens_sealed() {
    let fake = fake();
    let dir = tempfile::tempdir().unwrap();
    let (rt, mut rx) = runtime(&dir, &fake.base);

    // Without the owner's client, connecting says what to do.
    let err = act(&rt, "connectAccount", json!({"kind": "google"})).await;
    let first = signed(&mut rx).await;
    assert!(err.is_ok());
    assert_eq!(first["state"], "failed");
    assert!(first["problem"].as_str().unwrap().contains("OAuth client"), "{first}");

    act(&rt, "setGoogleClient", json!({"id": "fake-client.apps", "secret": "fake-secret"})).await.unwrap();
    act(&rt, "connectAccount", json!({"kind": "google"})).await.unwrap();
    let done = signed(&mut rx).await;
    assert_eq!(done["state"], "connected", "{done}");
    common::started(&rt, "google", 10).await;

    let list = act(&rt, "connections", Value::Null).await.unwrap();
    let g = connection(&list, "google");
    assert_eq!(g["state"], "connected", "{g}");
    assert_eq!(g["who"], "owner@example.test");
    assert_eq!(g["trust"], json!(["Can read", "Asks before changing", "Never deletes"]));
    assert!(g["reaches"].as_array().unwrap().iter().any(|r| r == "Gmail, read only"), "{g}");
    assert!(g["expires"].is_string(), "testing-mode expiry is shown");

    let mail = call(&rt, "mcp__google__gmail_search", json!({"query": "invoice"})).await;
    assert!(mail.contains("Invoice 42"), "{mail}");
    let read = call(&rt, "mcp__google__gmail_read", json!({"id": "m1"})).await;
    assert!(read.contains("by Friday"), "{read}");
    let events = call(&rt, "mcp__google__calendar_events", json!({})).await;
    assert!(events.contains("Standup"), "{events}");
    let saved = call(&rt, "mcp__google__drive_save", json!({"name": "plan.md", "content": "# Plan"})).await;
    assert!(saved.contains("Saved plan.md"), "{saved}");

    // No token is ever stored or logged in the clear.
    drop(rt);
    let (rt, mut rx) = runtime(&dir, &fake.base);
    let bytes = std::fs::read(dir.path().join("oscar.sqlite")).unwrap();
    let wal = std::fs::read(dir.path().join("oscar.sqlite-wal")).unwrap_or_default();
    for b in [bytes, wal] {
        assert!(!b.windows(4).any(|w| w == b"tok_"), "a token was stored in the clear");
    }
    rt.start_mcp().await;

    // Google ends the sign-in (testing mode, 7 days): OSCAR says to connect again.
    reqwest::Client::new().post(format!("{}/expire-all", fake.base)).send().await.unwrap();
    let tool = rt.mcp.tool("mcp__google__gmail_search").unwrap();
    let lapsed = rt.mcp.call(&tool, Map::new(), &CancellationToken::new()).await.unwrap();
    let said = serde_json::to_string(&lapsed.content).unwrap();
    assert!(said.contains("Connect again"), "{said}");
    let g = connection(&act(&rt, "connections", Value::Null).await.unwrap(), "google");
    assert_eq!(g["state"], "expired", "{g}");

    // Connecting again works, and revoking tells Google and forgets everything.
    act(&rt, "connectAccount", json!({"kind": "google"})).await.unwrap();
    assert_eq!(signed(&mut rx).await["state"], "connected");
    common::started(&rt, "google", 10).await;
    let list = act(&rt, "revokeConnection", json!("google")).await.unwrap();
    assert!(connection(&list, "google").is_null(), "{list}");
    assert!(rt.mcp.tool("mcp__google__gmail_search").is_none());
    let stats: Value = reqwest::get(format!("{}/stats", fake.base)).await.unwrap().json().await.unwrap();
    assert_eq!(stats["revoked"], 1);
    assert_eq!(stats["pkceFailed"], 0);
}

#[tokio::test]
async fn an_mcp_server_that_signs_in_is_discovered_registered_and_used() {
    let fake = fake();
    let dir = tempfile::tempdir().unwrap();
    let (rt, mut rx) = runtime(&dir, &fake.base);
    act(&rt, "connectAccount", json!({"kind": "mcp", "url": format!("{}/mcp", fake.base), "name": "fakeauth"}))
        .await
        .unwrap();
    let done = signed(&mut rx).await;
    assert_eq!(done["state"], "connected", "{done}");
    common::started(&rt, "fakeauth", 10).await;
    assert_eq!(call(&rt, "mcp__fakeauth__whoami", json!({})).await.contains("hello owner"), true);

    let c = connection(&act(&rt, "connections", Value::Null).await.unwrap(), "fakeauth");
    assert_eq!(c["kind"], "mcp");
    assert_eq!(c["state"], "connected", "{c}");
    // A server's own "read only" hint is not trusted: the gate asks.
    assert_eq!(c["trust"], json!(["Asks before changing", "Never deletes"]));
    let stats: Value = reqwest::get(format!("{}/stats", fake.base)).await.unwrap().json().await.unwrap();
    assert_eq!(stats["registered"], 1, "registered itself (DCR)");

    // After a restart the sealed sign-in still works.
    drop(rt);
    let (rt, _rx) = runtime(&dir, &fake.base);
    rt.start_mcp().await;
    assert!(call(&rt, "mcp__fakeauth__whoami", json!({})).await.contains("hello owner"));
    let bytes = std::fs::read(dir.path().join("oscar.sqlite")).unwrap();
    assert!(!bytes.windows(4).any(|w| w == b"tok_"));
}

#[tokio::test]
async fn one_sign_in_at_a_time_and_it_can_be_cancelled() {
    let dir = tempfile::tempdir().unwrap();
    // Nobody follows this page, so the sign-in waits until cancelled.
    std::fs::write(dir.path().join(".env.local"), "OSCAR_GOOGLE_BASE=http://127.0.0.1:9\n").unwrap();
    let (tx, mut rx) = mpsc::unbounded_channel();
    let rt = Runtime::open(dir.path(), &dir.path().join("oscar.sqlite"), move |e| {
        let v = serde_json::to_value(&e).unwrap();
        if v["type"] == "sign-in" {
            let _ = tx.send(v);
        }
    })
    .unwrap();
    act(&rt, "setGoogleClient", json!({"id": "c", "secret": "s"})).await.unwrap();
    act(&rt, "connectAccount", json!({"kind": "google"})).await.unwrap();
    let waiting = rx.recv().await.unwrap();
    assert_eq!(waiting["state"], "waiting");
    let url = waiting["url"].as_str().unwrap();
    assert!(url.contains("code_challenge_method=S256") && url.contains("access_type=offline"), "{url}");
    assert!(!url.contains("fake-secret") && !url.contains("client_secret"));
    let second = act(&rt, "connectAccount", json!({"kind": "google"})).await;
    assert!(second.unwrap_err().to_string().contains("Finish connecting"));
    act(&rt, "cancelSignIn", Value::Null).await.unwrap();
    let ended = rx.recv().await.unwrap();
    assert_eq!(ended["state"], "failed");

    // A server can't sign in under a name that is already something else.
    let taken = act(&rt, "connectAccount", json!({"kind": "mcp", "url": "https://mcp.google.com/mcp"})).await;
    assert!(taken.unwrap_err().to_string().contains("another name"));
}
