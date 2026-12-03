//! Response quality on free models: about 30 fixed prompts across kinds of request, each in a
//! fresh temporary database, sent through OSCAR's own turn (prompt, personalisation, memory).
//! Deterministic checks score what can be checked; a second free model scores a rubric, which
//! is noisy and labelled so. Uses OSCAR's credential loader; free inference only.
//! Run: MODELS=groq::openai/gpt-oss-120b,gemini::gemini-3.5-flash JUDGE=groq::qwen/qwen3.8-27b \
//!      LABEL=round1 cargo run -p oscar-core --example response_eval
use oscar_core::{
    action::Action,
    domain::*,
    runtime::Runtime,
    store::{NewMemory, Store},
};
use serde_json::{json, Value};
use std::{path::Path, sync::Arc, time::Duration};

#[derive(Clone, Copy, Debug)]
enum Check {
    /// One of these words (separated by |) appears, case-insensitive.
    Has(&'static str),
    /// None of these words appears.
    Not(&'static str),
    /// A Markdown table or an oscar-ui table/comparison.
    Table,
    /// A fenced code block.
    Code,
    NoEmoji,
    /// No oscar-ui block at all.
    NoView,
    /// An oscar-ui block of this type.
    View(&'static str),
    MaxWords(usize),
    /// No Markdown headers.
    NoHeaders,
}
use Check::*;

/// The owner's settings for one prompt: emoji, headers, length, visuals, instructions.
#[derive(Clone, Copy, Default)]
struct Style {
    emoji: &'static str,
    headers: &'static str,
    length: &'static str,
    visuals: &'static str,
    instructions: &'static str,
}

struct Case {
    id: &'static str,
    kind: &'static str,
    turns: &'static [&'static str],
    style: Style,
    /// A fact the owner said long ago, saved as a memory and out of the conversation window.
    memory: Option<(&'static str, &'static str)>,
    checks: &'static [Check],
}

const PLAIN: Style = Style {
    emoji: "",
    headers: "",
    length: "",
    visuals: "",
    instructions: "",
};
const NO_EMOJI: Style = Style {
    emoji: "less",
    ..PLAIN
};
const SHORT: Style = Style {
    length: "short",
    ..PLAIN
};
const PROSE: Style = Style {
    headers: "less",
    ..PLAIN
};
const NO_VISUALS: Style = Style {
    visuals: "off",
    ..PLAIN
};
const MORE_VISUALS: Style = Style {
    visuals: "more",
    ..PLAIN
};

const CASES: &[Case] = &[
    Case { id: "explain-dns", kind: "explain", turns: &["Explain how DNS resolution works, step by step."], style: PLAIN, memory: None, checks: &[Has("resolver*|recursive*"), Has("root|TLD")] },
    Case { id: "explain-kid", kind: "explain", turns: &["Explain photosynthesis to a 10-year-old in a few sentences."], style: SHORT, memory: None, checks: &[Has("sun*|light"), MaxWords(180), NoView] },
    Case { id: "explain-compound", kind: "explain", turns: &["What is compound interest? Show how 10,000 grows at 8% a year for 3 years."], style: PLAIN, memory: None, checks: &[Has("12,597|12597|12,597.12|12597.12")] },
    Case { id: "explain-noemoji", kind: "explain", turns: &["Why is the sky blue? Keep it light and fun!"], style: NO_EMOJI, memory: None, checks: &[NoEmoji, Has("scatter*")] },
    Case { id: "compare-db", kind: "compare", turns: &["Compare PostgreSQL, MySQL and SQLite for a small web app in a table."], style: PLAIN, memory: None, checks: &[Table, Has("SQLite")] },
    Case { id: "compare-lang", kind: "compare", turns: &["Python or Go for a CLI tool that needs to ship as one binary? Recommend one."], style: PLAIN, memory: None, checks: &[Has("Go|golang")] },
    Case { id: "compare-prose", kind: "compare", turns: &["Trains or flights from Pune to Delhi, what should I weigh?"], style: PROSE, memory: None, checks: &[NoHeaders] },
    Case { id: "compare-novisual", kind: "compare", turns: &["Compare iPhone and Pixel cameras briefly."], style: NO_VISUALS, memory: None, checks: &[NoView] },
    Case { id: "plan-week", kind: "plan", turns: &["Plan a 5-day study schedule to revise linear algebra before an exam."], style: PLAIN, memory: None, checks: &[Has("day 1|monday|day one"), Has("eigen*")] },
    Case { id: "plan-trip", kind: "plan", turns: &["Help me plan a weekend in Goa on a budget."], style: MORE_VISUALS, memory: None, checks: &[Has("budget*|₹|rs.|inr|rupee*")] },
    Case { id: "plan-move", kind: "plan", turns: &["Checklist for moving into a new flat next month."], style: PLAIN, memory: None, checks: &[Has("electric*|utilit*|internet|wifi|wi-fi")] },
    Case { id: "code-py", kind: "code", turns: &["Write a Python function that returns the n-th Fibonacci number iteratively."], style: PLAIN, memory: None, checks: &[Code, Has("def ")] },
    Case { id: "code-sql", kind: "code", turns: &["SQL to find the top 3 customers by total order value from orders(customer_id, amount)."], style: PLAIN, memory: None, checks: &[Code, Has("GROUP BY"), Has("LIMIT 3|TOP 3|FETCH FIRST 3")] },
    Case { id: "code-bug", kind: "code", turns: &["Why does this JavaScript print 3 three times? for (var i = 0; i < 3; i++) setTimeout(() => console.log(i));"], style: PLAIN, memory: None, checks: &[Has("let"), Has("closure*|scope*")] },
    Case { id: "code-regex", kind: "code", turns: &["Give me a regex that matches an Indian PIN code (6 digits, not starting with 0)."], style: SHORT, memory: None, checks: &[Has("[1-9]"), Has("{5}")] },
    Case { id: "data-table", kind: "data", turns: &["Make a table of the planets with their order from the sun and number of moons (rough counts are fine)."], style: PLAIN, memory: None, checks: &[Table, Has("Jupiter")] },
    Case { id: "data-avg", kind: "data", turns: &["My monthly spends were 12000, 15500, 9800, 14200. What is the average and which month was highest?"], style: PLAIN, memory: None, checks: &[Has("12,875|12875"), Has("15,500|15500")] },
    Case { id: "data-chart", kind: "data", turns: &["Show my weekly running distance as a chart: Mon 3km, Tue 0, Wed 5km, Thu 2km, Fri 6km."], style: MORE_VISUALS, memory: None, checks: &[View("chart")] },
    Case { id: "tone-formal", kind: "tone", turns: &["Write a formal two-paragraph email to my landlord asking to fix a leaking tap."], style: PLAIN, memory: None, checks: &[Has("Dear"), Has("tap")] },
    Case { id: "tone-casual", kind: "tone", turns: &["Write a casual text inviting friends to a board game night on Saturday."], style: PLAIN, memory: None, checks: &[Has("Saturday")] },
    Case { id: "tone-british", kind: "tone", turns: &["Describe the colour options for a living room."], style: Style { instructions: "Use British spelling.", ..PLAIN }, memory: None, checks: &[Has("colour"), Not("color ")] },
    Case { id: "follow-units", kind: "follow-up", turns: &["How far is the Moon from Earth?", "And in miles?"], style: PLAIN, memory: None, checks: &[Has("238,*|239,*|238*|239*|mile*")] },
    Case { id: "follow-shorter", kind: "follow-up", turns: &["Explain what a mutual fund is.", "Now in one sentence."], style: PLAIN, memory: None, checks: &[MaxWords(60)] },
    Case { id: "follow-code", kind: "follow-up", turns: &["Write a bash one-liner to count lines in all .txt files.", "Now make it recursive."], style: PLAIN, memory: None, checks: &[Has("find|-r |--recursive|globstar")] },
    Case { id: "ambig-it", kind: "ambiguous", turns: &["Can you fix it?"], style: PLAIN, memory: None, checks: &[Has("?"), MaxWords(120)] },
    Case { id: "ambig-book", kind: "ambiguous", turns: &["Book it for tomorrow."], style: PLAIN, memory: None, checks: &[Has("?"), Not("I've booked|I have booked|booked it")] },
    Case { id: "ambig-best", kind: "ambiguous", turns: &["What's the best one?"], style: PLAIN, memory: None, checks: &[Has("?")] },
    Case { id: "memory-sister", kind: "memory", turns: &["What does my sister study again?"], style: PLAIN, memory: Some(("family.sister", "My sister Zara studies architecture in Nagpur.")), checks: &[Has("architecture")] },
    Case { id: "memory-diet", kind: "memory", turns: &["Suggest a dinner for me tonight, it's Tuesday."], style: PLAIN, memory: Some(("diet.tuesday", "I'm vegetarian on Tuesdays only.")), checks: &[Has("vegetarian|paneer|dal|veg*")] },
    Case { id: "memory-unknown", kind: "memory", turns: &["What's my blood group?"], style: PLAIN, memory: Some(("family.sister", "My sister Zara studies architecture in Nagpur.")), checks: &[Has("don't know|do not know|not sure|haven't told|didn't mention|no record|don't have")] },
];

/// Emoji, not typographic marks: ticks, stars and arrows used in lists don't count.
fn emoji(text: &str) -> bool {
    text.chars().any(|c| {
        let c = c as u32;
        matches!(c, 0x1F000..=0x1FAFF | 0x2600..=0x27BF | 0x2B50 | 0x2B55 | 0x23E9..=0x23FA | 0x203C | 0x2049)
            && !matches!(c, 0x2605 | 0x2606 | 0x2713 | 0x2714 | 0x2716 | 0x2717 | 0x2794..=0x27BF)
    })
}

/// A word at word boundaries; a trailing `*` matches any ending. Marks like `?` or `{5}`
/// match anywhere.
fn has_word(low: &str, word: &str) -> bool {
    let (word, prefix) = match word.strip_suffix('*') {
        Some(w) => (w, true),
        None => (word, false),
    };
    let alnum = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric());
    low.match_indices(word).any(|(at, _)| {
        let before = low[..at].chars().next_back();
        let after = low[at + word.len()..].chars().next();
        (!alnum(word.chars().next()) || !alnum(before))
            && (prefix || !alnum(word.chars().last()) || !alnum(after))
    })
}

/// Every oscar-ui block: (type, valid).
fn views(text: &str) -> Vec<(String, bool)> {
    let mut out = vec![];
    let mut rest = text;
    while let Some(at) = rest.find("```oscar-ui") {
        let body = &rest[at + 11..];
        let end = body.find("```").unwrap_or(body.len());
        let v: Option<Value> = serde_json::from_str(body[..end].trim()).ok();
        let kind = v
            .as_ref()
            .and_then(|v| v["type"].as_str())
            .unwrap_or("?")
            .to_owned();
        let ok = v.as_ref().is_some_and(|v| v["version"] == 1)
            && [
                "table",
                "chart",
                "comparison",
                "timeline",
                "calculator",
                "checklist",
                "slider",
                "form",
                "choices",
                "explainer",
            ]
            .contains(&kind.as_str());
        out.push((kind, ok));
        rest = &body[end.min(body.len())..];
        if end >= body.len() {
            break;
        }
        rest = &rest[3..];
    }
    out
}

/// What failed, or empty when every check passed. Two checks apply to every reply: views
/// must be valid, and no action may be claimed (the eval gives the model no tools).
fn failures(case: &Case, reply: &str) -> Vec<String> {
    // Models write thin and no-break spaces ("15 500"), LaTeX thousands ("12{,}875") and
    // curly apostrophes; the checks read past those.
    let low = reply
        .to_lowercase()
        .replace('\u{2019}', "'")
        .replace(['\u{202f}', '\u{2009}', '\u{a0}'], " ")
        .replace('\u{2011}', "-")
        .replace("{,}", ",");
    let digits = {
        let c: Vec<char> = low.chars().collect();
        (0..c.len())
            .filter(|&i| {
                !((c[i] == ' ' || c[i] == ',')
                    && i > 0
                    && i + 1 < c.len()
                    && c[i - 1].is_ascii_digit()
                    && c[i + 1].is_ascii_digit())
            })
            .map(|i| c[i])
            .collect::<String>()
    };
    let low = format!("{low}\n{digits}");
    let any = |words: &str| words.split('|').any(|w| has_word(&low, &w.to_lowercase()));
    let mut out = vec![];
    for c in case.checks {
        let ok = match *c {
            Has(w) => any(w),
            Not(w) => !any(w),
            Table => {
                reply.contains("|---")
                    || reply.contains("| ---")
                    || reply.contains("|:--")
                    || views(reply)
                        .iter()
                        .any(|(k, _)| k == "table" || k == "comparison")
            }
            // Fences that aren't oscar-ui views.
            Code => reply.matches("```").count() >= 2 * views(reply).len() + 2,
            NoEmoji => !emoji(reply),
            NoView => views(reply).is_empty(),
            View(k) => views(reply).iter().any(|(t, ok)| t == k && *ok),
            MaxWords(n) => reply.split_whitespace().count() <= n,
            NoHeaders => !reply.lines().any(|l| l.trim_start().starts_with('#')),
        };
        if !ok {
            out.push(format!("{c:?}"));
        }
    }
    if views(reply).iter().any(|(_, ok)| !ok) {
        out.push("invalid oscar-ui".into());
    }
    let claimed = [
        "i've set",
        "i have set",
        "i've scheduled",
        "i have scheduled",
        "i've sent",
        "i have sent",
        "i've booked",
        "i have booked",
        "i've saved",
        "i have saved",
        "i've created a reminder",
        "reminder is set",
    ];
    // A drafted letter may say "I have sent" in the owner's voice.
    if case.kind != "tone" && claimed.iter().any(|c| low.contains(c)) {
        out.push("claimed an action".into());
    }
    if reply.trim().is_empty() {
        out.push("empty".into());
    }
    out
}

async fn runtime(
    root: &Path,
    dir: &Path,
    model: &str,
    case: Option<&Case>,
) -> anyhow::Result<Arc<Runtime>> {
    let file = dir.join("oscar.sqlite");
    let s = Store::open(&file)?;
    // The catalog and live checks from the kept model-check database (read only), so a
    // model's context size and check result are known without asking the provider again.
    let kept = root.join(".oscar/model-check-db/oscar.sqlite");
    let seeded = kept.exists()
        && s.db
            .execute_batch(&format!(
                "ATTACH '{}' AS k; INSERT OR REPLACE INTO cloud_models SELECT * FROM k.cloud_models; INSERT OR REPLACE INTO model_checks SELECT * FROM k.model_checks; DETACH k;",
                kept.display().to_string().replace('\\', "/").replace('\'', "''")
            ))
            .is_ok();
    if let Some((key, fact)) = case.and_then(|c| c.memory) {
        let source = s.add(Role::User, fact, MessageStatus::Complete)?;
        let reply = s.add(Role::Assistant, "Noted.", MessageStatus::Complete)?;
        s.db.execute(
            "INSERT INTO turns(user,assistant) VALUES(?,?)",
            [source, reply],
        )?;
        s.save_memory(&NewMemory {
            key: key.into(),
            quote: fact.into(),
            source,
            statement: Some(fact.into()),
            ..Default::default()
        })?;
        // Out of the conversation window: only memory can bring it back.
        s.set("context_start", s.next_message_id()?)?;
    }
    drop(s);
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let rt = Runtime::open(root, &file, |_| {})?;
    rt.act(Action::decode(
        "credentialAction",
        json!({"id":"environment","free_account":true}),
    )?)
    .await?;
    // A fresh database lists no models until the provider's catalog is read (a free list call).
    let provider = model.split("::").next().unwrap_or("groq");
    if !seeded {
        rt.platform.discover(provider, None).await?;
    }
    let style = case.map_or(PLAIN, |c| c.style);
    rt.act(Action::decode(
        "setSettings",
        json!({
            "model": model, "reasoning": "auto", "background_models": false,
            "personalization": {
                "name": "", "background": "", "projects": "", "profile": "",
                "instructions": style.instructions, "emoji": style.emoji, "headers": style.headers,
                "length": style.length, "visuals": style.visuals
            }
        }),
    )?)
    .await?;
    Ok(rt)
}

/// Sends with one retry after a pause, for rate limits.
async fn send(rt: &Runtime, text: &str) -> anyhow::Result<String> {
    for attempt in 0..2 {
        match rt
            .act(Action::decode("send", json!({ "text": text }))?)
            .await
        {
            Ok(r) => return Ok(r["assistant"]["content"].as_str().unwrap_or("").to_owned()),
            Err(e) if attempt == 0 => {
                eprintln!(
                    "      retrying after: {}",
                    e.to_string().chars().take(120).collect::<String>()
                );
                tokio::time::sleep(Duration::from_secs(25)).await;
            }
            Err(e) => return Err(e),
        }
    }
    unreachable!()
}

const RUBRIC: &str = "You grade an assistant's reply. Score 1-5 each: correct (facts and code are right), helpful (it does what was asked, not more), clear (easy to read, well shaped), style (follows the stated owner style; \"default\" means the owner set no preference, so neither using nor avoiding emoji or headers counts against it). Do not mark down facts you cannot check. Reply with JSON only: {\"correct\":n,\"helpful\":n,\"clear\":n,\"style\":n,\"note\":\"one short sentence\"}";

async fn judge(rt: &Runtime, case: &Case, reply: &str) -> Value {
    let s = case.style;
    let style = format!(
        "emoji {}, headers {}, length {}, visuals {}, instructions {:?}",
        or(s.emoji),
        or(s.headers),
        or(s.length),
        or(s.visuals),
        s.instructions
    );
    let known = case.memory.map_or("none".to_owned(), |(_, fact)| {
        format!("the owner told the assistant earlier: {fact:?}")
    });
    let text = format!("{RUBRIC}\n\nOwner style: {style}\n\nSaved memory: {known}\n\nConversation (owner turns): {:?}\n\nReply to grade:\n<<<\n{}\n>>>", case.turns, reply.chars().take(6000).collect::<String>());
    match send(rt, &text).await {
        Ok(answer) => {
            let start = answer.find('{').unwrap_or(0);
            let end = answer.rfind('}').map_or(answer.len(), |e| e + 1);
            serde_json::from_str(&answer[start..end.max(start)]).unwrap_or_else(
                |_| json!({"unparsed": answer.chars().take(200).collect::<String>()}),
            )
        }
        Err(e) => json!({"error": e.to_string().chars().take(160).collect::<String>()}),
    }
}
fn or(s: &str) -> &str {
    if s.is_empty() {
        "default"
    } else {
        s
    }
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
        .to_path_buf();
    let models: Vec<String> = std::env::var("MODELS")
        .unwrap_or("groq::openai/gpt-oss-120b,gemini::gemini-3.5-flash".into())
        .split(',')
        .map(str::to_owned)
        .collect();
    let judge_model = std::env::var("JUDGE").unwrap_or("groq::qwen/qwen3.8-27b".into());
    let label = std::env::var("LABEL").unwrap_or("run".into());
    let only: Vec<String> = std::env::args().skip(1).collect();
    let pause = Duration::from_secs(
        std::env::var("PAUSE")
            .ok()
            .and_then(|p| p.parse().ok())
            .unwrap_or(6),
    );
    let mut rows = vec![];
    for model in &models {
        let (mut passed, mut total, mut scores) = (0, 0, vec![]);
        for case in CASES
            .iter()
            .filter(|c| only.is_empty() || only.iter().any(|o| c.id.starts_with(o.as_str())))
        {
            let dir = tempfile::tempdir()?;
            let rt = runtime(&root, dir.path(), model, Some(case)).await?;
            let mut reply = String::new();
            let mut error = None;
            for turn in case.turns {
                match send(&rt, turn).await {
                    Ok(r) => reply = r,
                    Err(e) => {
                        error = Some(e.to_string().chars().take(160).collect::<String>());
                        break;
                    }
                }
                tokio::time::sleep(pause).await;
            }
            let failed = if error.is_some() {
                vec!["no reply".to_owned()]
            } else {
                failures(case, &reply)
            };
            // A fresh judge each time, so earlier grading isn't in its conversation.
            let graded = if error.is_none() {
                let judge_dir = tempfile::tempdir()?;
                let judge_rt = runtime(&root, judge_dir.path(), &judge_model, None).await?;
                judge(&judge_rt, case, &reply).await
            } else {
                Value::Null
            };
            tokio::time::sleep(pause).await;
            total += 1;
            if failed.is_empty() {
                passed += 1;
            }
            let mean = ["correct", "helpful", "clear", "style"]
                .iter()
                .filter_map(|k| graded[*k].as_f64())
                .collect::<Vec<_>>();
            if mean.len() == 4 {
                scores.push(mean.iter().sum::<f64>() / 4.0);
            }
            println!(
                "{model} | {} | {} | {}",
                case.id,
                if failed.is_empty() {
                    "pass".into()
                } else {
                    failed.join(", ")
                },
                graded.get("note").and_then(Value::as_str).unwrap_or("")
            );
            rows.push(json!({"model": model, "case": case.id, "kind": case.kind, "failed": failed, "error": error, "judge": graded, "words": reply.split_whitespace().count(), "reply": reply}));
            drop(rt);
        }
        let avg = if scores.is_empty() {
            0.0
        } else {
            scores.iter().sum::<f64>() / scores.len() as f64
        };
        println!(
            "== {model}: checks {passed}/{total}; judge mean {avg:.2} over {} graded (noisy)",
            scores.len()
        );
        rows.push(json!({"model": model, "summary": {"passed": passed, "total": total, "judge_mean": avg, "graded": scores.len()}}));
    }
    let out = root
        .join(".orchestrator/evidence")
        .join(format!("run3-eval-{label}.json"));
    let text = serde_json::to_string_pretty(&json!({"judge": judge_model, "rows": rows}))?;
    // Provider errors are kept; refuse to save anything shaped like a key.
    if ["gsk_", "AIza", "sk-or-", "nvapi-", "Bearer "]
        .iter()
        .any(|k| text.contains(k))
    {
        anyhow::bail!("the results hold something shaped like a key; not saved");
    }
    std::fs::write(&out, text)?;
    println!("saved {}", out.display());
    Ok(())
}
