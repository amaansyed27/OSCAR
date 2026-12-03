//! Live: which field Groq streams thinking in. Two tiny free requests (Qwen with parsed
//! reasoning, GPT-OSS with its default). Prints delta field names and lengths only.
//! Run with: cargo test -p oscar-core --test live_reasoning -- --ignored --nocapture
use futures_util::StreamExt;
use oscar_core::{action::Action, runtime::Runtime};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path, time::Duration};

#[tokio::test]
#[ignore = "live: spends two free Groq requests"]
async fn where_groq_streams_its_thinking() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(2).unwrap();
    let dir = tempfile::tempdir().unwrap();
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let rt = Runtime::open(repo, &dir.path().join("oscar.sqlite"), |_| {}).unwrap();
    rt.act(Action::decode("credentialAction", json!({"id": "environment", "free_account": true})).unwrap())
        .await
        .unwrap();
    let Ok((_, key)) = rt.platform.credential("groq", None) else {
        println!("no Groq key loaded; skipped");
        return;
    };
    let http = reqwest::Client::new();
    let ask = [
        json!({"model": "qwen/qwen3.8-27b", "reasoning_effort": "low", "reasoning_format": "parsed"}),
        json!({"model": "openai/gpt-oss-20b", "reasoning_effort": "low"}),
    ];
    for (i, mut body) in ask.into_iter().enumerate() {
        if i > 0 {
            tokio::time::sleep(Duration::from_secs(3)).await;
        }
        body["stream"] = json!(true);
        body["max_tokens"] = json!(400);
        body["messages"] = json!([{"role": "user", "content": "Is 91 prime? One line."}]);
        let r = http
            .post("https://api.groq.com/openai/v1/chat/completions")
            .bearer_auth(&key)
            .json(&body)
            .send()
            .await
            .unwrap();
        println!("{} -> HTTP {}", body["model"], r.status());
        let mut fields: BTreeMap<String, usize> = BTreeMap::new();
        let mut buf = String::new();
        let mut stream = r.bytes_stream();
        while let Some(Ok(bytes)) = stream.next().await {
            buf.push_str(&String::from_utf8_lossy(&bytes));
            while let Some(at) = buf.find('\n') {
                let line: String = buf.drain(..=at).collect();
                let Some(data) = line.trim().strip_prefix("data:") else { continue };
                let Ok(v) = serde_json::from_str::<Value>(data.trim()) else { continue };
                if !v["error"].is_null() {
                    println!("  error type: {}", v["error"]["type"]);
                }
                for (k, val) in v["choices"][0]["delta"].as_object().into_iter().flatten() {
                    *fields.entry(k.clone()).or_default() += val.as_str().map_or(0, str::len);
                }
            }
        }
        println!("  delta fields (chars): {fields:?}");
    }
}
