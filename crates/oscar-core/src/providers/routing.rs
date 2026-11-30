//! Decides what kind of work a turn needs and which models suit it.
use super::{Platform, Spec, Target};
use crate::{
    domain::{Fallback, SearchMode},
    text::{count, re},
};
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::Value;
pub const TASKS: &[&str] = &[
    "conversation",
    "knowledge questions",
    "complex reasoning",
    "mathematics",
    "programming",
    "research",
    "document analysis",
    "image analysis",
    "multi-step tasks",
];

pub fn ambiguous(text: &str, decision: &Decision) -> bool {
    decision.task == "conversation"
        && text.split_whitespace().count() >= 12
        && !re(r"(?i)^\s*(hi|hello|hey|rewrite|translate|summari[sz]e)\b").is_match(text)
}

pub fn classified(value: &Value, original: &Decision, search_mode: SearchMode) -> Result<Decision> {
    let task = value["task"]
        .as_str()
        .filter(|t| TASKS.contains(t))
        .ok_or_else(|| anyhow!("Invalid decision task."))?;
    let complex = value["complex"]
        .as_bool()
        .ok_or_else(|| anyhow!("Invalid complexity."))?;
    let search = value["search"]
        .as_bool()
        .ok_or_else(|| anyhow!("Invalid search decision."))?;
    Ok(Decision { task: task.into(), complex, search: search_mode == SearchMode::On || (search_mode != SearchMode::Off && (original.search || search)),
        vision: original.vision, reasoning: if complex {"high"} else {"low"}.into(),
        explanation: "Ambiguous request classified by a verified zero-price Decision Model; capability and spending rules remain enforced.".into() })
}
#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Decision {
    pub task: String,
    pub search: bool,
    pub complex: bool,
    pub vision: bool,
    pub reasoning: String,
    pub explanation: String,
}
pub fn decide(text: &str, search_mode: SearchMode, images: bool, documents: bool) -> Decision {
    let complex=re(r"(?i)\b(prove|derive|architecture|debug|multi.step|research|investigate|compare|analy[sz]e|mathematics|equation)\b").is_match(text);
    let current=re(r"(?i)\b(latest|today|current|news|recent|price|law|legal|medical|verify|look up|search|browse|research|new version|president|CEO|unfamiliar)\b").is_match(text);
    let trivial =
        re(r"(?i)^\s*(hi|hello|hey|rewrite|translate|summari[sz]e this|what is \d|calculate \d)\b")
            .is_match(text);
    let search =
        search_mode == SearchMode::On || (search_mode != SearchMode::Off && current && !trivial);
    let task = if images {
        "image analysis"
    } else if documents {
        "document analysis"
    } else if search {
        "research"
    } else if re(r"(?i)\b(code|function|program|debug|rust|javascript|python)\b").is_match(text) {
        "programming"
    } else if re(r"(?i)\b(prove|derive|mathematics|equation|calculate|integral)\b").is_match(text) {
        "mathematics"
    } else if re(r"(?i)\b(plan|multi.step|steps|schedule)\b").is_match(text) {
        "multi-step tasks"
    } else if complex {
        "complex reasoning"
    } else {
        "conversation"
    };
    Decision {
        task: task.into(),
        search,
        complex,
        vision: images,
        reasoning: if complex { "high" } else { "low" }.into(),
        explanation: if search {
            "Fresh or explicitly requested sources are needed."
        } else {
            "No separate decision-model request is necessary for this task."
        }
        .into(),
    }
}
pub fn rank(
    mut models: Vec<Spec>,
    mode: &str,
    decision: &Decision,
    input: usize,
    ceiling: Option<f64>,
) -> Result<Vec<Spec>> {
    models.retain(|m| {
        (!decision.vision || m.vision == Some(true))
            && m.context.is_some_and(|n| n >= input + 1024)
            && m.streaming != Some(false)
    });
    if mode == "free" {
        models.retain(|m| {
            m.free
                && m.free_verified_at
                    .is_some_and(|t| chrono::Utc::now().timestamp() - t < 86400)
                && m.input_price == Some(0.)
                && m.output_price == Some(0.)
        });
    }
    if mode == "efficient" {
        models.retain(|m| m.input_price.is_some() && m.output_price.is_some());
    }
    if let Some(max) = ceiling {
        models.retain(|m| estimate(m, input, 4000).is_some_and(|p| p <= max));
    }
    if mode == "super" {
        let quality = |m: &Spec| m.task_quality.get(&decision.task).copied().or(m.quality);
        models.retain(|m| quality(m).is_some());
        models.sort_by(|a, b| {
            quality(b)
                .partial_cmp(&quality(a))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    } else {
        models.sort_by(|a, b| {
            estimate(a, input, 4000)
                .unwrap_or(f64::MAX)
                .total_cmp(&estimate(b, input, 4000).unwrap_or(f64::MAX))
                .then_with(|| {
                    a.latency_ms
                        .unwrap_or(f64::MAX)
                        .total_cmp(&b.latency_ms.unwrap_or(f64::MAX))
                })
        });
    }
    if models.is_empty() {
        return Err(anyhow!(match mode{"free"=>"No free model that passed a live check fits this request. Run Check models in Settings → Models. Free mode never uses paid inference.","super"=>"No suitable model has recorded quality evidence. Choose a model yourself in the model picker.",_=>"No suitable model has known pricing and capabilities. Run Check models in Settings → Models, or choose a model yourself."}));
    }
    Ok(models)
}
pub fn estimate(m: &Spec, input: usize, output: usize) -> Option<f64> {
    Some((m.input_price? * input as f64 + m.output_price? * output as f64) / 1_000_000.)
}
pub fn select_reasoning(spec: &Spec, choice: &str, decision: &Decision) -> Result<Option<String>> {
    if choice == "auto" || choice.is_empty() {
        return Ok(spec
            .reasoning
            .iter()
            .find(|s| *s == &decision.reasoning)
            .cloned());
    }
    if !spec.reasoning.iter().any(|s| s == choice) {
        return Err(anyhow!(
            "That reasoning level is not supported by the selected model."
        ));
    }
    Ok(Some(choice.into()))
}

/// A waterfall's Off, Auto or Deep, in each model's own levels. Off is the least thinking
/// the model allows (some always think); Deep is its highest. Auto keeps a level the owner
/// set on that step, or lets the message decide. A model with no levels gets none.
pub fn waterfall_reasoning(
    spec: &Spec,
    mode: &str,
    own: Option<&str>,
    decision: &Decision,
) -> Option<String> {
    let has = |l: &str| spec.reasoning.iter().any(|s| s == l);
    let pick = |order: &[&str]| order.iter().find(|l| has(l)).map(|l| l.to_string());
    match mode {
        "off" => {
            pick(&["none", "off", "minimal", "low"]).or_else(|| spec.reasoning.first().cloned())
        }
        "deep" => pick(&["high", "xhigh", "max"]).or_else(|| spec.reasoning.last().cloned()),
        _ => match own {
            Some(l) if has(l) => Some(l.into()),
            _ => spec
                .reasoning
                .iter()
                .find(|s| *s == &decision.reasoning)
                .cloned(),
        },
    }
}

/// Providers that cannot charge an account without a payment method. On these, a free
/// account is free whatever the list price says. Others can bill a key that holds credit.
/// The context the live check uses; a model that passed it can read at least this much.
pub const PROVEN_CONTEXT: usize = 8192;

// Ollama Cloud left this list on 2026-11-27: its free plan is now pay-as-you-go with a $0
// allowance, so only a known zero price counts as free there.
const CANNOT_BILL_FREE_ACCOUNTS: [&str; 3] = ["groq", "gemini", "nvidia"];

pub fn bills_free_accounts(provider: &str) -> bool {
    !CANNOT_BILL_FREE_ACCOUNTS.contains(&provider)
}

impl Platform {
    /// Whether this model costs nothing through the owner's keys.
    pub fn free_here(&self, spec: &Spec) -> bool {
        if spec.input_price == Some(0.) && spec.output_price == Some(0.) {
            return true;
        }
        // Both prices known and zero returned above. Anything else on a provider that can
        // bill a free account, priced or unknown, may cost money.
        let free_key = self
            .free_credentials(&spec.provider)
            .is_ok_and(|k| !k.is_empty());
        free_key && !bills_free_accounts(&spec.provider)
    }
    /// The model as it costs through a key on a free account. On a provider that can bill
    /// free accounts, only a known price of zero is free; a priced or unpriced model is not.
    fn on_account(&self, mut spec: Spec, chosen: Option<&str>) -> Result<(Spec, Option<String>)> {
        let zero = spec.input_price == Some(0.) && spec.output_price == Some(0.);
        let free = self.free_credentials(&spec.provider)?;
        let key = free
            .into_iter()
            .filter(|id| chosen.is_none_or(|c| c == id))
            .find(|id| self.credential(&spec.provider, Some(id)).is_ok());
        let charged = !zero && bills_free_accounts(&spec.provider);
        if let (Some(key), false) = (key, charged) {
            spec.input_price = Some(0.);
            spec.output_price = Some(0.);
            spec.free = true;
            spec.free_verified_at = Some(chrono::Utc::now().timestamp());
            return Ok((spec, Some(key)));
        }
        Ok((spec, chosen.map(String::from)))
    }
    /// Free models the owner lets read personal conversation, best first. The model used
    /// for conversation comes last so background work does not spend its limits.
    pub fn background_targets(&self) -> Result<Vec<Target>> {
        let settings = self.store().settings();
        let mut targets = vec![];
        for m in self.models(None)? {
            let allowed = m.enabled
                && m.spec.context.is_some_and(|c| c >= 16_000)
                && (settings.background_allows(&m.spec.provider) || m.spec.provider == "fixture");
            if !allowed || !settings.background_models {
                continue;
            }
            let provider = self.provider(&m.spec.provider)?;
            let (spec, credential) = self.on_account(m.spec, None)?;
            let fresh = spec
                .free_verified_at
                .is_some_and(|t| chrono::Utc::now().timestamp() - t < 86400);
            if !spec.free
                || !fresh
                || !provider.enabled
                || !provider.protocol.converses()
                || self
                    .credential(&spec.provider, credential.as_deref())
                    .is_err()
            {
                continue;
            }
            // A model resting on this key would only be refused again.
            if credential
                .as_deref()
                .is_some_and(|id| self.limit_left(id, &spec.model).is_some())
            {
                continue;
            }
            let reasoning = spec.reasoning.iter().find(|l| *l == "low").cloned();
            targets.push(Target {
                spec,
                provider,
                credential,
                reasoning,
                private: true,
            });
        }
        targets.sort_by(|a, b| {
            let rank = |t: &Target| {
                (
                    t.spec.structured != Some(true),
                    t.spec.id == settings.model,
                    t.spec.latency_ms.unwrap_or(f64::MAX) as i64,
                )
            };
            rank(a).cmp(&rank(b))
        });
        if targets.is_empty() {
            return Err(anyhow!(
                "No approved free model is available for background work."
            ));
        }
        Ok(targets)
    }
    /// Every model that may answer, in the order to try them.
    pub fn targets(
        &self,
        selection: &str,
        text: &str,
        vision: bool,
        documents: bool,
        decided: Option<Decision>,
    ) -> Result<(Vec<Target>, Decision)> {
        let settings = self.store().settings();
        let decision =
            decided.unwrap_or_else(|| decide(text, settings.search_mode, vision, documents));
        let automatic = selection.strip_prefix("auto:");
        let mut chosen: Vec<(Spec, Option<Fallback>)> = vec![];
        if let Some(mode) = automatic {
            // Automatic choices draw on models that answered a live check. Until any model
            // has (a new install, or before the first check finishes), they draw on the
            // enabled models with a key instead, so OSCAR answers out of the box; the mode's
            // own rules, such as free mode's zero price, still apply.
            let none_checked = !self.checked_any();
            let mut specs = vec![];
            for m in self.models(None)? {
                let ready = m.enabled
                    && (none_checked || self.verified(&m.spec.id))
                    && self.credential(&m.spec.provider, None).is_ok();
                if ready || (m.enabled && m.spec.provider == "fixture") {
                    specs.push(self.on_account(m.spec, None)?.0);
                }
            }
            let ranked = rank(
                specs,
                mode,
                &decision,
                count(text) + 1024,
                settings.ceiling(),
            )?;
            chosen.extend(ranked.into_iter().map(|s| (s, None)));
        } else {
            let mut unavailable = None;
            let steps = match selection.strip_prefix("waterfall:") {
                Some(id) => settings
                    .waterfall_profiles
                    .iter()
                    .find(|p| p.id == id)
                    .ok_or_else(|| anyhow!("This waterfall no longer exists."))?
                    .models
                    .clone(),
                // A chosen model answers alone; falling back is what a waterfall is for.
                None => {
                    match self.spec(selection) {
                        Ok(spec) => chosen.push((spec, None)),
                        Err(e) => unavailable = Some(e),
                    }
                    vec![]
                }
            };
            for step in steps.into_iter().filter(|f| f.enabled) {
                let Ok(spec) = self.spec(&step.model) else {
                    continue;
                };
                match chosen.iter_mut().find(|(s, _)| s.id == spec.id) {
                    Some((_, preference)) => {
                        preference.get_or_insert(step);
                    }
                    None => chosen.push((spec, Some(step))),
                }
            }
            if let (true, Some(e)) = (chosen.is_empty(), unavailable) {
                return Err(e);
            }
        }
        let mut targets = vec![];
        let mut unchecked = None;
        for (mut spec, step) in chosen {
            // Some listings (NVIDIA, Ollama, Z.ai) publish no context size. A model that
            // answered the live check did so within PROVEN_CONTEXT tokens, so that much is known.
            if spec.context.is_none() {
                if self.verified(&spec.id) {
                    spec.context = Some(PROVEN_CONTEXT);
                } else {
                    unchecked.get_or_insert_with(|| spec.name.clone());
                }
            }
            let usable = spec.context.is_some()
                && spec.streaming != Some(false)
                && (!vision || spec.vision == Some(true));
            let provider = self.provider(&spec.provider)?;
            if !usable || !provider.enabled || !provider.protocol.converses() {
                continue;
            }
            let credential = step
                .as_ref()
                .and_then(|s| s.credential.clone())
                .filter(|c| !c.is_empty());
            let (spec, credential) = self.on_account(spec, credential.as_deref())?;
            if self
                .credential(&spec.provider, credential.as_deref())
                .is_err()
            {
                continue;
            }
            let reasoning = if step.is_none() && automatic.is_none() {
                select_reasoning(&spec, &settings.reasoning, &decision)?
            } else {
                let own = step.as_ref().and_then(|s| s.reasoning.as_deref());
                waterfall_reasoning(&spec, &settings.waterfall_thinking, own, &decision)
            };
            targets.push(Target {
                reasoning,
                spec,
                provider,
                credential,
                private: false,
            });
        }
        if targets.is_empty() {
            return Err(match (vision, unchecked) {
                (true, _) => anyhow!("None of the chosen models can see images. Pick a model marked \"sees images\" in the model list."),
                (false, Some(name)) => anyhow!("{name} hasn't been checked yet, so OSCAR doesn't know how much it can read. Run Check models in Settings → Models, or pick a checked model."),
                (false, None) => anyhow!("No chosen model is available right now. Check its key in Settings → Providers and keys, or pick another model."),
            });
        }
        targets.truncate(8);
        Ok((targets, decision))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_search_for_trivial() {
        assert!(!decide("Hello", SearchMode::Auto, false, false).search);
        assert!(decide("latest Rust API", SearchMode::Auto, false, false).search);
        assert!(!decide("latest prices", SearchMode::Off, false, false).search);
    }
    #[test]
    fn unknown_is_not_free() {
        let mut m = Spec::manual("x", "x");
        m.context = Some(10000);
        assert!(rank(
            vec![m.clone()],
            "free",
            &decide("hello", SearchMode::Auto, false, false),
            100,
            None
        )
        .is_err());
        m.free = true;
        m.free_verified_at = Some(chrono::Utc::now().timestamp());
        m.input_price = Some(0.);
        m.output_price = Some(0.);
        assert!(rank(
            vec![m],
            "free",
            &decide("hello", SearchMode::Auto, false, false),
            100,
            None
        )
        .is_ok());
    }
}
