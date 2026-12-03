//! Counts the keys OSCAR's loader finds, per provider, in a temporary database.
//! Prints names and counts only, never values.
use oscar_core::{action::Action, runtime::Runtime};
use std::{collections::BTreeMap, path::Path};

fn main() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let dir = tempfile::tempdir()?;
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let rt = Runtime::open(root, &dir.path().join("oscar.sqlite"), |_| {})?;
    let runtime = tokio::runtime::Runtime::new()?;
    let free = serde_json::json!({"id": "environment", "free_account": true});
    runtime.block_on(rt.act(Action::decode("credentialAction", free)?))?;

    let mut claimed = BTreeMap::new();
    for p in rt.platform.providers()? {
        if p.credentials.is_empty() {
            if !p.provider.env.is_empty() && p.provider.id.starts_with("zai") {
                println!("{:12} no keys (prefix {})", p.provider.id, p.provider.env);
            }
            continue;
        }
        let from_env = p
            .credentials
            .iter()
            .filter(|c| c.source.starts_with("environment:"))
            .count();
        let free = p.credentials.iter().filter(|c| c.free_account).count();
        let enabled = p.credentials.iter().filter(|c| c.enabled == 1).count();
        let usable = p
            .credentials
            .iter()
            .filter(|c| rt.platform.credential(&p.provider.id, Some(&c.id)).is_ok())
            .count();
        let duplicates = p.credentials.iter().filter(|c| c.duplicate == 1).count();
        println!(
            "{:12} keys {from_env}  enabled {enabled}  free {free}  usable {usable}  duplicates {duplicates}",
            p.provider.id
        );
        let names: Vec<&str> = p.credentials.iter().map(|c| c.nickname.as_str()).collect();
        println!("{:12} names {names:?}", "");
        for c in &p.credentials {
            claimed.insert(c.nickname.clone(), p.provider.id.clone());
        }
    }
    // Names that look like keys but no provider claimed.
    let names: Vec<String> = oscar_core::providers::environment(root)?
        .into_iter()
        .filter(|(_, v)| !v.trim().is_empty())
        .map(|(k, _)| k)
        .filter(|k| {
            (k.contains("API_KEY") || k.ends_with("_TOKEN") || k.ends_with("_BASE_URL"))
                && !claimed.contains_key(k)
        })
        .collect();
    println!("unclaimed names: {names:?}");
    Ok(())
}
