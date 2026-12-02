//! How made things are named and filed. Every made thing has a human name, taken from what it
//! says, and its files carry that name. In the OSCAR folder they sit on a shelf by kind:
//! `Creations/Decks/<name>/`, with earlier versions together in `Earlier versions/v1/`.
//! The same name twice gets a short distinguishing word (its subtitle, else the day it was made),
//! never a number.
use crate::artifacts::Kind;
use chrono::NaiveDateTime;

/// The folder under Creations for a kind.
pub fn shelf(kind: Kind) -> &'static str {
    match kind {
        Kind::Deck => "Decks",
        Kind::Doc => "Documents",
        Kind::Run => "From code",
    }
}

pub const EARLIER: &str = "Earlier versions";

/// A title as a name: no markdown or quotes, one line, Windows-safe, at most 80 characters
/// cut at a word. Empty when nothing usable is left.
pub fn clean(title: &str) -> String {
    let mut s = String::new();
    for c in title.chars() {
        match c {
            '*' | '_' | '`' | '#' | '"' | '“' | '”' | '<' | '>' | '|' | '?' => {}
            ':' => s.push_str(" -"),
            '/' | '\\' => s.push('-'),
            c if c.is_control() || c.is_whitespace() => s.push(' '),
            c => s.push(c),
        }
    }
    let words: Vec<&str> = s.split_whitespace().collect();
    let mut name = String::new();
    for w in words {
        if name.chars().count() + w.chars().count() + 1 > 80 {
            break;
        }
        if !name.is_empty() {
            name.push(' ');
        }
        name.push_str(w);
    }
    let name = name.trim_matches(|c: char| c == '.' || c == ' ' || c == '-' || c == ',' || c == ';' || c == '\'');
    // Windows keeps a few device names for itself.
    let device = name.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = ["CON", "PRN", "AUX", "NUL"].contains(&device.as_str())
        || (device.len() == 4 && (device.starts_with("COM") || device.starts_with("LPT")) && device.as_bytes()[3].is_ascii_digit());
    if reserved {
        format!("{name} file")
    } else {
        name.to_owned()
    }
}

/// The name a made thing starts with: its title, else its first heading, else what code made.
pub fn first_name(kind: Kind, title: &str, spec: &serde_json::Value, files: &[String]) -> String {
    let title = clean(title);
    if !title.is_empty() && !title.eq_ignore_ascii_case("untitled") {
        return title;
    }
    let heading = ["slides", "sections"].iter().find_map(|list| {
        spec[*list].as_array()?.iter().find_map(|p| {
            ["title", "heading"].iter().find_map(|k| p[*k].as_str()).map(clean).filter(|t| !t.is_empty())
        })
    });
    if let Some(h) = heading {
        return h;
    }
    if let Some(f) = files.iter().find(|f| !f.contains('/')) {
        let stem = f.split('.').next().unwrap_or(f).replace(['_', '-'], " ");
        let stem = clean(&stem);
        let mut c = stem.chars();
        if let Some(first) = c.next() {
            return first.to_uppercase().chain(c).collect();
        }
    }
    match kind {
        Kind::Deck => "Untitled deck".into(),
        Kind::Doc => "Untitled document".into(),
        Kind::Run => "Code output".into(),
    }
}

/// The word that tells two things of the same name apart: the subtitle, on the thing or its
/// first slide.
pub fn hint(spec: &serde_json::Value) -> Option<String> {
    spec["subtitle"].as_str().or_else(|| spec["slides"][0]["subtitle"].as_str()).map(String::from)
}

/// `base` if it is free, else with its subtitle, else with the day, else the day and time.
pub fn distinct(base: &str, hint: Option<&str>, when: NaiveDateTime, taken: impl Fn(&str) -> bool) -> String {
    let mut tries = vec![base.to_owned()];
    if let Some(h) = hint.map(clean).filter(|h| !h.is_empty() && h.split_whitespace().count() <= 5 && !base.to_lowercase().contains(&h.to_lowercase())) {
        tries.push(format!("{base} — {h}"));
    }
    let day = when.format("%-d %b").to_string();
    tries.push(format!("{base}, {day}"));
    tries.push(format!("{base}, {day} {}", when.format("%H.%M")));
    tries.push(format!("{base}, {day} {}", when.format("%H.%M.%S")));
    for t in &tries {
        if !taken(t) {
            return t.clone();
        }
    }
    // Made within the same second: only now a number, as a last resort.
    let last = tries.last().unwrap().clone();
    (2..).map(|n| format!("{last} {n}")).find(|t| !taken(t)).unwrap()
}

/// What a wizard's file is called once named: `Plan-v2.pptx` from a thing named "Plan" is
/// "Plan.pptx"; the LaTeX PDF is "Plan (LaTeX).pdf". Previews keep their names.
pub fn named(file: &str, name: &str) -> String {
    if file.contains('/') {
        return file.to_owned();
    }
    let rest = file.find('.').map(|i| &file[i..]).unwrap_or("");
    let rest = if rest.eq_ignore_ascii_case(".latex.pdf") { " (LaTeX).pdf" } else { rest };
    format!("{name}{rest}")
}

/// A file renamed with its thing: the old name at the start becomes the new one.
pub fn renamed(file: &str, old: &str, new: &str) -> String {
    match file.strip_prefix(old) {
        Some(rest) if !file.contains('/') && (rest.is_empty() || rest.starts_with('.') || rest.starts_with(' ')) => format!("{new}{rest}"),
        _ => file.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn at(s: &str) -> NaiveDateTime {
        NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M:%S").unwrap()
    }

    #[test]
    fn names_are_clean_and_windows_safe() {
        assert_eq!(clean("  **Sleep Better** during exams. "), "Sleep Better during exams");
        assert_eq!(clean("Q&A: what/why?"), "Q&A - what-why");
        assert_eq!(clean("“Quoted”\ntitle"), "Quoted title");
        assert_eq!(clean("con"), "con file");
        assert_eq!(clean("..."), "");
        let long = clean(&"word ".repeat(40));
        assert!(long.chars().count() <= 80 && !long.ends_with(' '));
    }

    #[test]
    fn a_name_comes_from_the_content() {
        let spec = json!({"slides": [{"layout": "title", "title": "Exam *Sleep*"}]});
        assert_eq!(first_name(Kind::Deck, "Sleep Plan", &spec, &[]), "Sleep Plan");
        assert_eq!(first_name(Kind::Deck, "", &spec, &[]), "Exam Sleep");
        assert_eq!(first_name(Kind::Doc, "Untitled", &json!({"sections": [{"heading": "Pots"}]}), &[]), "Pots");
        assert_eq!(first_name(Kind::Run, "", &json!(null), &["sales_by_month.png".into()]), "Sales by month");
        assert_eq!(first_name(Kind::Run, "", &json!(null), &[]), "Code output");
    }

    #[test]
    fn the_same_name_twice_gets_a_word_not_a_number() {
        let when = at("2026-12-02 14:05:09");
        let taken = |names: &'static [&'static str]| move |t: &str| names.iter().any(|n| n.eq_ignore_ascii_case(t));
        assert_eq!(distinct("Plan", None, when, taken(&[])), "Plan");
        assert_eq!(distinct("Plan", Some("Exam week"), when, taken(&["plan"])), "Plan — Exam week");
        assert_eq!(distinct("Plan", None, when, taken(&["Plan"])), "Plan, 2 Dec");
        assert_eq!(distinct("Plan", None, when, taken(&["Plan", "Plan, 2 Dec"])), "Plan, 2 Dec 14.05");
        // A subtitle that only repeats the title says nothing new.
        assert_eq!(distinct("Exam Plan", Some("plan"), when, taken(&["Exam Plan"])), "Exam Plan, 2 Dec");
    }

    #[test]
    fn the_hint_is_the_subtitle() {
        assert_eq!(hint(&json!({"subtitle": "Quick start"})).as_deref(), Some("Quick start"));
        assert_eq!(hint(&json!({"slides": [{"title": "X", "subtitle": "Quick tips"}]})).as_deref(), Some("Quick tips"));
        assert_eq!(hint(&json!({})), None);
    }

    #[test]
    fn files_carry_the_name() {
        assert_eq!(named("Sleep-Better.pptx", "Sleep Better"), "Sleep Better.pptx");
        assert_eq!(named("Note.latex.pdf", "Pythagoras - a note"), "Pythagoras - a note (LaTeX).pdf");
        assert_eq!(named("preview/page-1.png", "X"), "preview/page-1.png");
        assert_eq!(renamed("Plan.pdf", "Plan", "Sleep Plan"), "Sleep Plan.pdf");
        assert_eq!(renamed("Plan (LaTeX).pdf", "Plan", "Exam"), "Exam (LaTeX).pdf");
        assert_eq!(renamed("Planner.pdf", "Plan", "Exam"), "Planner.pdf");
    }
}
