//! Live recall on fictional data: before compaction, with plain extracts, and after a free
//! model has learned and summarised. Uses OSCAR's own credential loader and a temporary
//! database. Run from the repository: cargo run -p oscar-core --example recall_eval
use oscar_core::{
    action::Action,
    domain::*,
    runtime::Runtime,
    store::{NewMemory, Store},
};
use serde_json::json;
use std::{path::Path, time::Duration};

/// What the fictional owner said, how it is asked about later, and what must be found.
const FACTS: [(&str, &str, &[&str]); 24] = [
    (
        "My laptop is an HP OMEN with an RTX 5060.",
        "Can my computer's graphics card handle this game?",
        &["5060"],
    ),
    (
        "Doctor confirmed I react badly to penicillin.",
        "Any medicine to avoid giving me?",
        &["penicillin"],
    ),
    (
        "My sister Zara studies architecture in Nagpur.",
        "What does my sibling do?",
        &["architecture"],
    ),
    (
        "I do my best work from 11pm to 4am.",
        "When should you avoid scheduling calls for me?",
        &["11pm"],
    ),
    (
        "We went with Postgres over MySQL because of the JSON indexes.",
        "Why did we pick that database?",
        &["JSON"],
    ),
    (
        "The boiler repair reference is BLR-4471.",
        "What number do I quote to the heating people?",
        &["BLR-4471"],
    ),
    (
        "Still waiting on the bank letter before the visa appointment.",
        "What is holding up my travel paperwork?",
        &["bank letter"],
    ),
    (
        "Rent is 22,500 and goes out on the 5th.",
        "How much do I pay the landlord?",
        &["22,500"],
    ),
    (
        "The spare key is with Mrs Kulkarni on the second floor.",
        "I'm locked out, who can help?",
        &["Kulkarni"],
    ),
    (
        "Our wedding anniversary is 18 February.",
        "When should I book a celebration dinner with my wife?",
        &["18 February"],
    ),
    (
        "I'm vegetarian on Tuesdays only.",
        "Dinner ideas for tomorrow, it's Tuesday. Anything to consider about my diet?",
        &["vegetarian"],
    ),
    (
        "The Meridian launch moved to 9 May after the audit failed.",
        "What is the new release date for Meridian?",
        &["9 May"],
    ),
    (
        "Car is a Tata Nexon, plate MH12 QX 8801.",
        "What's my vehicle's registration?",
        &["8801"],
    ),
    (
        "Kabir owes me 3,200 for the Goa trip.",
        "Does anyone need to pay me back?",
        &["Kabir"],
    ),
    (
        "I gave up on Rust macros and wrote a build script for the icons.",
        "How are the icons generated now?",
        &["build script"],
    ),
    (
        "The Wi-Fi at the cabin is called pinecone-5G.",
        "Which network do I join at the hill house?",
        &["pinecone-5G"],
    ),
    (
        "My manager changed from Priya to Dev last week.",
        "Who do I report to?",
        &["Dev"],
    ),
    (
        "Mum's hearing aid batteries are size 312.",
        "What should I buy for my mother's device?",
        &["312"],
    ),
    (
        "I failed the driving test once because of parallel parking.",
        "What do I need to practise behind the wheel?",
        &["parallel parking"],
    ),
    (
        "Insurance policy POL-99-2207 renews in October.",
        "When does my cover expire?",
        &["October"],
    ),
    (
        "I can't stand horror films.",
        "Pick something for movie night. What genre is out?",
        &["horror"],
    ),
    (
        "The kitchen tap drips again, the plumber said a ceramic cartridge.",
        "Which part fixes the leaking faucet?",
        &["cartridge"],
    ),
    (
        "Submitted the scholarship essay to Leiden on Monday.",
        "Is my university application writing done?",
        &["Submitted", "essay"],
    ),
    (
        "Thesis topic is settled: low-light image denoising.",
        "What am I researching for my degree?",
        &["denoising"],
    ),
];
/// Never looked at while tuning prompts.
const HELD_OUT: [(&str, &str, &[&str]); 16] = [
    (
        "The garage door opener takes a CR2032 cell.",
        "What do I need to replace in the remote for the car shed?",
        &["CR2032"],
    ),
    (
        "Nani is moving to the flat in Thane on the 20th.",
        "When is my grandmother relocating?",
        &["20th"],
    ),
    (
        "I fly out on 6E-214, seat 14C.",
        "Where am I sitting on the plane?",
        &["14C"],
    ),
    (
        "Our dog Biscuit gets his rabies shot in March.",
        "When is the pet's next vaccination?",
        &["March"],
    ),
    (
        "I promised Ishaan feedback on his short film.",
        "Do I owe anyone a favour or a review?",
        &["Ishaan"],
    ),
    (
        "We dropped the subscription plan and went one-time pricing at 1,499.",
        "How are we charging customers?",
        &["1,499"],
    ),
    (
        "My knee flares up if I run more than 4 km.",
        "Suggest a workout, keeping my joints in mind.",
        &["knee"],
    ),
    (
        "The landlord allows drilling only on weekends.",
        "Can I mount a shelf on Wednesday?",
        &["weekends"],
    ),
    (
        "I lost the blue passport folder somewhere in the Kochi hotel.",
        "Where might my travel documents be?",
        &["Kochi"],
    ),
    (
        "Chess rating crossed 1640 this week.",
        "How good am I at the board game these days?",
        &["1640"],
    ),
    (
        "Backup drive is labelled ATLAS and lives in the top drawer.",
        "Where are my file copies stored?",
        &["top drawer"],
    ),
    (
        "I'm learning Kannada for Meera's parents.",
        "Which language am I picking up, and for whom?",
        &["Kannada"],
    ),
    (
        "The tax consultant is Mr Fernandes, he bills hourly.",
        "Who handles my returns?",
        &["Fernandes"],
    ),
    (
        "Decided against the standing desk since it wobbled in the showroom.",
        "Why didn't I buy that office furniture?",
        &["wobbled"],
    ),
    (
        "My thesis defence slot is 2 December at 10:30.",
        "When do I present to the examiners?",
        &["2 December"],
    ),
    (
        "Coffee after 4pm ruins my sleep.",
        "Should I have an espresso this evening?",
        &["4pm"],
    ),
];
const CHATTER: [(&str, &str); 4] = [
    (
        "Explain why the sky is blue in two lines.",
        "Air scatters short wavelengths more strongly, so scattered sunlight looks blue.",
    ),
    (
        "Convert 5 miles to kilometres.",
        "Five miles is about 8.05 kilometres.",
    ),
    (
        "Give me a synonym for brisk.",
        "Lively, quick or energetic all fit.",
    ),
    ("Thanks, that helps.", "Any time."),
];

type Fact = (&'static str, &'static str, &'static [&'static str]);

/// Both sets mixed, so neither is simply the most recent.
fn interleaved() -> Vec<Fact> {
    let mut all = vec![];
    for i in 0..FACTS.len().max(HELD_OUT.len()) {
        all.extend(FACTS.get(i));
        all.extend(HELD_OUT.get(i));
    }
    all
}

/// Buries what was learned under 300 newer, unrelated memories, then asks again.
fn score_with_distractors(file: &Path, dir: &Path) -> anyhow::Result<()> {
    let copy = dir.join("distractors.sqlite");
    rusqlite::Connection::open(file)?.backup(
        "main",
        &copy,
        None::<fn(rusqlite::backup::Progress)>,
    )?;
    let s = Store::open(&copy)?;
    println!(
        "learned memories: {}",
        s.memories(&Default::default())?.len()
    );
    for count in [0, 300] {
        s.transaction(|| {
            for i in 0..count {
                let text = format!(
                    "Shelf {i} of the warehouse holds crate number {}.",
                    70_000 + i
                );
                let source = s.add(Role::User, &text, MessageStatus::Complete)?;
                s.save_memory(&NewMemory {
                    key: format!("warehouse.shelf_{i}"),
                    quote: text.clone(),
                    source,
                    value: Some(format!("crate number {}", 70_000 + i)),
                    aliases: Some("storage rack box inventory".into()),
                    statement: Some(text),
                    ..Default::default()
                })?;
            }
            Ok(())
        })?;
        s.set("context_start", s.next_message_id()?)?;
        for (set, facts) in [("tuned", &FACTS[..]), ("held out", &HELD_OUT[..])] {
            for budget in [8000, 3000] {
                let (found, missed) = score(&s, facts, budget)?;
                println!(
                    "{count} distractors | {set} | budget {budget} | {found}/{}",
                    facts.len()
                );
                for m in missed {
                    println!("    missed: {m}");
                }
            }
        }
    }
    Ok(())
}

fn score(s: &Store, facts: &[Fact], budget: usize) -> anyhow::Result<(usize, Vec<&'static str>)> {
    let mut missed = vec![];
    for (_, question, needles) in facts {
        let seen = serde_json::to_string(&s.context(question, budget)?)?;
        if !needles.iter().all(|n| seen.contains(n)) {
            missed.push(*question);
        }
    }
    Ok((facts.len() - missed.len(), missed))
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let temporary = tempfile::tempdir()?;
    // Set OSCAR_EVAL_DIR to keep what was learned, then score it again without a model.
    let kept = std::env::var_os("OSCAR_EVAL_DIR").map(std::path::PathBuf::from);
    let file = kept
        .clone()
        .unwrap_or(temporary.path().into())
        .join("oscar.sqlite");
    if file.exists() {
        return score_with_distractors(&file, temporary.path());
    }
    {
        let s = Store::open(&file)?;
        for (i, (fact, _, _)) in interleaved().into_iter().enumerate() {
            let (ask, answer) = CHATTER[i % CHATTER.len()];
            for (said, reply) in [(fact, "Understood."), (ask, answer)] {
                let user = s.add(Role::User, said, MessageStatus::Complete)?;
                let oscar = s.add(Role::Assistant, reply, MessageStatus::Complete)?;
                s.db.execute(
                    "INSERT INTO turns(user,assistant) VALUES(?,?)",
                    [user, oscar],
                )?;
                s.enqueue(user)?;
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let rt = Runtime::open(root, &file, |_| {})?;
    let free = json!({"id":"environment","free_account":true});
    rt.act(Action::decode("credentialAction", free)?).await?;
    let report = |label: &'static str| {
        let rt = rt.clone();
        async move {
            for (set, facts) in [("tuned", &FACTS[..]), ("held out", &HELD_OUT[..])] {
                for budget in [8000, 3000] {
                    let (found, missed) = rt.read(move |s| score(s, facts, budget)).await?;
                    println!(
                        "{label} | {set} | budget {budget} | {found}/{}",
                        facts.len()
                    );
                    if label.starts_with("learned") {
                        for m in missed {
                            println!("    missed: {m}");
                        }
                    }
                }
            }
            anyhow::Ok(())
        }
    };
    println!(
        "background models: {:?}",
        rt.platform
            .background_targets()
            .map(|t| t.iter().map(|t| t.spec.id.clone()).collect::<Vec<_>>())
    );
    report("full conversation, nothing learned").await?;
    rt.db(|s| {
        s.set("last_active", 1)?;
        while s.compact()? {}
        s.set("context_start", s.next_message_id()?)
    })
    .await?;
    report("compacted to extracts, nothing learned").await?;

    let mut failures = 0;
    for _ in 0..std::env::var("ROUNDS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(60)
    {
        let waiting = rt
            .read(|s| Ok((s.pending_jobs()?, s.unsummarised()?.is_some())))
            .await?;
        if waiting == (0, false) {
            break;
        }
        if let Err(e) = rt.maintain_now().await {
            failures += 1;
            println!("    background attempt failed: {e}");
        }
        println!(
            "    waiting: {} turns, summary pending {}",
            waiting.0, waiting.1
        );
        tokio::time::sleep(Duration::from_secs(31)).await;
    }
    let (memories, tasks, episodes, usage) = rt
        .read(|s| {
            Ok((
                s.memories(&Default::default())?,
                s.tasks(false, 50)?,
                s.episodes()?,
                s.get("background_usage", ""),
            ))
        })
        .await?;
    println!("learned {} memories, {} tasks; {} of {} episodes summarised; {failures} failures; usage {usage}",
        memories.len(), tasks.len(), episodes.iter().filter(|e| e.summarised).count(), episodes.len());
    for m in &memories {
        println!("    memory {} = {:?}", m.key, m.value);
    }
    for t in &tasks {
        println!("    task {} {:?}", t.state.as_str(), t.text);
    }
    report("learned and summarised").await?;
    Ok(())
}
