//! "You": the owner as OSCAR knows them. People, rhythms, ongoing worries and open follow-ups,
//! read from memory, tasks and learned patterns. Nothing here is a new store: every item is a
//! memory, a task or a pattern, so it keeps its source and can be corrected or forgotten the
//! same way everywhere.
use super::patterns::parse_time;
use crate::{domain::*, store::Store};
use anyhow::Result;
use chrono::{DateTime, Duration, FixedOffset, Utc};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Item {
    /// "memory", "task" or "pattern".
    pub kind: &'static str,
    /// The memory or task id; a pattern's key.
    pub id: String,
    pub text: String,
    /// The owner's message it came from (for a pattern, the first of its evidence).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<i64>,
    /// When it happens or happened, for follow-ups.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub when: Option<String>,
    /// The person a memory is about, for people.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub who: Option<String>,
    /// How many messages support it, for a pattern.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    /// A pattern the owner corrected.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub corrected: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct You {
    pub people: Vec<Item>,
    pub rhythms: Vec<Item>,
    pub worries: Vec<Item>,
    pub followups: Vec<Item>,
}

const PEOPLE: &[&str] = &["people", "person", "family", "friend", "friends", "relationship", "relationships", "partner", "colleague", "colleagues", "contact", "contacts", "team"];
const RELATIONS: &[&str] = &["mother", "father", "mom", "mum", "dad", "sister", "brother", "wife", "husband", "girlfriend", "boyfriend", "partner", "friend", "cofounder", "co-founder", "son", "daughter", "grandma", "grandpa", "grandmother", "grandfather", "uncle", "aunt", "cousin", "mentor", "roommate", "flatmate", "boss", "manager"];
const WORRY_KEYS: &[&str] = &["worries", "worry", "concern", "concerns", "health", "stress", "anxiety", "fears", "fear", "struggles"];
const WORRY_WORDS: &[&str] = &["worr", "anxious", "anxiety", "stress", "nervous", "scared", "afraid", "struggl", "overwhelm", "burnt out", "burned out", "can't sleep", "insomnia", "lonely"];

fn title(s: &str) -> String {
    let s = s.replace(['_', '-'], " ");
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Who a memory is about, if it is about a person.
pub fn person_of(m: &Memory) -> Option<String> {
    let parts: Vec<&str> = m.key.split('.').collect();
    let first = parts.first().copied().unwrap_or("");
    if PEOPLE.contains(&first) {
        return Some(title(parts.get(1).copied().unwrap_or(first)));
    }
    for p in &parts {
        if let Some(r) = RELATIONS.iter().find(|r| p.split('_').any(|w| w == **r)) {
            return Some(title(r));
        }
    }
    None
}

/// Whether a memory is something the owner is worried about.
pub fn is_worry(m: &Memory) -> bool {
    let first = m.key.split('.').next().unwrap_or("");
    if WORRY_KEYS.contains(&first) {
        return true;
    }
    let said = format!("{} {}", m.quote, m.statement).to_lowercase();
    WORRY_WORDS.iter().any(|w| said.contains(w))
}

fn text_of(m: &Memory) -> String {
    if m.statement.trim().is_empty() { m.text.clone() } else { m.statement.clone() }
}

impl Store {
    pub fn you(&self, now: DateTime<Utc>, tz: FixedOffset) -> Result<You> {
        let memories = self.memories_where("m.state='active' ORDER BY m.id DESC LIMIT 2000", [])?;
        let mut you = You::default();
        let today = now.with_timezone(&tz).date_naive();
        for m in &memories {
            let item = |who: Option<String>| Item {
                kind: "memory",
                id: m.id.to_string(),
                text: text_of(m),
                source: Some(m.source),
                when: m.occurred.clone(),
                who,
                count: None,
                corrected: false,
            };
            if let Some(who) = person_of(m) {
                you.people.push(item(Some(who)));
            }
            if is_worry(m) {
                you.worries.push(item(None));
            }
            // Coming up, or just happened (three days back).
            if let Some(day) = m.occurred.as_deref().and_then(|o| chrono::NaiveDate::parse_from_str(o.get(..10).unwrap_or(o), "%Y-%m-%d").ok()) {
                if day >= today - Duration::days(3) {
                    you.followups.push(item(None));
                }
            }
        }
        // People grouped together, the most talked-about first.
        let mut counts = std::collections::HashMap::<String, usize>::new();
        for p in &you.people {
            *counts.entry(p.who.clone().unwrap_or_default()).or_default() += 1;
        }
        you.people.sort_by(|a, b| {
            let (wa, wb) = (a.who.clone().unwrap_or_default(), b.who.clone().unwrap_or_default());
            counts[&wb].cmp(&counts[&wa]).then(wa.cmp(&wb))
        });
        you.followups.sort_by(|a, b| a.when.cmp(&b.when));
        for t in self.tasks(true, 50)? {
            you.followups.push(Item { kind: "task", id: t.id.to_string(), text: t.text, source: Some(t.source), when: None, who: None, count: None, corrected: false });
        }
        for p in self.patterns(false)? {
            you.rhythms.push(Item {
                kind: "pattern",
                id: p.key,
                text: p.text,
                source: p.evidence.first().copied(),
                when: parse_time(&p.updated).map(|t| t.to_rfc3339()),
                who: None,
                count: Some(p.count),
                corrected: p.state == "corrected",
            });
        }
        Ok(you)
    }
}
