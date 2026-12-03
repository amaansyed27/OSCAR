//! Automations told in plain words: a draft with at most one question, the page as a
//! conversation of runs, a reply that edits the automation, the day ring and suggestions.
use crate::common;
use common::*;
use oscar_core::action::{Action, SendMessage};
use serde_json::{json, Value};

fn act(name: &str, arg: Value) -> Action {
    Action::decode(name, arg).unwrap()
}

/// Background requests (not streamed) get `background`; streamed ones run `steps`.
fn model(background: fn(&Value) -> String, steps: Vec<String>) -> Fixture {
    Fixture::new(move |request| {
        if request["stream"] != true {
            return background(request);
        }
        let n = request["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "tool").count();
        steps.get(n).cloned().unwrap_or_else(|| "Done.".into())
    })
}

fn asked(request: &Value) -> String {
    request["messages"][1]["content"].as_str().unwrap_or("").to_string()
}

#[tokio::test]
async fn telling_oscar_drafts_an_automation_with_at_most_one_question() {
    let fixture = model(
        |r| {
            let data = asked(r);
            if data.contains("\"answer\"") {
                // Even if the model asks again, the answered draft comes back without a question.
                json!({"name": "Inbox digest", "instructions": "Summarise new mail from today.", "kind": "schedule",
                       "cron": "0 8 * * 1-5", "question": "Which inbox?", "options": ["Work"]}).to_string()
            } else {
                json!({"name": "Inbox digest", "instructions": "Summarise new mail.", "kind": "schedule",
                       "cron": "", "question": "What time each morning?", "options": ["7:00", "8:00", "9:00"]}).to_string()
            }
        },
        vec![],
    );
    let rt = fixture.runtime();
    let first = rt.act(act("describeAutomation", json!({"text": "Every weekday morning, sum up my email"}))).await.unwrap();
    assert_eq!(first["question"]["text"], "What time each morning?", "{first}");
    assert_eq!(first["question"]["options"].as_array().unwrap().len(), 3);
    assert!(first["draft"].is_null(), "an empty cron is a question, not a draft: {first}");
    assert_eq!(first["worksBestWith"], "google", "mail works best with Gmail");

    let second = rt
        .act(act("describeAutomation", json!({"text": "Every weekday morning, sum up my email",
                                              "question": "What time each morning?", "answer": "8:00"})))
        .await
        .unwrap();
    assert!(second["question"].is_null(), "only one question: {second}");
    assert_eq!(second["draft"]["trigger"]["cron"], "0 8 * * 1-5");
    assert_eq!(second["nextRuns"].as_array().unwrap().len(), 3);
    // Nothing exists until the owner saves it.
    let all = rt.act(act("automations", Value::Null)).await.unwrap();
    assert!(all["automations"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn a_reply_on_an_automations_page_is_scoped_to_it_and_can_change_it() {
    let fixture = model(
        |_| "{}".into(),
        vec![json!({"call": "update_automation", "arguments": {"cron": "30 9 * * *"}}).to_string()],
    );
    let rt = fixture.runtime();
    let saved = rt
        .act(act("saveAutomation", json!({"draft": {"name": "Morning check", "instructions": "Check the project and report.",
            "trigger": {"kind": "schedule", "cron": "0 8 * * *"}, "zone": "Asia/Kolkata", "grants": ["mcp__x__write"],
            "notify": "never", "missed": "once"}})))
        .await
        .unwrap();
    let id = saved["id"].as_i64().unwrap();
    let sent = rt
        .send(SendMessage { text: "Make it 9:30 instead.".into(), automation: Some(id), ..Default::default() })
        .await
        .unwrap();
    assert_eq!(sent.assistant.content, "Done.");

    let first = fixture.requests.lock().unwrap().iter().find(|r| r["stream"] == true).cloned().unwrap();
    let names: Vec<&str> = first["tools"].as_array().unwrap().iter().filter_map(|t| t["function"]["name"].as_str()).collect();
    assert!(names.contains(&"update_automation") && !names.contains(&"propose_automation"), "{names:?}");
    assert!(first.to_string().contains("Morning check"), "the turn knows the automation");

    // Nothing changes until the owner confirms the card.
    let thread = rt.act(act("automationThread", json!(id))).await.unwrap();
    assert_eq!(thread["automation"]["trigger"]["cron"], "0 8 * * *", "a card, not a change");
    let cards = rt.act(act("automationProposals", json!(sent.assistant.id))).await.unwrap();
    assert_eq!(cards[0]["draft"]["trigger"]["cron"], "30 9 * * *", "{cards}");
    rt.act(act("confirmProposal", json!({"id": cards[0]["id"], "grants": []}))).await.unwrap();
    let thread = rt.act(act("automationThread", json!(id))).await.unwrap();
    let a = &thread["automation"];
    assert_eq!(a["trigger"]["cron"], "30 9 * * *");
    assert_eq!((a["id"].as_i64(), a["name"].as_str()), (Some(id), Some("Morning check")), "the same automation");
    assert_eq!(a["grants"], json!(["mcp__x__write"]), "permissions stay as they were");
    assert_eq!((a["notify"].as_str(), a["missed"].as_str()), (Some("never"), Some("once")), "unnamed fields stay");
    let all = rt.act(act("automations", Value::Null)).await.unwrap();
    assert_eq!(all["automations"].as_array().unwrap().len(), 1, "no second automation");
    let items = thread["items"].as_array().unwrap();
    assert_eq!(items.len(), 2, "the reply and the answer are on the page: {thread}");
    assert_eq!(items[0]["content"], "Make it 9:30 instead.");

    // Out of the chat's own context: the next chat turn doesn't see it.
    rt.send(SendMessage { text: "Hello".into(), ..Default::default() }).await.unwrap();
    let last = fixture.requests.lock().unwrap().iter().rev().find(|r| r["stream"] == true).cloned().unwrap();
    assert!(!last.to_string().contains("Make it 9:30"), "replies stay on the automation's page");
}

#[tokio::test]
async fn the_day_ring_shows_times_still_due_today() {
    let fixture = model(|_| "{}".into(), vec![]);
    let rt = fixture.runtime();
    let zone = oscar_core::automations::schedule::local_zone();
    rt.act(act("saveAutomation", json!({"draft": {"name": "Every hour", "instructions": "Check.",
        "trigger": {"kind": "schedule", "cron": "0 * * * *"}, "zone": zone}})))
        .await
        .unwrap();
    let day = rt.act(act("automationDay", Value::Null)).await.unwrap();
    let due = day["marks"].as_array().unwrap().iter().filter(|m| m["kind"] == "due").count();
    let hour: usize = chrono::Local::now().format("%H").to_string().parse().unwrap();
    assert_eq!(due, 23 - hour, "{day}");
}

#[tokio::test]
async fn suggestions_come_from_real_memories_and_link_back_to_them() {
    let fixture = model(
        |r| {
            let data = asked(r);
            let id: i64 = data.split("\"id\":").nth(1).and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()).unwrap_or(0);
            json!({"suggestions": [
                {"text": "Every Friday, remind me to send the invoice email", "memory": id},
                {"text": "Made up", "memory": 99999}
            ]})
            .to_string()
        },
        vec![],
    );
    let rt = fixture.runtime();
    let none = rt.act(act("automationSuggestions", Value::Null)).await.unwrap();
    assert_eq!(none, json!([]), "no memories, no suggestions, no model call");
    {
        let s = rt.store.lock().unwrap();
        learn(&s, "invoices", "I invoice clients every Friday", "Invoices clients every Friday");
    }
    let list = rt.act(act("automationSuggestions", Value::Null)).await.unwrap();
    let rows = list.as_array().unwrap();
    assert_eq!(rows.len(), 1, "a suggestion with no real memory is dropped: {list}");
    assert!(rows[0]["quote"].as_str().unwrap().contains("Friday"), "{list}");
    assert_eq!(rows[0]["worksBestWith"], "google");
    let asked_before = fixture.requests.lock().unwrap().len();
    rt.act(act("automationSuggestions", Value::Null)).await.unwrap();
    assert_eq!(fixture.requests.lock().unwrap().len(), asked_before, "kept until memory changes");
}
