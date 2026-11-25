//! Chooses what OSCAR brings to a turn, within a token budget.
use crate::{
    domain::*,
    store::{ClaimBasis, Extract, Store},
    text::{clean, count, fts, passage, re, truncate},
};
use anyhow::Result;
use serde::Serialize;
use std::{collections::BTreeMap, time::Instant};

#[derive(Clone, Debug, Default, Serialize)]
pub struct Context {
    pub memories: Vec<Recalled>,
    pub history: Vec<Turn>,
    pub working: Vec<Work>,
    pub summaries: Vec<Summary>,
    #[serde(skip)]
    pub tokens: usize,
    #[serde(skip)]
    pub retrieval_ms: f64,
    #[serde(skip)]
    pub packing_ms: f64,
    /// Memory revision this was built from. A newer one makes it unusable.
    #[serde(skip)]
    pub revision: i64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Recalled {
    #[serde(skip)]
    pub id: i64,
    #[serde(skip)]
    pub value: String,
    pub text: String,
    pub scope: String,
    pub source: i64,
    #[serde(rename = "sourceRef")]
    pub reference: String,
    pub recorded: String,
    pub state: MemoryState,
}

#[derive(Clone, Debug, Serialize)]
pub struct Turn {
    pub id: i64,
    pub role: Role,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end: Option<usize>,
    /// Memories this turn was itself built from.
    #[serde(skip)]
    pub dependencies: Vec<i64>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Work {
    pub source: i64,
    pub quote: String,
    pub state: WorkState,
}

#[derive(Clone, Debug, Serialize)]
pub struct Summary {
    pub first: i64,
    pub last: i64,
    pub body: Vec<Extract>,
}

/// Counts everything admitted against one budget.
struct Packer {
    used: usize,
    budget: usize,
}
impl Packer {
    fn size(item: &impl Serialize) -> usize {
        count(&serde_json::to_string(item).unwrap_or_default()) + 12
    }
    fn admit(&mut self, item: &impl Serialize, max: usize) -> bool {
        let size = Self::size(item);
        let fits = size <= max && self.used + size <= self.budget;
        if fits {
            self.used += size;
        }
        fits
    }
}

impl Context {
    /// Messages an answer built from this context may cite.
    pub fn citable(&self) -> std::collections::HashSet<i64> {
        let history = self.history.iter().map(|t| t.id);
        let memories = self.memories.iter().map(|m| m.source);
        let working = self.working.iter().map(|w| w.source);
        let summaries = self
            .summaries
            .iter()
            .flat_map(|s| s.body.iter().map(|e| e.source));
        history
            .chain(memories)
            .chain(working)
            .chain(summaries)
            .collect()
    }
    /// What an answer's claims may rest on, including memories behind earlier replies.
    pub fn claim_basis(&self, store: &Store) -> Result<Vec<ClaimBasis>> {
        let mut basis: BTreeMap<i64, ClaimBasis> = BTreeMap::new();
        for m in &self.memories {
            basis.insert(
                m.id,
                ClaimBasis {
                    memory: m.id,
                    value: m.value.clone(),
                    references: vec![m.source],
                },
            );
        }
        for turn in &self.history {
            for id in &turn.dependencies {
                if !basis.contains_key(id) {
                    let Some(m) = store.recallable_memory(*id)? else {
                        continue;
                    };
                    basis.insert(
                        *id,
                        ClaimBasis {
                            memory: m.id,
                            value: m.fact(),
                            references: vec![m.source],
                        },
                    );
                }
                if let Some(claim) = basis.get_mut(id) {
                    claim.references.push(turn.id);
                }
            }
        }
        Ok(basis.into_values().collect())
    }
}

impl Store {
    pub fn context(&self, text: &str, budget: usize) -> Result<Context> {
        let begin = Instant::now();
        self.compact_if_due(chrono::Utc::now().timestamp_millis())?;
        let historical = re(r"(?i)\b(before|previously|used to|last year|last month|in 20\d\d|earlier preference)\b").is_match(text);
        let search = self.expand(text)?;
        let query = fts(&search);
        let hits = self.matching(&query, 12)?;
        let recent = self.recent(24)?;
        let memories = self.matching_memories(&query, historical, 12)?;
        let working = self.work(8)?;
        let episodes = self.matching_episodes(&query, 4)?;
        let retrieval_ms = begin.elapsed().as_secs_f64() * 1000.;

        let packing = Instant::now();
        let mut packer = Packer { used: 0, budget };
        let mut history: BTreeMap<i64, Turn> = BTreeMap::new();
        let mut recent_used = 0;
        for m in recent {
            let turn = self.turn(&m, &search, historical)?;
            let size = Packer::size(&turn);
            if !turn.content.is_empty()
                && recent_used + size <= budget * 55 / 100
                && packer.admit(&turn, budget * 60 / 100)
            {
                recent_used += size;
                history.insert(m.id, turn);
            }
        }
        let mut open = vec![];
        for item in working {
            let (source, quote) = match item.resolved_source {
                Some(id) if item.state == WorkState::Closed => (id, self.message(id)?.content),
                _ => (item.source, item.quote),
            };
            let work = Work {
                source,
                quote: clean(&self.safe(&quote, historical, None)?),
                state: item.state,
            };
            if !work.quote.is_empty() && packer.admit(&work, 1500) {
                open.push(work);
            }
        }
        let mut facts = vec![];
        for m in memories {
            let value = self.safe(&m.fact(), historical, Some(&m.key))?;
            let text = clean(&self.safe(&m.text, historical, Some(&m.key))?);
            if text.is_empty() || value.contains("[memory omitted]") {
                continue;
            }
            let fact = Recalled {
                id: m.id,
                value,
                text,
                scope: m.key,
                source: m.source,
                reference: format!("[#{}]", m.source),
                recorded: m.created,
                state: m.state,
            };
            if packer.admit(&fact, 1200) {
                facts.push(fact);
            }
        }
        for hit in hits {
            for m in self.around(hit.id, 2)? {
                if m.status != MessageStatus::Complete || history.contains_key(&m.id) {
                    continue;
                }
                let turn = self.turn(&m, &search, historical)?;
                if !turn.content.is_empty() && packer.admit(&turn, 1600) {
                    history.insert(m.id, turn);
                }
            }
        }
        let mut summaries = vec![];
        for e in episodes {
            let mut body = vec![];
            for extract in e.extracts {
                let quote = clean(&self.safe(&extract.quote, historical, None)?);
                if !quote.is_empty() {
                    body.push(Extract { quote, ..extract });
                }
            }
            let summary = Summary {
                first: e.first,
                last: e.last,
                body,
            };
            if !summary.body.is_empty() && packer.admit(&summary, 1200) {
                summaries.push(summary);
            }
        }
        Ok(Context {
            memories: facts,
            history: history.into_values().collect(),
            working: open,
            summaries,
            tokens: packer.used,
            retrieval_ms,
            packing_ms: packing.elapsed().as_secs_f64() * 1000.,
            revision: self.revision(),
        })
    }
    fn expand(&self, text: &str) -> Result<String> {
        let mut search = text.to_string();
        for (pattern, extra) in [
            (r"(?i)\b(prefer|favourite|favorite)\b", "preference"),
            (r"(?i)\b(drink|beverage|cup)\b", "tea coffee beverage"),
            (r"(?i)\b(live|reside|home)\b", "location city home"),
            (r"(?i)\b(food|meal|eat)\b", "diet food preference"),
        ] {
            if re(pattern).is_match(text) {
                search.push(' ');
                search.push_str(extra);
            }
        }
        if re(r"(?i)\b(it|that|this project)\b").is_match(text) {
            let previous = self.messages_where(
                "WHERE m.role='user' AND m.status='complete' ORDER BY m.id DESC LIMIT 1",
                [],
            )?;
            if let Some(m) = previous.first() {
                search.push_str(&format!(" {}", truncate(&m.content, 200)));
            }
        }
        Ok(search)
    }
    fn turn(&self, m: &Message, search: &str, historical: bool) -> Result<Turn> {
        let passage = passage(&self.safe_message(m, historical)?, search);
        Ok(Turn {
            id: m.id,
            role: m.role,
            content: clean(&passage.content),
            start: passage.span.map(|s| s.0),
            end: passage.span.map(|s| s.1),
            dependencies: self.dependencies(m.id)?,
        })
    }
}
