//! Thinking levels for any provider, custom ones included: the owner's own setting wins; a
//! listing that names reasoning is read; otherwise the protocol's usual field is a guess that
//! the model check's one call confirms, leaves unconfirmed or drops. Against mock
//! OpenAI-compatible servers on 127.0.0.1 that take, refuse or ignore `reasoning_effort`.
use crate::common::*;
use oscar_core::{action::Action, providers::{levels, Protocol}, runtime::Runtime, store::Store};
use serde_json::{json, Value};
use std::{
    io::{Read, Write},
    net::TcpListener,
    sync::{Arc, Mutex},
};

#[derive(Clone, Copy)]
enum Server {
    /// Takes reasoning_effort and thinks: reasoning text and reasoning tokens come back.
    Takes,
    /// 400 naming the field, as servers that don't know it do.
    Refuses,
    /// Takes the request and says nothing about thinking.
    Ignores,
}

type Bodies = Arc<Mutex<Vec<Value>>>;

/// GET /models lists `listing`; chat completions answer as `kind` says.
fn server(kind: Server, listing: Value) -> (String, Bodies) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://127.0.0.1:{}/v1", listener.local_addr().unwrap().port());
    let bodies: Bodies = Arc::new(Mutex::new(vec![]));
    let seen = bodies.clone();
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
            let path = head.split_whitespace().nth(1).unwrap_or("").to_owned();
            if path.ends_with("/models") {
                let reply = listing.to_string();
                let _ = write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len());
                continue;
            }
            let request: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
            seen.lock().unwrap().push(request.clone());
            let asked = !request["reasoning_effort"].is_null();
            if matches!(kind, Server::Refuses) && asked {
                let reply = json!({"error": {"message": "Unrecognized request argument supplied: reasoning_effort", "type": "invalid_request_error"}}).to_string();
                let _ = write!(socket, "HTTP/1.1 400 Bad Request\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len());
                continue;
            }
            let thinks = matches!(kind, Server::Takes) && asked;
            let mut events = vec![];
            if thinks {
                events.push(json!({"choices":[{"delta":{"reasoning_content":"Short thought."},"finish_reason":null}]}));
            }
            events.push(json!({"choices":[{"delta":{"content":"ready"},"finish_reason":null}]}));
            let usage = if thinks {
                json!({"prompt_tokens":9,"completion_tokens":5,"completion_tokens_details":{"reasoning_tokens":4}})
            } else {
                json!({"prompt_tokens":9,"completion_tokens":1})
            };
            events.push(json!({"choices":[{"delta":{},"finish_reason":"stop"}],"usage":usage}));
            let reply: String = events.iter().map(|e| format!("data: {e}\n\n")).collect::<String>() + "data: [DONE]\n\n";
            let _ = write!(socket, "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len());
        }
    });
    (base, bodies)
}

async fn act(rt: &Runtime, name: &str, arg: Value) -> anyhow::Result<Value> {
    rt.act(Action::decode(name, arg)?).await
}
/// Adds a local endpoint (no key) and returns its id.
async fn endpoint(rt: &Runtime, base: &str, protocol: &str) -> String {
    let p = act(rt, "saveProvider", json!({"name": "Mock", "base": base, "protocol": protocol, "auth": "none"})).await.unwrap();
    p["id"].as_str().unwrap().to_owned()
}
async fn model(rt: &Runtime, id: &str) -> Value {
    let all = act(rt, "cloudModels", json!({"provider": id})).await.unwrap();
    all.as_array().unwrap().first().cloned().unwrap_or(Value::Null)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_custom_endpoints_guess_is_confirmed_left_unconfirmed_or_dropped_by_the_check() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    let listing = json!({"data": [{"id": "m"}]});
    for (kind, source, kept) in [(Server::Takes, "confirmed", true), (Server::Ignores, "unconfirmed", true), (Server::Refuses, "refused", false)] {
        let (base, bodies) = server(kind, listing.clone());
        let id = endpoint(&rt, &base, "openai").await;
        act(&rt, "setCustomModels", json!({"provider": id, "models": [{"model": "m"}]})).await.unwrap();
        // The guess: OpenAI-compatible servers take reasoning_effort low / medium / high.
        let before = model(&rt, &id).await;
        assert_eq!(before["reasoning"], json!(["low", "medium", "high"]), "{before}");
        assert_eq!(before["reasoning_parameter"], "reasoning_effort");
        assert_eq!(before["levels_source"], "guess");

        // The check's own call carries the field at low: no extra request when it's taken.
        let report = act(&rt, "checkEndpoint", json!(id)).await.unwrap();
        assert_eq!(report["works"], 1, "the model is still checked: {report}");
        let sent = bodies.lock().unwrap().clone();
        assert_eq!(sent[0]["reasoning_effort"], "low", "{sent:?}");
        if kept {
            assert_eq!(sent.len(), 1, "one call: {sent:?}");
        } else {
            assert_eq!(sent.len(), 2, "refused, then asked again without the field: {sent:?}");
            assert!(sent[1]["reasoning_effort"].is_null());
        }
        let after = model(&rt, &id).await;
        assert_eq!(after["levels_source"], source, "{after}");
        assert_eq!(after["reasoning"].as_array().unwrap().len(), if kept { 3 } else { 0 }, "{after}");
        let thinking = after["checks"].as_array().unwrap().iter().find(|c| c["probe"] == "thinking").cloned().unwrap();
        assert_eq!(thinking["status"], if kept { "works" } else { "unsupported" }, "the outcome is recorded with the check: {thinking}");

        // A guess that was settled stays settled on the next check and at start.
        bodies.lock().unwrap().clear();
        act(&rt, "checkEndpoint", json!(id)).await.unwrap();
        if !kept {
            assert!(bodies.lock().unwrap()[0]["reasoning_effort"].is_null(), "a refused field isn't sent again");
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn the_owners_custom_levels_win_and_are_sent_as_chosen() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    let (base, bodies) = server(Server::Takes, json!({"data": [{"id": "m"}]}));
    let id = endpoint(&rt, &base, "openai").await;
    // Set while adding the endpoint: named levels and the field that carries them.
    act(&rt, "setCustomModels", json!({"provider": id, "models": [{"model": "m", "context": 32768, "thinking": {"mode": "custom", "levels": ["fast", "deep"], "field": "reasoning_effort"}}]})).await.unwrap();
    let m = model(&rt, &id).await;
    assert_eq!(m["reasoning"], json!(["fast", "deep"]), "{m}");
    assert_eq!(m["reasoning_parameter"], "field:reasoning_effort");
    assert_eq!(m["levels_source"], "hand");
    assert_eq!(m["thinking"]["mode"], "custom", "editing the endpoint shows the saved setting");

    act(&rt, "setSettings", json!({"model": m["id"], "reasoning": "deep"})).await.unwrap();
    let sent = act(&rt, "send", json!({"text": "Hello"})).await.unwrap();
    assert_eq!(sent["assistant"]["content"], "ready", "{sent}");
    assert_eq!(bodies.lock().unwrap().last().unwrap()["reasoning_effort"], "deep");

    // A JSON path, switched on or off.
    act(&rt, "setThinking", json!({"id": m["id"], "thinking": {"mode": "custom", "levels": ["off", "on"], "field": "chat_template_kwargs.thinking"}})).await.unwrap();
    act(&rt, "setSettings", json!({"model": m["id"], "reasoning": "on"})).await.unwrap();
    act(&rt, "send", json!({"text": "Again"})).await.unwrap();
    let last = bodies.lock().unwrap().last().cloned().unwrap();
    assert_eq!(last["chat_template_kwargs"]["thinking"], true, "{last}");
    assert!(last["reasoning_effort"].is_null());

    // Bad settings are refused, not saved: a field OSCAR itself sends, odd level names.
    for bad in [json!({"mode": "custom", "levels": ["x"], "field": "messages"}), json!({"mode": "custom", "levels": ["a b"], "field": "effort"}), json!({"mode": "loud"})] {
        assert!(act(&rt, "setThinking", json!({"id": m["id"], "thinking": bad})).await.is_err(), "{bad}");
    }

    // None turns levels off; the check doesn't override the owner either.
    act(&rt, "setThinking", json!({"id": m["id"], "thinking": {"mode": "none"}})).await.unwrap();
    assert_eq!(model(&rt, &id).await["reasoning"], json!([]));
    act(&rt, "checkEndpoint", json!(id)).await.unwrap();
    assert_eq!(model(&rt, &id).await["levels_source"], "hand");

    // Automatic again (saving the endpoint with no setting) hands it back to the guess.
    act(&rt, "setCustomModels", json!({"provider": id, "models": [{"model": "m"}]})).await.unwrap();
    let back = model(&rt, &id).await;
    assert_eq!(back["reasoning"], json!(["low", "medium", "high"]), "{back}");
    assert_eq!(back["levels_source"], "guess");
    assert!(back["thinking"].is_null());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hand_setting_survives_a_refusal_at_chat_time() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    let (base, bodies) = server(Server::Refuses, json!({"data": []}));
    let id = endpoint(&rt, &base, "openai").await;
    act(&rt, "setCustomModels", json!({"provider": id, "models": [{"model": "m", "context": 32768, "thinking": {"mode": "lmh"}}]})).await.unwrap();
    let m = model(&rt, &id).await;
    act(&rt, "setSettings", json!({"model": m["id"], "reasoning": "high"})).await.unwrap();
    let sent = act(&rt, "send", json!({"text": "Hello"})).await.unwrap();
    assert_eq!(sent["assistant"]["content"], "ready", "the turn is asked again without a level: {sent}");
    assert_eq!(bodies.lock().unwrap().len(), 2);
    assert_eq!(model(&rt, &id).await["reasoning"], json!(["low", "medium", "high"]), "the owner's levels stay");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_listing_that_names_reasoning_is_read_before_any_guess() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    let listing = json!({"data": [
        {"id": "efforts", "reasoning": {"supported_efforts": ["none", "low", "high"]}},
        {"id": "flagged", "supported_parameters": ["tools", "reasoning"]},
        {"id": "plain"},
    ]});
    let (base, _) = server(Server::Ignores, listing);
    let id = endpoint(&rt, &base, "openai").await;
    let listed = act(&rt, "listModels", json!({"provider": id})).await.unwrap();
    let of = |name: &str| listed.as_array().unwrap().iter().find(|m| m["model"] == name).cloned().unwrap();
    assert_eq!(of("efforts")["reasoning"], json!(["low", "high"]), "{listed}");
    assert_eq!(of("efforts")["levels_source"], "listed");
    assert_eq!(of("flagged")["reasoning"], json!(["low", "medium", "high"]));
    assert_eq!(of("flagged")["levels_source"], "listed");
    assert_eq!(of("plain")["levels_source"], "guess");
}

#[test]
fn each_protocol_has_its_own_usual_field_and_described_providers_get_no_guess() {
    let g = |p: &str, protocol| levels::guess(p, protocol).map(|(l, f)| (l.join(","), f));
    assert_eq!(g("custom-x", Protocol::OpenAi), Some(("low,medium,high".into(), "reasoning_effort")));
    assert_eq!(g("custom-x", Protocol::Anthropic), Some(("off,on".into(), "thinking.enabled")));
    assert_eq!(g("custom-x", Protocol::Gemini), Some(("low,medium,high".into(), "thinking.level")));
    assert_eq!(g("mistral", Protocol::OpenAi), Some(("low,medium,high".into(), "reasoning_effort")), "a built-in without a table");
    for described in ["nvidia", "openrouter", "groq", "zai", "cloudflare", "gemini", "ollama"] {
        assert_eq!(g(described, Protocol::OpenAi), None, "{described}: its docs or listing said");
    }
    assert!(levels::thought_seen(&json!({"completion_tokens_details": {"reasoning_tokens": 3}})));
    assert!(levels::thought_seen(&json!({"thought": "hm"})));
    assert!(!levels::thought_seen(&json!({"completion_tokens_details": {"reasoning_tokens": 0}})));
}

#[tokio::test(flavor = "multi_thread")]
async fn saved_custom_models_get_the_guess_at_start() {
    let d = tempfile::tempdir().unwrap();
    let (base, _) = server(Server::Ignores, json!({"data": []}));
    let id = {
        let rt = runtime(&d);
        let id = endpoint(&rt, &base, "anthropic").await;
        act(&rt, "setCustomModels", json!({"provider": id, "models": [{"model": "c"}]})).await.unwrap();
        id
    };
    // As saved before this layer existed: no levels, no source.
    let store = Store::open(&d.path().join("oscar.sqlite")).unwrap();
    store.db.execute("UPDATE cloud_models SET definition=json_remove(json_set(definition,'$.reasoning',json('[]'),'$.reasoning_parameter',NULL),'$.levels_source') WHERE provider=?", [&id]).unwrap();
    drop(store);
    let rt = runtime(&d);
    let m = model(&rt, &id).await;
    assert_eq!(m["reasoning"], json!(["off", "on"]), "{m}");
    assert_eq!(m["reasoning_parameter"], "thinking.enabled");
}
