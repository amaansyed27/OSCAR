//! Unofficial relays (Moonmath, Apinex, OrcaRouter, Infron) are built-in listed providers:
//! their models come from GET /models with the generic thinking layer, their privacy is
//! unknown, and Auto waterfalls leave them out until the owner lets one in. Picking a relay's
//! model by hand always works. Against the loopback fixture standing in for Apinex.
use crate::common::*;
use oscar_core::{action::Action, runtime::Runtime, store::Store};
use serde_json::{json, Value};

async fn act(rt: &Runtime, name: &str, arg: Value) -> anyhow::Result<Value> {
    rt.act(Action::decode(name, arg)?).await
}

/// A fixture answering chats with "relay ok" and model lists with `listing`; Apinex points at
/// it, with a test key in this run's own loader file.
fn relay(listing: Value) -> (Fixture, std::sync::Arc<Runtime>) {
    let fixture = Fixture::new(move |r| if r["get"].is_string() { format!("RAW {listing}") } else { "relay ok".into() });
    let env = fixture.dir.path().join(".env.local");
    let base = std::fs::read_to_string(&env).unwrap().trim().trim_start_matches("OSCAR_FIXTURE_ENDPOINT=").to_owned();
    std::fs::write(&env, format!("OSCAR_FIXTURE_ENDPOINT={base}\nAPINEX_API_KEY_1=fixture-test-key\n")).unwrap();
    let rt = fixture.runtime();
    let store = Store::open(&fixture.dir.path().join("oscar.sqlite")).unwrap();
    store.db.execute("UPDATE cloud_providers SET definition=json_set(definition,'$.base',?) WHERE id='apinex'", [&base]).unwrap();
    (fixture, rt)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_relay_is_listed_with_unknown_privacy_and_its_models_are_discovered() {
    let (_fixture, rt) = relay(json!({"data": [{"id": "deep/r1:free", "supported_parameters": ["reasoning"]}, {"id": "plain-chat"}]}));
    let providers = act(&rt, "cloudProviders", Value::Null).await.unwrap();
    for id in ["moonmath", "apinex", "orcarouter", "infron"] {
        let p = providers.as_array().unwrap().iter().find(|p| p["id"] == id).cloned().unwrap_or_else(|| panic!("{id} is built in"));
        assert_eq!(p["relay"], true, "{p}");
        assert_eq!(p["in_waterfalls"], false, "off by default: {p}");
        assert!(p["data_policy"].as_str().unwrap().starts_with("Unknown"), "{p}");
        assert_eq!(p["protocol"], "openai");
    }
    let found = act(&rt, "discoverModels", json!({"provider": "apinex"})).await.unwrap();
    assert_eq!(found["models"], 2, "{found}");
    let models = act(&rt, "cloudModels", json!({"provider": "apinex"})).await.unwrap();
    let of = |m: &str| models.as_array().unwrap().iter().find(|x| x["model"] == m).cloned().unwrap();
    assert_eq!(of("deep/r1:free")["levels_source"], "listed", "{models}");
    assert_eq!(of("plain-chat")["reasoning"], json!(["low", "medium", "high"]));
    assert_eq!(of("plain-chat")["levels_source"], "guess", "a relay gets the guess the check confirms");
}

#[tokio::test(flavor = "multi_thread")]
async fn auto_waterfalls_skip_relays_until_let_in_and_a_hand_pick_always_works() {
    let (_fixture, rt) = relay(json!({"data": []}));
    act(&rt, "registerModel", json!({"provider": "apinex", "model": "free-x:free", "context": 32768, "output": 1000, "streaming": true, "input_price": 0, "output_price": 0})).await.unwrap();
    let used = |trace: &Value| trace["targets"].as_array().unwrap().iter().map(|t| t["model"].as_str().unwrap().to_owned()).collect::<Vec<_>>();
    let ask = |text: &'static str| {
        let rt = rt.clone();
        async move {
            let sent = act(&rt, "send", json!({"text": text})).await.unwrap();
            act(&rt, "turnTrace", sent["assistant"]["id"].clone()).await.unwrap()
        }
    };

    act(&rt, "setSettings", json!({"model": "auto:super"})).await.unwrap();
    let off = used(&ask("Hello").await);
    assert!(!off.is_empty() && !off.iter().any(|m| m.starts_with("apinex::")), "{off:?}");

    act(&rt, "setRelayWaterfalls", json!({"provider": "apinex", "on": true})).await.unwrap();
    let on = used(&ask("Hello again").await);
    assert!(on.iter().any(|m| m == "apinex::free-x:free"), "let in: {on:?}");

    act(&rt, "setRelayWaterfalls", json!({"provider": "apinex", "on": false})).await.unwrap();
    act(&rt, "setSettings", json!({"model": "apinex::free-x:free"})).await.unwrap();
    let sent = act(&rt, "send", json!({"text": "Hi relay"})).await.unwrap();
    assert_eq!(sent["assistant"]["content"], "relay ok", "a hand pick works with the relay kept out of Auto: {sent}");

    assert!(act(&rt, "setRelayWaterfalls", json!({"provider": "groq", "on": false})).await.is_err(), "only relays are kept out");
}
