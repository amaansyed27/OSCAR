//! Decides what kind of work a turn needs and which models suit it.
use super::{Platform, Spec, Target};
use crate::{
    domain::{Fallback, SearchMode},
    text::{count, re},
};
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use rusqlite::params;
use serde_json::{json, Value};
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
        // A score the owner recorded wins; otherwise what the model's own listing shows.
        let quality = |m: &Spec| Some(m.task_quality.get(&decision.task).copied().or(m.quality).unwrap_or_else(|| estimated_quality(m)));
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
        return Err(anyhow!(match mode{"free"=>"No free model that passed a live check fits this request. Run Check models in Settings → Models. Free mode never uses paid inference.","super"=>"No model with a key can take this request. Add a provider in Settings → Providers and keys, or choose a model yourself.",_=>"No suitable model has known pricing and capabilities. Run Check models in Settings → Models, or choose a model yourself."}));
    }
    Ok(models)
}
/// How capable a model probably is, 0–100, from what its listing shows: its size in the name
/// (120b, 1t; an "a12b" active size is ignored), its tier words, reasoning, tools and context.
/// Only used to order Super when no score is recorded.
pub fn estimated_quality(m: &Spec) -> f64 {
    let name = m.model.to_lowercase();
    let size = re(r"(?:^|[^a-z0-9.])(\d+(?:\.\d+)?)([bt])\b")
        .captures_iter(&name)
        .filter_map(|c| c[1].parse::<f64>().ok().map(|n| if &c[2] == "t" { n * 1000. } else { n }))
        .fold(None, |best: Option<f64>, n| Some(best.map_or(n, |b| b.max(n))));
    let mut score = match size {
        Some(b) => (b.max(1.).log2() * 6.).min(60.),
        None => 36., // about a 64b model when the name doesn't say
    };
    if re(r"\b(pro|large|ultra|max|opus|plus)\b").is_match(&name) {
        score += 8.;
    }
    if re(r"\b(mini|nano|lite|small|tiny|flash|haiku|guard|embed)\b").is_match(&name) {
        score -= 8.;
    }
    if !m.reasoning.is_empty() {
        score += 10.;
    }
    if m.tools == Some(true) {
        score += 5.;
    }
    if m.context.is_some_and(|c| c >= 128_000) {
        score += 5.;
    }
    score.clamp(0., 100.)
}
pub fn estimate(m: &Spec, input: usize, output: usize) -> Option<f64> {
    Some((m.input_price? * input as f64 + m.output_price? * output as f64) / 1_000_000.)
}
/// Thinking levels on one scale, lowest first, by the names providers use. A name not here
/// is placed by the first of these words it contains ("reasoning-high" is high).
const SCALE: [(&str, u8); 13] = [
    ("none", 0), ("off", 0), ("minimal", 1), ("low", 2), ("light", 2), ("default", 3),
    ("medium", 3), ("auto", 3), ("high", 4), ("deep", 4), ("xhigh", 5), ("max", 5), ("extended", 5),
];
fn step_of(level: &str) -> Option<u8> {
    let level = level.to_lowercase();
    if let Some((_, n)) = SCALE.iter().find(|(name, _)| *name == level) {
        return Some(*n);
    }
    // Longer words first, so "xhigh" is not read as "high" nor "minimal" as "min".
    let mut words = SCALE;
    words.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    words.iter().find(|(name, _)| level.contains(name)).map(|(_, n)| *n)
}
/// The model's level nearest to `wanted` on the scale (the lower one on a tie). A wanted
/// level off the scale counts as medium; a model whose names are all off it gets its usual one.
pub fn nearest_level(spec: &Spec, wanted: &str) -> Option<String> {
    let target = step_of(wanted).unwrap_or(3) as i16;
    spec.reasoning
        .iter()
        .filter_map(|l| Some((l, step_of(l)? as i16)))
        .min_by_key(|(_, n)| ((n - target).abs(), *n))
        .map(|(l, _)| l.clone())
        .or_else(|| usual_level(spec))
}
/// The level to use when the saved one isn't offered: medium, default or low, else the
/// first (the picker's own choice). None for a model with no levels.
pub fn usual_level(spec: &Spec) -> Option<String> {
    let has = |l: &str| spec.reasoning.iter().any(|s| s == l);
    ["medium", "default", "low"]
        .into_iter()
        .find(|l| has(l))
        .map(String::from)
        .or_else(|| spec.reasoning.first().cloned())
}
/// The level a model picked by hand is sent. "auto" maps the message's own level onto the
/// model's; a saved level the model doesn't offer (left from another model, or its levels
/// changed) falls back to its usual one: a turn never fails over this.
pub fn select_reasoning(spec: &Spec, choice: &str, decision: &Decision) -> Option<String> {
    if spec.reasoning.is_empty() {
        return None;
    }
    if choice == "auto" || choice.is_empty() {
        return nearest_level(spec, &decision.reasoning);
    }
    if spec.reasoning.iter().any(|s| s == choice) {
        return Some(choice.into());
    }
    usual_level(spec)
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
            _ if spec.reasoning.is_empty() => None,
            _ => nearest_level(spec, &decision.reasoning),
        },
    }
}

/// Providers that cannot charge an account without a payment method. On these, a free
/// account is free whatever the list price says. Others can bill a key that holds credit.
/// The context the live check uses; a model that passed it can read at least this much.
pub const PROVEN_CONTEXT: usize = 8192;

// Ollama Cloud left this list on 2026-11-27: its free plan is now pay-as-you-go with a $0
// allowance, so only a known zero price counts as free there.
// Cloudflare joined on 2026-12-03: on the Workers Free plan, use past the daily neurons
// "will fail with an error"; only Workers Paid is charged (workers-ai/platform/pricing,
// dateModified 2026-11-18).
// The relays give free accounts a daily allowance and bill only bought credit (owner, 2026-12-04).
const CANNOT_BILL_FREE_ACCOUNTS: [&str; 8] = ["groq", "gemini", "nvidia", "cloudflare", "moonmath", "apinex", "orcarouter", "infron"];

/// A model whose id or name says it is free: "…:free", "…-free", "free/…", "(Free)".
pub fn marked_free(spec: &Spec) -> bool {
    let id = spec.model.to_lowercase();
    id.ends_with(":free") || id.ends_with("-free") || id.starts_with("free/") || id.contains("/free/") || spec.name.to_lowercase().contains("(free)")
}

pub fn bills_free_accounts(provider: &str) -> bool {
    !CANNOT_BILL_FREE_ACCOUNTS.contains(&provider)
}

impl Platform {
    /// Whether a priced or unpriced model here could charge a free-account key: the owner's own
    /// answer for this provider ("Never bills my free key"), else the built-in list.
    pub fn bills_free(&self, provider: &str) -> bool {
        match self.store().get(&format!("never_bills:{provider}"), "").as_str() {
            "1" => false,
            "0" => true,
            _ => bills_free_accounts(provider),
        }
    }
    pub fn set_never_bills(&self, provider: &str, on: bool) -> Result<()> {
        self.provider(provider)?;
        self.store().set(&format!("never_bills:{provider}"), if on { "1" } else { "0" })
    }
}

/// How a model has done in OSCAR's own requests: from the usage ledger, the last 7 days.
#[derive(Clone, Debug, Default, Serialize)]
pub struct Outcome {
    /// Requests that reached a verdict (rate limits are not a verdict on the model).
    pub tries: i64,
    /// Requests that came back with an answer.
    pub answered: i64,
    /// Failures in a row today, newest first, before any answer.
    pub failed_in_a_row: i64,
}

/// Which free providers answer best in real use, best first. Groq first for the models it
/// serves, then Cloudflare, then OpenRouter's :free. NVIDIA NIM answered poorly in the
/// owner's real use (2026-12-01), so it is last and never the first pick while others fit.
pub fn provider_tier(provider: &str) -> u8 {
    match provider {
        "fixture" | "groq" => 0,
        "cloudflare" => 1,
        "openrouter" => 2,
        "nvidia" => 9,
        _ => 5,
    }
}

/// A free model that failed twice in a row today rests for the rest of the day.
pub const FAILS_TO_REST: i64 = 2;

/// Orders free models by real outcomes: models resting today are dropped (and named), then
/// models that mostly fail go last, then provider preference, success rate and latency.
pub fn order_free(models: Vec<Spec>, outcomes: &std::collections::HashMap<String, Outcome>) -> (Vec<Spec>, Vec<Spec>) {
    let (rested, mut kept): (Vec<Spec>, Vec<Spec>) = models
        .into_iter()
        .partition(|m| outcomes.get(&m.id).is_some_and(|o| o.failed_in_a_row >= FAILS_TO_REST));
    let rate = |m: &Spec| outcomes.get(&m.id).filter(|o| o.tries > 0).map_or(0.75, |o| o.answered as f64 / o.tries as f64);
    let poor = |m: &Spec| outcomes.get(&m.id).is_some_and(|o| o.tries >= 3 && o.answered * 2 < o.tries);
    kept.sort_by(|a, b| {
        (poor(a), provider_tier(&a.provider))
            .cmp(&(poor(b), provider_tier(&b.provider)))
            .then_with(|| rate(b).total_cmp(&rate(a)))
            .then_with(|| a.latency_ms.unwrap_or(f64::MAX).total_cmp(&b.latency_ms.unwrap_or(f64::MAX)))
    });
    (kept, rested)
}

/// Why Auto Free put this model first, in a few words.
pub fn free_reason(top: &Spec, outcome: Option<&Outcome>, rested: usize) -> String {
    let provider = match top.provider.as_str() {
        "groq" => "Groq comes first for free models",
        "cloudflare" => "Cloudflare, as Groq has nothing that fits",
        "openrouter" => "OpenRouter free, as Groq and Cloudflare have nothing that fits",
        "nvidia" => "NVIDIA, as nothing else fits",
        _ => "the best free model that fits",
    };
    let mut why = provider.to_owned();
    match outcome.filter(|o| o.tries > 0) {
        Some(o) => why.push_str(&format!(" · answered {} of {} this week", o.answered, o.tries)),
        None => why.push_str(" · not used yet"),
    }
    if let Some(ms) = top.latency_ms {
        why.push_str(&format!(" · {:.1} s at its check", ms / 1000.));
    }
    if rested > 0 {
        why.push_str(&format!(" · {rested} resting today after failing twice"));
    }
    why
}

impl Platform {
    /// A model picked by hand keeps a level it offers: a saved level it doesn't (its levels
    /// changed after a check) becomes its usual one. "auto" and waterfalls are left alone.
    pub fn heal_reasoning(&self) -> Result<Option<String>> {
        let settings = self.store().settings();
        if settings.reasoning == "auto" || settings.model.starts_with("auto:") || settings.model.starts_with("waterfall:") {
            return Ok(None);
        }
        let Ok(spec) = self.spec(&settings.model) else {
            return Ok(None);
        };
        if spec.reasoning.is_empty() || spec.reasoning.contains(&settings.reasoning) {
            return Ok(None);
        }
        let level = usual_level(&spec);
        if let Some(level) = &level {
            self.store().set("reasoning", level)?;
        }
        Ok(level)
    }
    /// Each model's real outcomes from the usage ledger. A reply still streaming is not
    /// counted, nor are the check's own probes (a vision probe refused is not a failed chat).
    pub fn outcomes(&self) -> std::collections::HashMap<String, Outcome> {
        let now = chrono::Utc::now().timestamp();
        let (today, _) = super::limits::day_and_month_start();
        let rows: Vec<(String, i64, i64, i64)> = self
            .store()
            .rows(
                "SELECT l.model,l.at,l.status,l.output FROM usage_ledger l WHERE l.at>=?1 AND l.status!=429 AND NOT (l.status<400 AND l.output=0 AND l.at>?2) AND NOT EXISTS (SELECT 1 FROM model_checks c WHERE c.model=l.model AND l.at BETWEEN c.checked-180 AND c.checked) ORDER BY l.model, l.at DESC, l.id DESC",
                params![now - 7 * 86_400, now - 120],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .unwrap_or_default();
        let mut out: std::collections::HashMap<String, Outcome> = Default::default();
        let mut streak_over: std::collections::HashSet<String> = Default::default();
        for (model, at, status, output) in rows {
            let answered = status < 400 && output > 0;
            let o = out.entry(model.clone()).or_default();
            o.tries += 1;
            o.answered += answered as i64;
            if !streak_over.contains(&model) {
                if answered || at < today {
                    streak_over.insert(model);
                } else {
                    o.failed_in_a_row += 1;
                }
            }
        }
        out
    }
    /// What Auto Free would pick now, and why, for Settings → Models.
    pub fn auto_free(&self) -> Result<Value> {
        let outcomes = self.outcomes();
        let kept = self.kept_from_waterfalls()?;
        let free: Vec<Spec> = self
            .models(None)?
            .into_iter()
            .filter(|m| !kept.contains(&m.spec.provider))
            .filter(|m| m.enabled && m.verified && self.credential(&m.spec.provider, None).is_ok())
            .map(|m| self.on_account(m.spec, None).map(|s| s.0))
            .collect::<Result<_>>()?;
        let free: Vec<Spec> = free.into_iter().filter(|m| m.free && m.input_price == Some(0.) && m.output_price == Some(0.)).collect();
        let (order, rested) = order_free(free, &outcomes);
        let Some(top) = order.first() else {
            return Ok(json!({"pick": null, "reason": "No free model has answered a check on your keys yet.", "next": [], "resting": rested.iter().map(|m| &m.name).collect::<Vec<_>>()}));
        };
        Ok(json!({
            "pick": {"id": top.id, "name": top.name, "provider": top.provider},
            "reason": free_reason(top, outcomes.get(&top.id), rested.len()),
            "next": order.iter().skip(1).take(3).map(|m| json!({"id": m.id, "name": m.name, "provider": m.provider})).collect::<Vec<_>>(),
            "resting": rested.iter().map(|m| &m.name).collect::<Vec<_>>(),
        }))
    }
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
        free_key && !self.may_charge(spec)
    }
    /// Whether a model not priced at zero could cost money through a free-account key: on a
    /// provider that can bill one, yes; on a relay, which lists free and paid (credit) models
    /// side by side, unless its id or name marks it free.
    fn may_charge(&self, spec: &Spec) -> bool {
        if spec.input_price == Some(0.) && spec.output_price == Some(0.) {
            return false;
        }
        if self.bills_free(&spec.provider) {
            return true;
        }
        let relay = self.provider(&spec.provider).is_ok_and(|p| p.is_relay());
        relay && !marked_free(spec)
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
        let charged = !zero && self.may_charge(&spec);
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
                || !self.private_allowed(&spec.id)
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
        crate::trace::chosen(selection);
        let automatic = selection.strip_prefix("auto:");
        let mut chosen: Vec<(Spec, Option<Fallback>)> = vec![];
        if let Some(mode) = automatic {
            // Automatic choices follow whatever providers have keys. Models that answered a
            // live check come first. A provider with no checked model yet (just added, or its
            // first check still running) takes part with its unchecked models after them, so
            // a new provider works at once. Each mode's own rules, such as free mode's zero
            // price, apply to both.
            let proven = self.proven_providers();
            let (mut checked, mut unchecked) = (vec![], vec![]);
            // Relays the owner hasn't let in stay out; picking one by hand still works.
            let kept = self.kept_from_waterfalls()?;
            for m in self.models(None)? {
                if !m.enabled || kept.contains(&m.spec.provider) {
                    continue;
                }
                if m.spec.provider == "fixture" || (self.verified(&m.spec.id) && self.credential(&m.spec.provider, None).is_ok()) {
                    checked.push(self.on_account(m.spec, None)?.0);
                } else if !proven.contains(&m.spec.provider)
                    && m.spec.kind.as_deref().is_none_or(|k| k == "chat")
                    && super::checks::looks_like_chat(&m.spec)
                    && self.credential(&m.spec.provider, None).is_ok()
                {
                    unchecked.push(self.on_account(m.spec, None)?.0);
                }
            }
            let input = count(text) + 1024;
            let mut first = rank(checked, mode, &decision, input, settings.ceiling());
            let mut more = rank(unchecked, mode, &decision, input, settings.ceiling());
            if mode == "free" {
                // Free models in the order they answer real chats, not the order they list.
                let outcomes = self.outcomes();
                for list in [&mut first, &mut more] {
                    if let Ok(models) = list {
                        *models = order_free(std::mem::take(models), &outcomes).0;
                    }
                }
            }
            let ranked = match (first, more) {
                (Ok(mut a), Ok(b)) => (a.extend(b), a).1,
                (Ok(a), Err(_)) | (Err(_), Ok(a)) => a,
                (Err(e), Err(_)) => return Err(e),
            };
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
            let (asked, reasoning) = if step.is_none() && automatic.is_none() {
                (settings.reasoning.clone(), select_reasoning(&spec, &settings.reasoning, &decision))
            } else {
                let own = step.as_ref().and_then(|s| s.reasoning.as_deref());
                let asked = match (settings.waterfall_thinking.as_str(), own) {
                    ("auto", Some(own)) => own.to_owned(),
                    ("auto", None) => format!("auto ({})", decision.reasoning),
                    (mode, _) => mode.to_owned(),
                };
                (asked, waterfall_reasoning(&spec, &settings.waterfall_thinking, own, &decision))
            };
            crate::trace::target(&spec.id, &asked, reasoning.as_deref());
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
    fn estimated_quality_orders_by_what_the_listing_shows() {
        let spec = |model: &str| -> Spec {
            serde_json::from_value(serde_json::json!({"id": model, "provider": "t", "model": model, "name": model, "context": null, "output": null, "vision": null, "tools": null, "structured": null, "streaming": null, "reasoning": [], "reasoning_parameter": null, "input_price": null, "output_price": null, "free": false, "quality": null, "evidence": ""})).unwrap()
        };
        let q = |model: &str| estimated_quality(&spec(model));
        assert!(q("openai/gpt-oss-120b") > q("openai/gpt-oss-20b"));
        assert!(q("kimi-k2-1t-instruct") > q("openai/gpt-oss-120b"));
        assert!(q("qwen3-235b-a22b") > q("qwen3-32b"), "the active size is not the model's size");
        assert!(q("gemini-pro") > q("gemini-flash-lite"));
        let mut thinking = spec("llama-70b");
        thinking.reasoning = vec!["effort".into()];
        assert!(estimated_quality(&thinking) > q("llama-70b"));
    }
    #[test]
    fn speech_image_and_embedding_models_are_not_taken_for_chat() {
        let spec = |model: &str| -> Spec {
            serde_json::from_value(serde_json::json!({"id": model, "provider": "t", "model": model, "name": model, "context": null, "output": null, "vision": null, "tools": null, "structured": null, "streaming": null, "reasoning": [], "reasoning_parameter": null, "input_price": null, "output_price": null, "free": false, "quality": null, "evidence": ""})).unwrap()
        };
        use crate::providers::checks::looks_like_chat;
        for not in ["gemini-2.5-flash-preview-tts", "nvidia/nv-embedqa-mistral-7b-v2", "meta-llama/llama-prompt-guard-2-86m", "gemini-3-pro-image-banana", "nvidia/nvclip"] {
            assert!(!looks_like_chat(&spec(not)), "{not}");
        }
        for chat in ["openai/gpt-oss-safeguard-20b", "gemini-3.5-flash", "mistralai/mistral-large-4-1t-a52b"] {
            assert!(looks_like_chat(&spec(chat)), "{chat}");
        }
    }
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
