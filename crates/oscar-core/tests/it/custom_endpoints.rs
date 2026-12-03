//! The owner's own endpoints ("Your own endpoint"): add one by URL and protocol, list its
//! models, keep the ones picked or added by ID, get a reply, edit it, delete it. Against a
//! mock OpenAI-compatible server on 127.0.0.1. No real keys, no paid inference.
use crate::common;
use common::*;
use oscar_core::{action::Action, runtime::Runtime};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
};

/// What the mock saw: method, path and the Authorization header.
type Seen = Arc<Mutex<Vec<(String, String, String)>>>;

/// A local model server: GET /v1/models lists three models; POST /v1/chat/completions
/// streams "local says hi".
fn server() -> (String, Seen) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}/v1", listener.local_addr().unwrap().port());
    let seen: Seen = Arc::new(Mutex::new(vec![]));
    let log = seen.clone();
    std::thread::spawn(move || {
        for socket in listener.incoming() {
            let mut socket = socket.unwrap();
            let mut bytes = vec![];
            let mut buf = [0u8; 8192];
            let (head, body) = loop {
                let n = socket.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    break (String::new(), String::new());
                }
                bytes.extend_from_slice(&buf[..n]);
                let Some(at) = bytes.windows(4).position(|w| w == b"\r\n\r\n") else { continue };
                let head = String::from_utf8_lossy(&bytes[..at]).to_string();
                let length: usize = head.lines().find_map(|l| l.to_lowercase().strip_prefix("content-length:")?.trim().parse().ok()).unwrap_or(0);
                if bytes.len() >= at + 4 + length {
                    break (head, String::from_utf8_lossy(&bytes[at + 4..at + 4 + length]).to_string());
                }
            };
            let mut words = head.split_whitespace();
            let (method, path) = (words.next().unwrap_or("").to_owned(), words.next().unwrap_or("").to_owned());
            let auth = head.lines().find_map(|l| l.to_lowercase().starts_with("authorization:").then(|| l[14..].trim().to_owned())).unwrap_or_default();
            log.lock().unwrap().push((method.clone(), path.clone(), auth));
            let (kind, reply) = if path.ends_with("/models") {
                ("application/json", json!({"object":"list","data":[{"id":"local-a","context_length":32768},{"id":"local-b"},{"id":"embed-x","output_modalities":["embedding"]}]}).to_string())
            } else {
                let stream = serde_json::from_str::<Value>(&body).map(|v| v["stream"] == true).unwrap_or(false);
                if stream {
                    ("text/event-stream", format!(
                        "data: {}\n\ndata: {}\n\ndata: [DONE]\n\n",
                        json!({"choices":[{"delta":{"content":"local says hi"},"finish_reason":null}]}),
                        json!({"choices":[{"delta":{},"finish_reason":"stop"}],"usage":{"prompt_tokens":9,"completion_tokens":3}})
                    ))
                } else {
                    ("application/json", json!({"choices":[{"message":{"content":"local says hi"},"finish_reason":"stop"}],"usage":{"prompt_tokens":9,"completion_tokens":3}}).to_string())
                }
            };
            let _ = write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len());
        }
    });
    (base, seen)
}

async fn act(rt: &Runtime, name: &str, arg: Value) -> anyhow::Result<Value> {
    rt.act(Action::decode(name, arg)?).await
}

#[tokio::test(flavor = "multi_thread")]
async fn a_local_endpoint_is_added_listed_picked_answers_edited_and_deleted() {
    let (base, seen) = server();
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);

    // Add: a name, a base URL, a protocol, no key (a server on this computer).
    let p = act(&rt, "saveProvider", json!({"name": "Home server", "base": format!("{base}/"), "protocol": "openai", "auth": "none"})).await.unwrap();
    let id = p["id"].as_str().unwrap().to_owned();
    assert!(id.starts_with("custom-") && id.len() > 20, "{id}");
    assert_eq!(p["base"], base, "the trailing slash goes");

    // Fetch available models: chat models only, nothing kept yet.
    let listed = act(&rt, "listModels", json!({"provider": id})).await.unwrap();
    let names: Vec<&str> = listed.as_array().unwrap().iter().map(|m| m["model"].as_str().unwrap()).collect();
    assert_eq!(names, ["local-a", "local-b"], "the embedding model is left out");
    assert_eq!(listed[0]["context"], 32768);
    assert_eq!(act(&rt, "cloudModels", json!({"provider": id})).await.unwrap().as_array().unwrap().len(), 0);
    assert!(seen.lock().unwrap().iter().all(|(_, _, auth)| auth.is_empty()), "no key, no Authorization header");

    // Pick one from the list and add one by ID, each with an optional context window.
    act(&rt, "setCustomModels", json!({"provider": id, "models": [{"model": "local-a", "context": 32768}, {"model": "my-finetune", "context": 8192}]})).await.unwrap();
    let models = act(&rt, "cloudModels", json!({"provider": id})).await.unwrap();
    let models = models.as_array().unwrap();
    assert_eq!(models.len(), 2);
    let a = models.iter().find(|m| m["model"] == "local-a").unwrap();
    assert_eq!(a["context"], 32768);
    assert_eq!((a["input_price"].as_f64(), a["free_here"].as_bool()), (Some(0.), Some(true)), "a server on this computer costs nothing");
    assert!(act(&rt, "setCustomModels", json!({"provider": id, "models": [{"model": "x", "context": 10}]})).await.is_err(), "a context window under 2048 is refused");

    // One reply, then a check that marks the models that answer.
    let model = format!("{id}::local-a");
    let reply = act(&rt, "testConnection", json!({"model": model, "allowBillable": true})).await.unwrap();
    assert_eq!(reply["success"], true, "{reply}");
    let check = act(&rt, "checkEndpoint", json!(id)).await.unwrap();
    assert_eq!(check["works"], 2, "{check}");
    let verified = act(&rt, "cloudModels", json!({"provider": id})).await.unwrap();
    assert!(verified.as_array().unwrap().iter().all(|m| m["verified"] == true));
    // A model the owner picked is a model the router can pick.
    act(&rt, "setSettings", json!({"model": model})).await.unwrap();

    // A relisting (as after a new key) keeps the owner's picks.
    act(&rt, "discoverModels", json!({"provider": id})).await.unwrap();
    assert_eq!(act(&rt, "cloudModels", json!({"provider": id})).await.unwrap().as_array().unwrap().len(), 2);

    // Edit: rename; drop a model; then add a key, which goes as a Bearer token.
    let renamed = act(&rt, "saveProvider", json!({"id": id, "name": "Desk GPU", "base": base, "protocol": "openai", "auth": "none"})).await.unwrap();
    assert_eq!(renamed["name"], "Desk GPU");
    act(&rt, "setCustomModels", json!({"provider": id, "models": [{"model": "local-a", "context": 32768}]})).await.unwrap();
    assert_eq!(act(&rt, "cloudModels", json!({"provider": id})).await.unwrap().as_array().unwrap().len(), 1);
    act(&rt, "saveCredential", json!({"provider": id, "secret": "test-key-not-real-0001", "nickname": "Desk key"})).await.unwrap();
    act(&rt, "saveProvider", json!({"id": id, "name": "Desk GPU", "base": base, "protocol": "openai"})).await.unwrap();
    act(&rt, "listModels", json!({"provider": id})).await.unwrap();
    assert!(seen.lock().unwrap().iter().any(|(_, path, auth)| path.ends_with("/models") && auth == "Bearer test-key-not-real-0001"));

    // Delete: the endpoint, its models and its key are gone.
    act(&rt, "removeProvider", json!(id)).await.unwrap();
    let providers = act(&rt, "cloudProviders", Value::Null).await.unwrap();
    assert!(!providers.as_array().unwrap().iter().any(|p| p["id"] == id));
    assert_eq!(act(&rt, "cloudModels", json!({"provider": id})).await.unwrap().as_array().unwrap().len(), 0);
}

#[tokio::test(flavor = "multi_thread")]
async fn only_the_owners_own_endpoints_reach_this_computer_and_only_they_can_be_deleted() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    // Another machine on the network stays blocked, as do credentials in the URL.
    for base in ["http://192.168.1.20:1234/v1", "http://user:pw@localhost:1234/v1", "http://localhost:1234/v1?k=1"] {
        assert!(act(&rt, "saveProvider", json!({"name": "LAN", "base": base, "protocol": "openai"})).await.is_err(), "{base}");
    }
    // A shipped provider can't be pointed at this computer or deleted.
    assert!(act(&rt, "saveProvider", json!({"id": "groq", "name": "Groq", "base": "http://127.0.0.1:9/v1", "protocol": "openai"})).await.is_err());
    assert!(act(&rt, "removeProvider", json!("groq")).await.is_err());
    // A name is needed, and the old empty templates are gone.
    assert!(act(&rt, "saveProvider", json!({"name": " ", "base": "https://api.example.com/v1", "protocol": "openai"})).await.is_err());
    let providers = act(&rt, "cloudProviders", Value::Null).await.unwrap();
    assert!(!providers.as_array().unwrap().iter().any(|p| p["id"] == "custom-openai" || p["id"] == "custom-anthropic"));
    // A cloud endpoint is fine; Anthropic Messages gets its own key header by default.
    let p = act(&rt, "saveProvider", json!({"name": "Proxy", "base": "https://llm.example.com/v1", "protocol": "anthropic"})).await.unwrap();
    assert_eq!(p["auth"], "anthropic-key");
}
