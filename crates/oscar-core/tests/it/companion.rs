//! Slices 09 and 10 against the real store and Runtime: initiative limits, hushes and reasons;
//! the "You" view; pattern learning with corrections; memory import; account identity.
use crate::common::*;
use chrono::{Duration, Utc};
use oscar_core::{
    accounts::Account,
    action::Action,
    companion::local_offset,
    domain::*,
    store::NewMemory,
};
use serde_json::{json, Value};

async fn act(rt: &oscar_core::runtime::Runtime, name: &str, arg: Value) -> Value {
    rt.act(Action::decode(name, arg).unwrap()).await.unwrap()
}

fn yesterday() -> String {
    (Utc::now().with_timezone(&local_offset()).date_naive() - Duration::days(1)).to_string()
}

/// The owner said something dated; it was yesterday.
fn viva(s: &oscar_core::store::Store) -> i64 {
    let id = user(s, "My viva is on Thursday, wish me luck.");
    s.save_memory(&NewMemory {
        key: "events.viva".into(),
        quote: "My viva is on Thursday".into(),
        value: Some("My viva".into()),
        source: id,
        occurred: Some(yesterday()),
        ..Default::default()
    })
    .unwrap()
}

#[tokio::test]
async fn oscar_speaks_first_once_a_day_says_why_and_hushes_by_kind() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    let memory = viva(&rt.store.lock().unwrap());

    let said = act(&rt, "lookAround", Value::Null).await;
    assert_eq!(said["content"], "You mentioned your viva, yesterday. How did it go?", "{said}");
    assert!(said["origin"].as_str().unwrap().starts_with("initiative:follow-up:"));
    assert_eq!(said["chat"], 0, "it shows at home, as a normal message");
    let id = said["id"].as_i64().unwrap();
    let details = act(&rt, "responseDetails", json!(id)).await;
    let why = &details["initiative"];
    assert_eq!(why["kind"], "follow-up");
    assert!(why["reason"].as_str().unwrap().contains("“My viva is on Thursday”"), "{why}");
    assert_eq!(why["memory"], memory);
    // It is part of the talk: the owner's answer is read with it.
    let context = rt.store.lock().unwrap().recent(10).unwrap();
    assert!(context.iter().any(|m| m.id == id));

    // At most one a day, even with more to say.
    rt.store.lock().unwrap().db.execute("INSERT INTO automations(draft,state,reason,failures) VALUES('{\"name\":\"Morning brief\"}','paused','Failed 3 times in a row',3)", []).unwrap();
    assert!(act(&rt, "lookAround", Value::Null).await.is_null(), "one a day");

    // Next day: work that needs the owner comes first, and the follow-up is never repeated.
    rt.jump_clock(86_400);
    let said = act(&rt, "lookAround", Value::Null).await;
    assert_eq!(said["content"], "“Morning brief” stopped: Failed 3 times in a row. Want to look at it together?");
    rt.jump_clock(86_400);
    assert!(act(&rt, "lookAround", Value::Null).await.is_null(), "nothing is said twice");

    // Hushed for good: a new stop says nothing.
    let hushes = act(&rt, "hush", json!({"kind": "done", "span": "forever"})).await;
    assert_eq!(hushes, json!([["done", null]]));
    rt.store.lock().unwrap().db.execute("INSERT INTO automations(draft,state,reason,failures) VALUES('{\"name\":\"Inbox sweep\"}','paused','The page moved',3)", []).unwrap();
    assert!(act(&rt, "lookAround", Value::Null).await.is_null(), "a hushed kind stays quiet");
    // A day's hush lapses.
    act(&rt, "hush", json!({"kind": "done", "span": "day"})).await;
    rt.jump_clock(2 * 86_400);
    assert!(act(&rt, "lookAround", Value::Null).await["content"].as_str().unwrap().contains("Inbox sweep"));
    assert!(rt.act(Action::decode("hush", json!({"kind": "done", "span": "year"})).unwrap()).await.is_err());
}

#[tokio::test]
async fn never_mid_task_and_never_about_what_the_owner_already_brought_up() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    {
        let s = rt.store.lock().unwrap();
        viva(&s);
        s.set("last_active", Utc::now().timestamp_millis()).unwrap();
    }
    assert!(act(&rt, "lookAround", Value::Null).await.is_null(), "mid-task");
    {
        let s = rt.store.lock().unwrap();
        s.set("last_active", 0).unwrap();
        user(&s, "The viva went fine, they liked the demo.");
    }
    assert!(act(&rt, "lookAround", Value::Null).await.is_null(), "already talked about");
}

/// Owner messages spread over the last `days` days at 10:00, 14:00 and 23:30 local.
fn history(s: &oscar_core::store::Store, days: i64) -> Vec<i64> {
    let tz = local_offset();
    let today = Utc::now().with_timezone(&tz).date_naive();
    let mut ids = vec![];
    for back in 1..=days {
        for (h, m) in [(10, 0), (14, 0), (23, 30)] {
            let id = user(s, &format!("Working on the thesis, day {back}."));
            let at = (today - Duration::days(back)).and_hms_opt(h, m, 0).unwrap().and_local_timezone(tz).unwrap().with_timezone(&Utc);
            s.db.execute("UPDATE messages SET created=? WHERE id=?", rusqlite::params![at.format("%Y-%m-%dT%H:%M:%S%.3fZ").to_string(), id]).unwrap();
            ids.push(id);
        }
    }
    ids
}

#[tokio::test]
async fn you_shows_people_worries_follow_ups_and_learned_rhythms_each_with_a_source() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    let (sister, sleep, ids) = {
        let s = rt.store.lock().unwrap();
        let ids = history(&s, 10);
        let sister = learn(&s, "people.asha.sister", "Asha is my older sister", "");
        let sleep = learn(&s, "health.sleep", "I've been anxious and can't sleep before deadlines", "");
        learn(&s, "music.trombone", "I play the trombone", "");
        viva(&s);
        let t = user(&s, "I still need to send the grant form.");
        s.open_task("Send the grant form", t).unwrap();
        (sister, sleep, ids)
    };
    let you = act(&rt, "you", Value::Null).await;
    assert_eq!(you["people"][0]["who"], "Asha");
    assert_eq!(you["people"][0]["id"], sister.to_string());
    assert!(you["people"].as_array().unwrap().iter().all(|p| p["source"].is_i64()));
    assert_eq!(you["worries"][0]["id"], sleep.to_string());
    let follow: Vec<&str> = you["followups"].as_array().unwrap().iter().map(|f| f["kind"].as_str().unwrap()).collect();
    assert_eq!(follow, ["memory", "task"], "{you}");
    assert!(!you.to_string().contains("trombone"), "only the four views");
    let rhythms = you["rhythms"].as_array().unwrap();
    let day = rhythms.iter().find(|r| r["id"] == "rhythm.day").expect("a learned day");
    assert_eq!(day["text"], "Your day with OSCAR usually runs from about 10:00 to 23:30.");
    // A pattern names the owner's own messages it came from.
    let source = act(&rt, "source", day["source"].clone()).await;
    assert_eq!(source["role"], "user");

    // Corrected: the owner's words stay, even after relearning.
    act(&rt, "correctPattern", json!({"key": "rhythm.day", "text": "I start at 9 on weekdays."})).await;
    let you = act(&rt, "you", Value::Null).await;
    let day = you["rhythms"].as_array().unwrap().iter().find(|r| r["id"] == "rhythm.day").unwrap().clone();
    assert_eq!((day["text"].as_str(), day["corrected"].as_bool()), (Some("I start at 9 on weekdays."), Some(true)));
    // Forgotten: gone, and never learned again.
    act(&rt, "forgetPattern", json!("rhythm.day")).await;
    let you = act(&rt, "you", Value::Null).await;
    assert!(you["rhythms"].as_array().unwrap().iter().all(|r| r["id"] != "rhythm.day"), "{you}");
    let kept: String = rt.store.lock().unwrap().db.query_row("SELECT learned||correction||evidence FROM patterns WHERE key='rhythm.day'", [], |r| r.get(0)).unwrap();
    assert_eq!(kept, "[]", "no words or evidence kept");
    // Forgetting a memory takes it out of You too.
    act(&rt, "forget", json!(sister)).await;
    assert!(act(&rt, "you", Value::Null).await["people"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn imported_memories_are_reviewed_first_then_kept_source_linked() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    let pasted = "```\n[2026-03-01] - Lives in Pune.\n[unknown] - Prefers dark mode in every app.\n- Has a cat named Miso.\n```";
    let staged = act(&rt, "importMemories", json!({"source": "ChatGPT", "name": "ChatGPT answer", "text": pasted})).await;
    let items = staged["items"].as_array().unwrap();
    assert_eq!(items.len(), 3);
    assert!(items.iter().all(|i| i["state"] == "pending"));
    assert_eq!(act(&rt, "memories", Value::Null).await, json!([]), "nothing is kept before review");
    assert_eq!(act(&rt, "imports", Value::Null).await.as_array().unwrap().len(), 1);

    let id = staged["id"].as_i64().unwrap();
    let item = |n: usize| items[n]["id"].as_i64().unwrap();
    let done = act(&rt, "reviewImport", json!({"id": id, "decisions": [
        {"id": item(0), "keep": true},
        {"id": item(1), "keep": true, "text": "Prefers dark mode."},
        {"id": item(2), "keep": false},
    ]})).await;
    let states: Vec<&str> = done["items"].as_array().unwrap().iter().map(|i| i["state"].as_str().unwrap()).collect();
    assert_eq!(states, ["kept", "kept", "dropped"]);
    let memories = act(&rt, "memories", Value::Null).await;
    let texts: Vec<&str> = memories.as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["Prefers dark mode.", "Lives in Pune."]);
    // Source-linked to the imported text, which stays out of every chat.
    let source = memories[0]["source"].as_i64().unwrap();
    let message = act(&rt, "source", json!(source)).await;
    assert!(message["content"].as_str().unwrap().contains("It said: Prefers dark mode in every app."), "{message}");
    assert!(message["origin"].as_str().unwrap().starts_with("import:"));
    let home = act(&rt, "history", json!({"visible": true})).await;
    assert!(home.as_array().unwrap().iter().all(|m| m["id"] != source), "imports never show in a chat");
    assert!(act(&rt, "imports", Value::Null).await.as_array().unwrap().is_empty());
    // Forgettable like any memory.
    act(&rt, "forget", json!(memories[0]["id"])).await;
    assert_eq!(act(&rt, "memories", Value::Null).await.as_array().unwrap().len(), 1);
    assert!(rt.act(Action::decode("importMemories", json!({"source": "x", "name": "n", "text": "\n"})).unwrap()).await.is_err());
}

#[tokio::test]
async fn accounts_are_grouped_by_whose_they_are_and_keep_the_owners_labels() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    let account = |id: &str, who: &str| Account { id: id.into(), kind: "google".into(), label: "Google".into(), who: who.into(), connected: "2026-12-04".into(), state: "connected".into(), ..Default::default() };
    {
        let s = rt.store.lock().unwrap();
        s.save_account(&account("google:a", "a@example.com"), None).unwrap();
        s.save_account(&account("google:b", "b@example.com"), None).unwrap();
    }
    act(&rt, "setAccount", json!({"id": "google:a", "role": "personal", "label": "Me"})).await;
    let list = act(&rt, "setAccount", json!({"id": "google:b", "role": "personal"})).await;
    let role = |id: &str| list["connections"].as_array().unwrap().iter().find(|c| c["id"] == id).unwrap()["role"].clone();
    assert_eq!((role("google:a"), role("google:b")), (json!("other"), json!("personal")), "one personal account");
    act(&rt, "setAccount", json!({"id": "google:a", "role": "oscar"})).await;
    // Signing in again keeps the owner's label and grouping.
    rt.store.lock().unwrap().save_account(&account("google:a", "a@example.com"), None).unwrap();
    let list = act(&rt, "connections", Value::Null).await;
    let a = list["connections"].as_array().unwrap().iter().find(|c| c["id"] == "google:a").unwrap();
    assert_eq!((a["label"].as_str(), a["role"].as_str()), (Some("Me"), Some("oscar")));
    assert!(rt.act(Action::decode("setAccount", json!({"id": "google:a", "role": "boss"})).unwrap()).await.is_err());
}

#[tokio::test]
async fn quiet_for_days_when_the_owner_usually_talks_often_gets_one_gentle_check_in() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    history(&rt.store.lock().unwrap(), 14);
    let first = act(&rt, "lookAround", Value::Null).await;
    assert!(first.is_null(), "a day's quiet is normal: {first}");
    rt.jump_clock(4 * 86_400);
    let said = act(&rt, "lookAround", Value::Null).await;
    assert!(said["content"].as_str().unwrap().starts_with("It's been 4 days. No agenda"), "{said}");
    assert!(said["content"].as_str().unwrap().contains("with people"), "nudges toward people, never possessive");
    let why = act(&rt, "responseDetails", said["id"].clone()).await;
    assert!(why["initiative"]["reason"].as_str().unwrap().contains("about 7 days a week"), "{why}");
}
