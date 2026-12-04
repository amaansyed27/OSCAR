//! The live-test model chain without live calls: a provider's 429 moves to the next model.
use crate::common;
use oscar_core::action::Action;
use serde_json::json;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

#[tokio::test]
async fn a_rate_limited_model_hands_over_to_the_next() {
    let asked = Arc::new(AtomicUsize::new(0));
    let seen = asked.clone();
    // The first model is rate limited for two minutes; the next one answers.
    let fixture = common::Fixture::new(move |_| match seen.fetch_add(1, Ordering::SeqCst) {
        0 => "LIMIT 120".into(),
        _ => "ready".into(),
    });
    let rt = fixture.runtime();
    rt.act(Action::decode("setSettings", json!({"model": "fixture::fixture", "background_models": false})).unwrap()).await.unwrap();
    let chain = vec!["first".to_string(), "second".to_string(), "third".to_string()];
    let tried = Arc::new(std::sync::Mutex::new(vec![]));
    let chosen = common::first_answering(&chain, |m| {
        tried.lock().unwrap().push(m);
        let rt = rt.clone();
        // Every name reaches the one fixture provider, which answers in order.
        async move { common::probe(&rt, "fixture::fixture").await }
    })
    .await;
    assert_eq!(chosen.as_deref(), Some("second"));
    assert_eq!(*tried.lock().unwrap(), ["first", "second"], "stops at the first that answers");
    assert_eq!(asked.load(Ordering::SeqCst), 2, "the 429 is not retried on the same model");
}

#[tokio::test]
async fn nothing_answering_is_none() {
    let chain = vec!["a".to_string(), "b".to_string()];
    let chosen = common::first_answering(&chain, |_| async { Err(anyhow::anyhow!("HTTP 429")) }).await;
    assert_eq!(chosen, None);
}
