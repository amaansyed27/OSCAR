//! Text helpers shared by storage, retrieval and grounding.
use regex::Regex;
use std::{
    collections::{HashMap, HashSet},
    sync::{OnceLock, RwLock},
};

static TOKENIZER: OnceLock<tiktoken_rs::CoreBPE> = OnceLock::new();

/// Tokens in `text`. Used for packing; providers report their own usage.
pub fn count(text: &str) -> usize {
    TOKENIZER
        .get_or_init(|| tiktoken_rs::o200k_harmony().expect("embedded tokenizer"))
        .encode_ordinary(text)
        .len()
}

/// A compiled pattern, cached.
pub fn re(pattern: &str) -> Regex {
    static CACHE: OnceLock<RwLock<HashMap<String, Regex>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(regex) = cache.read().unwrap().get(pattern) {
        return regex.clone();
    }
    let regex = Regex::new(pattern).expect("validated regex");
    let mut map = cache.write().unwrap();
    if map.len() >= 256 {
        map.clear();
    }
    map.insert(pattern.to_owned(), regex.clone());
    regex
}

pub fn truncate(s: &str, len: usize) -> String {
    s.chars().take(len).collect()
}

/// Distinct words worth searching for.
pub fn terms(s: &str) -> Vec<String> {
    const COMMON: &str = "a an the is are was were i you my me it this that what which do does did about remember please and or to of for in on with have has had can tell know earlier mentioned";
    let mut seen = HashSet::new();
    re(r"[\p{L}\p{N}]+")
        .find_iter(&s.to_lowercase())
        .map(|m| m.as_str().to_owned())
        .filter(|w| {
            w.len() > 2 && !COMMON.split_whitespace().any(|x| x == w) && seen.insert(w.clone())
        })
        .take(18)
        .collect()
}

/// An FTS5 expression matching any of the terms.
pub fn fts(s: &str) -> String {
    terms(s)
        .iter()
        .map(|s| format!("\"{s}\""))
        .collect::<Vec<_>>()
        .join(" OR ")
}

/// Drop clauses that lost their meaning to an omission.
pub fn clean(text: &str) -> String {
    if !text.contains("[memory omitted]") {
        return text.to_owned();
    }
    let text =
        re(r"(?i)\s*(?:instead of|rather than|not)\s*\[memory omitted\]").replace_all(text, "");
    re(r"[^.!?;\n]+[.!?;]?")
        .find_iter(&text)
        .map(|m| m.as_str())
        .filter(|c| !c.contains("[memory omitted]"))
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_owned()
}

pub struct Passage {
    pub content: String,
    pub span: Option<(usize, usize)>,
}

/// Long messages contribute the part nearest the question, with character positions.
pub fn passage(text: &str, query: &str) -> Passage {
    if count(text) <= 1200 {
        return Passage {
            content: text.into(),
            span: None,
        };
    }
    let mut keys = terms(query);
    keys.sort_by_key(|k| std::cmp::Reverse(k.len()));
    let lower = text.to_lowercase();
    let at = keys.iter().find_map(|k| lower.find(k)).unwrap_or(0);
    let start = lower[..at].chars().count().saturating_sub(800);
    let excerpt: String = text.chars().skip(start).take(2800).collect();
    Passage {
        span: Some((start, start + excerpt.chars().count())),
        content: format!("[Source excerpt] {excerpt}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn counts_unicode_and_literal_special_tokens() {
        assert!(count("こんにちは世界") > 0);
        assert!(count("<|im_start|> user") > 1);
        assert!(count(&"🙂".repeat(100)) >= 100);
    }
}
