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
