//! Fallbacks with less context than the conversation needs.
use crate::common;
use common::Fixture;
use oscar_core::{
    providers::{adapters, Platform, Target},
    store::Store,
};
use serde_json::json;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc, Mutex,
};
use tokio_util::sync::CancellationToken;

fn fixture_target(fixture: &Fixture) -> (Arc<Platform>, Target) {
    let s = Store::open(&fixture.dir.path().join("oscar.sqlite")).unwrap();
    let p = Platform::new(fixture.dir.path(), Arc::new(Mutex::new(s))).unwrap();
    let (targets, _) = p
        .targets("fixture::fixture", "hello", false, false, None)
        .unwrap();
    (p, targets[0].clone())
}
/// About `tokens` tokens of conversation.
fn long_prompt(tokens: usize) -> serde_json::Value {
    json!([{"role":"system","content":"You are OSCAR."},{"role":"user","content":"word ".repeat(tokens)}])
}

#[tokio::test]
async fn a_tight_model_answers_in_the_room_it_has() {
    let fixture = Fixture::new(|_| "Fits.".into());
    let (p, mut small) = fixture_target(&fixture);
    let prompt = long_prompt(5000);
    let input = adapters::input_tokens(&prompt, &small.spec.model);
    // Room for 2,000 tokens of reply, not the 4,000 the model may write.
    small.spec.context = Some(input + 1024 + 2000);
    small.spec.output = Some(4000);
    let done = adapters::stream(&p, &[small], prompt, &CancellationToken::new(), |_, _| {
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(done.0, "Fits.");
    let sent = fixture.requests.lock().unwrap()[0]["max_tokens"]
        .as_u64()
        .unwrap();
    assert_eq!(sent, 2000, "reply room shrank to fit");
}

#[tokio::test]
async fn a_model_with_no_room_is_skipped_without_hiding_a_rate_limit() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    // The first model is limited for a moment, then answers.
    let fixture = Fixture::new(move |_| {
        if seen.fetch_add(1, Ordering::SeqCst) == 0 {
            "LIMIT 1".into()
        } else {
            "After the wait.".into()
        }
    });
    let (p, big) = fixture_target(&fixture);
    let mut tiny = big.clone();
    tiny.spec.context = Some(2048);
    let done = adapters::stream(
        &p,
        &[big, tiny],
        long_prompt(3000),
        &CancellationToken::new(),
        |_, _| Ok(()),
    )
    .await
    .unwrap();
    assert_eq!(done.0, "After the wait.");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        2,
        "the tiny model was never asked"
    );
}

#[tokio::test]
async fn too_long_for_every_model_says_so() {
    let fixture = Fixture::new(|_| "never".into());
    let (p, mut small) = fixture_target(&fixture);
    small.spec.context = Some(4096);
    let err = adapters::stream(
        &p,
        &[small],
        long_prompt(5000),
        &CancellationToken::new(),
        |_, _| Ok(()),
    )
    .await
    .unwrap_err();
    assert!(err.to_string().contains("too long"), "{err}");
    assert!(fixture.requests.lock().unwrap().is_empty());
}

/// The chat-created automation that never finished: the answering model's stream was cut,
/// then it answered 502, and the only fallback was too small for the conversation.
#[tokio::test]
async fn a_cut_stream_then_a_502_is_retried_when_the_fallback_is_too_small() {
    let calls = Arc::new(AtomicUsize::new(0));
    let seen = calls.clone();
    let fixture = Fixture::new(move |_| match seen.fetch_add(1, Ordering::SeqCst) {
        0 => "CUT".into(),
        1 => "STATUS 502".into(),
        _ => "Back again.".into(),
    });
    let (p, big) = fixture_target(&fixture);
    let mut tiny = big.clone();
    tiny.spec.context = Some(2048);
    let done = adapters::stream(
        &p,
        &[big, tiny],
        long_prompt(3000),
        &CancellationToken::new(),
        |_, _| Ok(()),
    )
    .await
    .unwrap();
    assert_eq!(done.0, "Back again.");
    assert_eq!(calls.load(Ordering::SeqCst), 3, "the tiny model was never asked");
}

#[tokio::test]
async fn a_lasting_outage_still_fails_with_the_real_reason() {
    let fixture = Fixture::new(|_| "STATUS 503".into());
    let (p, big) = fixture_target(&fixture);
    let err = adapters::stream(&p, &[big], long_prompt(100), &CancellationToken::new(), |_, _| {
        Ok(())
    })
    .await
    .unwrap_err();
    assert!(err.to_string().contains("503"), "{err}");
    // One try and two retry rounds, then it gives up.
    assert_eq!(fixture.requests.lock().unwrap().len(), 3);
}
