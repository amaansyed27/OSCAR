//! Live: a chat asks OSCAR to read one page by its address, and OSCAR Search reads it, with the
//! owner's own free model. Copy ~\.oscar\oscar.sqlite* into OSCAR_LIVE_DATA first
//! (OSCAR closed), then run:
//! cargo test -p oscar-core --test live_search -- --ignored --nocapture
use oscar_core::{
    action::{Action, SendMessage},
    runtime::Runtime,
};
use serde_json::json;
use std::path::PathBuf;

#[tokio::test]
#[ignore]
async fn a_chat_reads_a_page_by_its_address_through_search() {
    let data = PathBuf::from(std::env::var("OSCAR_LIVE_DATA").expect("set OSCAR_LIVE_DATA"));
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let rt = Runtime::open(&root, &data.join("oscar.sqlite"), |_| {}).unwrap();
    let sent = rt
        .send(SendMessage {
            text: "Read https://example.com/ and tell me the page's main heading, word for word.".into(),
            ..Default::default()
        })
        .await
        .unwrap();
    println!("reply: {}", sent.assistant.content);
    let details = rt
        .act(Action::decode("responseDetails", json!(sent.assistant.id)).unwrap())
        .await
        .unwrap();
    let activity = details["activity"].as_array().cloned().unwrap_or_default();
    println!("activity: {}", serde_json::to_string_pretty(&activity).unwrap());
    assert!(
        activity.iter().any(|a| a["tool"] == "search_web" && a["ok"] == true),
        "Search read the page"
    );
    assert!(
        !activity.iter().any(|a| a["tool"].as_str().is_some_and(|t| t.contains("fetch"))),
        "no Fetch connector"
    );
    assert!(sent.assistant.content.contains("Example Domain"), "{}", sent.assistant.content);
}
