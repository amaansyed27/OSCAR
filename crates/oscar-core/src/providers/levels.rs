//! Which thinking levels a model takes and how they are sent, from what each provider's API
//! or docs actually say. In order: the provider's own listing, its documented per-model table,
//! a documented family rule. Nothing by name alone. A level a provider still refuses is learned
//! at request time (adapters::ThinkingRefused) and dropped.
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
