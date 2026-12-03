use oscar_core::{
    action::Action,
    documents::{self, Passage},
    domain::SearchMode,
    providers::{
        adapters::{event_text, request_body},
        research, routing, Auth, Platform, Protocol, Provider, Spec, Target,
    },
    store::Store,
};
use serde_json::json;
use std::sync::{Arc, Mutex};

/// Forms decode exactly as a surface would send them.
macro_rules! form {
    ($action:literal, $variant:ident, $arg:tt) => {
        match Action::decode($action, json!($arg)).unwrap() {
            Action::$variant(form) => form,
            other => panic!("{other:?}"),
        }
    };
}
fn platform() -> (tempfile::TempDir, Arc<Platform>) {
    let d = tempfile::tempdir().unwrap();
    std::fs::write(d.path().join(".env.local"),"GROQ_API_KEY_1=test-environment-key-one\nGROQ_API_KEY_2=test-environment-key-one\nGROQ_API_KEY_3=test-environment-key-three\nZAI_CODING_API_KEY_1=test-restricted-coding-key\nOSCAR_KEY_SLOT=all\n").unwrap();
    let s = Store::open(&d.path().join("oscar.sqlite")).unwrap();
    let p = Platform::new(d.path(), Arc::new(Mutex::new(s))).unwrap();
    (d, p)
}
#[test]
fn numbered_credentials_and_duplicates() {
    let (d, p) = platform();
    let before = std::fs::read(d.path().join(".env.local")).unwrap();
    let all = p.providers().unwrap();
    let groq = all.iter().find(|p| p.provider.id == "groq").unwrap();
    assert_eq!(groq.credentials.len(), 3);
    assert_eq!(
        groq.credentials.iter().filter(|c| c.duplicate == 1).count(),
        2
    );
    assert!(!json!(all).to_string().contains("test-environment-key"));
    assert_eq!(std::fs::read(d.path().join(".env.local")).unwrap(), before);
}

#[test]
fn waterfall_thinking_speaks_each_models_own_levels() {
    let decision = routing::decide("Write a note", SearchMode::Off, false, false);
    let mut qwen = Spec::manual("groq", "qwen/qwen3.8-27b");
    qwen.reasoning = ["none", "default", "low", "medium", "high"]
        .map(String::from)
        .into();
    let mut oss = Spec::manual("groq", "openai/gpt-oss-120b");
    oss.reasoning = ["low", "medium", "high"].map(String::from).into();
    let plain = Spec::manual("groq", "llama");
    let level = |s: &Spec, mode, own| routing::waterfall_reasoning(s, mode, own, &decision);
    assert_eq!(level(&qwen, "off", None).as_deref(), Some("none"));
    // GPT-OSS always thinks; Off is its least.
    assert_eq!(level(&oss, "off", None).as_deref(), Some("low"));
    assert_eq!(level(&qwen, "deep", None).as_deref(), Some("high"));
    assert_eq!(
        level(&oss, "auto", Some("medium")).as_deref(),
        Some("medium")
    );
    assert_eq!(level(&plain, "deep", None), None);
}

#[test]
fn a_chosen_model_answers_alone_and_old_fallbacks_become_a_waterfall() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("oscar.sqlite");
    {
        let s = Store::open(&file).unwrap();
        s.set("model", "groq::openai/gpt-oss-20b").unwrap();
        s.set("waterfall", json!([{"model":"groq::openai/gpt-oss-120b"}]))
            .unwrap();
    }
    let s = Store::open(&file).unwrap();
    let settings = s.settings();
    assert!(settings.waterfall.is_empty());
    let mine = &settings.waterfall_profiles[0];
    assert_eq!(
        (mine.id.as_str(), mine.name.as_str()),
        ("fallbacks", "My fallbacks")
    );
    let order: Vec<_> = mine.models.iter().map(|m| m.model.as_str()).collect();
    assert_eq!(
        order,
        ["groq::openai/gpt-oss-20b", "groq::openai/gpt-oss-120b"]
    );

    let (_dir, platform) = platform();
    platform
        .store
        .lock()
        .unwrap()
        .set("waterfall", json!([{"model":"groq::openai/gpt-oss-120b"}]))
        .unwrap();
    let (targets, _) = platform
        .targets(
            "groq::openai/gpt-oss-20b",
            "Write a note",
            false,
            false,
            None,
        )
        .unwrap();
    assert_eq!(targets.len(), 1, "no hidden fallback behind a chosen model");
}

#[test]
fn office_visual_review_reads_only_supported_embedded_images() {
    use std::io::Write;
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("sample.docx");
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&file).unwrap());
    let options = zip::write::SimpleFileOptions::default();
    for name in ["word/media/figure.png", "word/unrelated.png"] {
        zip.start_file(name, options).unwrap();
        zip.write_all(include_bytes!("../../../../tests/attachments/square.png"))
            .unwrap();
    }
    zip.finish().unwrap();
    let previews = documents::embedded_visuals(&documents::Attachment {
        id: "sample".into(),
        name: "sample.docx".into(),
        mime: String::new(),
        bytes: 0,
        path: file.to_string_lossy().into(),
    })
    .unwrap();
    assert_eq!(previews.len(), 1);
    assert!(previews[0].name.contains("figure.png"));
    assert!(previews[0].url.starts_with("data:image/png;base64,"));
}

#[test]
fn named_waterfall_preserves_order_and_skips_disabled_steps() {
    let (_dir, platform) = platform();
    platform
        .store
        .lock()
        .unwrap()
        .set(
            "waterfall_profiles",
            json!([{
                "id":"writing","name":"Writing","models":[
                    {"model":"groq::openai/gpt-oss-20b","enabled":false},
                    {"model":"groq::openai/gpt-oss-120b","reasoning":"low"},
                    {"model":"groq::openai/gpt-oss-120b","reasoning":"high"}
                ]
            }]),
        )
        .unwrap();
    let (targets, _) = platform
        .targets("waterfall:writing", "Write a note", false, false, None)
        .unwrap();
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].spec.model, "openai/gpt-oss-120b");
    assert_eq!(targets[0].reasoning.as_deref(), Some("low"));
    assert!(platform
        .targets("waterfall:missing", "Write a note", false, false, None)
        .is_err());
}

#[test]
fn task_ratings_override_overall_without_weakening_constraints() {
    let mut a = Spec::manual("one", "general");
    a.context = Some(32000);
    a.quality = Some(95.);
    let mut b = a.clone();
    b.id = "specialist".into();
    b.quality = Some(60.);
    b.task_quality.insert("programming".into(), 99.);
    let d = routing::decide("debug this Rust function", SearchMode::Off, false, false);
    assert_eq!(
        routing::rank(vec![a.clone(), b.clone()], "super", &d, 100, None).unwrap()[0].id,
        "specialist"
    );
    assert!(routing::rank(vec![a, b], "super", &d, 100, Some(0.)).is_err());
    let (_dir, p) = platform();
    assert!(p
        .register(&form!("registerModel", RegisterModel, {"provider":"groq","model":"test","task_quality":{"programming":95}}))
        .is_err());
    let saved=p.register(&form!("registerModel", RegisterModel, {"provider":"groq","model":"test","task_quality":{"programming":95},"evaluation_evidence":"Three coding fixtures, 2026-11-10"})).unwrap();
    assert_eq!(saved.task_quality["programming"], 95.);
}

#[test]
fn decision_model_cannot_override_search_off_or_vision() {
    let original = routing::decide(
        "Can you explain which of these options would be appropriate for my situation",
        SearchMode::Off,
        false,
        false,
    );
    assert!(routing::ambiguous(
        "Can you explain which of these options would be appropriate for my situation",
        &original
    ));
    let refined = routing::classified(
        &json!({"task":"research","complex":true,"search":true,"vision":true}),
        &original,
        SearchMode::Off,
    )
    .unwrap();
    assert!(!refined.search);
    assert!(!refined.vision);
    assert!(routing::classified(
        &json!({"task":"execute shell","complex":true,"search":true}),
        &original,
        SearchMode::Auto
    )
    .is_err());
    assert!(!routing::ambiguous("Hello", &original));
}

#[test]
fn prediction_lifecycle_never_uses_foreign_urls_or_nontext_outputs() {
    use oscar_core::providers::adapters::{prediction_url, replicate_output};
    assert_eq!(
        prediction_url("https://api.replicate.com/v1", "abc123").unwrap(),
        "https://api.replicate.com/v1/predictions/abc123"
    );
    for id in ["../keys", "https://evil.example", "a?b", "a/b", ""] {
        assert!(prediction_url("https://api.replicate.com/v1", id).is_err());
    }
    assert_eq!(
        replicate_output(&json!({"output":["one ","two"]})).unwrap(),
        "one two"
    );
    assert!(replicate_output(&json!({"output":{"image":"file"}})).is_err());
}
#[test]
fn arbitrary_protected_credentials_and_replacement() {
    let (d, p) = platform();
    for i in 0..6 {
        p.save_credential(&form!("saveCredential", SaveCredential, {"provider":"openrouter","nickname":format!("Key {i}"),"secret":format!("test-only-settings-secret-{i}")})).unwrap();
    }
    let s = p.store.lock().unwrap();
    // The developer's own environment may also hold an OpenRouter key.
    let sealed: Vec<String> = s
        .rows(
            "SELECT secret FROM cloud_credentials WHERE provider='openrouter' AND source='settings'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(sealed.len(), 6);
    assert!(!sealed.concat().contains("test-only"));
    drop(s);
    let env_before = std::fs::read(d.path().join(".env.local")).unwrap();
    p.save_credential(&form!("saveCredential", SaveCredential, {"id":"groq:GROQ_API_KEY_3","provider":"groq","nickname":"Replacement","secret":"test-new-protected-replacement"})).unwrap();
    assert_eq!(
        std::fs::read(d.path().join(".env.local")).unwrap(),
        env_before
    );
    let replaced = p
        .store
        .lock()
        .unwrap()
        .number(
            "SELECT enabled FROM cloud_credentials WHERE id='groq:GROQ_API_KEY_3'",
            [],
        )
        .unwrap();
    assert_eq!(replaced, 0);
}
#[test]
fn restricted_product_cannot_escape_catalog() {
    let (_d, p) = platform();
    assert!(p
        .register(&form!("registerModel", RegisterModel, {"provider":"zai-coding","model":"glm"}))
        .is_err());
    assert!(p.save_credential(&form!("saveCredential", SaveCredential, {"provider":"groq","nickname":"restricted","secret":"test-restricted-coding-key"})).is_err());
}
#[test]
fn custom_cloud_blocks_unsafe_destinations() {
    let (_d, p) = platform();
    for base in [
        "http://example.com/v1",
        // A server on this computer is allowed for an owner's endpoint (custom_endpoints.rs);
        // the LAN and the metadata address never are.
        "https://192.168.1.10/v1",
        "https://169.254.169.254/latest",
        "https://user:secret@example.com",
    ] {
        assert!(p
            .save_provider(&form!("saveProvider", SaveProvider, {"name":"custom","base":base,"protocol":"openai"}))
            .is_err());
    }
    let provider = p
        .save_provider(&form!("saveProvider", SaveProvider, {"name":"custom","base":"https://api.example.com/v1","protocol":"anthropic"}))
        .unwrap();
    assert_eq!(provider.auth, Auth::AnthropicKey);
}
#[test]
fn every_catalog_entry_has_documented_protocol() {
    let (_d, p) = platform();
    let all = p.providers().unwrap();
    assert!(all.len() >= 34);
    for entry in all {
        let docs = entry.provider.about["docs"].as_str().unwrap_or_default();
        // Unofficial relays publish no API docs OSCAR could check: none is invented.
        if entry.provider.is_relay() {
            assert!(docs.is_empty() && entry.data_policy.contains("no published policy"), "{}", entry.provider.id);
            continue;
        }
        assert!(docs.starts_with("https://"), "{}", entry.provider.id);
    }
}
fn target(protocol: Protocol) -> Target {
    let mut spec = Spec::manual("test", "test-model");
    spec.context = Some(32768);
    spec.output = Some(1024);
    let provider: Provider = serde_json::from_value(json!({
        "id":"test", "protocol":protocol, "base":"https://api.example.com/v1",
        "auth":"bearer", "account":"test-account", "kind":"inference", "enabled":true
    }))
    .unwrap();
    Target {
        spec,
        provider,
        credential: None,
        reasoning: None,
        private: false,
    }
}
#[test]
fn adapter_families_use_actual_protocol_shapes() {
    let messages =
        json!([{"role":"system","content":"System"},{"role":"user","content":"Question"}]);
    for protocol in [
        Protocol::OpenAi,
        Protocol::Responses,
        Protocol::Anthropic,
        Protocol::Gemini,
        Protocol::Cohere,
        Protocol::Ollama,
        Protocol::Bedrock,
        Protocol::Replicate,
        Protocol::Cloudflare,
    ] {
        let t = target(protocol);
        let (url, body) = request_body(&t, messages.clone(), false, true).unwrap();
        assert!(url.starts_with("https://api.example.com/"));
        assert!(body.to_string().contains("Question"));
        match protocol {
            Protocol::Anthropic => {
                assert_eq!(body["system"], "System");
                assert_eq!(body["messages"].as_array().unwrap().len(), 1);
            }
            Protocol::Gemini => assert!(body["contents"].is_array()),
            Protocol::Responses => assert_eq!(body["store"], false),
            Protocol::Bedrock => assert!(body["inferenceConfig"].is_object()),
            Protocol::Replicate => assert!(body["input"]["prompt"].is_string()),
            _ => {}
        }
        assert!(body["reasoning_effort"].is_null());
    }
}
#[test]
fn groq_gpt_oss_structured_completion_hides_reasoning() {
    let mut t = target(Protocol::OpenAi);
    t.spec.provider = "groq".into();
    t.spec.model = "openai/gpt-oss-20b".into();
    t.spec.structured = Some(true);
    let messages = json!([{"role":"user","content":"Return a JSON object."}]);
    let (_, body) = request_body(&t, messages.clone(), true, false).unwrap();
    assert_eq!(body["response_format"]["type"], "json_object");
    assert_eq!(body["reasoning_format"], "hidden");
    let (_, chat) = request_body(&t, messages, false, true).unwrap();
    assert!(chat.get("reasoning_format").is_none());
}

#[test]
fn reasoning_is_model_specific() {
    let mut t = target(Protocol::OpenAi);
    t.spec.reasoning = vec!["low".into(), "high".into()];
    t.spec.reasoning_parameter = Some("reasoning_effort".into());
    let d = routing::decide("Prove this theorem", SearchMode::Auto, false, false);
    assert_eq!(
        routing::select_reasoning(&t.spec, "auto", &d),
        Some("high".into())
    );
    // A level the model doesn't offer no longer fails the turn: it gets its usual one.
    assert_eq!(routing::select_reasoning(&t.spec, "xhigh", &d), Some("low".into()));
    t.reasoning = Some("high".into());
    assert_eq!(
        request_body(&t, json!([]), false, true).unwrap().1["reasoning_effort"],
        "high"
    );
}
#[test]
fn provider_wide_cooldowns_do_not_rotate_keys() {
    let (_d, p) = platform();
    p.record_status("groq:GROQ_API_KEY_1", 429, 30).unwrap();
    assert!(p.credential("groq", None).is_err());
    let rotate = form!("setSettings", SetSettings, {"rotate_keys": true});
    p.store.lock().unwrap().apply_settings(&rotate).unwrap();
    p.change_credential(
        &form!("credentialAction", CredentialAction, {"id":"groq:GROQ_API_KEY_1","enabled":true}),
    )
    .unwrap();
    p.change_credential(
        &form!("credentialAction", CredentialAction, {"id":"groq:GROQ_API_KEY_2","enabled":true}),
    )
    .unwrap();
    p.change_credential(
        &form!("credentialAction", CredentialAction, {"id":"groq:GROQ_API_KEY_3","enabled":true}),
    )
    .unwrap();
    p.record_status("groq:GROQ_API_KEY_1", 429, 30).unwrap();
    let (next, _) = p.credential("groq", None).unwrap();
    assert_ne!(
        next, "groq:GROQ_API_KEY_1",
        "the owner allowed moving to another key"
    );
    let all = p.providers().unwrap();
    assert!(!json!(all).to_string().contains("test-environment-key"));
}
#[test]
fn automatic_modes_respect_unknown_and_ceiling() {
    let mut a = target(Protocol::OpenAi).spec;
    a.id = "a".into();
    a.input_price = Some(1.);
    a.output_price = Some(2.);
    a.quality = Some(50.);
    let mut b = a.clone();
    b.id = "b".into();
    b.input_price = Some(0.);
    b.output_price = Some(0.);
    b.free = true;
    b.free_verified_at = Some(chrono::Utc::now().timestamp());
    b.quality = Some(40.);
    let d = routing::decide("hello", SearchMode::Auto, false, false);
    assert_eq!(
        routing::rank(vec![a.clone(), b.clone()], "efficient", &d, 100, None).unwrap()[0].id,
        "b"
    );
    assert_eq!(
        routing::rank(vec![a.clone(), b.clone()], "super", &d, 100, None).unwrap()[0].id,
        "a"
    );
    assert_eq!(
        routing::rank(vec![a, b], "free", &d, 100, Some(0.)).unwrap()[0].id,
        "b"
    );
}
#[test]
fn stream_delta_never_exposes_thinking() {
    let event = json!({"type":"content_block_delta","delta":{"type":"thinking_delta","thinking":"private reasoning"}});
    assert_eq!(event_text(Protocol::Anthropic, &event), None);
}
#[test]
fn source_links_cannot_be_fabricated() {
    let sources = vec![json!({"title":"Official docs","url":"https://docs.example.com/page"})];
    let answer = research::ground_links(
        "Verified [W1]. Invalid [W9]. [invented](https://evil.example)",
        &sources,
    );
    assert!(answer.contains("[Official docs](https://docs.example.com/page)"));
    assert!(!answer.contains("https://evil.example"));
    assert!(answer.contains("source unavailable"));
}
#[test]
fn text_and_office_parser_bounds() {
    assert_eq!(
        documents::extract(b"original text", "notes.txt").unwrap(),
        "original text"
    );
    assert!(documents::extract(b"not a pdf", "fake.pdf").is_err());
    assert!(documents::extract(b"macro", "file.docm").is_err());
}

#[test]
fn citation_and_conflict_guards() {
    let e = [Passage::Text {
        attachment: "abc-123".into(),
        name: "plan.txt".into(),
        chunk: 2,
        text: "Launch 18 December".into(),
    }];
    assert_eq!(
        documents::ground_references("[D:abc-123:2] [D:abc-123:3]", &e),
        "[D:abc-123:2] [document source unavailable]"
    );
    let a =
        json!({"ref":"W1","excerpt":"Juniper public project launch target deadline December 12"});
    let b =
        json!({"ref":"W2","excerpt":"Juniper public project launch target deadline December 18"});
    assert_eq!(research::possible_conflicts(&[a, b]).len(), 1);
    let grounded = research::ground_links(
        "Raw https://madeup.example/x <a href=\"https://invented.example\">bad</a>",
        &[],
    );
    assert!(!grounded.contains("https://"));
}

#[test]
fn research_dedup_retains_document_identity_and_search_off() {
    use oscar_core::providers::research::{canonical_source, queries};
    assert_eq!(
        canonical_source("https://example.com/doc?id=1&utm_source=test#heading").unwrap(),
        "https://example.com/doc?id=1"
    );
    assert_ne!(
        canonical_source("https://example.com/doc?id=1").unwrap(),
        canonical_source("https://example.com/doc?id=2").unwrap()
    );
    assert!(canonical_source("https://127.0.0.1/doc").is_err());
    assert_eq!(queries("Rust versus Go", true), vec!["Rust", "Go"]);
    assert!(!routing::decide("research current news", SearchMode::Off, false, false).search);
}
#[test]
fn stale_free_and_image_constraints() {
    let mut m = target(Protocol::OpenAi).spec;
    m.free = true;
    m.input_price = Some(0.);
    m.output_price = Some(0.);
    m.free_verified_at = Some(chrono::Utc::now().timestamp() - 90000);
    assert!(routing::rank(
        vec![m.clone()],
        "free",
        &routing::decide("hello", SearchMode::Off, false, false),
        100,
        None
    )
    .is_err());
    m.free_verified_at = Some(chrono::Utc::now().timestamp());
    assert!(routing::rank(
        vec![m.clone()],
        "free",
        &routing::decide("image", SearchMode::Off, true, false),
        100,
        None
    )
    .is_err());
    m.vision = Some(true);
    assert!(routing::rank(
        vec![m],
        "free",
        &routing::decide("image", SearchMode::Off, true, false),
        100,
        None
    )
    .is_ok());
}
#[test]
fn image_translation_all_native_families() {
    let messages = json!([{"role":"user","content":[{"type":"text","text":"Inspect"},{"type":"image_url","image_url":{"url":"data:image/png;base64,aGVsbG8="}}]}]);
    for protocol in [
        Protocol::Anthropic,
        Protocol::Gemini,
        Protocol::Responses,
        Protocol::Ollama,
        Protocol::Bedrock,
    ] {
        let (_, body) = request_body(&target(protocol), messages.clone(), false, true).unwrap();
        assert!(body.to_string().contains("aGVsbG8="), "{protocol:?}");
        if protocol != Protocol::Responses {
            assert!(!body.to_string().contains("image_url"), "{protocol:?}");
        }
    }
}

#[test]
fn a_free_account_covers_unpriced_models_and_list_prices_only_where_unbillable() {
    let (_d, p) = platform();
    let verify = |id: &str| {
        p.store
            .lock()
            .unwrap()
            .db
            .execute(
                "INSERT OR REPLACE INTO model_checks VALUES(?,'k','chat','works','',0)",
                [id],
            )
            .unwrap();
    };
    let spec = |provider: &str, price: Option<f64>| {
        let mut m = Spec::manual(provider, "some-model");
        m.context = Some(32768);
        m.input_price = price;
        m.output_price = price;
        p.persist(&m, true).unwrap();
        verify(&m.id);
        p.toggle_model("groq::openai/gpt-oss-20b", false).unwrap();
        p.toggle_model("groq::openai/gpt-oss-120b", false).unwrap();
    };
    let free = || p.targets("auto:free", "hello", false, false, None);
    spec("groq", None);
    assert!(free().is_err(), "nothing is free until the owner says so");
    assert!(p.background_targets().is_err());
    p.change_credential(
        &form!("credentialAction", CredentialAction, {"id":"environment","free_account":true}),
    )
    .unwrap();
    let (targets, _) = free().unwrap();
    assert!(targets[0].spec.free);
    assert!(targets[0].credential.is_some(), "uses the free key itself");
    assert!(p.background_targets().unwrap()[0].private);
    // The flag leaves keys enabled and does not reach the catalogue.
    assert!(p.spec("groq::some-model").unwrap().input_price.is_none());
    // Groq cannot bill a free account, so its list price does not make it paid.
    spec("groq", Some(0.2));
    assert!(free().is_ok());
    // Z.ai can bill a key that holds credit: a priced model is never free there.
    p.toggle_model("groq::some-model", false).unwrap();
    spec("zai", Some(0.2));
    assert!(free().is_err());
}

#[test]
fn background_work_needs_an_approved_provider_and_the_switch() {
    let (_d, p) = platform();
    p.change_credential(
        &form!("credentialAction", CredentialAction, {"id":"environment","free_account":true}),
    )
    .unwrap();
    let set = |patch| {
        let patch = form!("setSettings", SetSettings, patch);
        p.store.lock().unwrap().apply_settings(&patch).unwrap();
    };
    assert!(p.background_targets().is_ok());
    set(json!({"background_providers":["ollama"]}));
    assert!(p.background_targets().is_err());
    set(json!({"background_providers":["groq"]}));
    assert!(p.background_targets().is_ok());
    set(json!({"background_models":false}));
    assert!(p.background_targets().is_err());
}
#[test]
fn a_replaced_environment_key_is_not_assumed_free() {
    let (d, p) = platform();
    p.change_credential(
        &form!("credentialAction", CredentialAction, {"id":"environment","free_account":true}),
    )
    .unwrap();
    let store = p.store.clone();
    drop(p);
    std::fs::write(
        d.path().join(".env.local"),
        "GROQ_API_KEY_1=a-different-account-key\nGROQ_API_KEY_3=test-environment-key-three\n",
    )
    .unwrap();
    let p = Platform::new(d.path(), store).unwrap();
    let flag = |id: &str| {
        p.credentials("groq")
            .unwrap()
            .into_iter()
            .find(|c| c.id == id)
            .unwrap()
            .free_account
    };
    assert!(!flag("groq:GROQ_API_KEY_1"));
    assert!(flag("groq:GROQ_API_KEY_3"));
}
#[test]
fn private_work_refuses_hosts_that_collect_data() {
    let mut t = target(Protocol::OpenAi);
    t.spec.provider = "openrouter".into();
    t.spec.free = true;
    t.private = true;
    let (_, body) = request_body(&t, json!([]), true, false).unwrap();
    assert_eq!(body["provider"]["data_collection"], "deny");
    assert_eq!(body["provider"]["max_price"]["prompt"], 0);
}

#[test]
fn a_rejected_key_is_set_aside_until_the_owner_re_enables_it() {
    let (_d, p) = platform();
    p.record_status("groq:GROQ_API_KEY_3", 401, 0).unwrap();
    let usable = |id: &str| p.credential("groq", Some(id)).is_ok();
    assert!(!usable("groq:GROQ_API_KEY_3"));
    assert!(usable("groq:GROQ_API_KEY_1"), "other keys carry on");
    let summary = p.credentials("groq").unwrap();
    let dead = summary
        .iter()
        .find(|c| c.id == "groq:GROQ_API_KEY_3")
        .unwrap();
    assert_eq!(dead.last_error.as_deref(), Some("Rejected by the provider"));
    p.change_credential(
        &form!("credentialAction", CredentialAction, {"id":"groq:GROQ_API_KEY_3","enabled":true}),
    )
    .unwrap();
    assert!(usable("groq:GROQ_API_KEY_3"));
}

// ---- Discovery, billing and checks (Phase 4) ----

#[test]
fn listings_say_what_each_model_can_do() {
    use oscar_core::providers::describe;
    let groq = describe("groq", &json!({"active":true,"context_window":131072,"id":"openai/gpt-oss-120b","input_modalities":["text"],"max_completion_tokens":65536,"name":"GPT OSS 120B","output_modalities":["text"],"pricing":{"completion":"0.0000006","prompt":"0.00000015"},"supported_features":["tools","json_mode","structured_outputs","reasoning"]})).unwrap();
    assert_eq!(
        (groq.context, groq.tools, groq.vision),
        (Some(131072), Some(true), Some(false))
    );
    assert_eq!(groq.kind.as_deref(), Some("chat"));
    assert!((groq.input_price.unwrap() - 0.15).abs() < 1e-9);
    assert_eq!(groq.reasoning, ["low", "medium", "high"]);
    let whisper = describe("groq", &json!({"id":"whisper-large-v3","context_window":448,"input_modalities":["audio"],"output_modalities":["transcription"]})).unwrap();
    assert_eq!(whisper.kind.as_deref(), Some("audio"));
    assert!(describe("groq", &json!({"id":"old","active":false})).is_none());
    let gemini = describe("gemini", &json!({"displayName":"Gemini 3.5 Flash","inputTokenLimit":1048576,"name":"models/gemini-3.5-flash","outputTokenLimit":65536,"supportedGenerationMethods":["generateContent","countTokens"]})).unwrap();
    assert_eq!(
        (
            gemini.model.as_str(),
            gemini.context,
            gemini.kind.as_deref()
        ),
        ("gemini-3.5-flash", Some(1048576), Some("chat"))
    );
    assert_eq!(gemini.name, "Gemini 3.5 Flash");
    let embed = describe("gemini", &json!({"name":"models/gemini-embedding-001","supportedGenerationMethods":["embedContent"]})).unwrap();
    assert_eq!(embed.kind.as_deref(), Some("embedding"));
    let ollama = describe("ollama", &json!({"capabilities":["completion","thinking","tools","vision"],"model":"gemma4:31b","name":"gemma4:31b"})).unwrap();
    assert_eq!(
        (ollama.tools, ollama.vision, ollama.kind.as_deref()),
        (Some(true), Some(true), Some("chat"))
    );
    let nvidia = describe(
        "nvidia",
        &json!({"id":"nvidia/nv-embedqa","model_type":"embedding","supports_tools":false}),
    )
    .unwrap();
    assert_eq!(
        (nvidia.kind.as_deref(), nvidia.tools),
        (Some("embedding"), Some(false))
    );
    let zai = describe("zai", &json!({"id":"glm-5.3-flash","object":"model"})).unwrap();
    assert_eq!(
        (zai.context, zai.kind),
        (None, None),
        "unknown stays unknown"
    );
    // OpenRouter lists its routers at -1: the price varies, so it is unknown.
    let router = describe("openrouter", &json!({"id":"openrouter/auto","name":"Auto Router","context_length":2000000,"pricing":{"prompt":"-1","completion":"-1"}})).unwrap();
    assert_eq!((router.input_price, router.output_price), (None, None));
}

#[test]
fn list_prices_count_only_where_a_free_account_can_be_billed() {
    let (_d, p) = platform();
    p.change_credential(
        &form!("credentialAction", CredentialAction, {"id":"environment","free_account":true}),
    )
    .unwrap();
    let priced = |provider: &str| {
        let mut m = Spec::manual(provider, "m");
        m.input_price = Some(0.15);
        m.output_price = Some(0.6);
        m
    };
    assert!(
        p.free_here(&priced("groq")),
        "Groq cannot bill a free account"
    );
    // No OpenRouter key is free-flagged in this fixture's environment, so add one.
    p.save_credential(&form!("saveCredential", SaveCredential, {"provider":"openrouter","secret":"test-openrouter-free-key"}))
        .unwrap();
    p.change_credential(
        &form!("credentialAction", CredentialAction, {"id":"environment","free_account":true}),
    )
    .unwrap();
    assert!(
        !p.free_here(&priced("openrouter")),
        "a key with credit could pay"
    );
    let mut zero = priced("openrouter");
    zero.input_price = Some(0.);
    zero.output_price = Some(0.);
    assert!(p.free_here(&zero));
    // A router's price varies by request, so it is unknown, and unknown can cost money.
    let mut router = priced("openrouter");
    router.input_price = None;
    router.output_price = None;
    assert!(!p.free_here(&router), "unknown price on a billing provider");
    assert!(p.free_here(&{
        let mut g = router.clone();
        g.provider = "groq".into();
        g
    }));
}

#[test]
fn automatic_modes_use_only_models_that_passed_a_live_check() {
    let (_d, p) = platform();
    // Before any model is checked (a new install), Auto Free still answers, from free models.
    p.change_credential(
        &form!("credentialAction", CredentialAction, {"id":"environment","free_account":true}),
    )
    .unwrap();
    let (first, _) = p.targets("auto:free", "hello", false, false, None).unwrap();
    assert!(!first.is_empty() && first.iter().all(|t| t.spec.free));
    p.store
        .lock()
        .unwrap()
        .db
        .execute(
            "INSERT INTO model_checks VALUES('groq::openai/gpt-oss-20b','groq:GROQ_API_KEY_1','chat','works','',0)",
            [],
        )
        .unwrap();
    // Once a provider has a checked model, Auto uses only its checked ones, first. Providers
    // with nothing checked yet still take part, after them, with their unchecked models.
    let (targets, _) = p.targets("auto:free", "hello", false, false, None).unwrap();
    assert_eq!(targets[0].spec.id, "groq::openai/gpt-oss-20b");
    assert_eq!(targets.iter().filter(|t| t.spec.provider == "groq").count(), 1);
    assert!(targets.iter().all(|t| t.spec.free));
    // Super never fails for want of hand-entered scores: it ranks on what the listing shows.
    let (best, _) = p.targets("auto:super", "hello", false, false, None).unwrap();
    assert!(!best.is_empty());
    let listed = p.models(Some("groq")).unwrap();
    assert!(listed.iter().any(|m| m.verified && m.free_here));
}

#[test]
fn remaining_quota_is_kept_when_the_provider_reports_it() {
    use reqwest::header::{HeaderMap, HeaderValue};
    let (_d, p) = platform();
    let mut headers = HeaderMap::new();
    headers.insert(
        "x-ratelimit-remaining-requests",
        HeaderValue::from_static("997"),
    );
    headers.insert(
        "x-ratelimit-limit-requests",
        HeaderValue::from_static("1000"),
    );
    headers.insert(
        "x-ratelimit-remaining-tokens",
        HeaderValue::from_static("7200"),
    );
    p.record_quota("groq:GROQ_API_KEY_1", "groq::openai/gpt-oss-20b", &headers)
        .unwrap();
    let quota = p.quota("groq::openai/gpt-oss-20b").unwrap();
    assert_eq!(
        (
            quota["requests_left"].clone(),
            quota["requests_limit"].clone()
        ),
        (json!(997), json!(1000))
    );
    p.record_quota("groq:GROQ_API_KEY_1", "groq::other", &HeaderMap::new())
        .unwrap();
    assert!(
        p.quota("groq::other").is_none(),
        "not reported means unknown"
    );
}

#[test]
fn check_failures_are_named_honestly() {
    use oscar_core::providers::checks::{classify, Status};
    let named = |text: &str| classify(&anyhow::anyhow!(text.to_owned()));
    assert_eq!(
        named("Z.ai returned HTTP 402. Insufficient balance"),
        Status::Billing
    );
    assert_eq!(
        named("GroqCloud returned HTTP 404. model not found"),
        Status::Gone
    );
    assert_eq!(
        named("NVIDIA returned HTTP 401. Check this credential"),
        Status::AuthFailed
    );
    assert_eq!(named("Stream interrupted."), Status::Failed);
}

#[test]
fn a_limit_on_one_model_leaves_the_others_usable() {
    let (_d, p) = platform();
    p.record_limit("groq:GROQ_API_KEY_1", "groq::openai/gpt-oss-120b", 60)
        .unwrap();
    let busy = p.credential_for("groq", None, Some("groq::openai/gpt-oss-120b"));
    assert!(
        busy.is_err(),
        "every key of the account waits on that model"
    );
    let other = p.credential_for("groq", None, Some("groq::openai/gpt-oss-20b"));
    assert!(other.is_ok(), "other models carry on");
}

#[test]
fn a_checked_model_without_a_listed_context_is_usable_within_the_checked_size() {
    let (_d, p) = platform();
    p.change_credential(
        &form!("credentialAction", CredentialAction, {"id":"environment","free_account":true}),
    )
    .unwrap();
    let m = Spec::manual("groq", "no-context");
    p.persist(&m, true).unwrap();
    let err = p
        .targets("groq::no-context", "hello", false, false, None)
        .unwrap_err()
        .to_string();
    assert!(err.contains("hasn't been checked"), "{err}");
    assert!(!err.contains("image"), "no images were sent: {err}");
    p.store
        .lock()
        .unwrap()
        .db
        .execute(
            "INSERT OR REPLACE INTO model_checks VALUES('groq::no-context','k','chat','works','',0)",
            [],
        )
        .unwrap();
    let (targets, _) = p
        .targets("groq::no-context", "hello", false, false, None)
        .unwrap();
    assert_eq!(
        targets[0].spec.context,
        Some(oscar_core::providers::routing::PROVEN_CONTEXT)
    );
}
