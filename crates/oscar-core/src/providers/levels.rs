//! Which thinking levels a model takes and how they are sent, from what each provider's API
//! or docs actually say. In order: the provider's own listing, its documented per-model table,
//! a documented family rule. Nothing by name alone. A level a provider still refuses is learned
//! at request time (adapters::ThinkingRefused) and dropped.
use super::Protocol;
use serde_json::Value;

/// Levels as names and the parameter that sends them (see adapters::request_body).
pub type Levels = (Vec<String>, &'static str);

fn own(levels: &[&str], parameter: &'static str) -> Option<Levels> {
    Some((levels.iter().map(|l| l.to_string()).collect(), parameter))
}

/// Per-model tables from each provider's model reference, read 2026-12-03. The model is the
/// provider's own id (Cloudflare's without "@cf/<author>/").
const DOCUMENTED: &[(&str, &str, &[&str], &str)] = &[
    // developers.cloudflare.com/workers-ai/models/<model>: "Reasoning" in Model Info and the
    // `reasoning_effort` enum, or `chat_template_kwargs.enable_thinking` in its input schema.
    ("cloudflare", "inkling-2-small", &["none", "minimal", "low", "medium", "high", "max"], "reasoning_effort"),
    ("cloudflare", "glm-5.3", &["low", "high", "max"], "reasoning_effort"),
    ("cloudflare", "qwen3.8-27b", &["low", "medium", "xhigh"], "reasoning_effort"),
    ("cloudflare", "deepseek-v4.1-flash-1017", &["none", "low", "high", "max"], "reasoning_effort"),
    // Model Info lists these levels; the page names no field, the endpoint's is reasoning_effort.
    ("cloudflare", "gpt-oss-120b", &["low", "medium", "high"], "reasoning_effort"),
    ("cloudflare", "gpt-oss-20b", &["low", "medium", "high"], "reasoning_effort"),
    ("cloudflare", "glm-4.7-flash", &["off", "on"], "chat_template_kwargs.enable_thinking"),
    // docs.api.nvidia.com/nim/reference/<model>-infer: the schema's `reasoning_effort` enum, or
    // a declared `chat_template_kwargs.enable_thinking`.
    ("nvidia", "openai/gpt-oss-120b", &["low", "medium", "high"], "reasoning_effort"),
    ("nvidia", "nvidia/nemotron-3-ultra-550b-a55b", &["none", "medium", "high"], "reasoning_effort"),
    ("nvidia", "nvidia/nemotron-3-super-120b-a12b", &["none", "low", "high"], "reasoning_effort"),
    ("nvidia", "nvidia/nemotron-3.5-super-vl-120b-a12b", &["none", "low", "high"], "reasoning_effort"),
    ("nvidia", "mistralai/mistral-large-4-1t-a52b", &["none", "high"], "reasoning_effort"),
    ("nvidia", "deepseek-ai/deepseek-v4-pro", &["none", "high", "max"], "reasoning_effort"),
    ("nvidia", "nvidia/nemotron-3.5-bolt-e4b", &["off", "on"], "chat_template_kwargs.enable_thinking"),
    // Shown only in these pages' examples; a live call (2026-12-03, Lightning, off) took it.
    ("nvidia", "nvidia/nemotron-3.5-lightning-30b-a3b", &["off", "on"], "chat_template_kwargs.enable_thinking"),
    ("nvidia", "nvidia/nemotron-3-nano-omni-30b-a3b-reasoning", &["off", "on"], "chat_template_kwargs.enable_thinking"),
    ("nvidia", "poolside/laguna-xs-2.1", &["off", "on"], "chat_template_kwargs.enable_thinking"),
    // docs.z.ai chat completion: forced thinking with low/high/max on GLM-5.3 and later; GLM-5.2
    // skips thinking at none and maps the rest to high or max; GLM-4.6 to 5.1 switch it on or off;
    // GLM-4.7's thinking is compulsory (nothing to choose).
    ("zai", "glm-5.4", &["low", "high", "max"], "reasoning_effort"),
    ("zai", "glm-5.3", &["low", "high", "max"], "reasoning_effort"),
    ("zai", "glm-5.3-flash", &["low", "high", "max"], "reasoning_effort"),
    ("zai", "glm-5.3-flashx", &["low", "high", "max"], "reasoning_effort"),
    ("zai", "glm-5.2", &["none", "high", "max"], "reasoning_effort"),
    ("zai", "glm-5.1", &["off", "on"], "zai.thinking"),
    ("zai", "glm-5", &["off", "on"], "zai.thinking"),
    ("zai", "glm-4.6", &["off", "on"], "zai.thinking"),
];

/// A model's levels from its provider's documented table (Gemini: its own rules).
pub fn documented(provider: &str, model: &str) -> Option<Levels> {
    if provider == "gemini" {
        return super::catalog::gemini_thinking(model, None);
    }
    let short = if provider == "cloudflare" { model.rsplit('/').next().unwrap_or(model) } else { model };
    DOCUMENTED
        .iter()
        .find(|(p, m, _, _)| *p == provider && *m == short)
        .and_then(|(_, _, levels, parameter)| own(levels, parameter))
}

/// OpenRouter's listing: `reasoning.supported_efforts` names the efforts; a `reasoning` object
/// without it means no effort choice, only on or off, and `mandatory` means it can't be off
/// (openrouter.ai/docs/use-cases/reasoning-tokens, read 2026-12-03).
pub fn openrouter(item: &Value) -> Option<Levels> {
    let reasoning = item["reasoning"].as_object()?;
    let mandatory = reasoning.get("mandatory").and_then(Value::as_bool) == Some(true);
    match reasoning.get("supported_efforts").and_then(Value::as_array) {
        Some(efforts) => {
            let levels: Vec<String> = efforts
                .iter()
                .filter_map(|e| e.as_str())
                .filter(|e| !(mandatory && *e == "none"))
                .map(String::from)
                .collect();
            (!levels.is_empty()).then_some((levels, "reasoning.effort.openrouter"))
        }
        None if mandatory => None,
        None => own(&["off", "on"], "reasoning.effort.openrouter"),
    }
}

/// Ollama's /api/show: `thinking.values` are the `think` values a model takes ([true, false]
/// is on or off, [false] none); with no values, the "thinking" capability means on or off
/// (docs.ollama.com/capabilities/thinking, read 2026-12-03).
pub fn ollama(show: &Value) -> Option<Levels> {
    if let Some(values) = show["thinking"]["values"].as_array() {
        if values.iter().all(Value::is_boolean) {
            return values.iter().any(|v| v == true).then(|| own(&["off", "on"], "ollama.think")).flatten();
        }
        let levels: Vec<String> = values.iter().filter_map(|v| v.as_str().map(String::from)).collect();
        return (!levels.is_empty()).then_some((levels, "ollama.think"));
    }
    let thinks = show["capabilities"].as_array()?.iter().any(|c| c == "thinking");
    thinks.then(|| own(&["off", "on"], "ollama.think")).flatten()
}

/// Providers whose levels come from their own listing or documented table above: what those
/// leave out is known to take none, so nothing is guessed for them.
pub const DESCRIBED: &[&str] = &["fixture", "groq", "openrouter", "nvidia", "gemini", "zai", "ollama", "cloudflare"];

/// The field most servers of a protocol take for effort levels, and for on or off.
fn fields(protocol: Protocol) -> Option<(&'static str, &'static str)> {
    use Protocol::*;
    match protocol {
        // reasoning_effort is the de facto field for OpenAI-compatible servers and relays;
        // chat_template_kwargs.enable_thinking the vLLM / SGLang switch.
        OpenAi | Cloudflare => Some(("reasoning_effort", "chat_template_kwargs.enable_thinking")),
        Anthropic => Some(("thinking.adaptive", "thinking.enabled")),
        Gemini => Some(("thinking.level", "thinking.budget")),
        Responses => Some(("reasoning.effort", "reasoning.effort")),
        Ollama => Some(("ollama.think", "ollama.think")),
        _ => None,
    }
}

/// A starting guess for a provider OSCAR has no listing reader or table for (a custom endpoint,
/// a relay): the protocol's usual field. The model check confirms or drops it.
pub fn guess(provider: &str, protocol: Protocol) -> Option<Levels> {
    if DESCRIBED.contains(&provider) {
        return None;
    }
    match protocol {
        Protocol::OpenAi | Protocol::Cloudflare => own(&["low", "medium", "high"], "reasoning_effort"),
        Protocol::Anthropic => own(&["off", "on"], "thinking.enabled"),
        Protocol::Gemini => own(&["low", "medium", "high"], "thinking.level"),
        _ => None,
    }
}

/// Any listing that names reasoning or thinking for a model (relays often copy OpenRouter's
/// shape or say `reasoning: true`). Efforts it lists are taken as they are; a bare "it reasons"
/// gets the protocol's usual field, still to be confirmed by the check.
pub fn listed(item: &Value, protocol: Protocol) -> Option<Levels> {
    let (effort, _) = fields(protocol)?;
    let efforts = item["reasoning"]["supported_efforts"].as_array().or(item["supported_efforts"].as_array());
    if let Some(efforts) = efforts {
        let levels: Vec<String> = efforts.iter().filter_map(|e| e.as_str()).filter(|e| *e != "none").map(String::from).collect();
        if !levels.is_empty() {
            return Some((levels, effort));
        }
    }
    let named = |v: &Value| {
        v.as_array().is_some_and(|a| {
            a.iter().any(|x| x.as_str().is_some_and(|s| ["reasoning", "reasoning_effort", "thinking", "include_reasoning"].contains(&s)))
        })
    };
    let says = ["reasoning", "thinking", "supports_reasoning", "supports_thinking", "is_reasoning"]
        .iter()
        .any(|k| item[*k] == true || item["capabilities"][*k] == true)
        || item["reasoning"].is_object()
        || ["supported_parameters", "capabilities", "features", "supported_features"].iter().any(|k| named(&item[*k]));
    says.then(|| own(&["low", "medium", "high"], effort)).flatten()
}

/// The owner's own Thinking setting for a model, as levels and the field that sends them.
/// "none" turns levels off; "custom" takes level names and a request field or JSON path.
pub fn hand(protocol: Protocol, mode: &str, levels: &[String], field: &str) -> anyhow::Result<(Vec<String>, Option<String>)> {
    let (effort, switch) = fields(protocol).ok_or_else(|| anyhow::anyhow!("This provider's protocol takes no thinking setting."))?;
    Ok(match mode {
        "none" => (vec![], None),
        "offon" => (vec!["off".into(), "on".into()], Some(switch.into())),
        "lmh" => (vec!["low".into(), "medium".into(), "high".into()], Some(effort.into())),
        "custom" => {
            let names: Vec<String> = levels.iter().map(|l| l.trim().to_lowercase()).filter(|l| !l.is_empty()).collect();
            let fine = |l: &String| l.len() <= 24 && l.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c));
            if names.is_empty() || names.len() > 8 || !names.iter().all(fine) {
                anyhow::bail!("Name one to eight levels, letters, digits, - or _ only.");
            }
            (names, Some(custom_field(field)?))
        }
        _ => anyhow::bail!("Unknown thinking setting."),
    })
}

/// Fields a custom path may not overwrite: what OSCAR itself sends.
const RESERVED: &[&str] = &["model", "messages", "stream", "stream_options", "tools", "tool_choice", "max_tokens", "max_completion_tokens", "contents", "system", "systemInstruction", "input"];

/// A request field or dotted JSON path ("reasoning_effort", "chat_template_kwargs.thinking"),
/// stored as "field:<path>" so it never reads as one of the named parameters.
pub fn custom_field(field: &str) -> anyhow::Result<String> {
    let path = field.trim();
    let parts: Vec<&str> = path.split('.').collect();
    let fine = !path.is_empty()
        && path.len() <= 80
        && parts.len() <= 4
        && parts.iter().all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-'))
        && !RESERVED.contains(&parts[0]);
    if !fine {
        anyhow::bail!("Give the request field as a name or a dotted path, like reasoning_effort or chat_template_kwargs.thinking.");
    }
    Ok(format!("field:{path}"))
}

/// Puts a level at a custom path: on and off as true and false, anything else as its name.
pub fn set_field(body: &mut Value, path: &str, level: &str) {
    let value = match level {
        "on" => Value::Bool(true),
        "off" => Value::Bool(false),
        _ => Value::String(level.into()),
    };
    let mut at = body;
    let parts: Vec<&str> = path.split('.').collect();
    for part in &parts[..parts.len() - 1] {
        if !at[*part].is_object() {
            at[*part] = serde_json::json!({});
        }
        at = &mut at[*part];
    }
    at[parts[parts.len() - 1]] = value;
}

/// A level only guessed or read from a generic listing: the next model check sends it once.
pub fn unconfirmed(source: Option<&str>) -> bool {
    matches!(source, Some("guess" | "listed" | "unconfirmed"))
}

/// Whether a 200 shows thinking: thought text, or reasoning tokens anywhere in the usage.
pub fn thought_seen(usage: &Value) -> bool {
    fn tokens(v: &Value) -> bool {
        match v {
            Value::Object(m) => m.iter().any(|(k, v)| {
                let k = k.to_lowercase();
                ((k.contains("reasoning") || k.contains("thought") || k.contains("thinking")) && v.as_u64().is_some_and(|n| n > 0)) || tokens(v)
            }),
            _ => false,
        }
    }
    usage["thought"].as_str().is_some_and(|t| !t.trim().is_empty()) || tokens(usage)
}
