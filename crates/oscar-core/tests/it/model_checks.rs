//! Checking one provider or one model again, from Settings → Models. Against the loopback
//! fixture provider with a made-up key: no real keys, no paid inference.
use crate::common::*;
use oscar_core::{action::Action, runtime::Runtime};
use serde_json::{json, Value};

async fn act(rt: &Runtime, name: &str, arg: Value) -> anyhow::Result<Value> {
    rt.act(Action::decode(name, arg)?).await
}
/// The core lets one check per provider id run at a time, process-wide; both tests use "fixture".
static SERIAL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
fn chats(fixture: &Fixture) -> usize {
    fixture.requests.lock().unwrap().iter().filter(|r| r["messages"].is_array()).count()
}

#[tokio::test(flavor = "multi_thread")]
async fn one_provider_or_one_model_is_checked_again_and_a_resting_key_is_not_asked() {
    let _serial = SERIAL.lock().await;
    let fixture = Fixture::new(|request| {
        if request["get"].is_string() {
            return format!("RAW {}", json!({"data": [{"id": "fixture"}]}));
        }
        "ready".into()
    });
    let rt = fixture.runtime();
    act(&rt, "saveCredential", json!({"provider": "fixture", "secret": "test-key-not-real-0001", "nickname": "Test key"})).await.unwrap();

    // One model: checked although its last check is fresh, and only that model.
    let one = act(&rt, "checkModels", json!({"model": "fixture::fixture"})).await.unwrap();
    assert_eq!(one["models"].as_array().unwrap().len(), 1, "{one}");
    assert_eq!(one["models"][0]["model"], "fixture::fixture");
    assert_eq!(one["models"][0]["chat"], "works", "{one}");
    let asked = chats(&fixture);
    assert!(asked >= 1, "the model was asked");

    // One provider again, forced: its models are asked again, nothing else.
    let again = act(&rt, "checkModels", json!({"provider": "fixture", "force": true})).await.unwrap();
    assert_eq!(again["models"][0]["chat"], "works", "{again}");
    assert!(again["keys"].as_array().unwrap().iter().all(|k| k["provider"] == "fixture"));
    assert!(chats(&fixture) > asked, "the provider's model was asked again");

    // Two checks of one provider at once: the second says so instead of asking the key too.
    let (a, b) = tokio::join!(
        act(&rt, "checkModels", json!({"provider": "fixture", "force": true})),
        act(&rt, "checkModels", json!({"model": "fixture::fixture"}))
    );
    let both = [a.unwrap(), b.unwrap()];
    assert_eq!(both.iter().filter(|r| r["stopped"].to_string().contains("already being checked")).count(), 1, "{both:?}");

    // A limit put the key at rest for this model (as a keyed provider's 429 does): checking
    // it again says so and asks nothing, not even the key's listing.
    let store = oscar_core::store::Store::open(&fixture.dir.path().join("oscar.sqlite")).unwrap();
    let until = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() + 120;
    store.db.execute("INSERT OR REPLACE INTO model_cooldowns SELECT id,'fixture::fixture',?1 FROM cloud_credentials WHERE provider='fixture'", [until as i64]).unwrap();
    let before = fixture.requests.lock().unwrap().len();
    let rested = act(&rt, "checkModels", json!({"model": "fixture::fixture"})).await.unwrap();
    assert!(rested["models"].as_array().unwrap().is_empty(), "{rested}");
    let why = rested["stopped"][0].as_str().unwrap_or_default();
    assert!(why.contains("Fixture: key") && why.contains("limit"), "{rested}");
    assert_eq!(fixture.requests.lock().unwrap().len(), before, "a resting key is not asked at all");
}

#[tokio::test(flavor = "multi_thread")]
async fn check_again_never_silently_does_nothing_and_checks_a_switched_off_model_asked_by_name() {
    let _serial = SERIAL.lock().await;
    let fixture = Fixture::new(|request| {
        if request["get"].is_string() {
            return format!("RAW {}", json!({"data": [{"id": "fixture"}]}));
        }
        "ready".into()
    });
    let rt = fixture.runtime();
    act(&rt, "saveCredential", json!({"provider": "fixture", "secret": "test-key-not-real-0002", "nickname": "Test key"})).await.unwrap();
    act(&rt, "discoverModels", json!({"provider": "fixture"})).await.unwrap();
    act(&rt, "toggleModels", json!({"provider": "fixture", "enabled": false})).await.unwrap();

    // Every model off: one provider and every provider say why instead of an empty report.
    for arg in [json!({"provider": "fixture", "force": true}), json!(null)] {
        let r = act(&rt, "checkModels", arg).await.unwrap();
        assert!(r["models"].as_array().unwrap().is_empty(), "{r}");
        assert!(r["stopped"].to_string().contains("every model is switched off"), "{r}");
    }

    // One model asked for by name is checked although it is switched off.
    let before = chats(&fixture);
    let one = act(&rt, "checkModels", json!({"model": "fixture::fixture"})).await.unwrap();
    assert_eq!(one["models"][0]["chat"], "works", "{one}");
    assert!(chats(&fixture) > before, "the model was asked");
}
