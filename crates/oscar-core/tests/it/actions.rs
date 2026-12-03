//! Message actions: edit and resend, regenerate, branch, asides and export. Nothing is
//! deleted; set-aside turns leave chat context and come back on restore.
use crate::common;
use common::*;
use oscar_core::action::*;
use serde_json::{json, Value};

fn act(name: &str, arg: Value) -> Action {
    Action::decode(name, arg).unwrap()
}

/// The fixture answers with what it was sent, so a test can see the model's context.
fn echo() -> Fixture {
    Fixture::new(|body| {
        let sent = body["messages"].to_string();
        // Coded, so the replies themselves never contain the words.
        format!(
            "P{} M{}",
            u8::from(sent.contains("pineapple")),
            u8::from(sent.contains("mango"))
        )
    })
}

#[tokio::test]
async fn an_edited_message_replaces_its_turn_in_context_and_the_original_comes_back() {
    let fixture = echo();
    let rt = fixture.runtime();
    let first = rt
        .act(act("send", json!({"text":"I like pineapple"})))
        .await
        .unwrap();
    let old = first["user"]["id"].as_i64().unwrap();
    let edited = rt
        .act(act("send", json!({"text":"I like mango", "edits": old})))
        .await
        .unwrap();
    // The original turn is out of the edited turn's context.
    assert_eq!(edited["assistant"]["content"], "P0 M1");
    let later = rt
        .act(act("send", json!({"text":"what now?"})))
        .await
        .unwrap();
    assert_eq!(later["assistant"]["content"], "P0 M1");

    // Nothing was deleted: the history still has the original, marked.
    let history = rt.act(act("history", json!(null))).await.unwrap();
    let original = history
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == old)
        .unwrap();
    assert_eq!(original["content"], "I like pineapple");
    assert_eq!(original["superseded_by"], edited["user"]["id"]);

    // Restore swaps them back.
    let by = edited["user"]["id"].as_i64().unwrap();
    rt.act(act("restoreSuperseded", json!(by))).await.unwrap();
    let back = rt
        .act(act("send", json!({"text":"and now?"})))
        .await
        .unwrap();
    assert_eq!(back["assistant"]["content"], "P1 M0");

    // The edited line is now the fold, keyed by the original; restoring it swaps again,
    // and only one version is ever in context.
    let history = rt.act(act("history", json!(null))).await.unwrap();
    let folded = history
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == by)
        .unwrap();
    assert_eq!(folded["superseded_by"], old);
    assert_eq!(folded["superseded_kind"], "edit");
    rt.act(act("restoreSuperseded", json!(old))).await.unwrap();
    let swapped = rt
        .act(act("send", json!({"text":"and again?"})))
        .await
        .unwrap();
    assert_eq!(swapped["assistant"]["content"], "P0 M1");
}

#[tokio::test]
async fn only_the_owners_live_messages_can_be_edited() {
    let fixture = echo();
    let rt = fixture.runtime();
    let first = rt.act(act("send", json!({"text":"hello"}))).await.unwrap();
    let reply = first["assistant"]["id"].as_i64().unwrap();
    let err = rt
        .act(act("send", json!({"text":"x", "edits": reply})))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("can be edited"), "{err}");
}

#[tokio::test]
async fn a_branch_sets_later_turns_aside_until_restored() {
    let fixture = echo();
    let rt = fixture.runtime();
    let first = rt.act(act("send", json!({"text":"start"}))).await.unwrap();
    rt.act(act("send", json!({"text":"pineapple talk"})))
        .await
        .unwrap();
    let reply = first["assistant"]["id"].as_i64().unwrap();
    rt.act(act("branch", json!(reply))).await.unwrap();
    let after = rt.act(act("send", json!({"text":"next"}))).await.unwrap();
    assert_eq!(after["assistant"]["content"], "P0 M0");
    rt.act(act("restoreSuperseded", json!(reply)))
        .await
        .unwrap();
    let again = rt.act(act("send", json!({"text":"again"}))).await.unwrap();
    assert_eq!(again["assistant"]["content"], "P1 M0");
    // The branch's own line was set aside in turn, so the two never interleave.
    let history = rt.act(act("history", json!(null))).await.unwrap();
    let next = history
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == after["user"]["id"])
        .unwrap();
    assert_eq!(next["superseded_by"], reply);
    assert_eq!(next["superseded_kind"], "branch");
    rt.act(act("restoreSuperseded", json!(reply)))
        .await
        .unwrap();
    let back = rt.act(act("send", json!({"text":"back"}))).await.unwrap();
    assert_eq!(back["assistant"]["content"], "P0 M0");
}

#[tokio::test]
async fn an_aside_is_answered_but_stays_out_of_chat_context_and_exports_marked() {
    let fixture = echo();
    let rt = fixture.runtime();
    let first = rt.act(act("send", json!({"text":"hello"}))).await.unwrap();
    let reply = first["assistant"]["id"].as_i64().unwrap();
    let aside = rt
        .act(act(
            "send",
            json!({"text":"Explain \u{201c}pineapple\u{201d}", "aside": reply}),
        ))
        .await
        .unwrap();
    assert_eq!(aside["user"]["origin"], format!("aside:{reply}"));
    assert_eq!(aside["assistant"]["origin"], format!("aside:{reply}"));
    let next = rt.act(act("send", json!({"text":"next"}))).await.unwrap();
    assert_eq!(next["assistant"]["content"], "P0 M0");

    let md = rt.act(act("exportMarkdown", json!(null))).await.unwrap();
    let md = md.as_str().unwrap();
    assert!(md.starts_with("# OSCAR conversation"));
    assert!(
        md.contains("## You (aside)") && md.contains("## OSCAR"),
        "{md}"
    );
}

#[tokio::test]
async fn a_message_can_use_another_model_once() {
    let fixture = echo();
    let rt = fixture.runtime();
    let err = rt
        .act(act(
            "send",
            json!({"text":"hello", "model":"nowhere::no-such-model"}),
        ))
        .await
        .unwrap_err();
    // The override is used: an unknown model is refused rather than silently replaced.
    assert!(!err.to_string().is_empty());
    let ok = rt.act(act("send", json!({"text":"hello"}))).await.unwrap();
    assert_eq!(ok["assistant"]["status"], "complete");
}

#[tokio::test]
async fn a_per_message_model_is_one_model_and_an_aside_cannot_edit() {
    let fixture = echo();
    let rt = fixture.runtime();
    let first = rt.act(act("send", json!({"text":"hello"}))).await.unwrap();
    for rule in ["auto:super", "waterfall:x", "auto"] {
        let err = rt
            .act(act("send", json!({"text":"x", "model": rule})))
            .await
            .unwrap_err();
        assert!(err.to_string().contains("one model"), "{rule}: {err}");
    }
    let reply = first["assistant"]["id"].as_i64().unwrap();
    let user = first["user"]["id"].as_i64().unwrap();
    let err = rt
        .act(act(
            "send",
            json!({"text":"x", "aside": reply, "edits": user}),
        ))
        .await
        .unwrap_err();
    assert!(err.to_string().contains("aside"), "{err}");
}
