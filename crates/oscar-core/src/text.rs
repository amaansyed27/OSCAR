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

/// Byte ranges of the sentences and lines in `text`, with any citations that follow.
pub fn sentences(text: &str) -> Vec<(usize, usize)> {
    let mut found = vec![];
    let mut start = 0;
    for end in re(r"[.!?]+(?:\s*\[#\d+\])*(?:\s+|$)|
")
    .find_iter(text)
    .map(|m| m.end())
    .chain([text.len()])
    {
        let trimmed = text[start..end].trim();
        if !trimmed.is_empty() {
            let first = start + text[start..end].find(trimmed).unwrap_or(0);
            found.push((first, first + trimmed.len()));
        }
        start = end;
    }
    found
}

/// The original words matching `quote`, forgiving only typographic variants of hyphens,
/// quotation marks and spaces, which models like to substitute.
pub fn locate(text: &str, quote: &str) -> Option<(usize, usize)> {
    if quote.is_empty() {
        return None;
    }
    if let Some(at) = text.find(quote) {
        return Some((at, at + quote.len()));
    }
    let plain: Vec<(usize, char)> = text.char_indices().map(|(i, c)| (i, fold(c))).collect();
    let wanted: Vec<char> = quote.chars().map(fold).collect();
    let at = plain
        .windows(wanted.len())
        .position(|w| w.iter().map(|p| p.1).eq(wanted.iter().copied()))?;
    let last = plain.get(at + wanted.len()).map_or(text.len(), |(i, _)| *i);
    Some((plain[at].0, last))
}
pub fn fold(c: char) -> char {
    match c {
        '\u{2010}'..='\u{2015}' | '\u{2212}' => '-',
        '\u{2018}' | '\u{2019}' => '\'',
        '\u{201c}' | '\u{201d}' => '"',
        '\u{a0}' | '\u{2000}'..='\u{200a}' | '\u{202f}' => ' ',
        c => c,
    }
}

/// Codes, dates, amounts and other tokens whose exact characters matter.
pub fn identifiers(text: &str) -> Vec<String> {
    let text: String = text.chars().map(fold).collect();
    re(r"[\p{L}\p{N}][\p{L}\p{N}._/:@-]*")
        .find_iter(&text)
        .map(|m| {
            m.as_str()
                .trim_end_matches(['.', ':', '-', '/'])
                .to_lowercase()
        })
        .filter(|w| w.len() >= 2 && w.chars().any(|c| c.is_ascii_digit()))
        .collect()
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
    fn sentences_keep_numbers_and_citations_whole() {
        let text = "Version 1.2 shipped. [#4] Rent is 22.5k!
Done";
        let parts: Vec<&str> = sentences(text).iter().map(|(a, b)| &text[*a..*b]).collect();
        assert_eq!(
            parts,
            ["Version 1.2 shipped. [#4]", "Rent is 22.5k!", "Done"]
        );
    }
    #[test]
    fn typographic_variants_locate_the_original_words() {
        let text = "Join pinecone-5G at Mum's cabin.";
        let (a, b) = locate(text, "pinecone\u{2011}5G at Mum\u{2019}s").unwrap();
        assert_eq!(&text[a..b], "pinecone-5G at Mum's");
        assert!(locate(text, "pinecone-6G").is_none());
        assert!(locate(text, "").is_none());
    }
    #[test]
    fn counts_unicode_and_literal_special_tokens() {
        assert!(count("こんにちは世界") > 0);
        assert!(count("<|im_start|> user") > 1);
        assert!(count(&"🙂".repeat(100)) >= 100);
    }
}
