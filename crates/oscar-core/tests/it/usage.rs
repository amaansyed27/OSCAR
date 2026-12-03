//! The usage ledger, seen through the action the Usage screen reads.
use crate::common;
use common::*;
use oscar_core::action::{Action, SendMessage};
use serde_json::Value;

#[tokio::test]
async fn every_answer_leaves_a_ledger_row_with_the_providers_own_token_counts() {
    let fixture = Fixture::new(|_| "Hello.".into());
    let rt = fixture.runtime();
    rt.send(SendMessage {
        text: "Hi.".into(),
        ..Default::default()
    })
    .await
    .unwrap();
    let usage = rt
        .act(Action::decode("usage", Value::Null).unwrap())
        .await
        .unwrap();
    let fixture_row = usage
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["provider"] == "fixture")
        .expect("fixture listed");
    let m = &fixture_row["keys"][0]["models"][0];
    assert_eq!(m["model"], "fixture::fixture");
    assert!(m["day"].as_i64().unwrap() >= 1);
    // The fixture streams usage {prompt_tokens: 42, completion_tokens: 3} on each reply.
    assert_eq!(m["tokens_in_today"].as_i64().unwrap() % 42, 0, "{m}");
    assert_eq!(m["tokens_measured"], true);
    let refused = rt
        .act(Action::decode("refreshUsage", serde_json::json!("nvidia")).unwrap())
        .await;
    assert!(refused
        .unwrap_err()
        .to_string()
        .contains("no usage endpoint"));
}

#[tokio::test]
async fn a_brief_rate_limit_is_waited_out_instead_of_failing_the_reply() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let streams = std::sync::Arc::new(AtomicUsize::new(0));
    let seen = streams.clone();
    let fixture = Fixture::new(move |r| {
        if r["stream"] == true && seen.fetch_add(1, Ordering::SeqCst) == 0 {
            "LIMIT 1".into()
        } else {
            "Answered after the pause.".into()
        }
    });
    let rt = fixture.runtime();
    let started = std::time::Instant::now();
    let sent = rt
        .send(SendMessage {
            text: "Hi.".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(sent.assistant.content, "Answered after the pause.");
    assert!(started.elapsed() >= std::time::Duration::from_secs(1));
    assert_eq!(streams.load(Ordering::SeqCst), 2, "one refusal, one answer");
    let usage = rt
        .act(Action::decode("usage", Value::Null).unwrap())
        .await
        .unwrap();
    let m = &usage
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["provider"] == "fixture")
        .unwrap()["keys"][0]["models"][0];
    assert_eq!(m["limited_today"], 1, "{m}");
    // The refused request sent nothing the provider counted; tokens stay measured.
    assert_eq!(m["tokens_measured"], true, "{m}");
    assert_eq!(m["tokens_in_today"].as_i64().unwrap() % 42, 0, "{m}");
}

#[tokio::test]
async fn a_stream_that_breaks_before_any_text_is_tried_once_more() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let streams = std::sync::Arc::new(AtomicUsize::new(0));
    let seen = streams.clone();
    let fixture = Fixture::new(move |r| {
        if r["stream"] == true && seen.fetch_add(1, Ordering::SeqCst) == 0 {
            "BREAK Service unavailable".into()
        } else {
            "Answered on the second try.".into()
        }
    });
    let rt = fixture.runtime();
    let sent = rt
        .send(SendMessage {
            text: "Hi.".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(sent.assistant.content, "Answered on the second try.");
    assert_eq!(streams.load(Ordering::SeqCst), 2, "one break, one answer");
}

#[tokio::test]
async fn a_stream_that_keeps_breaking_fails_with_the_providers_reason() {
    let fixture = Fixture::new(|r| {
        if r["stream"] == true {
            "BREAK Service unavailable".into()
        } else {
            "{}".into()
        }
    });
    let rt = fixture.runtime();
    let error = rt
        .send(SendMessage {
            text: "Hi.".into(),
            ..Default::default()
        })
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("Service unavailable"), "{error}");
}

#[tokio::test]
async fn background_learning_waits_quietly_while_the_free_model_pauses() {
    // Conversation streams; learning and compaction ask without streaming.
    let fixture = Fixture::new(|r| {
        if r["stream"] == true {
            "Noted.".into()
        } else {
            "LIMIT 30".into()
        }
    });
    let complaints = std::sync::Arc::new(std::sync::Mutex::new(0));
    let seen = complaints.clone();
    let rt = oscar_core::runtime::Runtime::open(
        fixture.dir.path(),
        &fixture.dir.path().join("oscar.sqlite"),
        move |e| {
            if matches!(e, oscar_core::event::Event::MaintenanceError { .. }) {
                *seen.lock().unwrap() += 1;
            }
        },
    )
    .unwrap();
    rt.send(SendMessage {
        text: "My sister lives in Nagpur.".into(),
        ..Default::default()
    })
    .await
    .unwrap();
    for _ in 0..3 {
        rt.maintain_now().await.unwrap();
    }
    assert_eq!(*complaints.lock().unwrap(), 0, "no warning for a pause");
    let asked = fixture
        .requests
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r["stream"] != true)
        .count();
    assert_eq!(asked, 1, "a held model is not asked again during its pause");
    let spent: i64 = rt
        .read(|s| {
            let usage: Value = s.json("background_usage");
            Ok(usage["tokens"].as_i64().unwrap_or(0))
        })
        .await
        .unwrap();
    assert_eq!(spent, 0, "a refused request does not use the daily budget");
}

#[tokio::test]
async fn a_broken_stream_then_a_limit_is_still_waited_out() {
    // Seen live on Groq: the stream broke, the retry was refused for 29 s, and the turn was lost.
    use std::sync::atomic::{AtomicUsize, Ordering};
    let streams = std::sync::Arc::new(AtomicUsize::new(0));
    let seen = streams.clone();
    let fixture = Fixture::new(move |r| {
        if r["stream"] != true {
            return "{}".into();
        }
        match seen.fetch_add(1, Ordering::SeqCst) {
            0 => "LIMIT 1".into(),
            1 => "BREAK upstream reset".into(),
            2 => "LIMIT 1".into(),
            _ => "Answered in the end.".into(),
        }
    });
    let rt = fixture.runtime();
    let sent = rt
        .send(SendMessage {
            text: "Hi.".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    assert_eq!(sent.assistant.content, "Answered in the end.");
    assert_eq!(streams.load(Ordering::SeqCst), 4);
}

#[tokio::test]
async fn a_picked_model_at_its_daily_limit_says_which_limit_at_once_and_is_traced() {
    let fixture = Fixture::new(|r| if r["stream"] == true { "TPD 423".into() } else { "{}".into() });
    let rt = fixture.runtime();
    rt.act(Action::decode("setSettings", serde_json::json!({"model": "fixture::fixture"})).unwrap())
        .await
        .unwrap();
    let started = std::time::Instant::now();
    let error = rt
        .send(SendMessage { text: "Hi.".into(), ..Default::default() })
        .await
        .unwrap_err()
        .to_string();
    // No waiting out a seven-minute limit, and no other model quietly answering.
    assert!(started.elapsed() < std::time::Duration::from_secs(10), "took {:?}", started.elapsed());
    assert!(error.contains("rate limit") && error.contains("tokens per day (TPD)"), "{error}");
    assert!(error.contains("resets in 7 min") && error.contains("retry after 423 seconds"), "{error}");
    // The failed turn's trace: the 429, Groq's headers, its body without the account id.
    let trace = rt.act(Action::decode("turnTrace", serde_json::json!(1)).unwrap()).await.unwrap();
    assert_eq!(trace["outcome"], "rate-limited", "{trace}");
    let call = trace["calls"].as_array().unwrap().iter().find(|c| c["status"] == 429).unwrap();
    assert_eq!(call["limits"]["retry-after"], "423");
    assert_eq!(call["limits"]["x-ratelimit-remaining-tokens"], "5000");
    let said = call["error"].as_str().unwrap();
    assert!(said.contains("(TPD)") && !said.contains("org_01fixture"), "{said}");
    assert!(trace["waits"].as_array().unwrap().is_empty(), "{trace}");
}
