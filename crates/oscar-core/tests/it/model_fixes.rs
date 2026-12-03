//! The model and provider fixes: key 1 only, honest labels, dropped models,
//! the Cloudflare account from the loader, and Auto Free's order.
use oscar_core::{
    providers::{
        adapters::{zai_error, zai_reset},
        checks::{classify_text, Status},
        routing::{self, Outcome},
        Platform, Spec,
    },
    store::Store,
};
use serde_json::json;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

fn platform(env: &str) -> (tempfile::TempDir, Arc<Platform>) {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join(".env.local"), env).unwrap();
    let s = Store::open(&d.path().join("oscar.sqlite")).unwrap();
    let p = Platform::new(d.path(), Arc::new(Mutex::new(s))).unwrap();
    (d, p)
}

const TWO_KEYS: &str = "GROQ_API_KEY_1=test-key-one\nGROQ_API_KEY_2=test-key-two\n";

#[test]
fn slot_one_uses_key_one_and_never_falls_through() {
    let (_d, p) = platform(&format!("{TWO_KEYS}OSCAR_KEY_SLOT=1\n"));
    assert_eq!(p.key_slot(), Some(1));
    assert_eq!(p.slot_one("groq").unwrap().as_deref(), Some("groq:GROQ_API_KEY_1"));
    let (id, _) = p.credential("groq", None).unwrap();
    assert_eq!(id, "groq:GROQ_API_KEY_1");
    p.record_status("groq:GROQ_API_KEY_1", 429, 60).unwrap();
    let e = p.credential("groq", None).unwrap_err().to_string();
    assert!(e.contains("Key 1") && e.contains("other keys are not tried"), "{e}");
    assert!(p.credential("groq", Some("groq:GROQ_API_KEY_2")).is_err());
    p.record_status("groq:GROQ_API_KEY_1", 401, 0).unwrap();
    assert!(p.credential("groq", None).is_err(), "a rejected key 1 does not hand over to key 2");
}

#[test]
fn slot_two_uses_key_two_and_never_touches_key_one() {
    // A debug build with no OSCAR_KEY_SLOT is the owner's app: key 2.
    let (_d, p) = platform(TWO_KEYS);
    assert_eq!(p.key_slot(), Some(2));
    let (id, _) = p.credential("groq", None).unwrap();
    assert_eq!(id, "groq:GROQ_API_KEY_2");
    p.record_status("groq:GROQ_API_KEY_2", 429, 60).unwrap();
    let e = p.credential("groq", None).unwrap_err().to_string();
    assert!(e.contains("Key 2"), "{e}");
}

#[test]
fn slot_two_without_a_key_two_uses_key_one_and_says_so() {
    let (_d, p) = platform("GROQ_API_KEY_1=test-key-one\nOSCAR_KEY_SLOT=2\n");
    let (id, _) = p.credential("groq", None).unwrap();
    assert_eq!(id, "groq:GROQ_API_KEY_1");
    let groq = p.providers().unwrap().into_iter().find(|s| s.provider.id == "groq").unwrap();
    assert_eq!(groq.key_slot, Some(serde_json::json!({"wanted": 2, "using": 1})));
}

#[test]
fn the_pin_can_be_switched_off_in_the_loader() {
    let (_d, p) = platform(&format!("{TWO_KEYS}OSCAR_KEY_SLOT=all\n"));
    assert_eq!(p.key_slot(), None);
    p.record_status("groq:GROQ_API_KEY_1", 401, 0).unwrap();
    let (id, _) = p.credential("groq", None).unwrap();
    assert_eq!(id, "groq:GROQ_API_KEY_2");
}

#[test]
fn errors_are_named_from_their_own_words() {
    let cases = [
        ("OpenRouter returned HTTP 404. No endpoints found matching your data policy (Free model training). Configure: https://openrouter.ai/settings/privacy", Status::PolicyBlocked),
        ("OpenRouter returned HTTP 404. qwen/x:free is no longer available on OpenRouter: no provider serves this model anymore", Status::Gone),
        ("OpenRouter returned HTTP 404. This model is unavailable for free. The paid version is available now", Status::Gone),
        ("OpenRouter returned HTTP 400. Provider returned error", Status::ProviderDown),
        ("OpenRouter returned HTTP 400. The toolcall model requires a non-empty 'tools' array", Status::ToolOnly),
        ("Z.ai returned HTTP 429, code 1113. Insufficient balance or no resource package.", Status::Billing),
        ("{\"error\":{\"code\":\"1311\",\"message\":\"plan does not include this model\"}}", Status::Billing),
        ("Z.ai returned HTTP 429, code 1308. Usage limit reached. Quota used up.", Status::QuotaUsed),
        ("Z.ai returned HTTP 429, code 1310. Weekly limit. Quota used up.", Status::QuotaUsed),
        ("Z.ai returned HTTP 429, code 1302. High concurrency.", Status::RateLimited),
        ("Groq returned HTTP 503. Service unavailable", Status::ProviderDown),
        // Cloudflare's own words, from the live check on 2026-12-03.
        ("Cloudflare Workers AI returned HTTP 403. AiError: Model @cf/zai-org/glm-5.3 is not available on the Workers Free plan. Upgrade to a paid plan.", Status::Billing),
        ("Cloudflare Workers AI returned HTTP 403. AiError: Ai: This account is not allowed to access @cf/swiss-ai/apertus-v1.5-8b.", Status::Unsupported),
        ("Cloudflare Workers AI returned HTTP 403. AiError: Model Agreement: Prior to using this model, you must submit the prompt 'agree'.", Status::Unsupported),
        // A request id that happens to contain "403" is not an auth failure.
        ("Cloudflare Workers AI returned HTTP 400. AiError: Bad input (9ec05bce-e027-4039-9a6a-6c145f6baaf0)", Status::Unsupported),
    ];
    for (text, want) in cases {
        assert_eq!(classify_text(text), want, "{text}");
    }
    assert_eq!(Status::PolicyBlocked.as_str(), "policy-blocked");
}

#[test]
fn zai_errors_give_their_code_and_reset() {
    let (code, message) = zai_error(&json!({"error":{"code":"1308","message":"Usage limit reached, resets at 2026-12-03 08:00:00"}}));
    assert_eq!(code, "1308");
    assert!(message.contains("resets"));
    let (code, _) = zai_error(&json!({"code":1302,"msg":"busy"}));
    assert_eq!(code, "1302");
    // Far in the past: nothing left to wait. A time in the future gives seconds.
    assert_eq!(zai_reset("resets at 2020-01-01 00:00:00"), None);
    let soon = (chrono::Utc::now() + chrono::Duration::hours(9)).format("%Y-%m-%d %H:%M:%S").to_string();
    let wait = zai_reset(&format!("resets at {soon}")).unwrap();
    assert!((3000..=3700).contains(&wait), "{wait}");
    assert_eq!(zai_reset("no time here"), None);
}

#[test]
fn the_cloudflare_account_comes_from_the_loader_and_is_never_stored() {
    let (_d, p) = platform("CLOUDFLARE_ACCOUNT_ID=test-account-from-env\n");
    assert_eq!(p.provider("cloudflare").unwrap().account, "test-account-from-env");
    let summaries = serde_json::to_string(&p.providers().unwrap()).unwrap();
    assert!(!summaries.contains("test-account-from-env"));
    assert!(summaries.contains("\"account_from_environment\":true"));
    let stored: String = p
        .store
        .lock()
        .unwrap()
        .db
        .query_row("SELECT definition FROM cloud_providers WHERE id='cloudflare'", [], |r| r.get(0))
        .unwrap();
    assert!(!stored.contains("test-account-from-env"));
}

fn add_model(p: &Platform, id: &str, evidence: &str, enabled: bool) {
    let mut spec = Spec::manual("openrouter", id);
    spec.id = id.into();
    let mut def = serde_json::to_value(&spec).unwrap();
    def["evidence"] = json!(evidence);
    p.store
        .lock()
        .unwrap()
        .db
        .execute(
            "INSERT OR REPLACE INTO cloud_models(id,provider,definition,enabled,updated) VALUES(?,?,?,?,'now')",
            rusqlite::params![id, "openrouter", def.to_string(), enabled as i64],
        )
        .unwrap();
}

#[test]
fn a_refresh_drops_unlisted_models_and_keeps_the_owners_choices() {
    let (_d, p) = platform("");
    p.store.lock().unwrap().db.execute("DELETE FROM cloud_models WHERE provider='openrouter'", []).unwrap();
    add_model(&p, "openrouter:still-here", "listed", false);
    add_model(&p, "openrouter:gone", "listed", true);
    add_model(&p, "openrouter:mine", "manual registration by the owner", true);
    p.store
        .lock()
        .unwrap()
        .db
        .execute("INSERT INTO model_checks VALUES('openrouter:gone','k','chat','works','',1)", [])
        .unwrap();
    let removed = p.drop_unlisted("openrouter", &["openrouter:still-here".into()]).unwrap();
    assert_eq!(removed, 1);
    let left: HashMap<String, bool> = p
        .models(Some("openrouter"))
        .unwrap()
        .into_iter()
        .map(|m| (m.spec.id.clone(), m.enabled))
        .collect();
    assert_eq!(left.get("openrouter:still-here"), Some(&false), "the owner's off stays off");
    assert!(left.contains_key("openrouter:mine"));
    assert!(!left.contains_key("openrouter:gone"));
    let checks: i64 = p
        .store
        .lock()
        .unwrap()
        .db
        .query_row("SELECT COUNT(*) FROM model_checks WHERE model='openrouter:gone'", [], |r| r.get(0))
        .unwrap();
    assert_eq!(checks, 0);
}

#[test]
fn old_checks_are_named_again() {
    let (_d, p) = platform("");
    {
        let s = p.store.lock().unwrap();
        s.db.execute("INSERT INTO model_checks VALUES('a','k','chat','unsupported','OpenRouter returned HTTP 404. No endpoints found matching your data policy (Free model training)',1)", []).unwrap();
        s.db.execute("INSERT INTO model_checks VALUES('b','k','chat','unsupported','OpenRouter returned HTTP 400. Provider returned error',1)", []).unwrap();
        s.db.execute("INSERT INTO model_checks VALUES('c','k','chat','failed','This model is unavailable for free. The paid version is available now',1)", []).unwrap();
    }
    p.relabel_checks().unwrap();
    let status = |m: &str, probe: &str| -> Option<String> {
        p.store
            .lock()
            .unwrap()
            .db
            .query_row("SELECT status FROM model_checks WHERE model=? AND probe=?", [m, probe], |r| r.get(0))
            .ok()
    };
    assert_eq!(status("a", "private").as_deref(), Some("policy-blocked"));
    assert_eq!(status("a", "chat"), None, "the real chat path is checked again");
    assert!(!p.private_allowed("a"));
    assert_eq!(status("b", "chat").as_deref(), Some("provider-down"));
    assert_eq!(status("c", "chat").as_deref(), Some("gone"));
}

fn free(provider: &str, model: &str, latency: f64) -> Spec {
    let mut s = Spec::manual(provider, model);
    s.free = true;
    s.latency_ms = Some(latency);
    s
}

#[test]
fn auto_free_prefers_groq_then_cloudflare_then_openrouter_and_nim_last() {
    let models = vec![
        free("nvidia", "fast-nim", 100.0),
        free("openrouter", "or", 300.0),
        free("cloudflare", "cf", 900.0),
        free("groq", "gpt-oss", 600.0),
    ];
    let (kept, rested) = routing::order_free(models, &HashMap::new());
    let order: Vec<&str> = kept.iter().map(|m| m.provider.as_str()).collect();
    assert_eq!(order, ["groq", "cloudflare", "openrouter", "nvidia"]);
    assert!(rested.is_empty());
}

#[test]
fn two_failures_in_a_row_rest_a_model_and_poor_answers_sink() {
    let models = vec![
        free("groq", "flaky", 100.0),
        free("groq", "poor", 100.0),
        free("groq", "steady", 800.0),
        free("cloudflare", "cf", 100.0),
    ];
    let mut o = HashMap::new();
    o.insert("groq::flaky".to_string(), Outcome { tries: 5, answered: 3, failed_in_a_row: 2 });
    o.insert("groq::poor".to_string(), Outcome { tries: 6, answered: 1, failed_in_a_row: 1 });
    o.insert("groq::steady".to_string(), Outcome { tries: 4, answered: 4, failed_in_a_row: 0 });
    let (kept, rested) = routing::order_free(models, &o);
    let ids: Vec<&str> = kept.iter().map(|m| m.model.as_str()).collect();
    assert_eq!(ids, ["steady", "cf", "poor"]);
    assert_eq!(rested.len(), 1);
    assert_eq!(rested[0].model, "flaky");
    let why = routing::free_reason(&kept[0], o.get("groq::steady"), rested.len());
    assert!(why.contains("Groq") && why.contains("4 of 4") && why.contains("1 resting"), "{why}");
}

#[test]
fn real_chat_outcomes_come_from_the_ledger_not_the_checks() {
    let (_d, p) = platform("");
    let now = chrono::Utc::now().timestamp();
    {
        let s = p.store.lock().unwrap();
        let row = |at: i64, model: &str, status: i64, output: i64| {
            s.db.execute(
                "INSERT INTO usage_ledger(at,provider,credential,model,status,input,output,measured,retry) VALUES(?,?,?,?,?,10,?,1,0)",
                rusqlite::params![at, "groq", "k", model, status, output],
            )
            .unwrap();
        };
        row(now - 600, "m", 200, 50);
        row(now - 140, "m", 500, 0);
        row(now - 130, "m", 500, 0);
        row(now - 300, "m", 429, 0); // a limit is not a verdict
        row(now - 300, "checked", 400, 0);
        s.db.execute("INSERT INTO model_checks VALUES('checked','k','vision','unsupported','',?)", [now - 290]).unwrap();
    }
    let o = p.outcomes();
    let m = o.get("m").unwrap();
    assert_eq!((m.tries, m.answered), (3, 1));
    let (today, _) = oscar_core::providers::limits::day_and_month_start();
    if today <= now - 140 {
        assert_eq!(m.failed_in_a_row, 2, "two failures today");
    }
    assert!(!o.contains_key("checked"), "check probes are not real use");
}

#[test]
fn cloudflare_models_are_named_as_requests_name_them() {
    let item = json!({
        "id": "f8a7e29e-0000-0000-0000-000000000000",
        "name": "@cf/openai/gpt-oss-20b",
        "task": {"name": "Text Generation"},
        "properties": [{"property_id": "context_window", "value": "128000"}, {"property_id": "function_calling", "value": "true"}]
    });
    let spec = oscar_core::providers::describe("cloudflare", &item).unwrap();
    assert_eq!(spec.id, "cloudflare::@cf/openai/gpt-oss-20b");
    assert_eq!(spec.name, "gpt-oss-20b");
    assert_eq!(spec.kind.as_deref(), Some("chat"));
    assert_eq!(spec.context, Some(128000));
    assert_eq!(spec.tools, Some(true));
    let embed = json!({"id": "x", "name": "@cf/baai/bge-m3", "task": {"name": "Text Embeddings"}});
    assert_eq!(oscar_core::providers::describe("cloudflare", &embed).unwrap().kind.as_deref(), Some("embedding"));
}

#[test]
fn a_cloudflare_model_refusal_does_not_rest_the_key() {
    use oscar_core::providers::adapters::key_still_good;
    assert!(key_still_good("cloudflare", 403, "AiError: Model @cf/x is not available on the Workers Free plan"));
    assert!(!key_still_good("cloudflare", 403, "Authentication error"));
    assert!(!key_still_good("cloudflare", 401, "anything"));
    assert!(!key_still_good("groq", 403, "Forbidden"));
}
