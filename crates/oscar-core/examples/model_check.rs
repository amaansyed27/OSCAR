//! The live model matrix: every key's health, then each candidate model, free inference only.
//! Uses a temporary database. Prints a summary per provider and keeps the full report.
use oscar_core::{action::Action, runtime::Runtime};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    // Kept between runs: a model verified within a week is not asked again.
    // OSCAR_DB points the check at another database, such as the owner's own (backed up first).
    let own = std::env::var_os("OSCAR_DB").map(std::path::PathBuf::from);
    let kept = repo.join(".oscar/model-check-db");
    std::fs::create_dir_all(&kept)?;
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let rt = Runtime::open(repo, &own.clone().unwrap_or(kept.join("oscar.sqlite")), |_| {})?;
    let only: Vec<String> = std::env::args().skip(1).collect();
    // FORCE=1 asks again even for models checked within the week.
    let force = std::env::var("FORCE").is_ok_and(|v| v == "1");
    let free = json!({"id":"environment","free_account":true});
    if own.is_none() {
        rt.act(Action::decode("credentialAction", free)?).await?;
    }
    for provider in [
        "groq",
        "openrouter",
        "cloudflare",
        "nvidia",
        "gemini",
        "zai",
        "ollama",
        "tavily",
    ] {
        if !only.is_empty() && !only.iter().any(|o| o == provider) {
            continue;
        }
        let found = rt.platform.discover(provider, None).await;
        eprintln!(
            "discovered {provider}: {}",
            found.map_or_else(|e| e.to_string(), |v| v["models"].to_string())
        );
    }
    let cancel = tokio_util::sync::CancellationToken::new();
    let mut report = oscar_core::providers::Report::default();
    let targets: Vec<Option<&str>> = if only.is_empty() {
        vec![None]
    } else {
        only.iter().map(|o| Some(o.as_str())).collect()
    };
    for provider in targets {
        let part = rt
            .platform
            .check(provider, None, force, &cancel, |m, _| eprintln!("{m}"))
            .await?;
        report.keys.extend(part.keys);
        report.stopped.extend(part.stopped);
    }
    let models = rt.platform.models(None)?;
    let mut summary: BTreeMap<String, Value> = BTreeMap::new();
    for m in &models {
        let row = summary.entry(m.spec.provider.clone()).or_insert_with(|| {
            json!({"listed":0,"chat":0,"candidates":0,"verified":0,"tools":0,"vision":0,"failed":0})
        });
        let bump = |row: &mut Value, k: &str| row[k] = json!(row[k].as_i64().unwrap_or(0) + 1);
        bump(row, "listed");
        if m.spec.kind.as_deref().is_none_or(|k| k == "chat") {
            bump(row, "chat");
        }
        if m.free_here {
            bump(row, "candidates");
        }
        if m.verified {
            bump(row, "verified");
        }
        if m.checks
            .iter()
            .any(|c| c.probe == "tools" && c.status == "works")
        {
            bump(row, "tools");
        }
        if m.checks
            .iter()
            .any(|c| c.probe == "vision" && c.status == "works")
        {
            bump(row, "vision");
        }
        if m.checks
            .iter()
            .any(|c| c.probe == "chat" && c.status != "works")
        {
            bump(row, "failed");
        }
    }
    let statuses: BTreeMap<String, usize> = models
        .iter()
        .flat_map(|m| {
            m.checks
                .iter()
                .filter(|c| c.probe == "chat")
                .map(|c| c.status.clone())
        })
        .fold(BTreeMap::new(), |mut acc, s| {
            *acc.entry(s).or_default() += 1;
            acc
        });
    let verified: Vec<&str> = models
        .iter()
        .filter(|m| m.verified)
        .map(|m| m.spec.id.as_str())
        .collect();
    println!(
        "{}",
        serde_json::to_string_pretty(&json!({
            "keys": report.keys, "stopped": report.stopped, "per_provider": summary,
            "chat_statuses": statuses, "verified": verified
        }))?
    );
    Ok(())
}
