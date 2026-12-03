//! v0.4 on the 300-turn persona (tests/data/persona.json), learning live on approved free
//! models, scored before and after compaction, then with each research idea removed.
//! Prints JSON. Run from the repository: cargo run -p oscar-core --example persona_new
use oscar_core::{action::Action, domain::*, runtime::Runtime, store::Store};
use serde_json::{json, Value};
use std::{path::Path, time::Duration};

fn score(s: &Store, questions: &[Value], budget: usize) -> anyhow::Result<Vec<Value>> {
    let mut out = vec![];
    for q in questions {
        let seen = serde_json::to_string(&s.context(q["question"].as_str().unwrap(), budget)?)?;
        let words = |k: &str| {
            q[k].as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_str().unwrap().to_owned())
                .collect::<Vec<_>>()
        };
        let has = words("must").iter().all(|m| seen.contains(m.as_str()));
        let leaks = words("never").iter().any(|m| seen.contains(m.as_str()));
        out.push(json!({"kind": q["kind"], "question": q["question"], "pass": has && !leaks}));
    }
    Ok(out)
}

/// A copy of the database with one derived tier taken away.
fn without(file: &Path, dir: &Path, name: &str, sql: &str) -> anyhow::Result<Store> {
    let copy = dir.join(format!("{name}.sqlite"));
    rusqlite::Connection::open(file)?.backup(
        "main",
        &copy,
        None::<fn(rusqlite::backup::Progress)>,
    )?;
    let s = Store::open(&copy)?;
    s.db.execute_batch(sql)?;
    Ok(s)
}

async fn settle(rt: &Runtime, label: &str) -> anyhow::Result<()> {
    for round in 0..120 {
        let (pending, unsummarised) = rt
            .read(|s| Ok((s.pending_jobs()?, s.unsummarised()?.is_some())))
            .await?;
        if pending == 0 && !unsummarised {
            return Ok(());
        }
        if let Err(e) = rt.maintain_now().await {
            eprintln!("{label}: background attempt failed: {e}");
        }
        eprintln!("{label} {round}: {pending} turns waiting, summary waiting {unsummarised}");
        tokio::time::sleep(Duration::from_secs(31)).await;
    }
    Ok(())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let persona: Value = serde_json::from_str(&std::fs::read_to_string(
        repo.join("tests/data/persona.json"),
    )?)?;
    let questions = persona["questions"].as_array().unwrap().clone();
    let dir = tempfile::tempdir()?;
    // Kept between runs, so an interrupted run carries on where it stopped.
    let kept = repo.join(".oscar/persona-new-db");
    std::fs::create_dir_all(&kept)?;
    let file = kept.join("oscar.sqlite");
    let resuming = file.exists();
    let turns = persona["turns"].as_array().unwrap().clone();
    if !resuming {
        let s = Store::open(&file)?;
        s.transaction(|| {
            // Learning first; compaction is held back so "before" means before.
            s.set("compacted_through", 1_000_000)?;
            s.set("background_daily_tokens", 2_000_000)?;
            for turn in &turns {
                let user = s.add(
                    Role::User,
                    turn["owner"].as_str().unwrap(),
                    MessageStatus::Complete,
                )?;
                let oscar = s.add(
                    Role::Assistant,
                    turn["oscar"].as_str().unwrap(),
                    MessageStatus::Complete,
                )?;
                s.db.execute(
                    "INSERT INTO turns(user,assistant) VALUES(?,?)",
                    [user, oscar],
                )?;
                s.enqueue(user)?;
            }
            Ok(())
        })?;
    }
    if std::env::var_os("SCORE_ONLY").is_some() {
        // Score what was already learned and compacted, without asking any model.
        let mut out = json!({});
        for budget in [8000usize, 3000] {
            let s = without(&file, dir.path(), &format!("now-{budget}"), "")?;
            out[format!("now_{budget}")] = json!(score(&s, &questions, budget)?);
            let s = without(
                &file,
                dir.path(),
                &format!("plain-{budget}"),
                "UPDATE memories SET statement='';",
            )?;
            out[format!("without_statements_{budget}")] = json!(score(&s, &questions, budget)?);
        }
        println!("{out}");
        return Ok(());
    }
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let rt = Runtime::open(repo, &file, |_| {})?;
    rt.act(Action::decode(
        "credentialAction",
        json!({"id":"environment","free_account":true}),
    )?)
    .await?;
    let models: Vec<String> = rt
        .platform
        .background_targets()?
        .iter()
        .map(|t| t.spec.id.clone())
        .collect();
    eprintln!("background models: {models:?}");
    settle(&rt, "learning").await?;
    let q = questions.clone();
    let before = rt.read(move |s| score(s, &q, 8000)).await?;
    let q = questions.clone();
    let before_tight = rt.read(move |s| score(s, &q, 3000)).await?;

    // Compaction through its real trigger: the owner's context size, made small.
    rt.db(|s| {
        s.set("compacted_through", 0)?;
        s.set("input_tokens", 8000)?;
        s.set("episode_tokens", 1_000_000)
    })
    .await?;
    let mut rounds = 0;
    while rt
        .db(|s| s.compact_if_due(chrono::Utc::now().timestamp_millis()))
        .await?
    {
        rounds += 1;
        rt.db(|s| s.set("episode_tokens", 1_000_000)).await?;
    }
    settle(&rt, "summarising").await?;
    let (episodes, summarised, memories, tasks, failed) = rt
        .read(|s| {
            let e = s.episodes()?;
            Ok((
                e.len(),
                e.iter().filter(|e| e.summarised).count(),
                s.memories(&Default::default())?.len(),
                s.tasks(false, 100)?.len(),
                s.number("SELECT count(*) FROM jobs WHERE state='failed'", [])?,
            ))
        })
        .await?;
    let q = questions.clone();
    let after = rt.read(move |s| score(s, &q, 8000)).await?;
    let q = questions.clone();
    let after_tight = rt.read(move |s| score(s, &q, 3000)).await?;
    let usage = rt.read(|s| Ok(s.get("background_usage", ""))).await?;
    drop(rt);

    let mut ablations = json!({});
    for (name, sql) in [
        ("without_statements", "UPDATE memories SET statement='';"),
        (
            "without_model_summaries",
            "DELETE FROM episode_items; UPDATE episodes SET summarised=0;",
        ),
    ] {
        let s = without(&file, dir.path(), name, sql)?;
        if name == "without_model_summaries" {
            // Back to plain extracts of what the owner said.
            let spans: Vec<(i64, i64)> = s.rows("SELECT first,last FROM episodes", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
            for (first, _) in spans {
                s.db.execute("UPDATE episodes SET summarised=0 WHERE first=?", [first])?;
            }
            s.db.execute_batch("DELETE FROM episodes;")?;
            s.set("compacted_through", 0)?;
            s.set("episode_tokens", 1_000_000)?;
            while s.compact_if_due(chrono::Utc::now().timestamp_millis())? {
                s.set("episode_tokens", 1_000_000)?;
            }
        }
        ablations[name] = json!(score(&s, &questions, 8000)?);
    }
    println!(
        "{}",
        json!({"code": "v0.4", "models": models, "memories": memories, "tasks": tasks,
               "job_failures": failed, "compaction_rounds": rounds, "episodes": episodes, "summarised": summarised,
               "usage": usage, "before": before, "before_tight": before_tight, "after": after,
               "after_tight": after_tight, "ablations": ablations})
    );
    Ok(())
}
