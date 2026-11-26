//! Which exact words state a memory. Correcting or forgetting hides those words from
//! recall and nothing else; the archive keeps them.
use super::Store;
use crate::{
    domain::*,
    text::{re, sentences},
};
use anyhow::Result;
use rusqlite::params;

/// Stands where hidden words were.
pub const REMOVED: &str = "[removed]";

impl Store {
    pub(super) fn mark_span(
        &self,
        message: i64,
        first: usize,
        last: usize,
        memory: i64,
    ) -> Result<()> {
        self.db.execute(
            "INSERT OR IGNORE INTO spans(message,first,last,memory) VALUES(?,?,?,?)",
            params![message, first as i64, last as i64, memory],
        )?;
        Ok(())
    }
    /// Links the memory's quote where the owner said it.
    pub(super) fn mark_quote(&self, m: &Memory, message: i64) -> Result<()> {
        self.mark_text(message, &m.quote, m.id)
    }
    /// Links a statement to its memory, and separately the words that carry its value,
    /// so a correction hides only what it corrects.
    pub fn mark_statement(
        &self,
        message: i64,
        quote: &str,
        value: &str,
        memory: i64,
    ) -> Result<()> {
        let content = self.message(message)?.content;
        let Some((first, last)) = crate::text::locate(&content, quote) else {
            return Ok(());
        };
        self.mark_span(message, first, last, memory)?;
        let narrower = !value.is_empty() && value.len() < quote.len();
        if let (true, Some((a, b))) = (narrower, crate::text::locate(&content[first..last], value))
        {
            self.db.execute(
                "INSERT OR IGNORE INTO spans(message,first,last,memory,part) VALUES(?,?,?,?,'value')",
                params![message, (first + a) as i64, (first + b) as i64, memory],
            )?;
        }
        Ok(())
    }
    /// Links exact words in a message to a memory.
    pub fn mark_text(&self, message: i64, words: &str, memory: i64) -> Result<()> {
        let content = self.message(message)?.content;
        if let Some((first, last)) = crate::text::locate(&content, words) {
            self.mark_span(message, first, last, memory)?;
        }
        Ok(())
    }
    /// Replies written with this memory in view, newest first.
    pub fn replies_that_saw(&self, memory: i64, limit: i64) -> Result<Vec<Message>> {
        self.messages_where(
            "JOIN reply_memories r ON r.message=m.id WHERE r.memory=? ORDER BY m.id DESC LIMIT ?",
            [memory, limit],
        )
    }
    /// Records that a reply was written with these memories in view.
    pub fn note_memories(&self, reply: i64, memories: &[i64]) -> Result<()> {
        for memory in memories {
            self.db.execute(
                "INSERT OR IGNORE INTO reply_memories(message,memory) VALUES(?,?)",
                [reply, *memory],
            )?;
        }
        Ok(())
    }
    /// The exact spans of these replies are now known.
    pub fn attributed(&self, reply: i64) -> Result<()> {
        self.db.execute(
            "UPDATE reply_memories SET attributed=1 WHERE message=?",
            [reply],
        )?;
        Ok(())
    }
    /// Memories a reply could see.
    pub fn reply_memories(&self, reply: i64) -> Result<Vec<i64>> {
        self.rows(
            "SELECT memory FROM reply_memories WHERE message=?",
            [reply],
            |r| r.get(0),
        )
    }
    /// Finds every place a memory is stated, before it stops being current.
    pub(super) fn settle_spans(&self, m: &Memory) -> Result<()> {
        let repeats = self.messages_where(
            "WHERE m.role='user' AND instr(m.content,?1)>0 AND ?1!=''",
            [&m.quote],
        )?;
        for message in repeats {
            self.mark_quote(m, message.id)?;
        }
        // Replies nobody has attributed yet: hide sentences carrying the fact's own words.
        let replies = self.messages_where(
            "JOIN reply_memories r ON r.message=m.id WHERE r.memory=? AND r.attributed=0",
            [m.id],
        )?;
        let words = distinctive(m);
        for reply in replies {
            for (first, last) in sentences(&reply.content) {
                let sentence = reply.content[first..last].to_lowercase();
                let cited = sentence.contains(&format!("[#{}]", m.source));
                if cited || words.iter().any(|w| mentions(&sentence, w)) {
                    self.mark_span(reply.id, first, last, m.id)?;
                }
            }
        }
        Ok(())
    }
    /// Work items are in OSCAR's words, so one that repeats a forgotten fact goes with it.
    pub(super) fn drop_tasks_naming(&self, m: &Memory) -> Result<()> {
        let words = distinctive(m);
        for source in self.messages_stating(m.id)? {
            let tasks: Vec<(i64, String)> = self.rows(
                "SELECT id,text FROM tasks WHERE source=?1 OR resolved_source=?1",
                [source],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            for (id, text) in tasks {
                if words.iter().any(|w| mentions(&text.to_lowercase(), w)) {
                    self.db.execute("DELETE FROM tasks WHERE id=?", [id])?;
                }
            }
        }
        Ok(())
    }
    pub(super) fn messages_stating(&self, memory: i64) -> Result<Vec<i64>> {
        self.rows(
            "SELECT DISTINCT message FROM spans WHERE memory=?",
            [memory],
            |r| r.get(0),
        )
    }
    fn hidden(&self, message: i64, historical: bool) -> Result<Vec<(usize, usize)>> {
        let mut spans: Vec<(usize, usize)> = self.rows(
            // Forgetting hides the whole statement. A correction hides the value it replaced,
            // or the whole statement when no narrower value was recorded.
            "SELECT s.first,s.last FROM spans s JOIN memories m ON m.id=s.memory WHERE s.message=?1 AND (m.state='forgotten' OR (?2=0 AND m.state='superseded' AND (s.part='value' OR NOT EXISTS(SELECT 1 FROM spans v WHERE v.memory=s.memory AND v.message=s.message AND v.part='value')))) ORDER BY s.first",
            params![message, historical],
            |r| Ok((r.get::<_, i64>(0)? as usize, r.get::<_, i64>(1)? as usize)),
        )?;
        spans.dedup_by(|next, kept| {
            let overlaps = next.0 <= kept.1;
            if overlaps {
                kept.1 = kept.1.max(next.1);
            }
            overlaps
        });
        Ok(spans)
    }
    /// True when any of these words were hidden in that message.
    pub fn is_hidden(&self, message: i64, words: &str) -> Result<bool> {
        let content = self.message(message)?.content;
        let hidden = self.hidden(message, false)?;
        let mut from = 0;
        while let Some(at) = content[from..].find(words).filter(|_| !words.is_empty()) {
            let (first, last) = (from + at, from + at + words.len());
            if !hidden.iter().any(|(a, b)| first < *b && *a < last) {
                return Ok(false);
            }
            from = last;
        }
        Ok(from > 0)
    }
    /// A message as OSCAR may recall it. Superseded words return for questions about the past.
    pub fn recallable(&self, m: &Message, historical: bool) -> Result<String> {
        let mut text = m.content.clone();
        for (first, last) in self.hidden(m.id, historical)?.into_iter().rev() {
            if text.is_char_boundary(first) && text.is_char_boundary(last) && last <= text.len() {
                text.replace_range(first..last, REMOVED);
            }
        }
        let nothing_left = text
            .replace(REMOVED, "")
            .chars()
            .all(|c| !c.is_alphanumeric());
        Ok(if nothing_left { String::new() } else { text })
    }
}

/// Words that identify a fact: its value, or the names and numbers in the statement.
fn distinctive(m: &Memory) -> Vec<String> {
    if !m.value.is_empty() && m.value != m.quote {
        return vec![m.value.to_lowercase()];
    }
    re(r"[\p{L}\p{N}]+")
        .find_iter(&m.quote)
        .skip(1)
        .map(|w| w.as_str())
        .filter(|w| {
            let starts_upper = w.chars().next().is_some_and(char::is_uppercase);
            w.chars().count() > 1 && (starts_upper || w.chars().any(|c| c.is_ascii_digit()))
        })
        .map(str::to_lowercase)
        .collect()
}

/// Whole-word match, so a short value cannot hit the inside of another word.
fn mentions(sentence: &str, words: &str) -> bool {
    let edge = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric());
    sentence.match_indices(words).any(|(at, hit)| {
        edge(sentence[..at].chars().next_back()) && edge(sentence[at + hit.len()..].chars().next())
    })
}
