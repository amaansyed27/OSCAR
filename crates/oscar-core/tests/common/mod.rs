//! Shared helpers. Everything runs in a temporary directory.
#![allow(dead_code)]
use oscar_core::{
    domain::*,
    runtime::Runtime,
    store::{NewMemory, Store},
};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    sync::{Arc, Mutex},
};
use tempfile::TempDir;

pub fn fresh() -> (TempDir, Store) {
    let d = tempfile::tempdir().unwrap();
    let s = Store::open(&d.path().join("oscar.sqlite")).unwrap();
    (d, s)
}
pub fn user(s: &Store, text: &str) -> i64 {
    s.add(Role::User, text, MessageStatus::Complete).unwrap()
}
pub fn reply(s: &Store, text: &str) -> i64 {
    s.add(Role::Assistant, text, MessageStatus::Complete)
        .unwrap()
}
pub fn new(key: &str, quote: &str, source: i64, value: &str) -> NewMemory {
    NewMemory {
        key: key.into(),
        quote: quote.into(),
        source,
        value: (!value.is_empty()).then(|| value.into()),
        ..Default::default()
    }
}
/// The owner states a fact and OSCAR keeps it.
pub fn learn(s: &Store, key: &str, quote: &str, value: &str) -> i64 {
    let id = user(s, quote);
    s.save_memory(&new(key, quote, id, value)).unwrap()
}
pub fn correct(s: &Store, key: &str, old: i64, quote: &str, value: &str) -> i64 {
    let id = user(s, quote);
    let mut m = new(key, quote, id, value);
    m.replaces = Some(old);
    s.save_memory(&m).unwrap()
}
/// Pushes everything so far out of the recent window.
pub fn bury(s: &Store) {
    for i in 0..60 {
        let text = format!("Filler exchange {i}.");
        if i % 2 == 0 {
            user(s, &text);
        } else {
            reply(s, &text);
        }
    }
    s.set("context_start", 10_000).unwrap();
}
/// Everything OSCAR would bring to this question, as the model would see it.
pub fn recall(s: &Store, question: &str) -> String {
    serde_json::to_string(&s.context(question, 6000).unwrap()).unwrap()
}
/// Waits for a saved MCP server to finish starting; returns its status.
pub async fn started(rt: &Runtime, name: &str, seconds: u64) -> Value {
    let action = || oscar_core::action::Action::decode("mcpServers", Value::Null).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(seconds);
    loop {
        let overview = rt.act(action()).await.unwrap();
        let status = overview["status"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["name"] == name)
            .cloned()
            .unwrap_or(Value::Null);
        if status["state"] != "connecting" || std::time::Instant::now() > deadline {
            return status;
        }
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
    }
}
pub fn runtime(d: &TempDir) -> Arc<Runtime> {
    // Test runs use each provider's key 1 only, never the owner's key 2 (dev-only slots). Set in
    // this test's own loader file, not the process: every test shares one process now.
    let env = d.path().join(".env.local");
    let mut file = std::fs::OpenOptions::new().create(true).append(true).open(&env).unwrap();
    writeln!(file, "\nOSCAR_KEY_SLOT=1").unwrap();
    Runtime::open(d.path(), &d.path().join("oscar.sqlite"), |_| {}).unwrap()
}

/// A provider on loopback. `answer` sees each request body and returns the reply text.
pub struct Fixture {
    pub requests: Arc<Mutex<Vec<Value>>>,
    pub dir: TempDir,
}
impl Fixture {
    pub fn new(answer: impl Fn(&Value) -> String + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let requests = Arc::new(Mutex::new(vec![]));
        let seen = requests.clone();
        std::thread::spawn(move || {
            for socket in listener.incoming() {
                let mut socket = socket.unwrap();
                let Some(request) = read_request(&mut socket) else {
                    continue;
                };
                seen.lock().unwrap().push(request.clone());
                let text = answer(&request);
                // An answer of "LIMIT n" is a rate limit asking for n seconds.
                if let Some(seconds) = text.strip_prefix("LIMIT ") {
                    let _ = write!(
                        socket,
                        "HTTP/1.1 429 Too Many Requests\r\nRetry-After: {seconds}\r\nContent-Length: 2\r\nConnection: close\r\n\r\n{{}}"
                    );
                    continue;
                }
                // "TPD n" answers as Groq does when a daily token limit is spent (n seconds).
                if let Some(seconds) = text.strip_prefix("TPD ") {
                    let body = json!({"error": {"message": "Rate limit reached for model `fixture` in organization `org_01fixturefixture` service tier `on_demand` on tokens per day (TPD): Limit 100000, Used 99990, Requested 500. Please try again in 7m2.5s.", "type": "tokens", "code": "rate_limit_exceeded"}}).to_string();
                    let _ = write!(
                        socket,
                        "HTTP/1.1 429 Too Many Requests\r\nretry-after: {seconds}\r\nx-ratelimit-remaining-tokens: 5000\r\nx-ratelimit-remaining-requests: 900\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    continue;
                }
                // "STATUS n" answers with that HTTP status and an empty body (a 502, say).
                if let Some(code) = text.strip_prefix("STATUS ") {
                    let _ = write!(
                        socket,
                        "HTTP/1.1 {code} Error
Content-Length: 2
Connection: close

{{}}"
                    );
                    continue;
                }
                // "CUT" promises a stream, then hangs up before any of it arrives.
                if text == "CUT" {
                    let _ = write!(
                        socket,
                        "HTTP/1.1 200 OK
Content-Type: text/event-stream
Content-Length: 500
Connection: close

data: "
                    );
                    continue;
                }
                // An answer of "BREAK reason" streams a provider error event and nothing else.
                if let Some(reason) = text.strip_prefix("BREAK ") {
                    let body = format!(
                        "data: {}\n\n",
                        json!({"error":{"message":reason,"type":"server_error"}})
                    );
                    let _ = write!(
                        socket,
                        "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    continue;
                }
                // "FORBID message" answers 403 with that message (a model the key can't reach,
                // credits used up, or a dead key).
                if let Some(message) = text.strip_prefix("FORBID ") {
                    let body = json!({"error": {"message": message}}).to_string();
                    let _ = write!(
                        socket,
                        "HTTP/1.1 403 Forbidden
Content-Type: application/json
Content-Length: {}
Connection: close

{body}",
                        body.len()
                    );
                    continue;
                }
                // "REFUSE message" answers 400 with that message, as a provider refusing a parameter.
                if let Some(message) = text.strip_prefix("REFUSE ") {
                    let body = json!({"error": {"message": message, "type": "invalid_request_error"}}).to_string();
                    let _ = write!(
                        socket,
                        "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    continue;
                }
                // "RAW " before a JSON body sends just that body (a model list, say).
                if let Some(body) = text.strip_prefix("RAW ") {
                    let _ = write!(
                        socket,
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    );
                    continue;
                }
                // "SILENT " before an answer streams it without usage, as some providers do.
                let (text, usage) = match text.strip_prefix("SILENT ") {
                    Some(rest) => (rest.to_string(), Value::Null),
                    None => (text, json!({"prompt_tokens":42,"completion_tokens":3})),
                };
                // An answer of {"call": name, "arguments": {...}} streams as a tool call.
                let call: Option<Value> = serde_json::from_str::<Value>(&text)
                    .ok()
                    .filter(|v| v["call"].is_string());
                let body = if let (true, Some(call)) = (request["stream"] == true, &call) {
                    format!(
                        "data: {}\n\ndata: {}\n\ndata: [DONE]\n\n",
                        json!({"choices":[{"delta":{"tool_calls":[{"index":0,"id":"call_1","function":{"name":call["call"],"arguments":call["arguments"].to_string()}}]},"finish_reason":null}]}),
                        json!({"choices":[{"delta":{},"finish_reason":"tool_calls"}],"usage":usage})
                    )
                } else if request["stream"] == true {
                    format!(
                        "data: {}\n\ndata: {}\n\ndata: [DONE]\n\n",
                        json!({"choices":[{"delta":{"content":text},"finish_reason":null}]}),
                        json!({"choices":[{"delta":{},"finish_reason":"stop"}],"usage":usage})
                    )
                } else {
                    json!({"choices":[{"message":{"content":text},"finish_reason":"stop"}]})
                        .to_string()
                };
                // A GET is a web page.
                let kind = if request["get"].is_string() { "Content-Type: text/html\r\n" } else { "" };
                let _ = write!(
                    socket,
                    "HTTP/1.1 200 OK\r\n{kind}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join(".env.local"),
            format!("OSCAR_FIXTURE_ENDPOINT=http://127.0.0.1:{port}/v1\n"),
        )
        .unwrap();
        Self { requests, dir }
    }
    pub fn runtime(&self) -> Arc<Runtime> {
        runtime(&self.dir)
    }
}

fn read_request(socket: &mut TcpStream) -> Option<Value> {
    let mut bytes = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = socket.read(&mut buf).ok()?;
        if n == 0 {
            return None;
        }
        bytes.extend_from_slice(&buf[..n]);
        let Some(at) = bytes.windows(4).position(|w| w == b"\r\n\r\n") else {
            continue;
        };
        let length: usize = String::from_utf8_lossy(&bytes[..at])
            .lines()
            .find_map(|l| {
                l.to_lowercase()
                    .strip_prefix("content-length:")?
                    .trim()
                    .parse()
                    .ok()
            })
            .unwrap_or(0);
        if bytes.len() >= at + 4 + length {
            // A GET (a watched page) is seen as {"get": "/path"}.
            if length == 0 {
                let head = String::from_utf8_lossy(&bytes[..at]).to_string();
                let path = head.split_whitespace().nth(1).unwrap_or("/").to_owned();
                return Some(json!({ "get": path }));
            }
            return serde_json::from_slice(&bytes[at + 4..]).ok();
        }
    }
}

/// The core runs one check per provider id at a time, process-wide: tests that check the same
/// provider take this first.
#[allow(dead_code)]
pub static ONE_CHECK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Live tests' default models: Gemini's cheapest two, which have generous free limits.
pub const LIVE_CHAIN: [&str; 2] = ["gemini::gemini-4-hydrogen", "gemini::gemini-3.5-flash-lite"];
/// After Gemini: this many of OpenRouter's best free models, then Groq.
const OPENROUTER_TRIES: usize = 3;
const GROQ_LAST: &str = "groq::openai/gpt-oss-120b";

/// The first model in `chain` that `probe` says answered. Each one passed over is printed with
/// why (a rate limit, say), and so is the one used, so a live run says what it ran on.
pub async fn first_answering<F, Fut>(chain: &[String], mut probe: F) -> Option<String>
where
    F: FnMut(String) -> Fut,
    Fut: std::future::Future<Output = anyhow::Result<()>>,
{
    for model in chain {
        match probe(model.clone()).await {
            Ok(()) => {
                println!("live model: {model}");
                return Some(model.clone());
            }
            Err(e) => println!("live model: passed over {model}: {}", e.to_string().lines().next().unwrap_or("")),
        }
    }
    None
}

/// One word back from exactly this model through OSCAR's own adapters (no fallback of its own).
pub async fn probe(rt: &Runtime, model: &str) -> anyhow::Result<()> {
    let (targets, _) = rt.platform.targets(model, "ready", false, false, None)?;
    let target = targets.into_iter().find(|t| t.spec.id == model).ok_or_else(|| anyhow::anyhow!("not offered"))?;
    let ask = json!([{"role": "user", "content": "Reply with the single word: ready"}]);
    let cancel = tokio_util::sync::CancellationToken::new();
    oscar_core::providers::adapters::stream(&rt.platform, &[target], ask, &cancel, |_, _| Ok(())).await?;
    Ok(())
}

/// The model a live test runs on, free only and on key slot 1 (the caller sets it): Gemini
/// Hydrogen, then Flash-Lite, then OpenRouter's best free models, then Groq, each tried with
/// one word. OSCAR_LIVE_MODEL pins one with no fallback. A test about one provider pins that
/// provider itself and doesn't call this. Marks the keys free accounts in the test's database.
pub async fn live_model(rt: &Runtime) -> String {
    let free = json!({"id": "environment", "free_account": true});
    rt.act(oscar_core::action::Action::decode("credentialAction", free).unwrap()).await.unwrap();
    let chosen = match std::env::var("OSCAR_LIVE_MODEL") {
        Ok(pinned) => {
            let _ = rt.platform.discover(pinned.split("::").next().unwrap_or(""), None).await;
            println!("live model: {pinned} (pinned)");
            pinned
        }
        Err(_) => chain_pick(rt).await,
    };
    let provider = chosen.split("::").next().unwrap().to_string();
    let settings = json!({"model": chosen, "background_providers": [provider]});
    rt.act(oscar_core::action::Action::decode("setSettings", settings).unwrap()).await.unwrap();
    chosen
}

async fn chain_pick(rt: &Runtime) -> String {
    for provider in ["gemini", "openrouter", "groq"] {
        let _ = rt.platform.discover(provider, None).await;
    }
    let listed = rt.platform.models(None).unwrap_or_default();
    // Never a paid model: only what costs nothing through these keys.
    let free_here = |id: &str| listed.iter().any(|m| m.spec.id == id && m.free_here);
    let mut openrouter: Vec<_> = listed.iter().filter(|m| m.spec.provider == "openrouter" && m.free_here).collect();
    openrouter.sort_by(|a, b| b.spec.quality.unwrap_or(0.).total_cmp(&a.spec.quality.unwrap_or(0.)));
    let chain: Vec<String> = LIVE_CHAIN
        .iter()
        .map(|m| m.to_string())
        .chain(openrouter.iter().take(OPENROUTER_TRIES).map(|m| m.spec.id.clone()))
        .chain([GROQ_LAST.to_string()])
        .filter(|m| free_here(m))
        .collect();
    println!("live chain: {chain:?}");
    first_answering(&chain, |m| async move {
        let r = probe(rt, &m).await;
        if r.is_err() {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await; // throttle
        }
        r
    })
    .await
    .expect("no free model answered; see the lines above")
}
