//! What OSCAR's memory owes its owner, stated as behaviour rather than implementation.
//! Everything marked `ignore` fails on v0.3.0 and proves a known defect.
//! Run them with: cargo test --test memory_truth -- --include-ignored
use oscar_core::{runtime::Runtime, store::*};
use serde_json::json;
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
};
use tempfile::tempdir;

fn fresh() -> (tempfile::TempDir, Store) {
    let d = tempdir().unwrap();
    let s = Store::open(&d.path().join("oscar.sqlite")).unwrap();
    (d, s)
}
fn user(s: &Store, text: &str) -> i64 {
    s.add("user", text, "complete").unwrap()
}
fn learn(s: &Store, key: &str, quote: &str, value: &str) -> i64 {
    let id = user(s, quote);
    s.save_memory(key, quote, id, None, Some(value), None)
        .unwrap()
}
fn correct(s: &Store, key: &str, old: i64, quote: &str, value: &str) -> i64 {
    let id = user(s, quote);
    s.save_memory(key, quote, id, Some(old), Some(value), None)
        .unwrap()
}
/// Pushes everything so far out of the recent window.
fn bury(s: &Store) {
    for i in 0..60 {
        s.add(
            if i % 2 == 0 { "user" } else { "assistant" },
            &format!("Filler exchange {i}."),
            "complete",
        )
        .unwrap();
    }
    s.set("context_start", 10_000).unwrap();
}
fn recall(s: &Store, question: &str) -> String {
    s.context(question, 6000).unwrap().to_string()
}

// ---- Guards: true today, must stay true ----

#[test]
fn forgotten_fact_leaves_recall_but_original_survives() {
    let (_d, s) = fresh();
    let id = user(&s, "I live in Pune.");
    let m = s
        .save_memory("home.city", "I live in Pune.", id, None, Some("Pune"), None)
        .unwrap();
    s.forget(m).unwrap();
    assert!(!recall(&s, "Where do I live?").contains("I live in Pune"));
    assert_eq!(st(&s.message(id).unwrap(), "content"), "I live in Pune.");
}
#[test]
fn correction_supersedes_the_old_value() {
    let (_d, s) = fresh();
    let old = learn(&s, "home.city", "I live in Pune.", "Pune");
    correct(&s, "home.city", old, "I moved to Bhopal.", "Bhopal");
    let c = recall(&s, "Where do I live, which city is home?");
    assert!(c.contains("Bhopal"));
    assert!(!c.contains("I live in Pune"));
}

// ---- Problem 3: forget and correct must not touch unrelated text ----

#[test]
#[ignore = "fails on v0.3.0: global phrase redaction"]
fn forgetting_home_city_keeps_unrelated_mentions_of_it() {
    let (_d, s) = fresh();
    let m = learn(&s, "home.city", "I live in Pune.", "Pune");
    user(&s, "The Pune meetup has forty people registered.");
    s.forget(m).unwrap();
    let c = recall(&s, "How many people registered for the meetup?");
    assert!(c.contains("The Pune meetup has forty people"), "{c}");
    assert!(!c.contains("I live in Pune"), "{c}");
}
#[test]
#[ignore = "fails on v0.3.0: global phrase redaction"]
fn correcting_laptop_gpu_keeps_unrelated_mentions_of_it() {
    let (_d, s) = fresh();
    let old = learn(
        &s,
        "devices.laptop",
        "My laptop is an HP OMEN with an RTX 5060.",
        "RTX 5060",
    );
    user(&s, "Rohan is selling his RTX 5060 for 24000 rupees.");
    correct(
        &s,
        "devices.laptop",
        old,
        "My laptop is an HP OMEN with an RTX 5070.",
        "RTX 5070",
    );
    let c = recall(&s, "How much is Rohan asking for his graphics card?");
    assert!(c.contains("24000"), "{c}");
}
#[test]
#[ignore = "fails on v0.3.0: global phrase redaction"]
fn correcting_a_drink_keeps_unrelated_sentences() {
    let (_d, s) = fresh();
    let old = learn(&s, "drink.preference", "I prefer tea.", "tea");
    user(&s, "The tea stall near the gate closes at nine.");
    correct(&s, "drink.preference", old, "I prefer coffee now.", "coffee");
    let c = recall(&s, "When does the stall near the gate close?");
    assert!(c.contains("closes at nine"), "{c}");
}
#[test]
#[ignore = "fails on v0.3.0: redaction removes the surrounding clause"]
fn forgetting_one_fact_keeps_its_neighbour_in_the_same_sentence() {
    let (_d, s) = fresh();
    let id = user(
        &s,
        "My manager is Priya and the audit is due on 14 March.",
    );
    let m = s
        .save_memory(
            "work.manager",
            "My manager is Priya",
            id,
            None,
            Some("Priya"),
            None,
        )
        .unwrap();
    s.forget(m).unwrap();
    let c = recall(&s, "When is the audit due?");
    assert!(c.contains("14 March"), "{c}");
    assert!(!c.contains("Priya"), "{c}");
}
#[test]
#[ignore = "fails on v0.3.0: any sentence repeating the value counts as derived"]
fn general_knowledge_in_a_reply_is_not_derived_from_a_memory() {
    let (_d, s) = fresh();
    let m = learn(&s, "home.city", "I live in Pune.", "Pune");
    let ctx = s.context("Tell me about where I live", 4000).unwrap();
    let text = "Monsoon rainfall around Pune averages 722 mm a year.";
    let reply = s.add("assistant", text, "complete").unwrap();
    s.record_claims(reply, text, &ctx).unwrap();
    s.forget(m).unwrap();
    let safe = s.safe_message(&s.message(reply).unwrap(), false).unwrap();
    assert!(safe.contains("722 mm"), "{safe}");
    assert!(safe.contains("Pune"), "{safe}");
}
#[test]
#[ignore = "fails on v0.3.0: paraphrases of a forgotten fact are not tracked"]
fn forgetting_also_removes_an_uncited_paraphrase_in_a_reply() {
    let (_d, s) = fresh();
    let m = learn(
        &s,
        "health.allergy",
        "I am allergic to penicillin.",
        "penicillin",
    );
    let ctx = s.context("What am I allergic to?", 4000).unwrap();
    let text = "Your allergy to that antibiotic matters here. The clinic opens at 8.";
    let reply = s.add("assistant", text, "complete").unwrap();
    s.record_claims(reply, text, &ctx).unwrap();
    s.forget(m).unwrap();
    let safe = s.safe_message(&s.message(reply).unwrap(), false).unwrap();
    assert!(!safe.contains("antibiotic"), "{safe}");
    assert!(safe.contains("opens at 8"), "{safe}");
}

// ---- Problem 2: test vocabulary baked into production ----

#[test]
#[ignore = "fails on v0.3.0: cup/drink expands to tea coffee beverage"]
fn asking_about_a_cup_does_not_summon_the_coffee_table() {
    let (_d, s) = fresh();
    learn(
        &s,
        "home.furniture",
        "The coffee table arrives on Friday.",
        "Friday",
    );
    let c = s
        .context("Which cup did Arjun win at the regatta?", 4000)
        .unwrap();
    assert!(!c["memories"].to_string().contains("coffee table"), "{c}");
}
#[test]
#[ignore = "fails on v0.3.0: the (tea|coffee)$ rule also excludes the first word"]
fn correcting_a_coffee_brand_does_not_hide_its_first_word_everywhere() {
    let (_d, s) = fresh();
    let old = learn(
        &s,
        "coffee.brand",
        "I buy Blue Tokai coffee.",
        "Blue Tokai coffee",
    );
    user(&s, "The blue environment serves production traffic.");
    correct(
        &s,
        "coffee.brand",
        old,
        "I buy Araku beans now.",
        "Araku beans",
    );
    let c = recall(&s, "Which environment serves production traffic?");
    assert!(c.contains("blue environment"), "{c}");
}
#[test]
#[ignore = "fails on v0.3.0: infer() only knows prefer/like/drink/live/name"]
fn correcting_a_hardware_fact_without_a_value_hides_the_old_one() {
    let (_d, s) = fresh();
    let a = user(
        &s,
        "Quick note: my laptop is an HP OMEN with an RTX 5060. The warranty ends in 2027.",
    );
    let old = s
        .save_memory(
            "devices.laptop",
            "my laptop is an HP OMEN with an RTX 5060",
            a,
            None,
            None,
            None,
        )
        .unwrap();
    let ctx = s.context("Which laptop do I have?", 4000).unwrap();
    let text = "You use an HP OMEN. The warranty ends in 2027.";
    let reply = s.add("assistant", text, "complete").unwrap();
    s.record_claims(reply, text, &ctx).unwrap();
    let b = user(&s, "My laptop is a ThinkPad X1 these days.");
    s.save_memory(
        "devices.laptop",
        "My laptop is a ThinkPad X1 these days.",
        b,
        Some(old),
        None,
        None,
    )
    .unwrap();
    let c = recall(&s, "Which laptop do I have and when does its warranty end?");
    assert!(c.contains("ThinkPad"), "{c}");
    assert!(!c.contains("OMEN"), "{c}");
    assert!(c.contains("2027"), "{c}");
}
#[test]
#[ignore = "fails on v0.3.0: recall needs shared keywords"]
fn facts_are_recalled_when_asked_in_different_words() {
    for (key, fact, value, question) in [
        (
            "devices.laptop",
            "My laptop is an HP OMEN with an RTX 5060.",
            "RTX 5060",
            "Can my computer's graphics card run this game?",
        ),
        (
            "health.allergy",
            "I am allergic to penicillin.",
            "penicillin",
            "Is there any medicine the doctor should avoid giving me?",
        ),
        (
            "family.sister",
            "My sister Zara studies architecture in Nagpur.",
            "Zara",
            "What does my sibling do?",
        ),
        (
            "work.schedule",
            "I usually work from 11pm to 4am.",
            "11pm to 4am",
            "When should you avoid scheduling calls?",
        ),
    ] {
        let (_d, s) = fresh();
        learn(&s, key, fact, value);
        bury(&s);
        let c = recall(&s, question);
        assert!(c.contains(value), "asked {question:?}");
    }
}

// ---- Problem 1: compaction, working state and learning are keyword regexes ----

#[test]
#[ignore = "fails on v0.3.0: compaction keeps only keyword-matching messages"]
fn compaction_keeps_decisions_and_identifiers_without_trigger_words() {
    let (_d, s) = fresh();
    let facts = [
        "We went with Postgres over MySQL because of the JSON indexes.",
        "The boiler repair reference is BLR-4471.",
        "Still waiting on the bank letter before the visa appointment.",
    ];
    for f in facts {
        user(&s, f);
        s.add("assistant", "Understood.", "complete").unwrap();
    }
    bury(&s);
    s.compact(true).unwrap();
    let kept = s
        .all("SELECT body FROM summaries", &[])
        .unwrap()
        .iter()
        .map(|r| st(r, "body").to_owned())
        .collect::<String>();
    for needle in ["Postgres", "BLR-4471", "bank letter"] {
        assert!(kept.contains(needle), "lost {needle:?}; kept {kept:?}");
    }
}
#[test]
#[ignore = "fails on v0.3.0: 'finish', 'must' and 'goal' always mean open work"]
fn ordinary_remarks_are_not_unfinished_work() {
    let (_d, s) = fresh();
    for remark in [
        "That film must have cost a fortune.",
        "Arjun scored the winning goal.",
        "The wood has a matte finish.",
    ] {
        s.track_work(user(&s, remark)).unwrap();
    }
    let open = s
        .all("SELECT quote FROM working WHERE state='open'", &[])
        .unwrap();
    assert!(open.is_empty(), "{open:?}");
}
#[test]
#[ignore = "fails on v0.3.0: completion must repeat the task verbatim"]
fn a_finished_task_closes_when_described_differently() {
    let (_d, s) = fresh();
    s.track_work(user(&s, "I need to finish the scholarship essay."))
        .unwrap();
    s.track_work(user(&s, "Submitted the essay for the scholarship last night."))
        .unwrap();
    let open = s
        .all("SELECT quote FROM working WHERE state='open'", &[])
        .unwrap();
    assert!(open.is_empty(), "{open:?}");
}

fn read_request(socket: &mut TcpStream) -> String {
    let mut bytes = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        let n = socket.read(&mut buf).unwrap_or(0);
        bytes.extend_from_slice(&buf[..n]);
        if n == 0 {
            break;
        }
        if let Some(at) = bytes.windows(4).position(|w| w == b"\r\n\r\n") {
            let length = String::from_utf8_lossy(&bytes[..at])
                .lines()
                .find_map(|l| {
                    l.to_lowercase()
                        .strip_prefix("content-length:")
                        .and_then(|s| s.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            if bytes.len() >= at + 4 + length {
                break;
            }
        }
    }
    String::from_utf8_lossy(&bytes).into_owned()
}
/// Answers every request locally; nothing leaves the machine.
fn loopback_model() -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for socket in listener.incoming() {
            let mut socket = socket.unwrap();
            let request = read_request(&mut socket);
            let body = if request.contains("\"stream\":true") {
                format!(
                    "data: {}\n\ndata: [DONE]\n\n",
                    json!({"choices":[{"delta":{"content":"Noted."},"finish_reason":"stop"}]})
                )
            } else {
                json!({"choices":[{"message":{"content":"{\"changes\":[]}"},"finish_reason":"stop"}]})
                    .to_string()
            };
            let _ = write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    port
}
#[tokio::test]
#[ignore = "fails on v0.3.0: learning is gated on I/my/remember/prefer and no trailing '?'"]
async fn every_personal_statement_reaches_the_learning_model() {
    std::env::set_var(
        "OSCAR_GROQ_ENDPOINT",
        format!("http://127.0.0.1:{}/", loopback_model()),
    );
    let d = tempdir().unwrap();
    let rt = Runtime::open(d.path(), &d.path().join("oscar.sqlite"), |_| {}).unwrap();
    let mut missed = vec![];
    for text in [
        "Allergic to penicillin, by the way.",
        "The HP OMEN with the RTX 5060 is mine.",
        "Our daughter starts at Vidya Valley in June.",
        "My blood group is B positive, can you keep that in mind?",
    ] {
        let sent = rt.send(text.into(), None).await.unwrap();
        let id = n(&sent["user"], "id");
        let queued = rt
            .db(move |s| s.one("SELECT 1 AS x FROM jobs WHERE source=?", &[&id]))
            .await
            .unwrap();
        if queued.is_null() {
            missed.push(text);
        }
    }
    assert!(missed.is_empty(), "never considered: {missed:#?}");
}
