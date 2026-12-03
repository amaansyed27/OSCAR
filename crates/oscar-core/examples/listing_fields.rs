//! What each provider's model listing exposes: field names and counts, never keys.
//! Listing models costs nothing; no inference runs.
use oscar_core::runtime::Runtime;
use serde_json::Value;
use std::{collections::BTreeMap, path::Path};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let dir = tempfile::tempdir()?;
    // Builder runs use each provider's key 1 only, never the owner's key 2 (dev-only).
    std::env::set_var("OSCAR_KEY_SLOT", "1");
    let rt = Runtime::open(root, &dir.path().join("oscar.sqlite"), |_| {})?;
    for provider in ["groq", "nvidia", "gemini", "ollama"] {
        let p = rt.platform.provider(provider)?;
        let (_, key) = rt.platform.credential(provider, None)?;
        let path = if provider == "ollama" {
            "tags"
        } else {
            "models"
        };
        let url = format!("{}/{path}", p.base);
        let client = reqwest::Client::new();
        let response = client
            .get(&url)
            .headers(rt.platform.headers(&p, &key)?)
            .send()
            .await?;
        let status = response.status().as_u16();
        let body: Value = response.json().await.unwrap_or(Value::Null);
        let list = ["data", "models", "result"]
            .iter()
            .find_map(|k| body[k].as_array())
            .cloned()
            .unwrap_or_default();
        let mut fields: BTreeMap<String, usize> = BTreeMap::new();
        for item in &list {
            for (k, v) in item.as_object().into_iter().flatten() {
                *fields.entry(k.clone()).or_default() += 1;
                if let Some(inner) = v.as_object() {
                    for k2 in inner.keys() {
                        *fields.entry(format!("{k}.{k2}")).or_default() += 1;
                    }
                }
            }
        }
        println!("{provider}: HTTP {status}, {} models", list.len());
        println!("  fields: {:?}", fields.keys().collect::<Vec<_>>());
        let pick = |id: &str| {
            list.iter()
                .find(|m| m["id"] == id || m["name"] == id)
                .cloned()
        };
        for id in [
            "openai/gpt-oss-120b",
            "whisper-large-v3",
            "z-ai/glm-5.3-flash",
            "nvidia/nv-embedqa-mistral-7b-v2",
            "gpt-oss:120b",
            "gemma4:31b",
            "models/gemini-3.5-flash",
        ] {
            if let Some(mut m) = pick(id) {
                for noisy in [
                    "description",
                    "model_card",
                    "public_apps",
                    "hugging_face_id",
                ] {
                    m.as_object_mut().unwrap().remove(noisy);
                }
                println!("  sample {id}: {m}");
            }
        }
    }
    Ok(())
}
