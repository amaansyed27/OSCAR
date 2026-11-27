//! The usage ledger, seen through the action the Usage screen reads.
mod common;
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
