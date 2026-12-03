//! Live: what each of the owner's providers actually reports about usage. One tiny request
//! per free model, plus the free key-info endpoints. Prints header names and numbers only.
//! Run with: cargo test -p oscar-core --test live_usage -- --ignored --nocapture
use oscar_core::{action::Action, runtime::Runtime};
use serde_json::{json, Value};
use std::{path::Path, time::Duration};

fn numbers(prefix: &str, v: &Value, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            for (k, v) in map {
                // Labels can hold a masked key or a name; only numbers and flags are printed.
                if k == "label" || k == "name" || k == "email" {
                    continue;
                }
                numbers(&format!("{prefix}{k}."), v, out);
            }
        }
        Value::Array(items) => {
            for (i, v) in items.iter().take(3).enumerate() {
                numbers(&format!("{prefix}{i}."), v, out);
            }
        }
        Value::Number(_) | Value::Bool(_) | Value::Null => {
            out.push(format!("{}={v}", prefix.trim_end_matches('.')))
        }
        Value::String(s) if s.len() < 40 && !s.contains(' ') && prefix.contains("reset") => {
            out.push(format!("{}={s}", prefix.trim_end_matches('.')))
        }
        _ => {}
    }
}

fn limit_headers(headers: &reqwest::header::HeaderMap) -> Vec<String> {
    let mut found: Vec<String> = headers
        .iter()
        .filter(|(n, _)| {
            let n = n.as_str();
            n.contains("ratelimit")
                || n.contains("retry")
                || n.contains("quota")
                || n.contains("limit")
        })
        .map(|(n, v)| {
            let v = v.to_str().unwrap_or("?");
            let shown = if v.len() < 32 { v } else { "(long)" };
            format!("{n}: {shown}")
        })
        .collect();
    found.sort();
    found
}

#[tokio::test]
#[ignore = "live: spends one free request per provider"]
async fn what_each_provider_reports_about_usage() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let rt = Runtime::open(repo, &dir.path().join("oscar.sqlite"), |_| {}).unwrap();
    rt.act(
        Action::decode(
            "credentialAction",
            json!({"id": "environment", "free_account": true}),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let http = reqwest::Client::new();
    let key = |p: &str| rt.platform.credential(p, None).ok().map(|(_, k)| k);
    let chat = |model: &str| json!({"model": model, "messages": [{"role": "user", "content": "Say ok."}], "max_tokens": 5});

    // Models come from each provider's own live list, so a retired id never skews the probe.
    let list = |url: &'static str, k: String, google: bool| {
        let http = http.clone();
        async move {
            let r = if google {
                http.get(url).header("x-goog-api-key", k)
            } else {
                http.get(url).bearer_auth(k)
            };
            let v: Value = r.send().await.ok()?.json().await.ok()?;
            let items = v["data"].as_array().or(v["models"].as_array())?.clone();
            Some(
                items
                    .iter()
                    .filter_map(|m| m["id"].as_str().or(m["name"].as_str()).map(String::from))
                    .collect::<Vec<_>>(),
            )
        }
    };
    let pick = |ids: Option<Vec<String>>, wants: &[&str]| -> Option<String> {
        let ids = ids?;
        wants
            .iter()
            .find_map(|w| ids.iter().find(|i| i.contains(w)).cloned())
    };
    let mut probes: Vec<(String, reqwest::RequestBuilder)> = vec![];
    if let Some(k) = key("groq") {
        if let Some(m) = pick(
            list("https://api.groq.com/openai/v1/models", k.clone(), false).await,
            &["gpt-oss-20b", "llama", "qwen"],
        ) {
            probes.push((
                format!("groq chat {m}"),
                http.post("https://api.groq.com/openai/v1/chat/completions")
                    .bearer_auth(&k)
                    .json(&chat(&m)),
            ));
        }
    }
    if let Some(k) = key("nvidia") {
        if let Some(m) = pick(
            list(
                "https://integrate.api.nvidia.com/v1/models",
                k.clone(),
                false,
            )
            .await,
            &["llama-3.3-70b-instruct", "llama-3.1-8b", "instruct"],
        ) {
            probes.push((
                format!("nvidia chat {m}"),
                http.post("https://integrate.api.nvidia.com/v1/chat/completions")
                    .bearer_auth(&k)
                    .json(&chat(&m)),
            ));
        }
    }
    if let Some(k) = key("gemini") {
        let m = pick(
            list(
                "https://generativelanguage.googleapis.com/v1beta/models?pageSize=200",
                k.clone(),
                true,
            )
            .await,
            &["flash-lite", "flash"],
        )
        .unwrap_or("models/gemini-flash-latest".into());
        probes.push((
            format!("gemini generateContent {m}"),
            http.post(format!("https://generativelanguage.googleapis.com/v1beta/{m}:generateContent"))
                .header("x-goog-api-key", &k)
                .json(&json!({"contents": [{"parts": [{"text": "Say ok."}]}], "generationConfig": {"maxOutputTokens": 5}})),
        ));
    }
    if let Some(k) = key("zai") {
        probes.push((
            "zai chat glm-4.5-flash".into(),
            http.post("https://api.z.ai/api/paas/v4/chat/completions")
                .bearer_auth(&k)
                .json(&chat("glm-4.5-flash")),
        ));
    }
    if let Some(k) = key("openrouter") {
        probes.push((
            "openrouter key info".into(),
            http.get("https://openrouter.ai/api/v1/key").bearer_auth(&k),
        ));
        let models: Value = http
            .get("https://openrouter.ai/api/v1/models")
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let free = models["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|m| m["id"].as_str())
            .find(|id| id.ends_with(":free"))
            .map(String::from);
        if let Some(free) = free {
            println!("openrouter free model picked: {free}");
            probes.push((
                "openrouter chat :free".into(),
                http.post("https://openrouter.ai/api/v1/chat/completions")
                    .bearer_auth(&k)
                    .json(&chat(&free)),
            ));
        }
    }
    if let Some(k) = key("ollama") {
        probes.push((
            "ollama usage 24h".into(),
            http.get("https://ollama.com/api/usage?range=24h")
                .bearer_auth(&k),
        ));
        probes.push((
            "ollama balance".into(),
            http.get("https://ollama.com/api/balance").bearer_auth(&k),
        ));
    }
    if let Some(k) = key("tavily") {
        probes.push((
            "tavily usage".into(),
            http.get("https://api.tavily.com/usage").bearer_auth(&k),
        ));
    }
    assert!(!probes.is_empty(), "no provider keys were loaded");
    for (what, request) in probes {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let Ok(response) = request.timeout(Duration::from_secs(40)).send().await else {
            println!("\n## {what}\nunreachable");
            continue;
        };
        let status = response.status().as_u16();
        let headers = limit_headers(response.headers());
        let body: Value = response.json().await.unwrap_or(Value::Null);
        let mut fields = vec![];
        if status >= 400 {
            let message = body["error"]["message"]
                .as_str()
                .or(body["error"].as_str())
                .or(body["message"].as_str())
                .unwrap_or_default();
            let mut message: String = message.chars().take(160).collect();
            for p in [
                "groq",
                "nvidia",
                "gemini",
                "zai",
                "openrouter",
                "ollama",
                "tavily",
            ] {
                if let Some(k) = key(p) {
                    message = message.replace(&k, "[key]");
                }
            }
            fields.push(format!("message: {message}"));
        }
        if what.as_str().contains("chat") || what.as_str().contains("generate") {
            numbers("", &body["usage"], &mut fields);
            numbers("", &body["usageMetadata"], &mut fields);
            if status >= 400 {
                numbers("error.", &body["error"], &mut fields);
            }
        } else {
            numbers("", &body, &mut fields);
        }
        println!("\n## {what}\nHTTP {status}\nheaders: {headers:#?}\nfields: {fields:#?}");
    }
}

#[tokio::test]
#[ignore = "live: one free OpenRouter request per key slot"]
async fn which_openrouter_slot_answers() {
    use oscar_core::providers::{adapters, checks, Target};
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let rt = Runtime::open(repo, &dir.path().join("oscar.sqlite"), |_| {}).unwrap();
    let provider = rt.platform.provider("openrouter").unwrap();
    // Listing models is free and does not check the key.
    rt.platform.discover("openrouter", None).await.unwrap();
    let free: Vec<String> = rt
        .platform
        .models(Some("openrouter"))
        .unwrap()
        .into_iter()
        .filter(|m| m.spec.id.ends_with(":free"))
        .map(|m| format!("{}{}", m.spec.id, if m.enabled { "" } else { " (off)" }))
        .collect();
    println!("free models: {}", free.join(", "));
    let model = rt
        .platform
        .models(Some("openrouter"))
        .unwrap()
        .into_iter()
        .find(|m| {
            m.enabled
                && m.spec.id.ends_with(":free")
                && std::env::var("PROBE_MODEL").map_or(true, |p| m.spec.id.contains(&p))
        })
        .expect("a free OpenRouter model");
    println!("model {}", model.spec.id);
    let cancel = tokio_util::sync::CancellationToken::new();
    for key in rt.platform.credentials("openrouter").unwrap() {
        let mut spec = model.spec.clone();
        spec.output = Some(16);
        let target = Target {
            spec,
            provider: provider.clone(),
            credential: Some(key.id.clone()),
            reasoning: None,
            private: false,
        };
        let messages = json!([{"role": "user", "content": "Say ok."}]);
        let outcome = adapters::complete(&rt.platform, &target, messages, &cancel).await;
        // Slot name and status only: never the key or the provider's message.
        let status = match &outcome {
            Ok(_) => "works".to_string(),
            Err(e) => {
                let text = e.to_string();
                let code = text
                    .split_once("HTTP ")
                    .map_or("no HTTP code", |(_, rest)| &rest[..3.min(rest.len())])
                    .to_string();
                format!("{:?} ({code})", checks::classify(e))
            }
        };
        println!("slot {} -> {status}", key.nickname);
        tokio::time::sleep(Duration::from_secs(3)).await;
    }
}

#[tokio::test]
#[ignore = "live: one free OpenRouter conversation turn"]
async fn which_openrouter_slot_answers_a_turn() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let rt = Runtime::open(repo, &dir.path().join("oscar.sqlite"), |_| {}).unwrap();
    let act = |name: &str, arg: Value| Action::decode(name, arg).unwrap();
    rt.act(act(
        "credentialAction",
        json!({"id": "environment", "free_account": true}),
    ))
    .await
    .unwrap();
    rt.platform.discover("openrouter", None).await.unwrap();
    let model = std::env::var("PROBE_MODEL").expect("PROBE_MODEL=openrouter::…:free");
    rt.act(act(
        "setSettings",
        json!({"model": model, "background_models": false}),
    ))
    .await
    .unwrap();
    let reply = rt
        .send(oscar_core::action::SendMessage {
            text: "Say ok.".into(),
            ..Default::default()
        })
        .await;
    println!("turn {}", if reply.is_ok() { "answered" } else { "failed" });
    if let Err(e) = &reply {
        let text = e.to_string();
        println!(
            "reason class {:?}",
            oscar_core::providers::checks::classify(e)
        );
        let shown: String = text.chars().take(300).collect();
        println!("reason {}", shown.replace("sk-", "[credential]"));
        println!(
            "http {}",
            text.split_once("HTTP ")
                .map_or("-", |(_, r)| &r[..3.min(r.len())])
        );
    }
    let usage = rt.act(act("usage", Value::Null)).await.unwrap();
    for p in usage.as_array().unwrap() {
        if p["provider"] != "openrouter" {
            continue;
        }
        for k in p["keys"].as_array().unwrap() {
            let asked: i64 = k["models"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|m| m["day"].as_i64())
                .sum();
            println!(
                "slot {} -> {asked} request(s) today",
                k["nickname"].as_str().unwrap_or("?")
            );
        }
    }
}

/// The numbers the Usage bars draw from, beside the provider's own numbers read straight after.
/// PROBE_DATA names a folder to keep, so the desktop app can open the same data afterwards.
#[tokio::test]
#[ignore = "live: one free turn each on Groq and OpenRouter, one tiny Groq request, two key-info reads"]
async fn usage_bars_match_what_the_providers_report() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let data = std::path::PathBuf::from(std::env::var("PROBE_DATA").expect("PROBE_DATA folder"));
    std::fs::create_dir_all(&data).unwrap();
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let rt = Runtime::open(repo, &data.join("oscar.sqlite"), |_| {}).unwrap();
    let act = |name: &str, arg: Value| Action::decode(name, arg).unwrap();
    rt.act(act(
        "credentialAction",
        json!({"id": "environment", "free_account": true}),
    ))
    .await
    .unwrap();
    rt.platform.discover("openrouter", None).await.unwrap();
    let http = reqwest::Client::new();
    let send = |text: &'static str| {
        rt.send(oscar_core::action::SendMessage {
            text: text.into(),
            ..Default::default()
        })
    };
    let key_of = |usage: &Value, provider: &str| -> Value {
        usage
            .as_array()
            .unwrap()
            .iter()
            .find(|p| p["provider"] == provider)
            .and_then(|p| {
                p["keys"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|k| !k["models"].as_array().unwrap().is_empty())
                    .cloned()
            })
            .unwrap_or(Value::Null)
    };

    // Groq: OSCAR's stored header numbers, then the same headers on the very next request.
    rt.act(act("setSettings", json!({"model": "groq::openai/gpt-oss-20b", "reasoning": "low", "background_models": false})))
        .await
        .unwrap();
    println!(
        "groq turn {}",
        if send("Say ok.").await.is_ok() {
            "answered"
        } else {
            "failed"
        }
    );
    let usage = rt.act(act("usage", Value::Null)).await.unwrap();
    let groq = key_of(&usage, "groq");
    let shown = groq["models"][0]["reported"].clone();
    println!(
        "groq {} bar: requests {}/{} left, tokens {}/{} left",
        groq["nickname"].as_str().unwrap_or("?"),
        shown["requests_left"],
        shown["requests_limit"],
        shown["tokens_left"],
        shown["tokens_limit"]
    );
    let (_, k) = rt.platform.credential("groq", groq["id"].as_str()).unwrap();
    let r = http
        .post("https://api.groq.com/openai/v1/chat/completions")
        .bearer_auth(&k)
        .json(&json!({"model": "openai/gpt-oss-20b", "messages": [{"role": "user", "content": "Say ok."}], "max_tokens": 5}))
        .send()
        .await
        .unwrap();
    let h = |n: &str| {
        r.headers()
            .get(n)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("-")
            .to_string()
    };
    println!(
        "groq direct next request (HTTP {}): requests {}/{} left",
        r.status().as_u16(),
        h("x-ratelimit-remaining-requests"),
        h("x-ratelimit-limit-requests")
    );
    let left: i64 = h("x-ratelimit-remaining-requests").parse().unwrap_or(-1);
    let stored = shown["requests_left"].as_i64().unwrap_or(-9);
    println!(
        "groq difference (stored - direct): {} (1 = only the direct request in between)",
        stored - left
    );

    // OpenRouter: a turn, OSCAR's refresh of the key endpoint, then the same endpoint read directly.
    tokio::time::sleep(Duration::from_secs(5)).await;
    rt.act(act(
        "setSettings",
        json!({"model": "openrouter::nvidia/nemotron-3.5-lightning:free"}),
    ))
    .await
    .unwrap();
    println!(
        "openrouter turn {}",
        if send("Say ok.").await.is_ok() {
            "answered"
        } else {
            "failed"
        }
    );
    let report = rt
        .act(act("refreshUsage", json!("openrouter")))
        .await
        .unwrap();
    let daily = &report["key"]["data"]["free_model_daily_requests"];
    println!(
        "openrouter bar: free requests used {} of {}, remaining {}",
        daily["used"], daily["limit"], daily["remaining"]
    );
    // The same key slot that answered the turn, read straight from the provider.
    let usage = rt.act(act("usage", Value::Null)).await.unwrap();
    let slot = key_of(&usage, "openrouter");
    let (_, k) = rt
        .platform
        .credential("openrouter", slot["id"].as_str())
        .unwrap();
    let direct: Value = http
        .get("https://openrouter.ai/api/v1/key")
        .bearer_auth(&k)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let d = &direct["data"]["free_model_daily_requests"];
    println!(
        "openrouter direct: free requests used {} of {}, remaining {}",
        d["used"], d["limit"], d["remaining"]
    );
    println!(
        "openrouter slot used: {}",
        slot["nickname"].as_str().unwrap_or("?")
    );
}
