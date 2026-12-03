//! Chooses what OSCAR brings to a turn, within a token budget. Reads only.
use crate::{
    domain::*,
    store::{Extract, Store},
    text::{count, fts, passage, re, truncate},
};
use anyhow::Result;
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashSet},
    time::Instant,
};

#[derive(Clone, Debug, Default, Serialize)]
pub struct Context {
    /// Source-linked facts the owner stated.
    pub memory: Vec<Recalled>,
    /// Unfinished and recently finished work.
    pub work: Vec<Work>,
    /// Points from older conversation.
    pub earlier: Vec<Extract>,
    /// Original turns, oldest first.
    pub history: Vec<Turn>,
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

/// One fact as one line: `[#45] My manager is Dev. (2026-11-26)`
#[derive(Clone, Debug)]
pub struct Recalled {
    pub id: i64,
    pub source: i64,
    pub text: String,
    pub said: String,
    pub occurred: Option<String>,
    pub replaced: bool,
}
impl Serialize for Recalled {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        let when = match &self.occurred {
            Some(date) => format!("said {}, happens {date}", self.said),
            None => format!("said {}", self.said),
        };
        let replaced = if self.replaced {
            ", no longer true"
        } else {
            ""
        };
        s.collect_str(&format_args!(
            "[#{}] {} ({when}{replaced})",
            self.source, self.text
        ))
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct Work {
    pub text: String,
    pub source: i64,
    pub state: WorkState,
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
    /// Takes items in order until their share is spent.
    fn share<T: Serialize>(&mut self, items: impl IntoIterator<Item = T>, share: usize) -> Vec<T> {
        let limit = self.used + share;
        items
            .into_iter()
            .filter(|i| self.used + Self::size(i) <= limit && self.admit(i, share))
            .collect()
    }
}

impl Context {
    /// Messages an answer built from this context may cite.
    pub fn citable(&self) -> HashSet<i64> {
        let history = self.history.iter().map(|t| t.id);
        let memory = self.memory.iter().map(|m| m.source);
        let work = self.work.iter().map(|w| w.source);
        let earlier = self.earlier.iter().flat_map(|e| e.sources.iter().copied());
        history.chain(memory).chain(work).chain(earlier).collect()
    }
    /// Memories behind this context, including those behind the replies it quotes.
    pub fn memory_ids(&self, store: &Store) -> Result<Vec<i64>> {
        let mut ids: HashSet<i64> = self.memory.iter().map(|m| m.id).collect();
        for turn in self.history.iter().filter(|t| t.role == Role::Assistant) {
            ids.extend(store.reply_memories(turn.id)?);
        }
        Ok(ids.into_iter().collect())
    }
}

/// A question about how things used to be may see replaced facts, labelled as such.
fn about_the_past(text: &str) -> bool {
    re(r"(?i)\b(before|previous(ly)?|formerly|used to|earlier|originally|last (year|month|time)|back (in|then)|in (19|20)\d\d)\b").is_match(text)
}

impl Store {
    pub fn context(&self, text: &str, budget: usize) -> Result<Context> {
        self.context_with(text, budget, None)
    }
    /// As `context`, with the message's meaning as a vector for semantic recall.
    /// Without one, recall is by words alone.
    pub fn context_with(
        &self,
        text: &str,
        budget: usize,
        vector: Option<&[f32]>,
    ) -> Result<Context> {
        let begin = Instant::now();
        let historical = about_the_past(text);
        let search = self.with_reference(text)?;
        let query = fts(&search);
        let recent = self.recent(24)?;
        let hits = self.matching(&query, 12)?;
        let memories = self.relevant_memories_with(&query, vector, historical, 120)?;
        let tasks = self.tasks(false, 12)?;
        let mut earlier = self.matching_extracts_with(&query, vector, 12)?;
        for e in self.latest_extracts(40)? {
            if !earlier.contains(&e) {
                earlier.push(e);
            }
        }
        let retrieval_ms = begin.elapsed().as_secs_f64() * 1000.;

        let packing = Instant::now();
        let mut packer = Packer { used: 0, budget };
        let memory = packer.share(
            memories.into_iter().map(|m| Recalled {
                id: m.id,
                source: m.source,
                text: if m.statement.is_empty() {
                    m.text
                } else {
                    m.statement
                },
                said: truncate(&m.created, 10),
                occurred: m.occurred,
                replaced: m.state == MemoryState::Superseded,
            }),
            budget / 3,
        );
        let work = packer.share(
            tasks.into_iter().map(|t| Work {
                source: t.resolved_source.unwrap_or(t.source),
                text: t.text,
                state: t.state,
            }),
            budget / 10,
        );
        let earlier = packer.share(earlier, budget / 6);
        let mut history: BTreeMap<i64, Turn> = BTreeMap::new();
        let recent_limit = packer.used + budget / 2;
        for m in recent {
            let turn = self.turn(&m, &search, historical)?;
            if !turn.content.is_empty()
                && packer.used + Packer::size(&turn) <= recent_limit
                && packer.admit(&turn, budget / 2)
            {
                history.insert(m.id, turn);
            }
        }
        for hit in hits {
            for m in self.around_in_context(hit.id, 2)? {
                if m.status != MessageStatus::Complete || history.contains_key(&m.id) {
                    continue;
                }
                let turn = self.turn(&m, &search, historical)?;
                if !turn.content.is_empty() && packer.admit(&turn, 1600) {
                    history.insert(m.id, turn);
                }
            }
        }
        Ok(Context {
            memory,
            work,
            earlier,
            history: history.into_values().collect(),
            tokens: packer.used,
            retrieval_ms,
            packing_ms: packing.elapsed().as_secs_f64() * 1000.,
            revision: self.revision(),
        })
    }
    /// "Continue that" means the previous turn, so its words join the search.
    fn with_reference(&self, text: &str) -> Result<String> {
        let mut search = text.to_string();
        if re(r"(?i)\b(it|that|this|those|them)\b").is_match(text) {
            let previous = self.messages_where(
                "WHERE m.role='user' AND m.status='complete' ORDER BY m.id DESC LIMIT 1",
                [],
            )?;
            if let Some(m) = previous.first() {
                search.push(' ');
                search.push_str(&truncate(&self.recallable(m, false)?, 200));
            }
        }
        Ok(search)
    }
    fn turn(&self, m: &Message, search: &str, historical: bool) -> Result<Turn> {
        let passage = passage(&self.recallable(m, historical)?, search);
        Ok(Turn {
            id: m.id,
            role: m.role,
            // A reply saved before markers were tidied must not teach the model its notation.
            content: if m.role == Role::Assistant { crate::text::tidy_markers(&passage.content) } else { passage.content },
            start: passage.span.map(|s| s.0),
            end: passage.span.map(|s| s.1),
        })
    }
}
