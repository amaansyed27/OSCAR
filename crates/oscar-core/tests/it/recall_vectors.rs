//! Semantic recall: vectors follow memory exactly, never bring back what was corrected or
//! forgotten, and their absence only means recall by words.
use crate::common;
use anyhow::{anyhow, Result};
use common::*;
use oscar_core::{
    action::{Action, SendMessage},
    embed::{normalize, Embedder, HashEmbedder},
    store::Store,
};
use serde_json::json;
use std::sync::Arc;

/// Words that mean the same thing land on the same axis, so the vector path finds
/// meaning that shares no words. A stand-in for a real model, deterministic.
struct Concepts;
const GROUPS: &[&[&str]] = &[
    &["sister", "sibling", "brother"],
    &["boiler", "heating", "radiator"],
    &["penicillin", "medicine", "antibiotic", "drug"],
    &["landlord", "rent", "flat"],
    &["seat", "sitting", "plane", "flight"],
    &["car", "vehicle", "registration", "plate"],
];
impl Embedder for Concepts {
    fn id(&self) -> String {
        "concepts-1".into()
    }
    fn dims(&self) -> usize {
        GROUPS.len() + 1
    }
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        Ok(texts
            .iter()
            .map(|t| {
                let t = t.to_lowercase();
                let mut v = vec![0f32; self.dims()];
                for (i, group) in GROUPS.iter().enumerate() {
                    v[i] = group.iter().filter(|w| t.contains(*w)).count() as f32;
                }
                v[GROUPS.len()] = 0.05;
                normalize(&mut v);
                v
            })
            .collect())
    }
}

struct Broken;
impl Embedder for Broken {
    fn id(&self) -> String {
        "broken".into()
    }
    fn dims(&self) -> usize {
        8
    }
    fn embed(&self, _: &[String]) -> Result<Vec<Vec<f32>>> {
        Err(anyhow!("model missing"))
    }
}

struct Slow;
impl Embedder for Slow {
    fn id(&self) -> String {
        "slow".into()
    }
    fn dims(&self) -> usize {
        8
    }
    fn embed(&self, texts: &[String]) -> Result<Vec<Vec<f32>>> {
        std::thread::sleep(std::time::Duration::from_secs(5));
        Ok(texts.iter().map(|_| vec![0.; 8]).collect())
    }
}

fn vector(s: &Store, text: &str) -> Vec<f32> {
    let _ = s;
    Concepts.embed(&[text.into()]).unwrap().pop().unwrap()
}

/// Many memories that share no words with the question, so word search alone misses.
fn crowd(s: &Store, n: usize) {
    for i in 0..n {
        learn(
            s,
            &format!("crowd.item_{i}"),
            &format!("Shelf {i} holds crate number {}.", 70_000 + i),
            "",
        );
    }
}

async fn indexed(d: &tempfile::TempDir) -> Arc<oscar_core::runtime::Runtime> {
    let rt = runtime(d);
    rt.set_embedder(Some(Arc::new(Concepts))).await.unwrap();
    rt.index_now().await.unwrap();
    rt
}

#[tokio::test]
async fn meaning_finds_a_fact_that_shares_no_words_with_the_question() {
    let d = tempfile::tempdir().unwrap();
    {
        let s = Store::open(&d.path().join("oscar.sqlite")).unwrap();
        learn(
            &s,
            "family.sister",
            "Zara studies architecture in Nagpur, she is my sister.",
            "",
        );
        crowd(&s, 200);
        bury(&s);
    }
    let rt = indexed(&d).await;
    let question = "What does my sibling do?";
    let v = rt.meaning(question).await.unwrap();
    let (words, hybrid) = rt
        .read(move |s| {
            let words = s.relevant_memories(&oscar_core::text::fts(question), false, 12)?;
            let hybrid =
                s.relevant_memories_with(&oscar_core::text::fts(question), Some(&v), false, 12)?;
            Ok((words, hybrid))
        })
        .await
        .unwrap();
    assert!(
        words.iter().all(|m| !m.text.contains("Zara")),
        "words alone should miss"
    );
    assert!(hybrid[0].text.contains("Zara"), "{:?}", hybrid[0].text);
}

#[tokio::test]
async fn only_active_memories_have_vectors_and_rewording_re_embeds() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    rt.set_embedder(Some(Arc::new(Concepts))).await.unwrap();
    let (old, new) = rt
        .db(|s| {
            let old = learn(
                s,
                "home.boiler",
                "The boiler repair reference is BLR-4471.",
                "BLR-4471",
            );
            Ok((old, 0))
        })
        .await
        .unwrap();
    assert_eq!(rt.index_now().await.unwrap(), 1);
    let new = rt
        .db(move |s| {
            let _ = new;
            Ok(correct(
                s,
                "home.boiler",
                old,
                "The boiler repair reference is now BLR-9902.",
                "BLR-9902",
            ))
        })
        .await
        .unwrap();
    // The correction retired the old vector in the same write.
    let counts = rt.read(|s| s.vector_counts()).await.unwrap();
    assert_eq!(counts.0, 0);
    assert_eq!(rt.index_now().await.unwrap(), 1);
    let v = vector(&rt.store.lock().unwrap(), "heating reference");
    let found = rt.read(move |s| s.similar_memories(&v, 10)).await.unwrap();
    assert_eq!(found, vec![new]);
}

#[tokio::test]
async fn corrected_and_forgotten_facts_never_return_through_meaning() {
    let d = tempfile::tempdir().unwrap();
    let (boiler, drug) = {
        let s = Store::open(&d.path().join("oscar.sqlite")).unwrap();
        let boiler = learn(
            &s,
            "home.boiler",
            "The boiler repair reference is BLR-4471.",
            "BLR-4471",
        );
        let drug = learn(
            &s,
            "health.allergy",
            "Doctor confirmed I react badly to penicillin.",
            "penicillin",
        );
        crowd(&s, 50);
        bury(&s);
        (boiler, drug)
    };
    let rt = indexed(&d).await;
    rt.db(move |s| {
        correct(
            s,
            "home.boiler",
            boiler,
            "The heating repair reference is now BLR-9902.",
            "BLR-9902",
        );
        s.forget(drug)
    })
    .await
    .unwrap();
    rt.index_now().await.unwrap();
    for question in [
        "What number do I quote to the heating people?",
        "Any medicine to avoid giving me?",
        "Which antibiotic drug am I allergic to?",
    ] {
        let v = rt.meaning(question).await.unwrap();
        let seen = rt
            .read(move |s| {
                Ok(serde_json::to_string(&s.context_with(
                    question,
                    6000,
                    Some(&v),
                )?)?)
            })
            .await
            .unwrap();
        assert!(
            !seen.contains("BLR-4471"),
            "{question}: corrected value came back"
        );
        assert!(
            !seen.to_lowercase().contains("penicillin"),
            "{question}: forgotten fact came back"
        );
    }
    let v = rt
        .meaning("What number do I quote to the heating people?")
        .await
        .unwrap();
    let seen = rt
        .read(move |s| {
            Ok(serde_json::to_string(&s.context_with(
                "What number do I quote to the heating people?",
                6000,
                Some(&v),
            )?)?)
        })
        .await
        .unwrap();
    assert!(seen.contains("BLR-9902"));
}

#[tokio::test]
async fn a_vector_made_while_its_memory_was_forgotten_is_not_stored() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    rt.set_embedder(Some(Arc::new(Concepts))).await.unwrap();
    let (id, text) = rt
        .db(|s| {
            let id = learn(
                s,
                "car.plate",
                "Car is a Tata Nexon, plate MH12 QX 8801.",
                "MH12 QX 8801",
            );
            Ok((id, s.unembedded(10)?.memories[0].1.clone()))
        })
        .await
        .unwrap();
    // Embedding happens outside the lock; the owner forgets the fact meanwhile.
    let v = Concepts
        .embed(std::slice::from_ref(&text))
        .unwrap()
        .pop()
        .unwrap();
    rt.db(move |s| s.forget(id)).await.unwrap();
    let stored = rt
        .db(move |s| s.put_vectors("concepts-1", &[(id, text, v)], &[]))
        .await
        .unwrap();
    assert_eq!(stored, 0);
    assert_eq!(rt.read(|s| s.vector_counts()).await.unwrap().0, 0);
}

#[tokio::test]
async fn compacted_points_get_vectors_and_lose_them_when_rebuilt() {
    let d = tempfile::tempdir().unwrap();
    {
        let s = Store::open(&d.path().join("oscar.sqlite")).unwrap();
        for i in 0..40 {
            user(
                &s,
                &format!("Point {i}: the landlord wants the flat inspected."),
            );
            reply(&s, "Noted.");
        }
        s.set("last_active", 1).unwrap();
        while s.compact().unwrap() {}
    }
    let rt = indexed(&d).await;
    let (memories, points) = rt.read(|s| s.vector_counts()).await.unwrap();
    assert_eq!(memories, 0);
    assert!(points > 0, "compacted points should be embedded");
    rt.db(|s| {
        s.db.execute_batch("DELETE FROM episode_items")?;
        Ok(())
    })
    .await
    .unwrap();
    assert_eq!(rt.read(|s| s.vector_counts()).await.unwrap().1, 0);
}

#[tokio::test]
async fn changing_the_model_rebuilds_and_removing_it_leaves_words() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    rt.db(|s| {
        Ok(learn(
            s,
            "family.sister",
            "My sister Zara studies architecture.",
            "",
        ))
    })
    .await
    .unwrap();
    rt.set_embedder(Some(Arc::new(Concepts))).await.unwrap();
    assert_eq!(rt.index_now().await.unwrap(), 1);
    rt.set_embedder(Some(Arc::new(HashEmbedder::default())))
        .await
        .unwrap();
    assert_eq!(rt.read(|s| s.vector_counts()).await.unwrap().0, 0);
    assert_eq!(rt.index_now().await.unwrap(), 1);
    rt.set_embedder(None).await.unwrap();
    assert!(rt.read(|s| Ok(s.vector_model())).await.unwrap().is_none());
    let seen = rt
        .read(|s| Ok(recall(s, "sister architecture")))
        .await
        .unwrap();
    assert!(seen.contains("Zara"));
}

#[tokio::test]
async fn a_broken_or_slow_embedder_never_fails_a_reply() {
    for (embedder, broken) in [
        (Arc::new(Broken) as Arc<dyn Embedder>, true),
        (Arc::new(Slow), false),
    ] {
        let fixture = Fixture::new(|request| {
            if request["stream"] == true {
                "Your sister studies architecture.".into()
            } else {
                "{}".into()
            }
        });
        let rt = fixture.runtime();
        let register =
            json!({"provider":"fixture","model":"fixture","tools":false,"context":131072});
        rt.act(Action::decode("registerModel", register).unwrap())
            .await
            .unwrap();
        rt.db(|s| {
            Ok(learn(
                s,
                "family.sister",
                "My sister Zara studies architecture.",
                "",
            ))
        })
        .await
        .unwrap();
        rt.set_embedder(Some(embedder)).await.unwrap();
        if broken {
            assert!(rt.index_now().await.is_err());
        }
        let started = std::time::Instant::now();
        let sent = rt
            .send(SendMessage {
                text: "What does my sister study?".into(),
                ..Default::default()
            })
            .await
            .unwrap();
        assert_eq!(sent.assistant.content, "Your sister studies architecture.");
        assert!(
            started.elapsed().as_secs() < 5,
            "the reply waited for the embedder"
        );
        // Word search still brought the fact.
        let asked = fixture
            .requests
            .lock()
            .unwrap()
            .iter()
            .any(|r| r.to_string().contains("Zara"));
        assert!(asked);
    }
}

#[tokio::test]
async fn settings_say_which_model_recall_uses_even_after_a_change() {
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    rt.load_local_model(d.path().join("models").join("absent"))
        .await;
    let recall = rt.settings().await.unwrap().recall;
    assert_eq!(recall.model, "");
    assert_eq!(recall.problem, "Not downloaded.");
    rt.db(|s| {
        Ok(learn(
            s,
            "family.sister",
            "My sister Zara studies architecture.",
            "",
        ))
    })
    .await
    .unwrap();
    indexed_into(&rt).await;
    // Saving any setting answers with the whole picture, recall included.
    let saved = rt
        .act(Action::decode("setSettings", json!({"theme": "dark"})).unwrap())
        .await
        .unwrap();
    let saved = serde_json::to_value(saved).unwrap();
    let recall = &saved["recall"];
    assert_eq!(recall["model"], "concepts-1", "{saved}");
    assert_eq!(recall["memories_indexed"], 1);
}

async fn indexed_into(rt: &oscar_core::runtime::Runtime) {
    rt.set_embedder(Some(Arc::new(Concepts))).await.unwrap();
    rt.index_now().await.unwrap();
}
