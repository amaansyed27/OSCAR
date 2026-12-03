//! One turn's trace, kept on this PC for triage: every model call (provider, model, key slot
//! label, timing, status, rate-limit headers, tokens), waits, tools, recalled memories and
//! errors. Never a key, never message text. Format "version": 1; add fields, never rename.
use serde::Serialize;
use serde_json::{json, Value};
use std::{
    future::Future,
    sync::{Arc, Mutex},
    time::Instant,
};

tokio::task_local! {
    static CURRENT: Recorder;
}

#[derive(Clone)]
pub struct Recorder(Arc<Mutex<Trace>>, Instant);

#[derive(Debug, Default, Serialize)]
pub struct Trace {
    pub version: u8,
    pub started: String,
    pub ms: u64,
    pub outcome: String,
    /// What the owner chose: a model id, a waterfall or an automatic mode.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub chosen: String,
    /// Each model that may answer, with the thinking level asked for and the one it is sent.
    pub targets: Vec<Value>,
    pub calls: Vec<Call>,
    pub waits: Vec<Value>,
    pub tools: Vec<Value>,
    pub memories: Vec<i64>,
    /// Estimated prompt tokens by part (system, tools, memories, history, input): chars / 4.
    pub parts: Value,
    pub errors: Vec<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct Call {
    pub provider: String,
    pub model: String,
    /// The key slot's label (an environment variable name or a saved key's id), never the key.
    pub key: String,
    pub start_ms: u64,
    pub end_ms: Option<u64>,
    pub status: u16,
    /// x-ratelimit-* and retry-after, as the provider sent them.
    pub limits: Value,
    /// Tokens as the provider reported them, with cached tokens when it says.
    pub usage: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip)]
    row: i64,
}

impl Recorder {
    fn now(&self) -> u64 {
        self.1.elapsed().as_millis() as u64
    }
}

/// Runs `f` with a fresh trace; returns its output and the trace.
pub async fn record<F: Future>(f: F) -> (F::Output, Trace) {
    let recorder = Recorder(
        Arc::new(Mutex::new(Trace {
            version: 1,
            started: chrono::Utc::now().to_rfc3339(),
            ..Default::default()
        })),
        Instant::now(),
    );
    let out = CURRENT.scope(recorder.clone(), f).await;
    let ms = recorder.now();
    let mut trace = std::mem::take(&mut *recorder.0.lock().unwrap());
    trace.ms = ms;
    (out, trace)
}

fn with(f: impl FnOnce(&mut Trace, u64)) {
    let _ = CURRENT.try_with(|r| {
        let now = r.now();
        f(&mut r.0.lock().unwrap(), now)
    });
}

/// Milliseconds since the turn began, when a trace is being recorded.
pub fn now() -> Option<u64> {
    CURRENT.try_with(|r| r.now()).ok()
}

/// A model request sent at `sent` (from `now`) got its status line back.
pub fn call(row: i64, sent: Option<u64>, provider: &str, model: &str, key: &str, status: u16, headers: &reqwest::header::HeaderMap) {
    let limits: serde_json::Map<String, Value> = headers
        .iter()
        .filter(|(n, _)| n.as_str().starts_with("x-ratelimit-") || n.as_str() == "retry-after")
        .filter_map(|(n, v)| Some((n.as_str().to_owned(), json!(v.to_str().ok()?))))
        .collect();
    with(|t, now| {
        t.calls.push(Call {
            provider: provider.into(),
            model: model.into(),
            key: key.into(),
            start_ms: sent.unwrap_or(now),
            status,
            limits: Value::Object(limits),
            row,
            ..Default::default()
        })
    });
}

/// The request's answer finished, with the provider's token counts if it sent them.
pub fn done(row: i64, usage: &Value) {
    with(|t, now| {
        if let Some(c) = t.calls.iter_mut().rev().find(|c| c.row == row) {
            c.end_ms = Some(now);
            c.usage = usage.clone();
        }
    });
}

/// The request failed: the provider's error body, redacted.
pub fn failed(row: i64, error: &str) {
    with(|t, now| {
        if let Some(c) = t.calls.iter_mut().rev().find(|c| c.row == row) {
            c.end_ms = Some(now);
            c.error = Some(redact(error));
        }
    });
}

/// What answers this turn, as chosen, before any call.
pub fn chosen(selection: &str) {
    with(|t, _| t.chosen = selection.into());
}

/// A model that may answer: the level asked for and the one it is sent (none: no level).
pub fn target(model: &str, asked: &str, used: Option<&str>) {
    let row = json!({"model": model, "asked": asked, "used": used});
    with(|t, _| {
        if !t.targets.contains(&row) {
            t.targets.push(row)
        }
    });
}

/// The provider refused this thinking level for the model; it is asked again without one.
pub fn refused(model: &str, level: &str) {
    with(|t, _| t.targets.push(json!({"model": model, "asked": level, "used": null, "refused": true})));
}

pub fn wait(provider: &str, seconds: u64) {
    with(|t, now| t.waits.push(json!({"provider": provider, "seconds": seconds, "at_ms": now})));
}

pub fn tool(name: &str, ms: i64, ok: bool) {
    with(|t, now| t.tools.push(json!({"tool": name, "ms": ms, "ok": ok, "end_ms": now})));
}

pub fn memories(ids: &[i64]) {
    with(|t, _| {
        for id in ids {
            if !t.memories.contains(id) {
                t.memories.push(*id);
            }
        }
    });
}

/// One part of the prompt, in estimated tokens.
pub fn part(name: &str, tokens: usize) {
    with(|t, _| {
        if !t.parts.is_object() {
            t.parts = json!({"estimated": "chars / 4"});
        }
        t.parts[name] = json!(tokens);
    });
}

/// Masks anything shaped like a key, token or account id.
pub fn redact(text: &str) -> String {
    let text = crate::text::truncate(text, 2000);
    crate::text::re(r"(?i)\b(?:sk|gsk|pk|rk|xai|hf|ghp|nvapi|csk|AIza)[-_][A-Za-z0-9_\-]{8,}|\bbearer\s+[A-Za-z0-9._\-]{8,}|\b(?:org|user|proj|acct)_[A-Za-z0-9]{6,}|\b[A-Za-z0-9_\-]{40,}\b")
        .replace_all(&text, "[redacted]")
        .into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn redacts_keys_and_accounts() {
        let said = redact("Rate limit reached for model `qwen` in organization `org_01abcdefgh` on tokens per day (TPD). key gsk_abcdefghijklmnop Bearer abc.def.ghijkl");
        assert!(!said.contains("org_01abcdefgh") && !said.contains("gsk_abc") && !said.contains("abc.def"), "{said}");
        assert!(said.contains("tokens per day (TPD)"), "{said}");
    }
}
