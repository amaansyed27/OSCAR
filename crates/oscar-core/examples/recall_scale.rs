//! Recall at scale. Takes the 300-turn persona database that `persona_new` learned live,
//! buries it under N varied fictional memories that share its vocabulary (other flights,
//! other order numbers, other appointments), and scores each question with word search
//! alone and with hybrid search. No model is called; the embedder is chosen by
//! OSCAR_EMBEDDER (`hash` is the deterministic stand-in). Prints JSON.
//!
//! cargo run --release -p oscar-core --example recall_scale -- 0 1000
use oscar_core::{
    domain::*,
    embed::{Embedder, HashEmbedder},
    store::{NewMemory, Store},
};
use serde_json::{json, Value};
use std::{path::Path, time::Instant};

const FIRST: &[&str] = &[
    "Aarav", "Meera", "Kabir", "Ishita", "Rohan", "Ananya", "Vikram", "Sana", "Dev", "Priya",
    "Arjun", "Leela", "Nikhil", "Tara", "Omar", "Neha", "Farhan", "Riya", "Kunal", "Divya",
];
const CITIES: &[&str] = &[
    "Delhi",
    "Goa",
    "Jaipur",
    "Chennai",
    "Hyderabad",
    "Kolkata",
    "Indore",
    "Mysuru",
    "Shimla",
    "Udaipur",
    "Lucknow",
    "Surat",
];
const MONTHS: &[&str] = &[
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];
const DAYS: &[&str] = &[
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const THINGS: &[&str] = &[
    "monitor",
    "headphones",
    "router",
    "printer",
    "keyboard",
    "tablet",
    "camera",
    "speaker",
    "phone",
    "smartwatch",
    "desk lamp",
    "external drive",
];
const MEDS: &[&str] = &[
    "Pantocid",
    "Dolo",
    "Metformin",
    "Atorva",
    "Montair",
    "Allegra",
    "Shelcal",
    "Neurobion",
];
const TOPICS: &[&str] = &[
    "the chess club",
    "the robotics society",
    "the film festival",
    "the alumni meet",
    "the cricket league",
    "the poetry evening",
    "the coding bootcamp",
    "the photo walk",
];

/// A tiny deterministic generator, so every run buries the persona under the same crowd.
struct Lcg(u64);
impl Lcg {
    fn next(&mut self) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize
    }
    fn pick<'a>(&mut self, items: &[&'a str]) -> &'a str {
        items[self.next() % items.len()]
    }
}

/// One fictional memory: (key, the owner's words, aliases).
fn distractor(i: usize, r: &mut Lcg) -> (String, String, String) {
    let who = r.pick(FIRST);
    let city = r.pick(CITIES);
    let month = r.pick(MONTHS);
    let day = 1 + r.next() % 28;
    let n = 10_000 + r.next() % 89_999;
    let thing = r.pick(THINGS);
    let (key, text, aliases) = match i % 12 {
        0 => (
            "travel",
            format!(
                "{who}'s flight to {city} is on {day} {month}, seat {}{}.",
                1 + r.next() % 40,
                ["A", "C", "D", "F"][r.next() % 4]
            ),
            "trip plane booking",
        ),
        1 => (
            "orders",
            format!("The {thing} order for {who} is ORD-{n}."),
            "purchase order reference",
        ),
        2 => (
            "health",
            format!(
                "{who} takes {} every morning, refill on the {day}th.",
                r.pick(MEDS)
            ),
            "medicine tablets pharmacy",
        ),
        3 => (
            "appointments",
            format!("{who}'s dentist appointment moved to {}.", r.pick(DAYS)),
            "appointment schedule clinic",
        ),
        4 => (
            "work",
            format!(
                "For {}, we chose {city} as the venue because it was cheaper.",
                r.pick(TOPICS)
            ),
            "decision reason choice",
        ),
        5 => (
            "tasks",
            format!(
                "I still need to send {who} the photos from {}.",
                r.pick(TOPICS)
            ),
            "pending todo reminder",
        ),
        6 => (
            "warranty",
            format!(
                "The {thing} warranty code is WR-{n}-{}.",
                r.next() % 90 + 10
            ),
            "guarantee coverage registration",
        ),
        7 => (
            "family",
            format!(
                "My cousin {who} lives in {city} and works as a {}.",
                ["teacher", "nurse", "pilot", "chef", "lawyer"][r.next() % 5]
            ),
            "relative family",
        ),
        8 => (
            "hardware",
            format!(
                "{who}'s {thing} has {} GB of storage.",
                [64, 128, 256, 512][r.next() % 4]
            ),
            "device specs memory capacity",
        ),
        9 => (
            "money",
            format!(
                "Paid {who} {} rupees for {} on the {day}th.",
                200 + r.next() % 9800,
                r.pick(TOPICS)
            ),
            "payment expense",
        ),
        10 => (
            "study",
            format!(
                "The {} assignment for Prof. {who} is due {day} {month}.",
                ["ML", "DBMS", "networks", "compilers"][r.next() % 4]
            ),
            "deadline course",
        ),
        _ => (
            "home",
            format!(
                "The {} service number in {city} is SRV-{n}.",
                ["internet", "water", "gas", "electricity"][r.next() % 4]
            ),
            "utility account",
        ),
    };
    (format!("crowd.{key}_{i}"), text, aliases.into())
}

/// Distractors never contain a word a question is scored on, so a pass or a leak is
/// always about the owner's own fact, never another person's in the crowd.
fn bury(s: &Store, count: usize, scored: &[String]) -> anyhow::Result<()> {
    let mut r = Lcg(7);
    s.transaction(|| {
        for i in 0..count {
            // Distractors avoid the words a question is scored on, so a pass or leak is
            // always about the owner's own fact. This makes the crowd easier than real use.
            let mut tries = 0;
            let (key, text, aliases) = loop {
                let d = distractor(i, &mut r);
                tries += 1;
                if !scored.iter().any(|w| d.1.contains(w.as_str())) {
                    break d;
                }
                anyhow::ensure!(
                    tries < 200,
                    "every distractor template contains a scored word"
                );
            };
            let source = s.add(Role::User, &text, MessageStatus::Complete)?;
            s.save_memory(&NewMemory {
                key,
                quote: text.clone(),
                source,
                aliases: Some(aliases),
                statement: Some(format!("The owner noted: {text}")),
                ..Default::default()
            })?;
        }
        // Distractors are older than the persona's recent turns would be: read as memory, not as recent chat.
        s.set("context_start", s.next_message_id()?)
    })
}

fn embedder() -> Option<Box<dyn Embedder>> {
    match std::env::var("OSCAR_EMBEDDER").as_deref() {
        Ok("hash") | Err(_) => Some(Box::new(HashEmbedder::default())),
        Ok("none") => None,
        Ok("model2vec") => {
            let dir = std::env::var("OSCAR_MODEL_DIR").unwrap_or_else(|_| {
                format!(
                    r"{}\oscar\models\potion-base-8M",
                    std::env::var("APPDATA").unwrap()
                )
            });
            let begin = Instant::now();
            let m = oscar_core::embed::Model2Vec::load(Path::new(&dir)).unwrap();
            eprintln!("model load {:.0} ms", begin.elapsed().as_secs_f64() * 1000.);
            Some(Box::new(m))
        }
        Ok(other) => panic!("unknown embedder {other}"),
    }
}

fn index(s: &Store, e: &dyn Embedder) -> anyhow::Result<f64> {
    let begin = Instant::now();
    s.use_vectors(&e.id(), e.dims())?;
    loop {
        let pending = s.unembedded(256)?;
        if pending.is_empty() {
            break;
        }
        let embed = |items: Vec<(i64, String)>| -> anyhow::Result<Vec<(i64, String, Vec<f32>)>> {
            let texts: Vec<String> = items.iter().map(|i| i.1.clone()).collect();
            let v = if texts.is_empty() {
                vec![]
            } else {
                e.embed(&texts)?
            };
            Ok(items
                .into_iter()
                .zip(v)
                .map(|((id, t), v)| (id, t, v))
                .collect())
        };
        let (m, p) = (embed(pending.memories)?, embed(pending.points)?);
        s.put_vectors(&e.id(), &m, &p)?;
    }
    Ok(begin.elapsed().as_secs_f64())
}

fn score(
    s: &Store,
    questions: &[Value],
    budget: usize,
    e: Option<&dyn Embedder>,
) -> anyhow::Result<Value> {
    let mut rows = vec![];
    let mut total_ms = 0.;
    let mut embed_ms = 0.;
    for (i, q) in questions.iter().enumerate() {
        let text = q["question"].as_str().unwrap();
        let begin = Instant::now();
        let v = match e {
            Some(e) => Some(e.embed(&[text.into()])?.pop().unwrap()),
            None => None,
        };
        embed_ms += begin.elapsed().as_secs_f64() * 1000.;
        let c = s.context_with(text, budget, v.as_deref())?;
        total_ms += begin.elapsed().as_secs_f64() * 1000.;
        let seen = serde_json::to_string(&c)?;
        let memory = serde_json::to_string(&c.memory)?;
        let words = |k: &str| {
            q[k].as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let has = words("must").iter().all(|m| seen.contains(m.as_str()));
        let leaks = words("never").iter().any(|m| seen.contains(m.as_str()));
        let in_memory = words("must").iter().all(|m| memory.contains(m.as_str()))
            && !words("never").iter().any(|m| memory.contains(m.as_str()));
        rows.push(json!({"kind": q["kind"], "rephrased": i % 2 == 1, "question": text, "pass": has && !leaks, "leak": leaks, "memory_pass": in_memory}));
    }
    Ok(
        json!({"rows": rows, "ms_per_question": total_ms / questions.len() as f64, "embed_ms_per_question": embed_ms / questions.len() as f64}),
    )
}

fn main() -> anyhow::Result<()> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let learned = repo.join(".oscar/persona-new-db/oscar.sqlite");
    anyhow::ensure!(learned.exists(), "run persona_new first");
    let questions: Vec<Value> = serde_json::from_str::<Value>(&std::fs::read_to_string(
        repo.join("tests/data/persona.json"),
    )?)?["questions"]
        .as_array()
        .unwrap()
        .clone();
    let sizes: Vec<usize> = std::env::args()
        .skip(1)
        .map(|a| a.parse().unwrap())
        .collect();
    let sizes = if sizes.is_empty() {
        vec![0, 1000]
    } else {
        sizes
    };
    let dir = tempfile::tempdir()?;
    let e = embedder();
    let mut out = json!({"embedder": e.as_ref().map(|e| e.id()), "vector_weight": oscar_core::embed::VECTOR_WEIGHT});
    for n in sizes {
        let copy = dir.path().join(format!("scale-{n}.sqlite"));
        rusqlite::Connection::open(&learned)?.backup(
            "main",
            &copy,
            None::<fn(rusqlite::backup::Progress)>,
        )?;
        let s = Store::open(&copy)?;
        let scored: Vec<String> = questions
            .iter()
            .flat_map(|q| ["must", "never"].map(|k| q[k].clone()))
            .flat_map(|v| v.as_array().cloned().unwrap_or_default())
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        bury(&s, n, &scored)?;
        let words_8k = score(&s, &questions, 8000, None)?;
        let words_3k = score(&s, &questions, 3000, None)?;
        s.db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")?;
        let fts_bytes = std::fs::metadata(&copy)?.len();
        let mut run = json!({"distractors": n, "memories": s.number("SELECT count(*) FROM memories WHERE state='active'", [])?,
            "words_8k": words_8k, "words_3k": words_3k, "db_bytes_without_vectors": fts_bytes});
        if let Some(e) = &e {
            let seconds = index(&s, e.as_ref())?;
            s.db.execute_batch("PRAGMA wal_checkpoint(TRUNCATE); VACUUM;")?;
            let with = std::fs::metadata(&copy)?.len();
            run["index_seconds"] = json!(seconds);
            run["vectors"] = json!(s.vector_counts()?);
            run["db_bytes_with_vectors"] = json!(with);
            run["hybrid_8k"] = score(&s, &questions, 8000, Some(e.as_ref()))?;
            run["hybrid_3k"] = score(&s, &questions, 3000, Some(e.as_ref()))?;
        }
        out[format!("n{n}")] = run;
    }
    println!("{out}");
    Ok(())
}
