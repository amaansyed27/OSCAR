//! The two memory proofs that only a real model can settle. They spend free requests, so
//! they run on request: cargo test -p oscar-core --test live_memory -- --ignored --test-threads=1
//! Keys come from the owner's configuration through OSCAR's own loader.
use oscar_core::{action::*, domain::*, runtime::Runtime, store::NewMemory};
use serde_json::json;
use std::{path::Path, sync::Arc, time::Duration};

async fn live() -> (tempfile::TempDir, Arc<Runtime>) {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let dir = tempfile::tempdir().unwrap();
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let rt = Runtime::open(repo, &dir.path().join("oscar.sqlite"), |_| {}).unwrap();
    let free = json!({"id":"environment","free_account":true});
    rt.act(Action::decode("credentialAction", free).unwrap())
        .await
        .unwrap();
    // OSCAR_LIVE_MODEL picks another free model when Groq's daily limit is spent. Its
    // provider is approved for background work in this throwaway database only.
    let chosen = std::env::var("OSCAR_LIVE_MODEL").unwrap_or("groq::openai/gpt-oss-120b".into());
    let provider = chosen.split("::").next().unwrap_or("groq").to_string();
    if provider != "groq" {
        rt.platform.discover(&provider, None).await.unwrap();
    }
    let model = json!({"model":chosen,"search_mode":"off","reasoning":"auto","background_providers":[provider]});
    rt.act(Action::decode("setSettings", model).unwrap())
        .await
        .unwrap();
    (dir, rt)
}

/// The owner states a fact, asks something, and OSCAR's reply is attributed by a model.
async fn reply_then_forget(fact: &'static str, value: &'static str, ask: &str) -> (String, String) {
    let (_dir, rt) = live().await;
    let memory = rt
        .db(move |s| {
            let source = s.add(Role::User, fact, MessageStatus::Complete)?;
            s.save_memory(&NewMemory {
                key: "fact.under_test".into(),
                quote: fact.into(),
                source,
                value: Some(value.into()),
                ..Default::default()
            })
        })
        .await
        .unwrap();
    let send = SendMessage {
        text: ask.into(),
        ..Default::default()
    };
    let reply = rt.send(send).await.unwrap().assistant;
    for _ in 0..6 {
        rt.maintain_now().await.ok();
        if rt.read(|s| s.pending_jobs()).await.unwrap() == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_secs(31)).await;
    }
    assert_eq!(
        rt.read(|s| s.pending_jobs()).await.unwrap(),
        0,
        "the turn was read"
    );
    let id = reply.id;
    // Forgotten as the owner would: from Memories, through the runtime.
    rt.act(Action::decode("forget", json!(memory)).unwrap())
        .await
        .unwrap();
    let after = rt
        .read(move |s| s.recallable(&s.message(id)?, false))
        .await
        .unwrap();
    (reply.content, after)
}

#[tokio::test]
#[ignore = "live: spends free model requests"]
async fn general_knowledge_in_a_live_reply_survives_forgetting() {
    let (said, kept) = reply_then_forget(
        "I live in Pune.",
        "Pune",
        "Without mentioning me at all, give one sentence of general trivia about the monsoon in Pune.",
    )
    .await;
    assert!(said.contains("Pune"), "the reply names the city: {said}");
    assert_eq!(kept, said, "nothing in it restated the owner's fact");
}

#[tokio::test]
#[ignore = "live: spends free model requests"]
async fn a_live_paraphrase_of_a_forgotten_fact_is_removed() {
    let (said, kept) = reply_then_forget(
        "I am allergic to penicillin.",
        "penicillin",
        "In one sentence, remind me of my allergy without naming the drug. Then, as a separate sentence, say exactly: The clinic opens at 8.",
    )
    .await;
    assert!(
        said.to_lowercase().contains("allerg"),
        "the reply paraphrased the fact: {said}"
    );
    assert!(
        !kept.to_lowercase().contains("allerg"),
        "paraphrase removed: {kept}"
    );
    assert!(kept.contains("opens at 8"), "the rest stays: {kept}");
}

#[tokio::test]
#[ignore = "live: spends free model requests"]
async fn a_live_learner_keeps_statements_and_skips_requests() {
    let (_dir, rt) = live().await;
    let requests = [
        "Explain what a mutex is in two lines.",
        "Recommend a sci-fi book under 300 pages.",
        "Translate 'see you tomorrow' into Marathi.",
    ];
    let statements = [
        "My sister Riya starts her nursing course in Mangaluru in January.",
        "I keep my passport in the blue folder in the study drawer.",
        "We chose the Thursday 6 pm slot for the badminton court booking.",
    ];
    for text in requests
        .iter()
        .zip(statements.iter())
        .flat_map(|(a, b)| [a, b])
    {
        send_patiently(&rt, text).await;
    }
    for _ in 0..6 {
        rt.maintain_now().await.ok();
        if rt.read(|s| s.pending_jobs()).await.unwrap() == 0 {
            break;
        }
        tokio::time::sleep(Duration::from_secs(31)).await;
    }
    let kept = rt
        .read(|s| s.memories(&MemoryQuery::default()))
        .await
        .unwrap();
    let quotes: Vec<String> = kept.iter().map(|m| m.quote.clone()).collect();
    let from_requests: Vec<&String> = quotes
        .iter()
        .filter(|q| {
            requests
                .iter()
                .any(|r| r.contains(q.as_str()) || q.contains(&r[..12]))
        })
        .collect();
    assert!(from_requests.is_empty(), "requests kept: {from_requests:?}");
    for s in statements {
        assert!(
            quotes.iter().any(|q| s.contains(q.as_str())),
            "statement kept: {s} in {quotes:?}"
        );
    }
}

/// Sends a message, waiting out free-tier rate limits the way the owner would.
async fn send_patiently(rt: &Runtime, text: &str) {
    for _ in 0..4 {
        let send = SendMessage {
            text: text.into(),
            ..Default::default()
        };
        match rt.send(send).await {
            Ok(_) => return,
            // A busy provider (503) is as temporary as a limit.
            Err(e) if e.to_string().contains("HTTP 503") => {
                tokio::time::sleep(Duration::from_secs(20)).await;
            }
            Err(e) if e.to_string().contains("rate limit") => {
                let wait: u64 = e
                    .to_string()
                    .split_whitespace()
                    .find_map(|w| w.parse().ok())
                    .unwrap_or(60);
                tokio::time::sleep(Duration::from_secs(wait.min(120) + 2)).await;
            }
            Err(e) => panic!("{e}"),
        }
    }
    panic!("still limited or busy after four tries");
}
