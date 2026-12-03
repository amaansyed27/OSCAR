//! Thinking levels never fail a turn: a saved level a model doesn't offer falls back to its
//! usual one (and the setting heals), a model with no levels gets none, and "auto" maps the
//! message's level onto the model's own names. Against the loopback fixture: no real keys.
use crate::common::*;
use oscar_core::{
    action::Action,
    domain::SearchMode,
    providers::{routing, Spec},
    store::Store,
};
use serde_json::{json, Value};

fn act(name: &str, arg: Value) -> Action {
    Action::decode(name, arg).unwrap()
}
fn levels(names: &[&str]) -> Spec {
    let mut spec = Spec::manual("t", "m");
    spec.reasoning = names.iter().map(|s| s.to_string()).collect();
    spec
}

#[test]
fn a_stale_level_falls_back_and_auto_maps_onto_the_models_own_names() {
    let hard = routing::decide("Prove this theorem step by step", SearchMode::Off, false, false);
    let easy = routing::decide("Hi", SearchMode::Off, false, false);
    assert_eq!(hard.reasoning, "high");
    assert_eq!(easy.reasoning, "low");
    let three = levels(&["low", "medium", "high"]);
    // A level left from another model: the usual one (medium, default or low, else the first).
    assert_eq!(routing::select_reasoning(&three, "xhigh", &hard).as_deref(), Some("medium"));
    assert_eq!(routing::select_reasoning(&levels(&["none", "default"]), "max", &hard).as_deref(), Some("default"));
    assert_eq!(routing::select_reasoning(&levels(&["on", "off"]), "high", &hard).as_deref(), Some("on"));
    assert_eq!(routing::select_reasoning(&three, "high", &easy).as_deref(), Some("high"), "an offered level is kept");
    // No levels: none is sent, whatever was saved.
    assert_eq!(routing::select_reasoning(&levels(&[]), "high", &hard), None);
    assert_eq!(routing::select_reasoning(&levels(&[]), "auto", &hard), None);
    // Auto: the message's level, on the model's own scale.
    let variants = levels(&["reasoning-low", "reasoning-medium", "reasoning-high"]);
    assert_eq!(routing::select_reasoning(&variants, "auto", &hard).as_deref(), Some("reasoning-high"));
    assert_eq!(routing::select_reasoning(&variants, "auto", &easy).as_deref(), Some("reasoning-low"));
    assert_eq!(routing::select_reasoning(&levels(&["minimal", "low", "medium"]), "auto", &hard).as_deref(), Some("medium"), "nearest below");
    assert_eq!(routing::select_reasoning(&levels(&["none", "default"]), "auto", &hard).as_deref(), Some("default"));
    assert_eq!(routing::select_reasoning(&levels(&["low", "xhigh"]), "auto", &hard).as_deref(), Some("xhigh"), "xhigh is not read as high");
    // Waterfalls on Auto map the same way.
    assert_eq!(routing::waterfall_reasoning(&variants, "auto", None, &hard).as_deref(), Some("reasoning-high"));
    assert_eq!(routing::waterfall_reasoning(&levels(&[]), "auto", None, &hard), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hand_picked_model_with_a_stale_level_still_answers_and_the_trace_says_why() {
    let fixture = Fixture::new(|_| "Fine.".into());
    let rt = fixture.runtime();
    let register = |model: &str, reasoning: Value| {
        act("registerModel", json!({"provider": "fixture", "model": model, "context": 32768, "output": 1000, "streaming": true, "input_price": 0, "output_price": 0, "reasoning": reasoning, "reasoning_parameter": "reasoning_effort"}))
    };
    rt.act(register("fixture", json!(["low", "medium", "high"]))).await.unwrap();
    // A level left from the model picked before, which this one doesn't offer.
    let store = Store::open(&fixture.dir.path().join("oscar.sqlite")).unwrap();
    store.set("model", "fixture::fixture").unwrap();
    store.set("reasoning", "xhigh").unwrap();

    let sent = rt.act(act("send", json!({"text": "Hello there"}))).await.unwrap();
    assert_eq!(sent["assistant"]["content"], "Fine.", "{sent}");
    let asked = fixture.requests.lock().unwrap().iter().rev().find(|r| r["stream"] == true).cloned().unwrap();
    assert_eq!(asked["reasoning_effort"], "medium", "the usual level is sent");
    let trace = rt.act(act("turnTrace", sent["assistant"]["id"].clone())).await.unwrap();
    assert_eq!(trace["chosen"], "fixture::fixture", "{trace}");
    assert_eq!(trace["targets"][0], json!({"model": "fixture::fixture", "asked": "xhigh", "used": "medium"}), "{trace}");

    // Choosing the model again heals the saved level; so does a check.
    let settings = rt.act(act("setSettings", json!({"model": "fixture::fixture"}))).await.unwrap();
    assert_eq!(settings["reasoning"], "medium", "{settings}");
    store.set("reasoning", "max").unwrap();
    rt.act(act("checkModels", json!({"provider": "fixture"}))).await.unwrap();
    assert_eq!(store.settings().reasoning, "medium", "a check heals it too");

    // A model with no levels: none is sent, and the trace says so.
    rt.act(register("plain", json!([]))).await.unwrap();
    store.set("model", "fixture::plain").unwrap();
    store.set("reasoning", "high").unwrap();
    let sent = rt.act(act("send", json!({"text": "And again"}))).await.unwrap();
    let asked = fixture.requests.lock().unwrap().iter().rev().find(|r| r["stream"] == true).cloned().unwrap();
    assert!(asked.get("reasoning_effort").is_none(), "{asked}");
    let trace = rt.act(act("turnTrace", sent["assistant"]["id"].clone())).await.unwrap();
    assert_eq!(trace["targets"][0], json!({"model": "fixture::plain", "asked": "high", "used": null}), "{trace}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_turn_that_fails_before_any_call_still_names_what_was_chosen() {
    let fixture = Fixture::new(|_| "Fine.".into());
    let rt = fixture.runtime();
    let store = Store::open(&fixture.dir.path().join("oscar.sqlite")).unwrap();
    store.set("model", "fixture::gone").unwrap();
    let failed = rt.act(act("send", json!({"text": "Hello"}))).await;
    assert!(failed.is_err() || failed.as_ref().unwrap()["assistant"]["status"] != "complete");
    let user = rt.act(act("history", json!({}))).await.unwrap();
    let id = user.as_array().unwrap().iter().filter(|m| m["role"] == "user").map(|m| m["id"].as_i64().unwrap()).max().unwrap();
    let trace = rt.act(act("turnTrace", json!(id))).await.unwrap();
    assert_eq!(trace["chosen"], "fixture::gone", "{trace}");
    assert!(trace["calls"].as_array().unwrap().is_empty());
}

#[test]
fn gemini_models_get_the_levels_googles_listing_and_docs_give_them() {
    // Items shaped as Google's models.list returns them (name, displayName, methods, thinking).
    let item = |name: &str, thinking: Option<bool>| {
        let mut v = json!({"name": format!("models/{name}"), "displayName": name, "inputTokenLimit": 1048576, "outputTokenLimit": 65536, "supportedGenerationMethods": ["generateContent", "countTokens"]});
        if let Some(t) = thinking {
            v["thinking"] = json!(t);
        }
        v
    };
    let levels = |s: &Spec| (s.reasoning.join(","), s.reasoning_parameter.clone().unwrap_or_default());
    let hydrogen = oscar_core::providers::describe("gemini", &item("gemini-4-hydrogen", Some(true))).unwrap();
    assert_eq!(levels(&hydrogen), ("low,medium,high,xhigh".into(), "thinking.level".into()));
    let carbon = oscar_core::providers::describe("gemini", &item("gemini-4-carbon", Some(true))).unwrap();
    assert_eq!(levels(&carbon), ("low,medium,high".into(), "thinking.level".into()));
    // A 3+ model the docs' table doesn't name yet: the levels every 3+ model takes.
    let newer = oscar_core::providers::describe("gemini", &item("gemini-4-helium-preview", Some(true))).unwrap();
    assert_eq!(levels(&newer), ("low,medium,high".into(), "thinking.level".into()));
    let lite = oscar_core::providers::describe("gemini", &item("gemini-3.1-flash-lite", None)).unwrap();
    assert_eq!(levels(&lite).0, "minimal,low,medium,high", "minimal only where documented");
    // 2.x thinkers take a budget, and only the listing's own flag says one thinks.
    let pro = oscar_core::providers::describe("gemini", &item("gemini-2.5-pro", Some(true))).unwrap();
    assert_eq!(levels(&pro), ("off,low,high".into(), "thinking.budget".into()));
    let old = oscar_core::providers::describe("gemini", &item("gemini-2.0-flash", None)).unwrap();
    assert!(old.reasoning.is_empty());
    let says_no = oscar_core::providers::describe("gemini", &item("gemini-4-hydrogen", Some(false))).unwrap();
    assert!(says_no.reasoning.is_empty(), "the listing's own no wins");
    // The level reaches Google as thinkingConfig, never both a level and a budget.
    let body = |spec: &Spec, level: &str| {
        let provider: oscar_core::providers::Provider = serde_json::from_value(json!({"id": "gemini", "protocol": "gemini", "base": "https://example.invalid/v1beta", "auth": "bearer", "kind": "inference", "enabled": true})).unwrap();
        let target = oscar_core::providers::Target { spec: spec.clone(), provider, credential: None, reasoning: Some(level.into()), private: false };
        oscar_core::providers::adapters::request_body(&target, json!([{"role": "user", "content": "hi"}]), false, true).unwrap().1
    };
    assert_eq!(body(&hydrogen, "medium")["generationConfig"]["thinkingConfig"], json!({"thinkingLevel": "medium"}));
    assert_eq!(body(&pro, "off")["generationConfig"]["thinkingConfig"], json!({"thinkingBudget": 0}));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_level_the_provider_refuses_is_dropped_and_the_turn_is_asked_again_without_it() {
    let fixture = Fixture::new(|request| {
        if request["reasoning_effort"] == "high" {
            "REFUSE Thinking level 'high' is not supported for this model.".into()
        } else {
            "Fine.".into()
        }
    });
    let rt = fixture.runtime();
    rt.act(act("registerModel", json!({"provider": "fixture", "model": "fixture", "context": 32768, "output": 1000, "streaming": true, "input_price": 0, "output_price": 0, "reasoning": ["low", "medium", "high"], "reasoning_parameter": "reasoning_effort"}))).await.unwrap();
    let store = Store::open(&fixture.dir.path().join("oscar.sqlite")).unwrap();
    store.set("model", "fixture::fixture").unwrap();
    store.set("reasoning", "high").unwrap();

    let sent = rt.act(act("send", json!({"text": "Think hard about this"}))).await.unwrap();
    assert_eq!(sent["assistant"]["content"], "Fine.", "{sent}");
    let streamed: Vec<Value> = fixture.requests.lock().unwrap().iter().filter(|r| r["stream"] == true).cloned().collect();
    assert_eq!(streamed.len(), 2, "asked once with the level, once without");
    assert!(streamed[1].get("reasoning_effort").is_none(), "{}", streamed[1]);
    // Learned for good: the model no longer offers it, and the saved level healed.
    let models = rt.act(act("cloudModels", Value::Null)).await.unwrap();
    let model = models.as_array().unwrap().iter().find(|m| m["id"] == "fixture::fixture").unwrap();
    assert_eq!(model["reasoning"], json!(["low", "medium"]), "{model}");
    assert_eq!(store.settings().reasoning, "medium");
    let trace = rt.act(act("turnTrace", sent["assistant"]["id"].clone())).await.unwrap();
    assert!(trace["targets"].as_array().unwrap().iter().any(|t| t["refused"] == true && t["asked"] == "high"), "{trace}");
}

/// The request body a level makes for a provider of this protocol.
fn sent(spec: &Spec, provider: &str, protocol: &str, level: &str) -> Value {
    let provider: oscar_core::providers::Provider = serde_json::from_value(json!({"id": provider, "protocol": protocol, "base": "https://example.invalid/v1", "auth": "bearer", "account": "acct", "kind": "inference", "enabled": true})).unwrap();
    let target = oscar_core::providers::Target { spec: spec.clone(), provider, credential: None, reasoning: Some(level.into()), private: false };
    oscar_core::providers::adapters::request_body(&target, json!([{"role": "user", "content": "hi"}]), false, true).unwrap().1
}
fn levels_of(s: &Spec) -> (String, String) {
    (s.reasoning.join(","), s.reasoning_parameter.clone().unwrap_or_default())
}

#[test]
fn each_provider_gets_the_levels_its_listing_or_docs_give_and_sends_its_own_field() {
    use oscar_core::providers::{describe, levels};
    // OpenRouter, as its listing returns them (2026-12-03): efforts, on/off only, or forced.
    let or = |reasoning: Value| describe("openrouter", &json!({"id": "x/m", "supported_parameters": ["reasoning", "include_reasoning"], "reasoning": reasoning})).unwrap();
    let efforts = or(json!({"supported_efforts": ["high", "medium", "low", "none"], "mandatory": true}));
    assert_eq!(levels_of(&efforts).0, "high,medium,low", "a forced thinker is never sent none");
    let switch = or(json!({"mandatory": false, "default_enabled": false}));
    assert_eq!(levels_of(&switch), ("off,on".into(), "reasoning.effort.openrouter".into()));
    assert_eq!(sent(&switch, "openrouter", "openai", "off")["reasoning"], json!({"enabled": false}));
    assert_eq!(sent(&efforts, "openrouter", "openai", "low")["reasoning"], json!({"effort": "low"}));
    assert!(or(json!({"mandatory": true})).reasoning.is_empty(), "always on: nothing to choose");
    assert!(describe("openrouter", &json!({"id": "x/plain", "supported_parameters": ["tools"]})).unwrap().reasoning.is_empty());

    // Cloudflare's model search item: its reference pages' levels, sent as reasoning_effort or
    // chat_template_kwargs.enable_thinking.
    let cf = |name: &str| describe("cloudflare", &json!({"id": "uuid", "name": name, "task": {"name": "Text Generation"}, "properties": []})).unwrap();
    assert_eq!(levels_of(&cf("@cf/openai/gpt-oss-120b")), ("low,medium,high".into(), "reasoning_effort".into()));
    assert_eq!(levels_of(&cf("@cf/zai-org/glm-5.3")).0, "low,high,max");
    let glm_flash = cf("@cf/zai-org/glm-4.7-flash");
    assert_eq!(levels_of(&glm_flash).0, "off,on");
    assert_eq!(sent(&glm_flash, "cloudflare", "cloudflare", "off")["chat_template_kwargs"], json!({"enable_thinking": false}));
    assert_eq!(sent(&cf("@cf/thinkingmachines/inkling-2-small"), "cloudflare", "cloudflare", "minimal")["reasoning_effort"], "minimal");
    assert!(cf("@cf/meta/llama-4-scout-17b-16e-instruct").reasoning.is_empty(), "no reasoning documented");

    // NVIDIA: its schema's reasoning_effort enum per model.
    let nv = |id: &str| describe("nvidia", &json!({"id": id, "object": "model"})).unwrap();
    assert_eq!(levels_of(&nv("nvidia/nemotron-3-ultra-550b-a55b")), ("none,medium,high".into(), "reasoning_effort".into()));
    assert_eq!(levels_of(&nv("mistralai/mistral-large-4-1t-a52b")).0, "none,high");
    assert_eq!(sent(&nv("nvidia/nemotron-3.5-bolt-e4b"), "nvidia", "openai", "on")["chat_template_kwargs"], json!({"enable_thinking": true}));
    assert!(nv("minimaxai/minimax-m3.1-flash").reasoning.is_empty(), "its schema has no reasoning field");
    assert_eq!(levels_of(&nv("nvidia/nemotron-3.5-lightning-30b-a3b")), ("off,on".into(), "chat_template_kwargs.enable_thinking".into()));

    // Z.ai: forced thinking with low/high/max, or the thinking switch.
    let zai = |id: &str| describe("zai", &json!({"id": id, "object": "model"})).unwrap();
    assert_eq!(levels_of(&zai("glm-5.4")), ("low,high,max".into(), "reasoning_effort".into()));
    let glm51 = zai("glm-5.1");
    assert_eq!(sent(&glm51, "zai", "openai", "off")["thinking"], json!({"type": "disabled"}));
    assert_eq!(sent(&glm51, "zai", "openai", "on")["thinking"], json!({"type": "enabled"}));
    assert!(zai("glm-4.7").reasoning.is_empty(), "compulsory thinking: nothing to choose");

    // Ollama's /api/show.
    let ollama = |show: Value| levels::ollama(&show).map(|(l, p)| (l.join(","), p.to_string()));
    assert_eq!(ollama(json!({"thinking": {"values": ["low", "medium", "high"], "default": "medium"}})), Some(("low,medium,high".into(), "ollama.think".into())));
    assert_eq!(ollama(json!({"thinking": {"values": [true, false]}})).unwrap().0, "off,on");
    assert_eq!(ollama(json!({"thinking": {"values": [false]}})), None);
    assert_eq!(ollama(json!({"capabilities": ["completion", "thinking", "vision"]})).unwrap().0, "off,on");
    assert_eq!(ollama(json!({"capabilities": ["completion"]})), None);
}

#[test]
fn saved_models_take_their_documented_levels_at_start_without_a_request() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("oscar.sqlite");
    {
        let s = Store::open(&file).unwrap();
        for (provider, model) in [("zai", "glm-5.4"), ("cloudflare", "@cf/openai/gpt-oss-120b"), ("nvidia", "minimaxai/minimax-m3.1-flash")] {
            let spec = Spec::manual(provider, model);
            s.db.execute("INSERT INTO cloud_models VALUES(?,?,?,1,datetime('now'))", rusqlite::params![spec.id, provider, serde_json::to_string(&spec).unwrap()]).unwrap();
        }
    }
    let rt = runtime(&d);
    let models = rt.platform.models(None).unwrap();
    let of = |id: &str| models.iter().find(|m| m.spec.id == id).map(|m| m.spec.reasoning.join(",")).unwrap();
    assert_eq!(of("zai::glm-5.4"), "low,high,max");
    assert_eq!(of("cloudflare::@cf/openai/gpt-oss-120b"), "low,medium,high");
    assert_eq!(of("nvidia::minimaxai/minimax-m3.1-flash"), "", "nothing documented, nothing added");
}
