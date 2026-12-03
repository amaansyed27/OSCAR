//! What OSCAR's memory owes its owner, stated as behaviour rather than implementation.
//! Every test here failed on v0.3.0 except the two guards.
use crate::common;
use common::*;
use oscar_core::action::{Action, SendMessage};
use serde_json::json;

// ---- Guards: true today, must stay true ----

#[test]
fn forgotten_fact_leaves_recall_but_original_survives() {
    let (_d, s) = fresh();
    let id = user(&s, "I live in Pune.");
    let m = s
        .save_memory(&new("home.city", "I live in Pune.", id, "Pune"))
        .unwrap();
    s.forget(m).unwrap();
    assert!(!recall(&s, "Where do I live?").contains("I live in Pune"));
    assert_eq!(s.message(id).unwrap().content, "I live in Pune.");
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
fn correcting_a_drink_keeps_unrelated_sentences() {
    let (_d, s) = fresh();
    let old = learn(&s, "drink.preference", "I prefer tea.", "tea");
    user(&s, "The tea stall near the gate closes at nine.");
    correct(
        &s,
        "drink.preference",
        old,
        "I prefer coffee now.",
        "coffee",
    );
    let c = recall(&s, "When does the stall near the gate close?");
    assert!(c.contains("closes at nine"), "{c}");
}
#[test]
fn forgetting_one_fact_keeps_its_neighbour_in_the_same_sentence() {
    let (_d, s) = fresh();
    let id = user(&s, "My manager is Priya and the audit is due on 14 March.");
    let m = s
        .save_memory(&new("work.manager", "My manager is Priya", id, "Priya"))
        .unwrap();
    s.forget(m).unwrap();
    let c = recall(&s, "When is the audit due?");
    assert!(c.contains("14 March"), "{c}");
    assert!(!c.contains("Priya"), "{c}");
}
/// A reply written with a memory in view, and what the model said about it.
async fn attributed_reply(
    fact: (&str, &str, &str),
    text: &'static str,
    restated: &[&str],
) -> String {
    let restated: Vec<String> = restated.iter().map(|r| r.to_string()).collect();
    let fixture = Fixture::new(move |request| {
        if request["stream"] == true {
            return text.into();
        }
        let data = learning_data(request);
        let turn = &data["turns"][0];
        // The model names sentences by number.
        let numbers: Vec<usize> = turn["oscar"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .filter(|(_, line)| {
                restated
                    .iter()
                    .any(|r| line.as_str().unwrap().ends_with(r.as_str()))
            })
            .map(|(i, _)| i + 1)
            .collect();
        let restates: Vec<_> = if numbers.is_empty() {
            vec![]
        } else {
            vec![json!({"memory": turn["saw"][0], "sentences": numbers})]
        };
        json!({"turns":[{"source":turn["source"],"restates":restates}]}).to_string()
    });
    let rt = fixture.runtime();
    let (key, quote, value) = (fact.0.to_owned(), fact.1.to_owned(), fact.2.to_owned());
    let memory = rt
        .db(move |s| Ok(learn(s, &key, &quote, &value)))
        .await
        .unwrap();
    let sent = rt.send(say("Tell me what matters here")).await.unwrap();
    rt.maintain_now().await.unwrap();
    rt.db(move |s| {
        s.forget(memory)?;
        s.recallable(&s.message(sent.assistant.id)?, false)
    })
    .await
    .unwrap()
}
#[tokio::test]
async fn general_knowledge_in_a_reply_is_not_derived_from_a_memory() {
    let text = "Monsoon rainfall around Pune averages 722 mm a year.";
    let safe = attributed_reply(("home.city", "I live in Pune.", "Pune"), text, &[]).await;
    assert_eq!(safe, text);
}
#[tokio::test]
async fn forgetting_also_removes_an_uncited_paraphrase_in_a_reply() {
    let safe = attributed_reply(
        (
            "health.allergy",
            "I am allergic to penicillin.",
            "penicillin",
        ),
        "Your allergy to that antibiotic matters here. The clinic opens at 8.",
        &["Your allergy to that antibiotic matters here."],
    )
    .await;
    assert!(!safe.contains("antibiotic"), "{safe}");
    assert!(safe.contains("opens at 8"), "{safe}");
}
#[test]
fn before_a_model_has_looked_replies_lose_only_sentences_with_the_fact() {
    let (_d, s) = fresh();
    let m = learn(&s, "home.city", "I live in Pune.", "Pune");
    let seen = reply(&s, "Since you are in Pune, go early. The gate opens at 8.");
    s.note_memories(seen, &[m]).unwrap();
    let unseen = reply(&s, "Pune hosts a film festival each January.");
    s.forget(m).unwrap();
    let text = |id| s.recallable(&s.message(id).unwrap(), false).unwrap();
    assert!(!text(seen).contains("Pune") && text(seen).contains("opens at 8"));
    assert!(text(unseen).contains("film festival"));
}

#[test]
fn a_correction_hides_only_the_value_it_replaces() {
    let (_d, s) = fresh();
    let id = user(
        &s,
        "Booked the Kochi flight for 14 December, IndiGo 6E-532, seat 21A.",
    );
    let old = s
        .save_memory(&new(
            "travel.kochi_flight",
            "Booked the Kochi flight for 14 December, IndiGo 6E-532, seat 21A.",
            id,
            "14 December",
        ))
        .unwrap();
    correct(
        &s,
        "travel.kochi_flight",
        old,
        "The Kochi flight moved to 16 December.",
        "16 December",
    );
    bury(&s);
    let seen = recall(&s, "Which seat do I have on the Kochi flight?");
    assert!(seen.contains("seat 21A"), "{seen}");
    assert!(!seen.contains("14 December"), "{seen}");
    let again = recall(&s, "When is my Kochi flight?");
    assert!(again.contains("16 December"), "{again}");
}

#[tokio::test]
async fn a_question_is_not_kept_as_a_fact_about_the_owner() {
    let messages = ["How many litres of water should I drink a day?"];
    let (_f, rt) = converse(&messages, |data| {
        let owner = &data["turns"][0]["owner"];
        json!({"memories":[{"op":"remember","key":"health.water","quote":owner,"value":owner}]})
    })
    .await;
    let kept = rt
        .act(Action::decode("memories", json!({})).unwrap())
        .await
        .unwrap();
    assert_eq!(kept, json!([]), "{kept}");
}

#[tokio::test]
async fn a_correction_carries_forward_the_details_it_did_not_change() {
    let messages = [
        "Booked the Kochi flight for 14 December, IndiGo 6E-532, seat 21A.",
        "Correction: the Kochi flight moved to 16 December, same flight number.",
    ];
    let (_f, rt) = converse(&messages, |data| {
        let turn = &data["turns"][0];
        match data["existing"][0]["id"].as_i64() {
            None => json!({"memories":[{"op":"remember","key":"travel.kochi_flight","quote":turn["owner"],"value":turn["owner"]}]}),
            Some(id) => json!({"memories":[
                {"op":"remember","key":"travel.kochi_flight","quote":"the Kochi flight moved to 16 December","value":"16 December","replaces":id,
                 "statement":"The owner's Kochi flight is on 16 December, IndiGo 6E-532, seat 21A."},
            ]}),
        }
    })
    .await;
    let seen = rt
        .db(|s| {
            bury(s);
            Ok(recall(s, "Which seat do I have on the Kochi flight?"))
        })
        .await
        .unwrap();
    assert!(seen.contains("seat 21A"), "{seen}");
    assert!(!seen.contains("14 December"), "{seen}");
}
#[tokio::test]
async fn a_correction_cannot_invent_details_the_owner_never_gave() {
    let messages = [
        "Booked the Kochi flight for 14 December.",
        "Correction: the Kochi flight moved to 16 December.",
    ];
    let (_f, rt) = converse(&messages, |data| {
        let turn = &data["turns"][0];
        match data["existing"][0]["id"].as_i64() {
            None => json!({"memories":[{"op":"remember","key":"travel.kochi_flight","quote":turn["owner"]}]}),
            Some(id) => json!({"memories":[
                {"op":"remember","key":"travel.kochi_flight","quote":"the Kochi flight moved to 16 December","value":"16 December","replaces":id,
                 "statement":"The owner's Kochi flight is on 16 December in seat 44F."},
            ]}),
        }
    })
    .await;
    let kept = rt.read(|s| s.memories(&Default::default())).await.unwrap();
    assert_eq!(kept.len(), 1);
    assert!(kept[0].statement.is_empty(), "{:?}", kept[0].statement);
}

// ---- Problem 2: test vocabulary baked into production ----

#[test]
fn a_question_searches_for_its_own_words_only() {
    let (_d, s) = fresh();
    user(&s, "The coffee table arrives on Friday.");
    user(&s, "Arjun won the regatta cup in Goa.");
    bury(&s);
    let c = recall(&s, "Which cup did Arjun win?");
    assert!(c.contains("regatta"), "{c}");
    assert!(!c.contains("Filler exchange 40"), "{c}");
}
#[test]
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
fn correcting_a_hardware_fact_without_a_value_hides_the_old_one() {
    let (_d, s) = fresh();
    let a = user(
        &s,
        "Quick note: my laptop is an HP OMEN with an RTX 5060. The warranty ends in 2027.",
    );
    let old = s
        .save_memory(&new(
            "devices.laptop",
            "my laptop is an HP OMEN with an RTX 5060",
            a,
            "",
        ))
        .unwrap();
    let text = "You use an HP OMEN. The warranty ends in 2027.";
    let id = reply(&s, text);
    s.note_memories(id, &[old]).unwrap();
    correct(
        &s,
        "devices.laptop",
        old,
        "My laptop is a ThinkPad X1 these days.",
        "",
    );
    let c = recall(&s, "Which laptop do I have and when does its warranty end?");
    assert!(c.contains("ThinkPad"), "{c}");
    assert!(!c.contains("OMEN"), "{c}");
    assert!(c.contains("2027"), "{c}");
}
#[test]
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
fn compaction_keeps_decisions_and_identifiers_without_trigger_words() {
    let (_d, s) = fresh();
    let facts = [
        "We went with Postgres over MySQL because of the JSON indexes.",
        "The boiler repair reference is BLR-4471.",
        "Still waiting on the bank letter before the visa appointment.",
    ];
    for f in facts {
        user(&s, f);
        reply(&s, "Understood.");
    }
    bury(&s);
    s.compact().unwrap();
    let kept = format!("{:?}", s.episodes().unwrap());
    for needle in ["Postgres", "BLR-4471", "bank letter"] {
        assert!(kept.contains(needle), "lost {needle:?}; kept {kept:?}");
    }
}
fn say(text: &str) -> SendMessage {
    SendMessage {
        text: text.into(),
        ..Default::default()
    }
}
fn learning_data(request: &serde_json::Value) -> serde_json::Value {
    let content = request["messages"][1]["content"].as_str().unwrap();
    serde_json::from_str(content).unwrap_or_default()
}
/// Sends each message, learning after each, and returns the runtime.
async fn converse(
    messages: &[&str],
    teach: impl Fn(&serde_json::Value) -> serde_json::Value + Send + Sync + 'static,
) -> (Fixture, std::sync::Arc<oscar_core::runtime::Runtime>) {
    let fixture = Fixture::new(move |request| {
        if request["stream"] == true {
            "Noted.".into()
        } else if learning_data(request)["turns"].is_null() {
            // The turn classifier asks too.
            "{}".into()
        } else {
            let data = learning_data(request);
            let mut lesson = teach(&data);
            lesson["source"] = data["turns"][0]["source"].clone();
            json!({"turns": [lesson]}).to_string()
        }
    });
    let rt = fixture.runtime();
    for text in messages {
        rt.send(say(text)).await.unwrap();
        rt.maintain_now().await.unwrap();
    }
    (fixture, rt)
}

#[tokio::test]
async fn the_model_decides_what_is_unfinished_work() {
    let remarks = [
        "That film must have cost a fortune.",
        "Arjun scored the winning goal.",
        "The wood has a matte finish.",
    ];
    let (_f, rt) = converse(&remarks, |_| json!({})).await;
    assert!(rt.read(|s| s.tasks(true, 10)).await.unwrap().is_empty());
}
#[tokio::test]
async fn a_finished_task_closes_when_described_differently() {
    let messages = [
        "I need to finish the scholarship essay.",
        "Submitted the essay for the scholarship last night.",
    ];
    let (_f, rt) = converse(&messages, |data| {
        match data["open_tasks"][0]["id"].as_i64() {
            Some(id) => json!({"tasks":[{"op":"close","id":id}]}),
            None => json!({"tasks":[{"op":"open","text":"Finish the scholarship essay"}]}),
        }
    })
    .await;
    let tasks = rt.read(|s| s.tasks(false, 10)).await.unwrap();
    assert_eq!(tasks.len(), 1);
    assert_eq!(tasks[0].state, oscar_core::domain::WorkState::Closed);
    assert!(tasks[0].resolved_source > Some(tasks[0].source));
}
#[tokio::test]
async fn learning_corrects_and_forgets_by_record() {
    let messages = [
        "My laptop is an HP OMEN with an RTX 5060.",
        "I swapped the laptop for a ThinkPad X1.",
        "Please drop what you know about my laptop. Rohan is selling his RTX 5060.",
    ];
    let (_f, rt) = converse(&messages, |data| {
        let turn = &data["turns"][0];
        let id = &data["existing"][0]["id"];
        let change = match turn["owner"].as_str().unwrap() {
            t if t.contains("OMEN") => json!({"op":"remember","key":"devices.laptop","quote":"My laptop is an HP OMEN with an RTX 5060.","value":"HP OMEN with an RTX 5060"}),
            t if t.contains("ThinkPad") => json!({"op":"remember","key":"devices.laptop","quote":"I swapped the laptop for a ThinkPad X1.","value":"ThinkPad X1","replaces":id}),
            _ => json!({"op":"forget","quote":"Please drop what you know about my laptop.","replaces":id}),
        };
        json!({"memories":[change]})
    })
    .await;
    let seen = rt
        .read(|s| {
            Ok(recall(
                s,
                "Who is selling an RTX 5060, and what laptop do I have?",
            ))
        })
        .await
        .unwrap();
    assert!(
        !seen.contains("OMEN") && !seen.contains("ThinkPad"),
        "{seen}"
    );
    assert!(seen.contains("Rohan is selling his RTX 5060"), "{seen}");
    let original = rt.read(|s| s.message(1)).await.unwrap().content;
    assert!(original.contains("OMEN"));
}
#[tokio::test]
async fn bad_proposals_change_nothing() {
    let (_f, rt) = converse(&["My sister Zara studies in Nagpur."], |_| {
        json!({"memories":[
            {"op":"remember","key":"family.sister","quote":"My sister Zara studies in Mumbai."},
            {"op":"invent","key":"family.sister","quote":"My sister Zara"},
            {"op":"remember","key":"Bad Key!","quote":"My sister Zara"},
            {"op":"forget","quote":"My sister Zara","replaces":42}
        ],"tasks":[{"op":"close","id":7}],"restates":[{"memory":9,"quote":"x"}]})
    })
    .await;
    assert!(rt
        .read(|s| s.memories(&Default::default()))
        .await
        .unwrap()
        .is_empty());
    assert_eq!(rt.read(|s| s.pending_jobs()).await.unwrap(), 0);
}
#[tokio::test]
async fn a_forgotten_fact_is_not_learned_again_from_old_words() {
    let quote = "My locker code is 4471.";
    let (d, s) = fresh();
    let m = learn(&s, "gym.locker", quote, "4471");
    let source = s.active_memory(m).unwrap().source;
    s.enqueue(source).unwrap();
    s.forget(m).unwrap();
    drop(s);
    let fixture = Fixture::new(move |_| {
        json!({"turns":[{"source":source,"memories":[{"op":"remember","key":"gym.locker","quote":quote,"value":"4471"}]}]}).to_string()
    });
    std::fs::copy(
        fixture.dir.path().join(".env.local"),
        d.path().join(".env.local"),
    )
    .unwrap();
    let rt = runtime(&d);
    rt.maintain_now().await.unwrap();
    assert!(rt
        .read(|s| s.memories(&Default::default()))
        .await
        .unwrap()
        .is_empty());
    for request in fixture.requests.lock().unwrap().iter() {
        assert!(
            !request.to_string().contains("4471"),
            "hidden words left the machine"
        );
    }
}

#[tokio::test]
async fn two_facts_with_one_name_are_both_kept() {
    let messages = [
        "Kabir owes me 3,200 for the Goa trip.",
        "Kabir's birthday is 4 August.",
    ];
    let (_f, rt) = converse(&messages, |data| {
        let quote = &data["turns"][0]["owner"];
        json!({"memories":[{"op":"remember","key":"people.kabir","quote":quote}]})
    })
    .await;
    // The model was shown people.kabir and reused it: that is a correction.
    let kept = rt.read(|s| s.memories(&Default::default())).await.unwrap();
    assert_eq!(kept.len(), 1);

    let (_f, rt) = converse(
        &["Kabir owes me 3,200. Kabir's birthday is 4 August."],
        |_| {
            json!({"memories":[
                {"op":"remember","key":"people.kabir","quote":"Kabir owes me 3,200."},
                {"op":"remember","key":"people.kabir","quote":"Kabir's birthday is 4 August."}
            ]})
        },
    )
    .await;
    let kept = rt.read(|s| s.memories(&Default::default())).await.unwrap();
    assert_eq!(kept.len(), 2);
}
#[tokio::test]
async fn turns_the_model_skips_are_read_again() {
    let fixture = Fixture::new(|request| {
        if request["stream"] == true {
            "Noted.".into()
        } else {
            json!({"turns":[]}).to_string()
        }
    });
    let rt = fixture.runtime();
    rt.send(say("My dentist is Dr Rao.")).await.unwrap();
    rt.maintain_now().await.unwrap();
    assert_eq!(rt.read(|s| s.pending_jobs()).await.unwrap(), 1);
    for _ in 0..4 {
        rt.maintain_now().await.unwrap();
    }
    assert_eq!(
        rt.read(|s| s.pending_jobs()).await.unwrap(),
        0,
        "gives up eventually"
    );
}

/// Every derived copy, as text. The archive itself is deliberately not here.
fn derived_tiers(s: &oscar_core::store::Store) -> String {
    let tables: Vec<String> = s
        .rows(
            "SELECT name FROM sqlite_master WHERE type='table' AND name NOT IN ('messages','sqlite_sequence') AND name NOT LIKE 'history_fts%' AND name NOT LIKE '%\\_data' ESCAPE '\\' AND name NOT LIKE '%\\_idx' ESCAPE '\\' AND name NOT LIKE '%\\_docsize' ESCAPE '\\' AND name NOT LIKE '%\\_config' ESCAPE '\\'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    let mut all = String::new();
    for table in tables {
        let rows: Vec<String> = s
            .rows(&format!("SELECT * FROM \"{table}\""), [], |r| {
                Ok((0..r.as_ref().column_count())
                    .map(|i| format!("{:?} ", r.get_ref(i).unwrap()))
                    .collect())
            })
            .unwrap();
        for row in rows {
            // SQLite text prints as bytes; compare on the decoded form.
            all.push_str(&row);
        }
        let texts: Vec<String> = s
            .rows(&format!("SELECT * FROM \"{table}\""), [], |r| {
                Ok((0..r.as_ref().column_count())
                    .filter_map(|i| r.get_ref(i).unwrap().as_str().ok().map(String::from))
                    .collect::<Vec<_>>()
                    .join(" "))
            })
            .unwrap();
        all.push_str(&texts.join("\n"));
    }
    all
}
#[tokio::test]
async fn forgetting_leaves_no_residue_in_any_derived_tier() {
    let messages = [
        "My locker code is QX7781 and I must renew it.",
        "The gym opens at six.",
    ];
    let (_f, rt) = converse(&messages, |data| {
        let turn = &data["turns"][0];
        if !turn["owner"].as_str().unwrap().contains("locker") {
            return json!({});
        }
        json!({
            "memories":[{"op":"remember","key":"gym.locker","quote":"My locker code is QX7781","value":"QX7781","statement":"The owner's locker code is QX7781.","when":"2027-01-01","aliases":"cupboard combination QX7781"}],
            "tasks":[{"op":"open","text":"Renew locker QX7781"}]
        })
    })
    .await;
    rt.db(|s| {
        bury(s);
        s.compact()?;
        let episode = s.episodes()?.remove(0);
        s.summarise(
            episode.id,
            &[oscar_core::store::Extract {
                kind: "fact".into(),
                text: "Locker code is QX7781".into(),
                sources: vec![1],
            }],
        )?;
        assert!(derived_tiers(s).contains("QX7781"));
        let memory = s.memories(&Default::default())?.remove(0);
        assert_eq!(memory.occurred.as_deref(), Some("2027-01-01"));
        s.forget(memory.id)?;
        let left = derived_tiers(s);
        let at = left
            .find("QX7781")
            .map(|i| left[i.saturating_sub(200)..i + 20].to_owned());
        assert!(at.is_none(), "residue: {at:?}");
        assert!(
            s.message(1)?.content.contains("QX7781"),
            "the archive is the owner's"
        );
        Ok(())
    })
    .await
    .unwrap();
}
#[tokio::test]
async fn a_failing_summary_never_touches_a_reply() {
    let fixture = Fixture::new(|request| {
        if request["stream"] == true {
            "Here is your answer.".into()
        } else {
            "this is not json".into()
        }
    });
    let rt = fixture.runtime();
    rt.db(|s| {
        s.set("input_tokens", 8000)?;
        for i in 0..40 {
            user(s, &format!("Note {i} about the garden."));
        }
        s.set("episode_tokens", 99_999)
    })
    .await
    .unwrap();
    for _ in 0..4 {
        rt.maintain_now().await.ok();
    }
    let episodes = rt.read(|s| s.episodes()).await.unwrap();
    assert!(!episodes.is_empty(), "compaction ran");
    assert!(
        episodes.iter().all(|e| !e.summarised),
        "plain extracts stay"
    );
    assert!(episodes[0].items.iter().all(|i| i.text.starts_with("Note")));
    let reply = rt.send(say("What should I plant?")).await.unwrap();
    assert_eq!(reply.assistant.content, "Here is your answer.");
}

// ---- The owner decides what free models may read ----

#[tokio::test]
async fn turning_background_models_off_sends_nothing_then_or_later() {
    let fixture = Fixture::new(|_| "Noted.".into());
    let rt = fixture.runtime();
    let set = |arg| Action::decode("setSettings", arg).unwrap();
    rt.send(say("My blood group is B positive.")).await.unwrap();
    rt.act(set(json!({"background_models":false})))
        .await
        .unwrap();
    rt.send(say("My dentist is Dr Rao.")).await.unwrap();
    rt.maintain_now().await.unwrap();
    rt.act(set(json!({"background_models":true})))
        .await
        .unwrap();
    rt.maintain_now().await.unwrap();
    let requests = fixture.requests.lock().unwrap();
    assert!(requests.iter().all(|r| r["stream"] == true));
}
#[tokio::test]
async fn every_personal_statement_reaches_the_learning_model() {
    let fixture = Fixture::new(|_| "Noted.".into());
    let rt = fixture.runtime();
    let mut missed = vec![];
    for text in [
        "Allergic to penicillin, by the way.",
        "The HP OMEN with the RTX 5060 is mine.",
        "Our daughter starts at Vidya Valley in June.",
        "My blood group is B positive, can you keep that in mind?",
    ] {
        let sent = rt.send(say(text)).await.unwrap();
        let queued = rt
            .db(move |s| s.exists("SELECT 1 FROM jobs WHERE source=?", [sent.user.id]))
            .await
            .unwrap();
        if !queued {
            missed.push(text);
        }
    }
    assert!(missed.is_empty(), "never considered: {missed:#?}");
}

#[tokio::test]
async fn switching_to_a_model_without_the_chosen_reasoning_level_lets_the_model_choose() {
    let fixture = Fixture::new(|_| "Noted.".into());
    let rt = fixture.runtime();
    let set = |arg| Action::decode("setSettings", arg).unwrap();
    rt.act(set(json!({"reasoning":"xhigh"}))).await.unwrap();
    let after = rt
        .act(set(json!({"model":"fixture::fixture"})))
        .await
        .unwrap();
    assert_eq!(after["reasoning"], "auto");
    let reply = rt.send(say("Hello there.")).await.unwrap();
    assert_eq!(reply.assistant.content, "Noted.");
}

#[test]
fn a_date_correction_keeps_the_seat_it_did_not_change() {
    let (_d, s) = fresh();
    let old = learn(
        &s,
        "travel.kochi_flight",
        "Booked the Kochi flight for 14 December, IndiGo 6E-532, seat 21A.",
        "",
    );
    let new = correct(
        &s,
        "travel.kochi_flight",
        old,
        "Correction: the Kochi flight moved to 16 December, same flight number.",
        "",
    );
    bury(&s);
    let seen = recall(&s, "Which seat do I have on the Kochi flight?");
    assert!(seen.contains("21A"), "the unchanged seat was lost: {seen}");
    assert!(
        seen.contains("6E-532"),
        "the unchanged flight number was lost"
    );
    assert!(seen.contains("16 December"));
    assert!(!seen.contains("14 December"), "the old date came back");
    // The memory itself carries the whole updated fact, not only the change.
    let m = s.active_memory(new).unwrap();
    assert!(
        m.statement.contains("21A") && m.statement.contains("16 December"),
        "{}",
        m.statement
    );
}

#[test]
fn an_unclear_correction_still_retires_the_whole_old_fact() {
    let (_d, s) = fresh();
    let old = learn(
        &s,
        "travel.kochi_flight",
        "Booked the Kochi flight for 14 December, IndiGo 6E-532, seat 21A.",
        "",
    );
    correct(
        &s,
        "travel.kochi_flight",
        old,
        "Correction: it is now Air India AI-681 on 16 December, seat 3C.",
        "",
    );
    bury(&s);
    let seen = recall(&s, "Kochi flight seat and date");
    for stale in ["14 December", "6E-532", "21A"] {
        assert!(!seen.contains(stale), "{stale} came back");
    }
}

#[test]
fn a_correction_that_changes_words_as_well_as_a_number_retires_the_whole_fact() {
    let (_d, s) = fresh();
    let old = learn(
        &s,
        "hardware.laptop",
        "My laptop is an HP OMEN with an RTX 5060.",
        "",
    );
    // A reply written with that memory in view, as a turn records it.
    let said = reply(&s, "You use an HP OMEN laptop.");
    s.note_memories(said, &[old]).unwrap();
    correct(
        &s,
        "hardware.laptop",
        old,
        "My laptop is a ThinkPad with an RTX 5070.",
        "",
    );
    bury(&s);
    let seen = recall(&s, "Which laptop do I have?");
    assert!(seen.contains("ThinkPad"), "{seen}");
    assert!(!seen.contains("OMEN"), "the old laptop came back: {seen}");
}

#[test]
fn switching_airline_does_not_carry_the_old_flight_into_the_new_fact() {
    let (_d, s) = fresh();
    let old = learn(
        &s,
        "travel.kochi_flight",
        "Booked the Kochi flight for 14 December, IndiGo 6E-532, seat 21A.",
        "",
    );
    let new = correct(
        &s,
        "travel.kochi_flight",
        old,
        "Correction: I switched to Air India, now 16 December.",
        "",
    );
    bury(&s);
    let seen = recall(&s, "Kochi flight airline and date");
    assert!(seen.contains("Air India"), "{seen}");
    for stale in ["IndiGo", "6E-532", "14 December"] {
        assert!(!seen.contains(stale), "{stale} came back: {seen}");
    }
    let m = s.active_memory(new).unwrap();
    assert!(!m.statement.contains("IndiGo"), "{}", m.statement);
}

#[test]
fn a_date_correction_keeps_the_seat_even_when_the_old_value_held_all_of_it() {
    let (_d, s) = fresh();
    let old = learn(
        &s,
        "travel.kochi_flight",
        "Booked the Kochi flight for 14 December, IndiGo 6E-532, seat 21A.",
        "14 December, IndiGo 6E-532, seat 21A",
    );
    correct(
        &s,
        "travel.kochi_flight",
        old,
        "Correction: the Kochi flight moved to 16 December, same flight number.",
        "16 December",
    );
    bury(&s);
    let seen = recall(&s, "Which seat do I have on the Kochi flight?");
    assert!(seen.contains("21A"), "the unchanged seat was lost: {seen}");
    assert!(seen.contains("16 December"));
    assert!(!seen.contains("14 December"), "the old date came back");
}
