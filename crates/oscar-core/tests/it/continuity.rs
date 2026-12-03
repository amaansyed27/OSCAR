//! One continuing conversation: storage, context, controls and recovery.
use crate::common;
use common::*;
use oscar_core::{action::*, domain::*, store::Store};
use serde_json::json;

fn act(name: &str, arg: serde_json::Value) -> Action {
    Action::decode(name, arg).unwrap()
}

// ---- Turns ----

#[tokio::test]
async fn a_turn_streams_persists_and_reports() {
    let fixture = Fixture::new(|_| "Hello 🙂".into());
    let rt = fixture.runtime();
    let sent = rt
        .act(act("send", json!({"text":"Good evening"})))
        .await
        .unwrap();
    assert_eq!(sent["assistant"]["content"], "Hello 🙂");
    assert_eq!(sent["assistant"]["status"], "complete");
    assert!(sent["assistant"]["elapsed_ms"].as_f64().unwrap() > 0.);
    let details = rt
        .act(act("responseDetails", sent["assistant"]["id"].clone()))
        .await
        .unwrap();
    assert_eq!(details["usage"]["prompt_tokens"], 42);
    assert_eq!(details["usage"]["provider"], "fixture");
    let history = rt.act(act("history", json!(null))).await.unwrap();
    assert_eq!(history.as_array().unwrap().len(), 2);
}
#[tokio::test]
async fn a_failed_turn_keeps_the_message_and_retries_without_duplicating_it() {
    let d = tempfile::tempdir().unwrap();
    // Nothing listens here, so the first attempt fails.
    let dead = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = dead.local_addr().unwrap().port();
    drop(dead);
    let config = d.path().join(".env.local");
    std::fs::write(
        &config,
        format!("OSCAR_FIXTURE_ENDPOINT=http://127.0.0.1:{port}/v1\n"),
    )
    .unwrap();
    let rt = runtime(&d);
    let failed = rt
        .act(act("send", json!({"text":"Plan the trek"})))
        .await
        .unwrap_err();
    assert!(failed.to_string().contains("could not be reached"));
    drop(rt);

    let fixture = Fixture::new(|_| "Planned.".into());
    std::fs::copy(fixture.dir.path().join(".env.local"), &config).unwrap();
    let rt = runtime(&d);
    let history = rt.act(act("history", json!(null))).await.unwrap();
    assert_eq!(history[0]["status"], "failed");
    let id = history[0]["id"].clone();
    let retry = json!({"text":"Plan the trek","retryId":id});
    rt.act(act("send", retry.clone())).await.unwrap();
    let history = rt.act(act("history", json!(null))).await.unwrap();
    let users = history.as_array().unwrap().iter();
    assert_eq!(users.filter(|m| m["role"] == "user").count(), 1);
    assert!(rt.act(act("send", retry)).await.is_err());
}
#[tokio::test]
async fn one_turn_at_a_time_and_stop_keeps_the_partial_state() {
    let fixture = Fixture::new(|_| {
        std::thread::sleep(std::time::Duration::from_millis(1500));
        "Too late.".into()
    });
    let rt = fixture.runtime();
    let first = tokio::spawn({
        let rt = rt.clone();
        async move { rt.act(act("send", json!({"text":"A slow one"}))).await }
    });
    tokio::time::sleep(std::time::Duration::from_millis(400)).await;
    let second = rt.act(act("send", json!({"text":"Me too"}))).await;
    assert!(second
        .unwrap_err()
        .to_string()
        .contains("already answering"));
    // Reading never waits behind a turn.
    assert_eq!(
        rt.act(act("status", json!(null))).await.unwrap()["busy"],
        true
    );
    rt.act(act("cancel", json!(null))).await.unwrap();
    let stopped = first.await.unwrap().unwrap_err();
    assert!(stopped.to_string().contains("stopped"));
    let history = rt.act(act("history", json!(null))).await.unwrap();
    assert_eq!(history[0]["status"], "interrupted");
    assert_eq!(
        rt.act(act("status", json!(null))).await.unwrap()["busy"],
        false
    );
}
#[tokio::test]
async fn invented_citations_are_removed() {
    let fixture = Fixture::new(|_| "As you said [#1], and earlier 【#999】.".into());
    let rt = fixture.runtime();
    let sent = rt
        .act(act("send", json!({"text":"What did I say?"})))
        .await
        .unwrap();
    let text = sent["assistant"]["content"].as_str().unwrap();
    assert!(text.contains("[#1]"), "{text}");
    assert!(!text.contains("999"), "{text}");
}

#[tokio::test]
async fn the_models_own_memory_notation_never_shows_or_is_saved() {
    // Seen live: "…while building with Claude code [#31 + new memory]."
    let fixture = Fixture::new(|_| "Got it, I've noted that you're testing me [#1 + new memory] [new memory].".into());
    let rt = fixture.runtime();
    let sent = rt
        .act(act("send", json!({"text":"I'm testing you while building with Claude Code, remember that."})))
        .await
        .unwrap();
    let text = sent["assistant"]["content"].as_str().unwrap();
    assert_eq!(text, "Got it, I've noted that you're testing me [#1].", "{text}");
    // The saved reply is the tidy one, so the next prompt's history never carries the notation.
    rt.act(act("send", json!({"text":"And now?"}))).await.unwrap();
    let asked = fixture.requests.lock().unwrap().last().unwrap().to_string();
    assert!(!asked.contains("new memory]"), "{asked}");
    // The prompt says how to cite, and that bookkeeping stays out of the reply.
    assert!(asked.contains("never write memory bookkeeping"), "prompt rule missing");
    // Each turn leaves a trace: the call, the provider's token counts and the prompt's parts.
    let id = sent["assistant"]["id"].as_i64().unwrap();
    let trace = rt.act(act("turnTrace", json!(id))).await.unwrap();
    assert_eq!(trace["version"], 1);
    assert_eq!(trace["outcome"], "answered");
    let call = trace["calls"].as_array().unwrap().iter().find(|c| c["status"] == 200).unwrap();
    assert_eq!(call["usage"]["prompt_tokens"], 42, "{trace}");
    assert!(call["end_ms"].is_u64() && call["key"].is_string(), "{trace}");
    for part in ["system", "memories", "history", "input", "tools"] {
        assert!(trace["parts"][part].is_u64(), "{part}: {trace}");
    }
}

// ---- Owner controls ----

#[tokio::test]
async fn clear_chat_is_visual_only_and_survives_restart() {
    let (d, s) = fresh();
    let id = user(&s, "Project Cedar deadline is December 12.");
    drop(s);
    let visible = || act("history", json!({"visible":true}));
    for _ in 0..2 {
        let rt = runtime(&d);
        rt.act(act("clearChat", json!(null))).await.unwrap();
        assert_eq!(rt.act(visible()).await.unwrap(), json!([]));
        let source = rt.act(act("source", json!(id))).await.unwrap();
        assert_eq!(source["content"], "Project Cedar deadline is December 12.");
        let seen = rt
            .db(|s| Ok(recall(s, "What is the Cedar deadline?")))
            .await
            .unwrap();
        assert!(seen.contains("December 12"));
    }
}
#[test]
fn reset_context_preserves_records() {
    let (d, s) = fresh();
    let quote = "My passport expires in August 2029.";
    learn(&s, "travel.passport", quote, "August 2029");
    s.set("draft", "unfinished text").unwrap();
    s.reset_context().unwrap();
    drop(s);
    let s = Store::open(&d.path().join("oscar.sqlite")).unwrap();
    assert_eq!(s.message(1).unwrap().content, quote);
    assert_eq!(s.memories(&Default::default()).unwrap().len(), 1);
    assert_eq!(s.get("draft", ""), "unfinished text");
}
#[tokio::test]
async fn settings_change_together_or_not_at_all() {
    let (d, s) = fresh();
    drop(s);
    let rt = runtime(&d);
    let bad = json!({"theme":"dark","spending_ceiling":"-4"});
    assert!(rt.act(act("setSettings", bad)).await.is_err());
    assert_eq!(
        rt.act(act("settings", json!(null))).await.unwrap()["theme"],
        "system"
    );
    let good = json!({"theme":"dark","inputTokens":32000,"personalization":{"name":"Mira"}});
    let saved = rt.act(act("setSettings", good)).await.unwrap();
    assert_eq!(saved["theme"], "dark");
    assert_eq!(saved["inputTokens"], 32000);
    assert_eq!(saved["personalization"]["name"], "Mira");
    for bad in [
        json!({"model":"auto:cheap"}),
        json!({"model":"waterfall:none"}),
        json!({"inputTokens":9}),
    ] {
        assert!(rt.act(act("setSettings", bad)).await.is_err());
    }
}

// ---- Memory ----

#[test]
fn memory_needs_the_owners_exact_words() {
    let (_d, s) = fresh();
    let a = reply(&s, "You live in Nashik.");
    assert!(s
        .save_memory(&new("home.city", "You live in Nashik.", a, ""))
        .is_err());
    let u = user(&s, "I live in Nashik.");
    assert!(s
        .save_memory(&new("home.city", "I live in Nagpur.", u, ""))
        .is_err());
}
#[test]
fn forgetting_one_person_keeps_another_with_the_same_name() {
    let (_d, s) = fresh();
    let id = user(&s, "My brother is Alex. My colleague is Alex.");
    let a = s
        .save_memory(&new("family.brother", "My brother is Alex.", id, "Alex"))
        .unwrap();
    s.save_memory(&new("work.colleague", "My colleague is Alex.", id, "Alex"))
        .unwrap();
    s.forget(a).unwrap();
    let c = s.context("Who is my colleague?", 3000).unwrap();
    assert!(c.memory.iter().any(|m| m.text == "My colleague is Alex."));
}
#[test]
fn old_values_appear_only_for_questions_about_the_past() {
    let (_d, s) = fresh();
    let old = learn(&s, "work.editor", "My work editor is Emacs.", "Emacs");
    correct(&s, "work.editor", old, "My work editor is Helix.", "Helix");
    let now = s.context("Which work editor do I have?", 4000).unwrap();
    assert!(now.memory.iter().all(|m| !m.replaced));
    let past = s
        .context("Which work editor did I use previously?", 4000)
        .unwrap();
    let superseded = past.memory.iter().find(|m| m.replaced);
    assert!(superseded.is_some_and(|m| m.text.contains("Emacs")));
}
#[test]
fn spans_survive_emoji() {
    let (_d, s) = fresh();
    let memory = learn(&s, "family.sister", "My sister lives in Nagpur.", "Nagpur");
    let text = "🙂 Your sister's city is in Vidarbha. [#1] Other work is ongoing.";
    let id = reply(&s, text);
    s.note_memories(id, &[memory]).unwrap();
    s.forget(memory).unwrap();
    let safe = s.recallable(&s.message(id).unwrap(), false).unwrap();
    assert!(!safe.contains("Vidarbha"), "{safe}");
    assert!(safe.contains("🙂") || safe.contains("Other work"), "{safe}");
    assert!(safe.contains("Other work"), "{safe}");
}
#[tokio::test]
async fn disabled_learning_contacts_nobody() {
    let fixture = Fixture::new(|_| "{\"changes\":[]}".into());
    let rt = fixture.runtime();
    rt.db(|s| s.enqueue(user(s, "My car is a Nexon.")))
        .await
        .unwrap();
    rt.act(act("setSettings", json!({"learn":false})))
        .await
        .unwrap();
    rt.maintain_now().await.unwrap();
    assert!(fixture.requests.lock().unwrap().is_empty());
    assert_eq!(rt.db(|s| s.pending_jobs()).await.unwrap(), 0);
}

// ---- Archive and budgets ----

#[test]
fn three_thousand_messages_later_the_source_is_still_found() {
    let (_d, s) = fresh();
    let id = user(&s, "The lighthouse archive code is MARIGOLD-73.");
    s.transaction(|| {
        for i in 0..3000 {
            user(&s, &format!("Ordinary note {i}"));
        }
        Ok(())
    })
    .unwrap();
    s.reset_context().unwrap();
    let c = s
        .context("What was the lighthouse archive code?", 1800)
        .unwrap();
    assert!(c.history.iter().any(|t| t.content.contains("MARIGOLD-73")));
    assert!(c.tokens <= 1800);
    let search = HistoryQuery {
        search: "lighthouse archive".into(),
        ..Default::default()
    };
    assert_eq!(s.history(&search).unwrap()[0].id, id);
    let page = s.history(&Default::default()).unwrap();
    assert_eq!(page.len(), 50);
    let older = HistoryQuery {
        before: Some(page[0].id),
        ..Default::default()
    };
    assert!(s.history(&older).unwrap().last().unwrap().id < page[0].id);
}
#[test]
fn ranked_pages_do_not_repeat() {
    let (_d, s) = fresh();
    for i in 0..120 {
        user(&s, &format!("lighthouse record {i}"));
    }
    let page = |cursor| {
        s.history(&HistoryQuery {
            search: "lighthouse".into(),
            sort: "relevance".into(),
            cursor,
            ..Default::default()
        })
        .unwrap()
    };
    let first = page(None);
    let last = first.last().unwrap();
    let second = page(Some(HistoryCursor {
        id: last.id,
        score: last.score.unwrap(),
    }));
    assert_eq!((first.len(), second.len()), (50, 50));
    assert!(second.iter().all(|r| first.iter().all(|a| a.id != r.id)));
}
#[test]
fn long_messages_contribute_the_relevant_part() {
    let (_d, s) = fresh();
    let text = format!(
        "{}The lighthouse archive code is MARIGOLD-73. {}",
        "Routine text. ".repeat(4000),
        "Other text. ".repeat(4000)
    );
    let id = user(&s, &text);
    s.set("context_start", id + 1).unwrap();
    let c = s.context("lighthouse archive code", 4000).unwrap();
    let turn = c.history.iter().find(|t| t.id == id).unwrap();
    assert!(turn.content.contains("MARIGOLD-73"));
    assert!(turn.start.unwrap() > 0 && turn.end > turn.start);
    assert_eq!(s.message(id).unwrap().content, text);
}
#[test]
fn every_budget_is_respected() {
    let (_d, s) = fresh();
    let source = user(&s, "Lighthouse archive code is MARIGOLD-73.");
    for i in 0..24 {
        let text = format!(
            "Recent exchange {i} {}",
            "Detailed recent work context. ".repeat(150)
        );
        if i % 2 == 0 {
            user(&s, &text);
        } else {
            reply(&s, &text);
        }
    }
    for budget in [8000, 16000, 32000] {
        let c = s.context("lighthouse archive code", budget).unwrap();
        assert!(c.tokens <= budget);
        assert!(c.history.iter().any(|t| t.id == source), "{budget}");
    }
}

// ---- Recovery and upgrades ----

#[test]
fn unfinished_turns_recover_as_interrupted() {
    let (d, s) = fresh();
    let u = s
        .add(Role::User, "A request", MessageStatus::Pending)
        .unwrap();
    let a = s
        .add(Role::Assistant, "A partial reply", MessageStatus::Pending)
        .unwrap();
    drop(s);
    let s = Store::open(&d.path().join("oscar.sqlite")).unwrap();
    assert_eq!(s.message(u).unwrap().status, MessageStatus::Interrupted);
    assert_eq!(s.message(a).unwrap().content, "A partial reply");
}
#[test]
fn a_late_checkpoint_cannot_overwrite_a_finished_reply() {
    let (_d, s) = fresh();
    let id = s.add(Role::Assistant, "", MessageStatus::Pending).unwrap();
    s.write_reply(id, "The whole reply", MessageStatus::Complete)
        .unwrap();
    s.write_reply(id, "The wh", MessageStatus::Pending).unwrap();
    let m = s.message(id).unwrap();
    assert_eq!(m.content, "The whole reply");
    assert_eq!(m.status, MessageStatus::Complete);
}
#[test]
fn first_version_databases_are_backed_up_and_upgraded() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("oscar.sqlite");
    let db = rusqlite::Connection::open(&file).unwrap();
    db.execute_batch("CREATE TABLE messages(id INTEGER PRIMARY KEY,role TEXT NOT NULL,content TEXT NOT NULL,created TEXT NOT NULL,status TEXT NOT NULL DEFAULT 'complete');CREATE TABLE memories(id INTEGER PRIMARY KEY,key TEXT NOT NULL,text TEXT NOT NULL,source INTEGER NOT NULL,quote TEXT NOT NULL,state TEXT NOT NULL DEFAULT 'active',replaces INTEGER,created TEXT NOT NULL); INSERT INTO messages VALUES(1,'user','I live in Nashik.','2026-01-01T00:00:00Z','complete'); INSERT INTO memories VALUES(1,'home.city','I live in Nashik.',1,'I live in Nashik.','active',NULL,'2026-01-01T00:00:00Z');PRAGMA user_version=1;").unwrap();
    drop(db);
    let s = Store::open(&file).unwrap();
    assert_eq!(s.memories(&Default::default()).unwrap().len(), 1);
    assert_eq!(s.message(1).unwrap().content, "I live in Nashik.");
    let backup = rusqlite::Connection::open(d.path().join("oscar.before-v6.sqlite")).unwrap();
    let version: i64 = backup
        .query_row("PRAGMA user_version", [], |r| r.get(0))
        .unwrap();
    assert_eq!(version, 1);
    assert_eq!(s.number("PRAGMA user_version", []).unwrap(), 6);
}

// ---- Compaction ----

#[tokio::test]
async fn token_pressure_compacts_in_the_background_and_codes_stay_findable() {
    let (d, s) = fresh();
    for round in 0..4 {
        user(
            &s,
            &format!("Meridian{round} uses archive code LANTERN-{round}7 until the review."),
        );
        for _ in 0..18 {
            reply(&s, "Context fixture only.");
        }
    }
    s.set("input_tokens", 8000).unwrap();
    s.set("episode_tokens", 7000).unwrap();
    s.set("context_start", 10_000).unwrap();
    drop(s);
    let rt = runtime(&d);
    rt.maintain_now().await.unwrap();
    rt.db(|s| {
        assert!(!s.episodes()?.is_empty());
        assert_eq!(s.get("episode_tokens", "-1"), "0");
        for round in 0..4 {
            let question = format!("What is the archive code for Meridian{round}?");
            let c = s.context(&question, 4000)?;
            let seen = serde_json::to_string(&c)?;
            assert!(seen.contains(&format!("LANTERN-{round}7")));
            assert!(c.tokens <= 4000);
        }
        Ok(())
    })
    .await
    .unwrap();
}
#[test]
fn inactivity_compacts_and_a_short_pause_does_not() {
    let (_d, s) = fresh();
    for i in 0..20 {
        user(&s, &format!("The {i}th parcel goes to Kolhapur."));
    }
    let now = chrono::Utc::now().timestamp_millis();
    s.set("last_active", now - 5 * 60_000).unwrap();
    assert!(!s.compact_if_due(now).unwrap());
    s.set("last_active", now - 121 * 60_000).unwrap();
    assert!(s.compact_if_due(now).unwrap());
    // The live conversation stays whole.
    assert_eq!(s.episodes().unwrap()[0].last, 12);
}
#[test]
fn compaction_never_touches_what_the_owner_sees() {
    let (_d, s) = fresh();
    for i in 0..40 {
        user(&s, &format!("Note {i}"));
    }
    let visible = || {
        s.history(&HistoryQuery {
            visible: true,
            ..Default::default()
        })
        .unwrap()
        .len()
    };
    let before = visible();
    s.compact().unwrap();
    assert_eq!(visible(), before);
}
#[test]
fn a_rebuilt_summary_drops_the_forgotten_fact_and_keeps_the_rest() {
    let (_d, s) = fresh();
    let id = user(
        &s,
        "Keep this: my locker code is 4471. The lighthouse report is due Friday.",
    );
    let memory = s
        .save_memory(&new("gym.locker", "my locker code is 4471", id, "4471"))
        .unwrap();
    for _ in 0..40 {
        reply(&s, "Other chronological content");
    }
    s.compact().unwrap();
    let episode = s.episodes().unwrap().remove(0);
    let item = |text: &str| oscar_core::store::Extract {
        kind: "fact".into(),
        text: text.into(),
        sources: vec![id],
    };
    s.summarise(
        episode.id,
        &[
            item("The locker code is 4471."),
            item("The lighthouse report is due Friday."),
        ],
    )
    .unwrap();
    s.forget(memory).unwrap();
    let seen = recall(&s, "lighthouse report locker code 4471");
    assert!(!seen.contains("4471"), "{seen}");
    assert!(seen.contains("lighthouse report"), "{seen}");
    assert!(!s.episodes().unwrap()[0].summarised);
}
#[test]
fn reset_context_hides_open_work_but_keeps_its_source() {
    let (_d, s) = fresh();
    let id = user(&s, "The scholarship essay is still unwritten.");
    s.open_task("Write the scholarship essay", id).unwrap();
    s.reset_context().unwrap();
    assert!(s.tasks(false, 10).unwrap().is_empty());
    assert!(s.message(id).unwrap().content.contains("scholarship"));
}

// ---- Upgrading from v0.3 ----

#[test]
fn v3_memory_work_and_redaction_carry_forward_exactly() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("oscar.sqlite");
    let db = rusqlite::Connection::open(&file).unwrap();
    db.execute_batch(include_str!("../v3.sql")).unwrap();
    drop(db);
    let s = Store::open(&file).unwrap();
    assert!(d.path().join("oscar.before-v6.sqlite").exists());
    let seen = recall(&s, "Where do I live and what is in Pune, and my manager?");
    assert!(!seen.contains("I live in Pune"), "{seen}");
    assert!(seen.contains("The Pune meetup has forty people"), "{seen}");
    assert!(seen.contains("My manager is Dev"), "{seen}");
    assert!(!seen.contains("Priya"), "{seen}");
    assert!(seen.contains("boiler"), "{seen}");
    assert_eq!(s.tasks(true, 10).unwrap().len(), 1);
    assert_eq!(
        s.message(1).unwrap().content,
        "I live in Pune. The flat has a balcony."
    );
    // Opening again changes nothing.
    drop(s);
    let s = Store::open(&file).unwrap();
    assert_eq!(s.tasks(true, 10).unwrap().len(), 1);
    assert_eq!(s.episodes().unwrap().len(), 1);
}

#[test]
fn v3_tables_holding_forgotten_words_are_gone_after_upgrade() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("oscar.sqlite");
    rusqlite::Connection::open(&file)
        .unwrap()
        .execute_batch(include_str!("../v3.sql"))
        .unwrap();
    let s = Store::open(&file).unwrap();
    for old in ["exclusions", "derived_claims", "working", "summaries"] {
        assert!(!s
            .exists("SELECT 1 FROM sqlite_master WHERE name=?", [old])
            .unwrap());
    }
}

#[test]
fn a_v5_database_is_backed_up_before_automations_arrive() {
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("oscar.sqlite");
    {
        let s = Store::open(&file).unwrap();
        s.add(
            Role::User,
            "Remind me about the dentist.",
            MessageStatus::Complete,
        )
        .unwrap();
        s.db.execute_batch(
            "PRAGMA user_version=5; DROP TABLE automation_runs; DROP TABLE automations;",
        )
        .unwrap();
    }
    let s = Store::open(&file).unwrap();
    assert!(d.path().join("oscar.before-v6.sqlite").exists());
    assert_eq!(s.number("PRAGMA user_version", []).unwrap(), 6);
    assert_eq!(s.number("SELECT count(*) FROM automations", []).unwrap(), 0);
    assert_eq!(
        s.message(1).unwrap().content,
        "Remind me about the dentist."
    );
}

#[test]
fn full_access_ends_when_oscar_restarts() {
    use oscar_core::permission::Mode;
    let d = tempfile::tempdir().unwrap();
    let file = d.path().join("oscar.sqlite");
    let s = Store::open(&file).unwrap();
    let mode = |m: &str| SettingsPatch {
        permission_mode: Some(serde_json::from_value(json!(m)).unwrap()),
        ..Default::default()
    };
    s.apply_settings(&mode("ask")).unwrap();
    s.apply_settings(&mode("full")).unwrap();
    s.apply_settings(&mode("full")).unwrap();
    assert_eq!(s.settings().permission_mode, Mode::Full);
    s.end_full_access().unwrap();
    assert_eq!(
        s.settings().permission_mode,
        Mode::Ask,
        "back to the mode before Full"
    );
    s.end_full_access().unwrap();
    assert_eq!(s.settings().permission_mode, Mode::Ask, "other modes stay");
}
