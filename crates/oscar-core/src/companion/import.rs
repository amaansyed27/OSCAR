//! Bringing memories from other assistants. Nothing is kept until the owner reviews it; every
//! kept fact is stored source-linked to the imported text, so it can be traced, corrected and
//! forgotten like any other memory.
//!
//! What reads (checked 2026-12-04):
//! - Claude's memory as Markdown files, in a ZIP or one by one, with or without YAML
//!   frontmatter (`name`, `description`, …), in folders such as profile, preferences, people,
//!   projects, topics and areas. Claude's help (2 Nov 2026) documents copying memory out, and a
//!   ZIP of Markdown files was reported as coming; both shapes read here.
//! - A `memory.json` / `memories.json` (a list of strings, or objects with content/memory/text).
//! - The list any assistant writes for the deep prompt: one memory per line, "[date] - memory".
use crate::{domain::*, store::{NewMemory, Store}};
use anyhow::{anyhow, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use std::io::Read;

/// The longest single fact kept; longer text is split at sentences.
const MAX_FACT: usize = 600;
/// A bigger export is cut here; the review would be unreadable anyway.
const MAX_ITEMS: usize = 400;
const MAX_BYTES: usize = 30 * 1024 * 1024;

/// The prompt the owner pastes into another assistant; its answer comes back to OSCAR.
pub const DEEP_PROMPT: &str = "I'm moving to a new personal assistant and want to bring what you know about me. List every memory and every saved detail you have about me, plus anything you've learned from our past conversations: who I am, my work and studies, the people in my life (names and how I know them), my projects, my preferences and how I like answers, my routines, things I'm worried about or working through, and dates or plans I've mentioned. Write one fact per line in this form: [date saved or first mentioned, if you know it] - the fact, in full, about me. Don't summarise or merge facts, don't add advice, and don't leave anything out because it seems small. Put the whole list in one code block.";

/// One fact to review.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Draft {
    /// Where it was in the export ("people/asha.md", "line 12").
    pub path: String,
    /// profile, preferences, people, projects, topics, areas, or "" when the export doesn't say.
    pub category: String,
    /// The file's name (frontmatter `name`) or its stem.
    pub title: String,
    pub text: String,
}

/// A saved import waiting for review, or reviewed.
#[derive(Clone, Debug, Serialize)]
pub struct Import {
    pub id: i64,
    pub source: String,
    pub name: String,
    pub created: String,
    pub items: Vec<ImportItem>,
}
#[derive(Clone, Debug, Serialize)]
pub struct ImportItem {
    pub id: i64,
    pub path: String,
    pub category: String,
    pub title: String,
    pub text: String,
    /// "pending", "kept" or "dropped".
    pub state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<i64>,
}

/// The owner's decision on one item: keep (maybe in their own words) or drop.
#[derive(Clone, Debug, Deserialize)]
pub struct Decision {
    pub id: i64,
    pub keep: bool,
    #[serde(default)]
    pub text: Option<String>,
}

const CATEGORIES: &[&str] = &["profile", "preferences", "people", "projects", "topics", "areas", "work", "health", "family", "friends"];

fn category_of(path: &str) -> String {
    let lower = path.to_lowercase().replace('\\', "/");
    for part in lower.split('/') {
        let stem = part.trim_end_matches(".md").trim_end_matches(".markdown").trim_end_matches(".txt");
        if CATEGORIES.contains(&stem) {
            return stem.into();
        }
        // "people-asha.md", "projects_oscar.md"
        if let Some(c) = CATEGORIES.iter().find(|c| stem.starts_with(&format!("{c}-")) || stem.starts_with(&format!("{c}_"))) {
            return (*c).into();
        }
    }
    String::new()
}

fn stem(path: &str) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    name.rsplit_once('.').map_or(name, |(s, _)| s).replace(['_', '-'], " ").trim().to_string()
}

/// YAML frontmatter's simple `key: value` lines, and the body after it.
fn frontmatter(text: &str) -> (Vec<(String, String)>, &str) {
    let t = text.trim_start_matches('\u{feff}');
    let Some(rest) = t.strip_prefix("---") else { return (vec![], t) };
    let Some(end) = rest.find("\n---") else { return (vec![], t) };
    let fields = rest[..end]
        .lines()
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_lowercase(), v.trim().trim_matches(['"', '\'']).to_string()))
        .collect();
    let body = &rest[end + 4..];
    (fields, body.trim_start_matches(|c| c != '\n').trim_start_matches('\n'))
}

/// Splits long text at sentence ends so each piece fits a memory.
fn fit(text: &str) -> Vec<String> {
    let text = text.trim();
    if text.chars().count() <= MAX_FACT {
        return vec![text.to_string()];
    }
    let mut out = vec![];
    let mut cur = String::new();
    for (a, b) in crate::text::sentences(text) {
        let s = text[a..b].trim();
        if !cur.is_empty() && cur.chars().count() + s.chars().count() + 1 > MAX_FACT {
            out.push(std::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(&s.chars().take(MAX_FACT).collect::<String>());
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// One line as a fact: bullets and "[date] - " prefixes removed. None for headings and noise.
fn fact(line: &str) -> Option<String> {
    let l = line.trim();
    if l.is_empty() || l.starts_with('#') || l.starts_with("```") || l.starts_with("---") || l.starts_with('|') {
        return None;
    }
    let l = l.trim_start_matches(|c: char| c == '-' || c == '*' || c == '+' || c == '•').trim();
    let l = match l.split_once(". ") {
        Some((n, rest)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => rest.trim(),
        _ => l,
    };
    // "[2026-01-02] - fact" or "[unknown] - fact"
    let l = match l.strip_prefix('[').and_then(|r| r.split_once(']')) {
        Some((_, rest)) => rest.trim_start().trim_start_matches(['-', '–', '—', ':']).trim(),
        None => l,
    };
    let l = l.trim_matches('*').trim();
    (l.chars().filter(|c| c.is_alphanumeric()).count() >= 3).then(|| l.to_string())
}

/// A Markdown memory file: one fact per bullet, or per paragraph when there are no bullets.
pub fn parse_markdown(path: &str, text: &str) -> Vec<Draft> {
    let (fields, body) = frontmatter(text);
    let get = |k: &str| fields.iter().find(|(f, _)| f == k).map(|(_, v)| v.clone()).filter(|v| !v.is_empty());
    let title = get("name").or_else(|| get("title")).unwrap_or_else(|| stem(path));
    let category = get("type").or_else(|| get("category")).map(|c| c.to_lowercase()).filter(|c| CATEGORIES.contains(&c.as_str())).unwrap_or_else(|| category_of(path));
    let bulleted = body.lines().any(|l| { let t = l.trim_start(); t.starts_with("- ") || t.starts_with("* ") || t.starts_with("• ") });
    let mut facts: Vec<String> = if bulleted {
        body.lines().filter(|l| { let t = l.trim_start(); t.starts_with("- ") || t.starts_with("* ") || t.starts_with("• ") || t.starts_with('[') }).filter_map(fact).collect()
    } else {
        body.split("\n\n").map(|p| p.lines().filter_map(fact).collect::<Vec<_>>().join(" ")).filter(|p| !p.is_empty()).collect()
    };
    if facts.is_empty() {
        facts.extend(get("description"));
    }
    facts
        .iter()
        .flat_map(|f| fit(f))
        .map(|text| Draft { path: path.replace('\\', "/"), category: category.clone(), title: title.clone(), text })
        .collect()
}

/// A JSON memory list.
pub fn parse_json(path: &str, text: &str) -> Vec<Draft> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(text) else { return vec![] };
    let list = match &v {
        serde_json::Value::Array(a) => a.clone(),
        serde_json::Value::Object(o) => ["memories", "memory", "items", "facts"].iter().find_map(|k| o.get(*k).and_then(|x| x.as_array().cloned())).unwrap_or_default(),
        _ => vec![],
    };
    list.iter()
        .filter_map(|x| match x {
            serde_json::Value::String(s) => Some((s.clone(), String::new())),
            serde_json::Value::Object(o) => ["content", "memory", "text", "value", "fact"].iter().find_map(|k| o.get(*k).and_then(|s| s.as_str())).map(|s| (s.to_string(), o.get("category").and_then(|c| c.as_str()).unwrap_or("").to_lowercase())),
            _ => None,
        })
        .filter_map(|(s, c)| fact(&s).map(|f| (f, c)))
        .flat_map(|(f, c)| fit(&f).into_iter().map(move |text| (text, c.clone())))
        .enumerate()
        .map(|(i, (text, category))| Draft { path: format!("{path} #{}", i + 1), category, title: stem(path), text })
        .collect()
}

/// Pasted text: the deep prompt's answer, or any list of facts.
pub fn parse_text(name: &str, text: &str) -> Vec<Draft> {
    if text.trim_start().starts_with("---") {
        return parse_markdown(name, text);
    }
    text.lines()
        .enumerate()
        .filter_map(|(i, l)| fact(l).map(|f| (i, f)))
        .flat_map(|(i, f)| fit(&f).into_iter().map(move |t| (i, t)))
        .map(|(i, text)| Draft { path: format!("line {}", i + 1), category: String::new(), title: String::new(), text })
        .collect()
}

/// Whatever the owner gave: a ZIP, a Markdown or JSON file, or pasted text.
pub fn parse(name: &str, bytes: &[u8]) -> Result<Vec<Draft>> {
    if bytes.len() > MAX_BYTES {
        return Err(anyhow!("That file is too large to import (over 30 MB)."));
    }
    let lower = name.to_lowercase();
    let mut out = vec![];
    if bytes.starts_with(b"PK") {
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| anyhow!("That ZIP couldn't be opened."))?;
        let mut names: Vec<String> = zip.file_names().map(String::from).collect();
        names.sort();
        for path in names {
            let p = path.to_lowercase();
            if p.contains("__macosx") || p.ends_with('/') {
                continue;
            }
            // Conversations aren't memory; only the files that hold memory are read.
            let kind = if p.ends_with(".md") || p.ends_with(".markdown") { "md" } else if p.ends_with("memory.json") || p.ends_with("memories.json") { "json" } else if p.ends_with(".txt") && (p.contains("memor") || category_of(&p) != "") { "txt" } else { continue };
            let mut text = String::new();
            let mut f = zip.by_name(&path)?;
            if f.size() > 5 * 1024 * 1024 {
                continue;
            }
            f.read_to_string(&mut text).map_err(|_| anyhow!("{path} isn't text."))?;
            out.extend(match kind {
                "md" => parse_markdown(&path, &text),
                "json" => parse_json(&path, &text),
                _ => parse_text(&path, &text),
            });
        }
    } else {
        let text = String::from_utf8(bytes.to_vec()).map_err(|_| anyhow!("That file isn't text, Markdown, JSON or a ZIP."))?;
        out = if lower.ends_with(".json") { parse_json(name, &text) } else if lower.ends_with(".md") || lower.ends_with(".markdown") { parse_markdown(name, &text) } else { parse_text(name, &text) };
    }
    out.dedup_by(|a, b| a.text == b.text);
    out.truncate(MAX_ITEMS);
    if out.is_empty() {
        return Err(anyhow!("No memories found in that. Is it the memory export, or the answer to the prompt?"));
    }
    Ok(out)
}

/// A memory key for an imported fact: its category, the file's name, a number.
fn key_for(source: &str, d: &Draft, n: usize) -> String {
    let slug = |s: &str| -> String {
        let s: String = s.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
        s.split('_').filter(|w| !w.is_empty()).collect::<Vec<_>>().join("_").chars().take(28).collect()
    };
    let cat = if d.category.is_empty() { format!("imported_{}", slug(source)) } else { slug(&d.category) };
    let title = slug(&d.title);
    let base = if title.is_empty() || title == cat { cat } else { format!("{cat}.{title}") };
    format!("{base}.i{n}")
}

impl Store {
    /// Saves a parsed import for review. Nothing becomes memory here.
    pub fn stage_import(&self, source: &str, name: &str, drafts: &[Draft]) -> Result<Import> {
        let id = self.atomic(|| {
            self.db.execute("INSERT INTO imports(source,name) VALUES(?,?)", params![source, name])?;
            let id = self.db.last_insert_rowid();
            for d in drafts {
                self.db.execute(
                    "INSERT INTO import_items(import,path,category,title,text) VALUES(?,?,?,?,?)",
                    params![id, d.path, d.category, d.title, d.text],
                )?;
            }
            Ok(id)
        })?;
        self.import(id)
    }
    pub fn import(&self, id: i64) -> Result<Import> {
        let (source, name, created) = self
            .row("SELECT source,name,created FROM imports WHERE id=?", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .ok_or_else(|| anyhow!("That import is gone."))?;
        let items = self.rows(
            "SELECT id,path,category,title,text,state,memory FROM import_items WHERE import=? ORDER BY id",
            [id],
            |r| Ok(ImportItem { id: r.get(0)?, path: r.get(1)?, category: r.get(2)?, title: r.get(3)?, text: r.get(4)?, state: r.get(5)?, memory: r.get(6)? }),
        )?;
        Ok(Import { id, source, name, created, items })
    }
    /// Imports with something still to review, newest first.
    pub fn open_imports(&self) -> Result<Vec<Import>> {
        let ids: Vec<i64> = self.rows("SELECT DISTINCT import FROM import_items WHERE state='pending' ORDER BY import DESC", [], |r| r.get(0))?;
        ids.into_iter().map(|id| self.import(id)).collect()
    }
    /// Applies the owner's review. A kept fact becomes a memory whose source is the imported
    /// text (kept out of every chat), so it is traced, corrected and forgotten like any other.
    pub fn review_import(&self, id: i64, decisions: &[Decision]) -> Result<Import> {
        let import = self.import(id)?;
        self.atomic(|| {
            for d in decisions {
                let Some(item) = import.items.iter().find(|i| i.id == d.id && i.state == "pending") else { continue };
                if !d.keep {
                    self.db.execute("UPDATE import_items SET state='dropped' WHERE id=?", [item.id])?;
                    continue;
                }
                let text = d.text.as_deref().map(str::trim).filter(|t| !t.is_empty()).unwrap_or(&item.text).to_string();
                if text.chars().count() > MAX_FACT || text.chars().filter(|c| c.is_alphanumeric()).count() < 3 {
                    return Err(anyhow!("Keep each fact between 3 and {MAX_FACT} characters."));
                }
                let content = if text == item.text {
                    format!("Imported from {} ({}):\n{}", import.source, item.path, text)
                } else {
                    format!("Imported from {} ({}), in my words:\n{}\n\nIt said: {}", import.source, item.path, text, item.text)
                };
                self.db.execute(
                    "INSERT INTO messages(role,content,status,origin,chat) VALUES(?,?,?,?,-1)",
                    params![Role::User, content, MessageStatus::Complete, format!("import:{id}:{}", item.id)],
                )?;
                let source = self.db.last_insert_rowid();
                let draft = Draft { path: item.path.clone(), category: item.category.clone(), title: item.title.clone(), text: text.clone() };
                let mut key = key_for(&import.source, &draft, item.id as usize);
                let mut n = 1;
                while self.has_active_key(&key)? {
                    n += 1;
                    key = format!("{}.{n}", key_for(&import.source, &draft, item.id as usize));
                }
                let memory = self.save_memory(&NewMemory {
                    key,
                    quote: text.clone(),
                    source,
                    statement: Some(text),
                    aliases: Some(format!("{} {} imported {}", item.category, item.title, import.source).trim().to_string()),
                    ..Default::default()
                })?;
                self.db.execute("UPDATE import_items SET state='kept',memory=? WHERE id=?", params![memory, item.id])?;
            }
            Ok(())
        })?;
        self.import(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_with_frontmatter_reads_one_fact_per_bullet() {
        let md = "---\nname: Asha\ndescription: The owner's sister, a doctor in Pune\n---\n\n# Asha\n\n- Asha is the owner's older sister.\n- She works as a doctor in Pune.\n";
        let got = parse_markdown("memory/people/asha.md", md);
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[0], Draft { path: "memory/people/asha.md".into(), category: "people".into(), title: "Asha".into(), text: "Asha is the owner's older sister.".into() });
        // No body: the description is the fact.
        let got = parse_markdown("profile.md", "---\nname: Profile\ndescription: Studies CSE at VIT Bhopal\n---\n");
        assert_eq!((got[0].category.as_str(), got[0].text.as_str()), ("profile", "Studies CSE at VIT Bhopal"));
    }

    #[test]
    fn paragraphs_long_text_and_the_pasted_list_all_read() {
        let got = parse_markdown("topics/rust.md", "Likes Rust for systems work.\n\nPrefers small crates.");
        assert_eq!(got.len(), 2);
        let long = "A sentence that goes on. ".repeat(60);
        assert!(parse_markdown("x.md", &long).iter().all(|d| d.text.chars().count() <= MAX_FACT));
        let pasted = "```\n[2026-03-01] - Lives in Pune.\n[unknown] - Is a night owl.\n- Prefers dark mode\n```";
        let got = parse_text("Answer", pasted);
        assert_eq!(got.iter().map(|d| d.text.as_str()).collect::<Vec<_>>(), ["Lives in Pune.", "Is a night owl.", "Prefers dark mode"]);
        let json = r#"{"memories":[{"content":"Has a cat named Miso"},"Drinks chai, not coffee"]}"#;
        assert_eq!(parse_json("memory.json", json).len(), 2);
    }

    #[test]
    fn a_zip_reads_memory_files_and_skips_conversations() {
        use std::io::Write;
        let mut buf = std::io::Cursor::new(Vec::new());
        {
            let mut z = zip::ZipWriter::new(&mut buf);
            let o = zip::write::SimpleFileOptions::default();
            z.start_file("memory/profile.md", o).unwrap();
            z.write_all(b"---\nname: Profile\n---\n- Studies at VIT Bhopal.\n").unwrap();
            z.start_file("memory/people/sairaj.md", o).unwrap();
            z.write_all(b"- Sairaj is the owner's co-founder.\n").unwrap();
            z.start_file("conversations.json", o).unwrap();
            z.write_all(b"[{\"name\":\"chat\"}]").unwrap();
            z.finish().unwrap();
        }
        let got = parse("memory.zip", buf.get_ref()).unwrap();
        assert_eq!(got.len(), 2, "{got:?}");
        assert_eq!(got[0].category, "people");
        assert_eq!(key_for("claude", &got[0], 7), "people.sairaj.i7");
        assert!(parse("empty.txt", b"\n\n").is_err());
    }
}
