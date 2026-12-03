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

/// A model's own notation around citations, tidied to plain ones: "[#31 + new memory]" and
/// "[Memory #31, #40]" become "[#31]" and "[#31][#40]"; brackets of memory bookkeeping
/// ("[new memory]", "[memory saved]") go. Links ("[#1 x](url)") are left alone.
pub fn tidy_markers(text: &str) -> String {
    let cited = re(r"(?i)\[\s*(?:memory|message|source)?\s*#\d+[^\[\]\n]{0,80}\]");
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for m in cited.find_iter(text) {
        if text[m.end()..].starts_with('(') {
            continue;
        }
        out.push_str(&text[last..m.start()]);
        for id in re(r"#(\d+)").captures_iter(m.as_str()) {
            out.push_str(&format!("[#{}]", &id[1]));
        }
        last = m.end();
    }
    out.push_str(&text[last..]);
    // Bookkeeping brackets, unless they are a link's text.
    let bookkeeping = re(r"(?i)[ \t]?\[(?:(?:new|saved|updated|stored|added)\s+memor(?:y|ies)|memor(?:y|ies)\s+(?:saved|updated|stored|added|noted))\]");
    let mut tidy = String::with_capacity(out.len());
    let mut last = 0;
    for m in bookkeeping.find_iter(&out) {
        if out[m.end()..].starts_with('(') {
            continue;
        }
        tidy.push_str(&out[last..m.start()]);
        last = m.end();
    }
    tidy.push_str(&out[last..]);
    tidy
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

/// The one attribute a correction changed, as exact words in each text: a date, time,
/// weekday, or a labelled number or code ("seat 21A" to "seat 22C"). None when nothing,
/// or more than one thing, clearly changed.
pub fn changed_value(old: &str, new: &str) -> Option<(String, String)> {
    // Whole month names or their abbreviations, so "30 marks" is not a date and a
    // sentence's full stop is not part of one.
    const MONTH: &str = r"(?:jan(?:uary)?|feb(?:ruary)?|mar(?:ch)?|apr(?:il)?|may|june?|july?|aug(?:ust)?|sept?(?:ember)?|oct(?:ober)?|nov(?:ember)?|dec(?:ember)?)\b";
    let kinds = [
        format!(
            r"(?i)\b\d{{1,2}}(?:st|nd|rd|th)?\s+(?:of\s+)?{MONTH}(?:\s+\d{{4}})?|\b{MONTH}\s+\d{{1,2}}(?:st|nd|rd|th)?(?:,?\s+\d{{4}})?\b|\b\d{{4}}-\d{{2}}-\d{{2}}\b"
        ),
        r"(?i)\b\d{1,2}(?::\d{2})?\s?(?:am|pm)\b|\b\d{1,2}:\d{2}\b".to_owned(),
        r"(?i)\b(?:mon|tues|wednes|thurs|fri|satur|sun)day\b".to_owned(),
        r"[\p{L}\p{N}]*\p{N}[\p{L}\p{N}.,/-]*[\p{L}\p{N}]|\p{N}".to_owned(),
    ];
    // Each kind takes its words out before the next looks, so "14 December" is one date.
    let take = |text: &str| {
        let mut rest = text.to_owned();
        kinds
            .iter()
            .map(|k| {
                let found: Vec<String> = re(k)
                    .find_iter(&rest)
                    .map(|m| m.as_str().to_owned())
                    .collect();
                rest = re(k).replace_all(&rest, " ").into_owned();
                found
            })
            .collect::<Vec<_>>()
    };
    const FILLER: &[&str] = &[
        "is", "was", "are", "now", "to", "at", "the", "a", "an", "my", "of", "it", "be",
        "actually", "changed", "moved", "became", "instead",
    ];
    // The word naming a number or code: "seat" in "my seat is 21A".
    let label = |text: &str, value: &str| {
        // Found in the text itself: lowercasing can change byte lengths.
        let at = re(&format!("(?i){}", regex::escape(value)))
            .find(text)?
            .start();
        let words: Vec<String> = re(r"\p{L}+")
            .find_iter(&text[..at])
            .map(|w| w.as_str().to_lowercase())
            .collect();
        words
            .into_iter()
            .rev()
            .take(4)
            .find(|w| !FILLER.contains(&w.as_str()))
    };
    let (before, after) = (take(old), take(new));
    let mut found = None;
    for (kind, (b, a)) in before.iter().zip(&after).enumerate() {
        let same = |x: &String, y: &String| x.eq_ignore_ascii_case(y);
        let gone: Vec<&String> = b.iter().filter(|x| !a.iter().any(|y| same(x, y))).collect();
        let came: Vec<&String> = a.iter().filter(|y| !b.iter().any(|x| same(x, y))).collect();
        // Details the correction does not mention are unchanged.
        if came.is_empty() {
            continue;
        }
        let [now] = came.as_slice() else { return None };
        let was: Vec<&&String> = if kind == 3 {
            // A number or code is the same attribute only under the same label word.
            let named = label(new, now);
            gone.iter()
                .filter(|g| named.is_some() && label(old, g) == named)
                .collect()
        } else {
            gone.iter().collect()
        };
        match (was.as_slice(), &found) {
            ([was], None) => found = Some(((**was).clone(), (*now).clone())),
            // Two attributes changed, or a new detail has no clear counterpart.
            _ => return None,
        }
    }
    // Only that value changed: every other word the correction says was already in the
    // old fact, or is the language of correcting. "ThinkPad with an RTX 5070" changed more.
    let (was, now) = found?;
    const CORRECTING: &[&str] = &[
        "correction",
        "sorry",
        "same",
        "still",
        "just",
        "also",
        "not",
        "no",
        "new",
        "number",
        "update",
        "updated",
        "please",
        "its",
        "that",
        "this",
        "and",
        "but",
        "on",
        "for",
        "in",
        "will",
        "has",
        "have",
        "i",
        "me",
    ];
    let words = |t: &str| -> Vec<String> {
        re(r"\p{L}+")
            .find_iter(t)
            .map(|w| w.as_str().to_lowercase())
            .collect()
    };
    let known = words(old);
    let rest = re(&format!("(?i){}", regex::escape(&now)))
        .replace(new, " ")
        .into_owned();
    let extra = words(&rest).into_iter().any(|w| {
        !known.contains(&w) && !FILLER.contains(&w.as_str()) && !CORRECTING.contains(&w.as_str())
    });
    (!extra).then_some((was, now))
}

#[cfg(test)]
mod changed_tests {
    use super::changed_value;
    fn pair(a: &str, b: &str) -> Option<(String, String)> {
        changed_value(a, b)
    }
    #[test]
    fn finds_the_one_attribute_a_correction_changed() {
        let flight = "Booked the Kochi flight for 14 December, IndiGo 6E-532, seat 21A.";
        assert_eq!(
            pair(flight, "It moved to 16 December, same flight."),
            Some(("14 December".into(), "16 December".into()))
        );
        assert_eq!(
            pair(flight, "Actually my seat is 22C."),
            Some(("21A".into(), "22C".into()))
        );
        assert_eq!(
            pair("Dentist on Tuesday at 4 pm.", "The dentist is at 5 pm now."),
            Some(("4 pm".into(), "5 pm".into()))
        );
    }
    #[test]
    fn refuses_when_it_is_not_one_clear_change() {
        let flight = "Booked the Kochi flight for 14 December, IndiGo 6E-532, seat 21A.";
        // A new value under a different label is a different attribute.
        assert_eq!(
            pair("My laptop has an RTX 4060.", "My laptop is a ThinkPad X1."),
            None
        );
        // Several things changed at once.
        assert_eq!(pair(flight, "Now AI-681 on 16 December, seat 3C."), None);
        // Nothing typed changed.
        assert_eq!(pair(flight, "I cancelled the Kochi flight."), None);
        // Other words changed with the number: the whole fact changed.
        assert_eq!(
            pair(
                "My laptop is an HP OMEN with an RTX 5060.",
                "My laptop is a ThinkPad with an RTX 5070."
            ),
            None
        );
        assert_eq!(
            pair(
                flight,
                "Correction: I switched to Air India, now 16 December."
            ),
            None
        );
    }
    #[test]
    fn words_that_start_like_months_are_not_dates() {
        assert_eq!(
            pair("I scored 30 marks.", "I scored 40 marks."),
            Some(("30".into(), "40".into()))
        );
        assert_eq!(
            pair("Round to 4 decimals.", "Round to 6 decimals."),
            Some(("4".into(), "6".into()))
        );
    }
    #[test]
    fn the_owners_correction_and_sentence_ends_still_narrow() {
        let flight = "Booked the Kochi flight for 14 December, IndiGo 6E-532, seat 21A.";
        assert_eq!(
            pair(
                flight,
                "Correction: the Kochi flight moved to 16 December, same flight number."
            ),
            Some(("14 December".into(), "16 December".into()))
        );
        assert_eq!(
            pair("The flight is on 14 December.", "No, it is on 16 December."),
            Some(("14 December".into(), "16 December".into()))
        );
    }
    #[test]
    fn text_whose_case_changes_length_never_panics() {
        assert_eq!(pair("İZMİR uçuşu koltuk 5", "Koltuk artık 7"), None);
        let _ = pair("\u{212A}€21A seat 21A", "seat 22C");
        let _ = pair("seat \u{212A}21A", "\u{212A} seat 22C");
    }

    #[test]
    fn tidies_model_notation() {
        assert_eq!(crate::text::tidy_markers("Got it, noted [#31 + new memory]."), "Got it, noted [#31].");
        assert_eq!(crate::text::tidy_markers("As said [Memory #3, #40] here"), "As said [#3][#40] here");
        assert_eq!(crate::text::tidy_markers("Saved [new memory]. Next"), "Saved. Next");
        assert_eq!(crate::text::tidy_markers("Done [memory saved]"), "Done");
        assert_eq!(crate::text::tidy_markers("Plain [#12] and [W1] stay; [#2 notes](https://x.y) too"), "Plain [#12] and [W1] stay; [#2 notes](https://x.y) too");
    }
}
