//! Unofficial relays (Moonmath, Apinex, OrcaRouter, Infron) are built-in listed providers:
//! their models come from GET /models with the generic thinking layer, and Auto waterfalls
//! use them unless the owner switches one off. Picking a relay's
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
async fn a_relay_is_listed_on_by_default_and_its_models_are_discovered() {
    let (_fixture, rt) = relay(json!({"data": [{"id": "deep/r1:free", "supported_parameters": ["reasoning"]}, {"id": "plain-chat"}]}));
    let providers = act(&rt, "cloudProviders", Value::Null).await.unwrap();
    for id in ["moonmath", "apinex", "orcarouter", "infron"] {
        let p = providers.as_array().unwrap().iter().find(|p| p["id"] == id).cloned().unwrap_or_else(|| panic!("{id} is built in"));
        assert_eq!(p["relay"], true, "{p}");
        assert_eq!(p["in_waterfalls"], true, "on by default: {p}");
        assert!(p["data_policy"].as_str().unwrap().contains("doesn't sell data"), "{p}");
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
async fn auto_waterfalls_use_relays_unless_switched_off_and_a_hand_pick_always_works() {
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
    let on = used(&ask("Hello").await);
    assert!(on.iter().any(|m| m == "apinex::free-x:free"), "on by default: {on:?}");

    act(&rt, "setRelayWaterfalls", json!({"provider": "apinex", "on": false})).await.unwrap();
    let off = used(&ask("Hello again").await);
    assert!(!off.is_empty() && !off.iter().any(|m| m.starts_with("apinex::")), "switched off: {off:?}");

    act(&rt, "setSettings", json!({"model": "apinex::free-x:free"})).await.unwrap();
    let sent = act(&rt, "send", json!({"text": "Hi relay"})).await.unwrap();
    assert_eq!(sent["assistant"]["content"], "relay ok", "a hand pick works with the relay kept out of Auto: {sent}");

    assert!(act(&rt, "setRelayWaterfalls", json!({"provider": "groq", "on": false})).await.is_err(), "only relays are kept out");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_relay_model_without_a_price_is_free_on_a_free_key_and_gets_checked() {
    let _one = ONE_CHECK.lock().await;
    let (_fixture, rt) = relay(json!({"data": [{"id": "free/some-model"}]}));
    act(&rt, "discoverModels", json!({"provider": "apinex"})).await.unwrap();
    act(&rt, "credentialAction", json!({"id": "apinex:APINEX_API_KEY_1", "free_account": true})).await.unwrap();
    let models = act(&rt, "cloudModels", json!({"provider": "apinex"})).await.unwrap();
    let m = models.as_array().unwrap().iter().find(|x| x["model"] == "free/some-model").cloned().unwrap();
    assert_eq!(m["free_here"], true, "a relay never bills a free key: {m}");
    act(&rt, "checkModels", json!({"model": m["id"]})).await.unwrap();
    let models = act(&rt, "cloudModels", json!({"provider": "apinex"})).await.unwrap();
    let m = models.as_array().unwrap().iter().find(|x| x["model"] == "free/some-model").cloned().unwrap();
    assert_eq!(m["verified"], true, "the check reached it: {m}");
}

#[tokio::test(flavor = "multi_thread")]
async fn the_owner_can_say_a_provider_never_bills_and_switch_every_model() {
    let (_fixture, rt) = relay(json!({"data": [{"id": "a:free"}, {"id": "b-free"}, {"id": "paid-x"}, {"id": "e", "model_type": "embedding"}]}));
    act(&rt, "discoverModels", json!({"provider": "apinex"})).await.unwrap();
    act(&rt, "credentialAction", json!({"id": "apinex:APINEX_API_KEY_1", "free_account": true})).await.unwrap();
    let free = |rt: std::sync::Arc<Runtime>| async move {
        let ms = act(&rt, "cloudModels", json!({"provider": "apinex"})).await.unwrap();
        ms.as_array().unwrap().iter().filter(|m| m["model"] != "e" && m["model"] != "paid-x").all(|m| m["free_here"] == true)
    };
    assert!(free(rt.clone()).await, "a relay never bills a free key by default");
    let ms = act(&rt, "cloudModels", json!({"provider": "apinex"})).await.unwrap();
    let paid = ms.as_array().unwrap().iter().find(|m| m["model"] == "paid-x").unwrap();
    assert_eq!(paid["free_here"], false, "a relay lists credit models too: unpriced and not marked free is not free: {paid}");
    act(&rt, "setNeverBills", json!({"provider": "apinex", "on": false})).await.unwrap();
    assert!(!free(rt.clone()).await, "the owner's answer wins: unpriced models may cost money");
    act(&rt, "setNeverBills", json!({"provider": "apinex", "on": true})).await.unwrap();
    assert!(free(rt.clone()).await);

    assert_eq!(act(&rt, "toggleModels", json!({"provider": "apinex", "enabled": false})).await.unwrap(), 3);
    let ms = act(&rt, "cloudModels", json!({"provider": "apinex"})).await.unwrap();
    assert!(ms.as_array().unwrap().iter().all(|m| m["enabled"] == false), "{ms}");
    let n = act(&rt, "toggleModels", json!({"enabled": true})).await.unwrap().as_u64().unwrap();
    assert!(n > 2, "every provider's models: {n}");
    let ms = act(&rt, "cloudModels", json!({"provider": "apinex"})).await.unwrap();
    let e = ms.as_array().unwrap().iter().find(|m| m["model"] == "e").unwrap();
    assert_eq!(e["enabled"], false, "switch-all leaves embeddings alone: {e}");
}

/// A relay's 403 about one model or about credits marks that model; only a 403 about the key
/// sets the key aside (OrcaRouter and Infron keys were parked for 30 days by the first two).
#[tokio::test(flavor = "multi_thread")]
async fn a_403_about_a_model_or_credits_marks_the_model_and_only_a_dead_key_is_set_aside() {
    let _one = ONE_CHECK.lock().await;
    use oscar_core::providers::adapters::key_still_good;
    use oscar_core::providers::checks::{classify_text, Status};
    let access = "This API key does not have access to model orcarouter/fusion-flash";
    let credits = "Your current credits have been used up. Please top up.";
    let dead = "Invalid API key provided";
    assert!(key_still_good("orcarouter", 403, access));
    assert!(key_still_good("infron", 403, credits));
    assert!(!key_still_good("infron", 403, dead));
    assert!(!key_still_good("infron", 401, access), "a 401 is always the key");
    assert_eq!(classify_text(&format!("OrcaRouter returned HTTP 403. {access}")), Status::Unsupported);
    assert_eq!(classify_text(&format!("Infron returned HTTP 403. {credits}")), Status::Billing);
    assert_eq!(classify_text(&format!("Infron returned HTTP 403. {dead}")), Status::AuthFailed);

    let listing = json!({"data": [{"id": "locked:free"}, {"id": "credits:free"}, {"id": "ok:free"}]});
    let dead_now = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let dead_flag = dead_now.clone();
    let fixture = Fixture::new(move |r| match r["model"].as_str() {
        Some(_) if dead_flag.load(std::sync::atomic::Ordering::SeqCst) => format!("FORBID {dead}"),
        Some("locked:free") => format!("FORBID {access}"),
        Some("credits:free") => format!("FORBID {credits}"),
        Some(_) => "relay ok".into(),
        None => format!("RAW {listing}"),
    });
    let env = fixture.dir.path().join(".env.local");
    let base = std::fs::read_to_string(&env).unwrap().trim().trim_start_matches("OSCAR_FIXTURE_ENDPOINT=").to_owned();
    std::fs::write(&env, format!("OSCAR_FIXTURE_ENDPOINT={base}
APINEX_API_KEY_1=fixture-test-key
")).unwrap();
    let rt = fixture.runtime();
    let store = Store::open(&fixture.dir.path().join("oscar.sqlite")).unwrap();
    store.db.execute("UPDATE cloud_providers SET definition=json_set(definition,'$.base',?) WHERE id='apinex'", [&base]).unwrap();
    act(&rt, "discoverModels", json!({"provider": "apinex"})).await.unwrap();
    act(&rt, "credentialAction", json!({"id": "apinex:APINEX_API_KEY_1", "free_account": true})).await.unwrap();
    let report = act(&rt, "checkModels", json!({"provider": "apinex", "force": true})).await.unwrap();
    let chat = |m: &str| report["models"].as_array().unwrap().iter().find(|x| x["model"] == format!("apinex::{m}")).map(|x| x["chat"].clone());
    assert_eq!(chat("locked:free"), Some(json!("unsupported")), "{report}");
    assert_eq!(chat("credits:free"), Some(json!("billing")), "{report}");
    assert_eq!(chat("ok:free"), Some(json!("works")), "the run went on: {report}");
    let parked: i64 = store.db.query_row("SELECT cooldown_until FROM cloud_credentials WHERE id='apinex:APINEX_API_KEY_1'", [], |r| r.get(0)).unwrap();
    assert_eq!(parked, 0, "the key is not set aside");

    // The key itself refused: that one is set aside.
    dead_now.store(true, std::sync::atomic::Ordering::SeqCst);
    let one = act(&rt, "checkModels", json!({"model": "apinex::ok:free"})).await.unwrap();
    assert_eq!(one["models"][0]["chat"], "auth-failed", "{one}");
    let parked: i64 = store.db.query_row("SELECT cooldown_until FROM cloud_credentials WHERE id='apinex:APINEX_API_KEY_1'", [], |r| r.get(0)).unwrap();
    assert!(parked > 0, "a dead key is set aside");
}
