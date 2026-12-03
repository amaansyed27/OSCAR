//! Upgrades a temporary copy of a database and reports counts, never content.
//! Usage: cargo run -p oscar-core --example check_upgrade -- <oscar.sqlite>
use oscar_core::{providers::Platform, store::Store};
use std::sync::{Arc, Mutex};

fn main() -> anyhow::Result<()> {
    let source = std::env::args().nth(1).expect("path to a database");
    let dir = tempfile::tempdir()?;
    let copy = dir.path().join("oscar.sqlite");
    rusqlite::Connection::open_with_flags(
        &source,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )?
    .backup("main", &copy, None::<fn(rusqlite::backup::Progress)>)?;
    let counts = |s: &Store| -> anyhow::Result<Vec<(String, i64)>> {
        [
            "messages",
            "memories",
            "jobs",
            "attachments",
            "cloud_providers",
            "cloud_credentials",
            "cloud_models",
            "response_details",
        ]
        .iter()
        .map(|t| {
            Ok((
                t.to_string(),
                s.number(&format!("SELECT count(*) FROM {t}"), [])?,
            ))
        })
        .collect()
    };
    let before = {
        let s = Store {
            db: rusqlite::Connection::open(&copy)?,
        };
        counts(&s)?
    };
    let s = Store::open(&copy)?;
    let after = counts(&s)?;
    for ((table, a), (_, b)) in before.iter().zip(&after) {
        println!("{table:20} {a:6} -> {b:6}");
    }
    println!("history page: {}", s.history(&Default::default())?.len());
    println!(
        "active memories: {}",
        s.memories(&Default::default())?.len()
    );
    println!(
        "context tokens: {}",
        s.context("What am I working on?", 8000)?.tokens
    );
    let settings = s.settings();
    println!(
        "model set: {}, waterfalls: {}",
        !settings.model.is_empty(),
        settings.waterfall_profiles.len()
    );
    for key in ["waterfall", "waterfall_profiles", "personalization"] {
        let raw = s.get(key, "");
        let parses = match key {
            "personalization" => {
                raw.is_empty()
                    || serde_json::from_str::<oscar_core::domain::Personalization>(&raw).is_ok()
            }
            "waterfall" => {
                raw.is_empty()
                    || serde_json::from_str::<Vec<oscar_core::domain::Fallback>>(&raw).is_ok()
            }
            _ => {
                raw.is_empty()
                    || serde_json::from_str::<Vec<oscar_core::domain::Waterfall>>(&raw).is_ok()
            }
        };
        println!("{key} parses: {parses}");
    }
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let p = Platform::new(dir.path(), Arc::new(Mutex::new(s)))?;
    println!("providers parse: {}", p.providers()?.len());
    println!("models parse: {}", p.models(None)?.len());
    Ok(())
}
