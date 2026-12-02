//! Things OSCAR makes: documents and decks from the Doc and Deck Wizards, and the files code
//! leaves behind. Each is made in the runner (the OSCAR Box), checked as rendered pages, kept
//! as numbered versions under the insides, and the newest is copied to the OSCAR folder's
//! Creations. Changing one part makes a new version from the old spec with only that part
//! replaced.
use crate::{
    home::free_name,
    runner::{Job, Language, Outcome},
    runtime::Runtime,
    store::Store,
};
use anyhow::{anyhow, Result};
use rusqlite::params;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    time::Duration,
};
use tokio_util::sync::CancellationToken;

/// The wizard engines, carried inside OSCAR and copied into every run.
const ENGINE: &[(&str, &[u8])] = &[
    ("wizards/house.py", include_bytes!("../../../box/wizards/house.py")),
    ("wizards/check.py", include_bytes!("../../../box/wizards/check.py")),
    ("wizards/deck.py", include_bytes!("../../../box/wizards/deck.py")),
    ("wizards/doc.py", include_bytes!("../../../box/wizards/doc.py")),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Doc,
    Deck,
    Run,
}
impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Kind::Doc => "doc",
            Kind::Deck => "deck",
            Kind::Run => "run",
        }
    }
    fn parse(s: &str) -> Kind {
        match s {
            "doc" => Kind::Doc,
            "deck" => Kind::Deck,
            _ => Kind::Run,
        }
    }
    /// The list in a spec that "slide 3" or "section 2" points into.
    fn parts(self) -> &'static str {
        match self {
            Kind::Deck => "slides",
            _ => "sections",
        }
    }
}

#[derive(Debug, Serialize)]
pub struct ArtifactVersion {
    pub n: i64,
    pub note: String,
    /// Where this version's files are.
    pub folder: String,
    pub files: Vec<String>,
    pub problems: Vec<String>,
    pub pages: i64,
    /// Page images, relative to the folder.
    pub preview: Vec<String>,
    pub at: String,
}

#[derive(Debug, Serialize)]
pub struct Artifact {
    pub id: i64,
    pub kind: Kind,
    pub title: String,
    pub turn: Option<i64>,
    /// Oldest first.
    pub versions: Vec<ArtifactVersion>,
}

impl Store {
    pub fn artifact_new(&self, kind: Kind, title: &str, turn: Option<i64>) -> Result<i64> {
        let title: String = title.trim().chars().take(120).collect();
        self.db.execute(
            "INSERT INTO artifacts(kind,title,turn) VALUES(?,?,?)",
            params![kind.as_str(), if title.is_empty() { "Untitled" } else { &title }, turn],
        )?;
        Ok(self.db.last_insert_rowid())
    }
    pub fn artifact_next(&self, id: i64) -> Result<i64> {
        Ok(self.db.query_row(
            "SELECT COALESCE(MAX(n),0)+1 FROM artifact_versions WHERE artifact=?",
            [id],
            |r| r.get(0),
        )?)
    }
    #[allow(clippy::too_many_arguments)]
    pub fn artifact_add(
        &self,
        id: i64,
        n: i64,
        spec: &str,
        note: &str,
        folder: &str,
        files: &[String],
        problems: &[String],
        pages: i64,
        written: &BTreeMap<String, String>,
    ) -> Result<()> {
        self.db.execute(
            "INSERT INTO artifact_versions(artifact,n,spec,note,folder,files,problems,pages,written) VALUES(?,?,?,?,?,?,?,?,?)",
            params![id, n, spec, note, folder, serde_json::to_string(files)?, serde_json::to_string(problems)?, pages, serde_json::to_string(written)?],
        )?;
        Ok(())
    }
    pub fn artifact(&self, id: i64) -> Result<Artifact> {
        let (kind, title, turn): (String, String, Option<i64>) = self.db.query_row(
            "SELECT kind,title,turn FROM artifacts WHERE id=?",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )?;
        let mut q = self.db.prepare(
            "SELECT n,note,folder,files,problems,pages,at FROM artifact_versions WHERE artifact=? ORDER BY n",
        )?;
        let versions = q
            .query_map([id], |r| {
                let files: String = r.get(3)?;
                let problems: String = r.get(4)?;
                let files: Vec<String> = serde_json::from_str(&files).unwrap_or_default();
                let preview = files.iter().filter(|f| f.starts_with("preview/")).cloned().collect();
                Ok(ArtifactVersion {
                    n: r.get(0)?,
                    note: r.get(1)?,
                    folder: r.get(2)?,
                    files: files.into_iter().filter(|f| !f.starts_with("preview/")).collect(),
                    problems: serde_json::from_str(&problems).unwrap_or_default(),
                    pages: r.get(5)?,
                    preview,
                    at: r.get(6)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(Artifact { id, kind: Kind::parse(&kind), title, turn, versions })
    }
    /// The newest spec and what OSCAR last wrote to Creations (name -> sha256).
    pub fn artifact_latest(&self, id: i64) -> Result<(String, BTreeMap<String, String>)> {
        let (spec, written): (String, String) = self.db.query_row(
            "SELECT spec,written FROM artifact_versions WHERE artifact=? ORDER BY n DESC LIMIT 1",
            [id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        Ok((spec, serde_json::from_str(&written).unwrap_or_default()))
    }
    /// Artifacts made in a reply, oldest first.
    pub fn artifacts_of(&self, turn: i64) -> Result<Vec<i64>> {
        let mut q = self.db.prepare("SELECT id FROM artifacts WHERE turn=? ORDER BY id")?;
        let ids = q.query_map([turn], |r| r.get(0))?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(ids)
    }
    /// The latest things made, newest first, with their parts, so a later turn can name one
    /// to change ("make slide 3 a quote") without the owner knowing its number.
    pub fn artifacts_recent(&self, limit: usize) -> Result<Vec<Value>> {
        let mut q = self.db.prepare(
            "SELECT a.id,a.kind,a.title,v.n,v.spec FROM artifacts a JOIN artifact_versions v ON v.artifact=a.id AND v.n=(SELECT MAX(n) FROM artifact_versions WHERE artifact=a.id) ORDER BY a.id DESC LIMIT ?",
        )?;
        let rows = q
            .query_map([limit as i64], |r| {
                let spec: String = r.get(4)?;
                let spec: Value = serde_json::from_str(&spec).unwrap_or(Value::Null);
                let part = |key: &str, name: &str| -> Vec<String> {
                    spec[key].as_array().into_iter().flatten().enumerate()
                        .map(|(i, p)| {
                            let words = [name, "title", "quote", "text"].iter().find_map(|k| p[*k].as_str()).unwrap_or("");
                            let layout = p["layout"].as_str().map(|l| format!(" ({l})")).unwrap_or_default();
                            format!("{} {}: {words}{layout}", if key == "slides" { "slide" } else { "section" }, i + 1)
                        })
                        .collect()
                };
                let mut parts = part("slides", "title");
                parts.extend(part("sections", "heading"));
                Ok(json!({"artifact": r.get::<_, i64>(0)?, "kind": r.get::<_, String>(1)?, "title": r.get::<_, String>(2)?, "version": r.get::<_, i64>(3)?, "parts": parts}))
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }
    /// The same kind and title already made in this reply, if any.
    pub fn artifact_in_turn(&self, kind: Kind, title: &str, turn: Option<i64>) -> Result<Option<i64>> {
        use rusqlite::OptionalExtension;
        let Some(turn) = turn else { return Ok(None) };
        Ok(self
            .db
            .query_row(
                "SELECT id FROM artifacts WHERE turn=? AND kind=? AND lower(title)=lower(?) ORDER BY id DESC LIMIT 1",
                params![turn, kind.as_str(), title.trim()],
                |r| r.get(0),
            )
            .optional()?)
    }
    /// The newest artifact of a kind with this title, for "change slide 3".
    pub fn artifact_named(&self, title: &str) -> Result<Option<i64>> {
        use rusqlite::OptionalExtension;
        Ok(self
            .db
            .query_row(
                "SELECT id FROM artifacts WHERE lower(title)=lower(?) ORDER BY id DESC LIMIT 1",
                [title.trim()],
                |r| r.get(0),
            )
            .optional()?)
    }
}

fn sha(path: &Path) -> String {
    std::fs::read(path)
        .map(|b| format!("{:x}", Sha256::digest(b)))
        .unwrap_or_default()
}

/// Copies a version's files into `creations/<title>/`. A file there that the owner changed
/// since OSCAR wrote it is left alone; the new one goes beside it under a free name.
fn publish(
    version: &Path,
    files: &[String],
    creations: &Path,
    title: &str,
    before: &BTreeMap<String, String>,
) -> Result<BTreeMap<String, String>> {
    let folder = creations.join(crate::home::safe_name(title));
    std::fs::create_dir_all(&folder)?;
    let mut written = BTreeMap::new();
    for name in files.iter().filter(|f| !f.contains('/')) {
        let from = version.join(name);
        let mut to = folder.join(name);
        if to.exists() {
            let theirs = sha(&to);
            if before.get(name) != Some(&theirs) {
                to = free_name(&folder, name);
            }
        }
        std::fs::copy(&from, &to)?;
        // The kept version is read-only; the owner's copy is theirs to edit.
        let mut perms = std::fs::metadata(&to)?.permissions();
        #[allow(clippy::permissions_set_readonly_false)]
        perms.set_readonly(false);
        std::fs::set_permissions(&to, perms)?;
        written.insert(name.clone(), sha(&to));
    }
    Ok(written)
}

/// Replaces one named part of a spec: "title", "subtitle", "theme", "author", "slide N",
/// "section N", "new slide N" (inserts before N), or a part with `null` to remove it.
pub fn revise(kind: Kind, spec: &mut Value, part: &str, replacement: Value) -> Result<String> {
    let part = part.trim().to_lowercase();
    let words: Vec<&str> = part.split_whitespace().collect();
    let list = kind.parts();
    match words.as_slice() {
        [field @ ("title" | "subtitle" | "theme" | "author" | "date" | "formats")] => {
            spec[*field] = replacement;
            Ok(format!("Changed the {field}"))
        }
        ["new", unit, n] | ["add", unit, n] if list.starts_with(unit.trim_end_matches('s')) => {
            let n: usize = n.parse().map_err(|_| anyhow!("Say which number, like “new slide 3”."))?;
            let items = spec[list].as_array_mut().ok_or_else(|| anyhow!("The spec has no {list}."))?;
            let at = n.saturating_sub(1).min(items.len());
            items.insert(at, replacement);
            Ok(format!("Added {} {}", unit, at + 1))
        }
        [unit, n] if list.starts_with(unit.trim_end_matches('s')) => {
            let n: usize = n.parse().map_err(|_| anyhow!("Say which number, like “slide 3”."))?;
            let items = spec[list].as_array_mut().ok_or_else(|| anyhow!("The spec has no {list}."))?;
            if n == 0 || n > items.len() {
                return Err(anyhow!("There is no {unit} {n}; there are {}.", items.len()));
            }
            if replacement.is_null() {
                items.remove(n - 1);
                Ok(format!("Removed {unit} {n}"))
            } else {
                items[n - 1] = replacement;
                Ok(format!("Changed {unit} {n}"))
            }
        }
        _ => Err(anyhow!(
            "Name one part: title, subtitle, theme, {} N, or new {} N.",
            &list[..list.len() - 1],
            &list[..list.len() - 1]
        )),
    }
}

impl Runtime {
    /// The runner in use (the OSCAR Box, or a fake in tests).
    pub fn runner(&self) -> crate::runner::Shared {
        self.runner.lock().unwrap().clone()
    }
    pub fn set_runner(&self, runner: crate::runner::Shared) {
        *self.runner.lock().unwrap() = runner;
    }
    fn artifact_dir(&self, id: i64, n: i64) -> PathBuf {
        self.homes().insides.join("artifacts").join(id.to_string()).join(format!("v{n}"))
    }

    /// Makes a document or deck from `spec` as a new artifact, or a new version of `into`.
    pub async fn make(
        &self,
        kind: Kind,
        spec: Value,
        note: &str,
        into: Option<i64>,
        turn: Option<i64>,
        cancel: &CancellationToken,
    ) -> Result<Value> {
        let title = spec["title"].as_str().unwrap_or("Untitled").to_owned();
        let engine = match kind {
            Kind::Doc => "wizards/doc.py",
            Kind::Deck => "wizards/deck.py",
            Kind::Run => return Err(anyhow!("Use run_code to run code.")),
        };
        let spec_text = serde_json::to_string_pretty(&spec)?;
        let mut files: Vec<(String, Vec<u8>)> =
            ENGINE.iter().map(|(n, b)| (n.to_string(), b.to_vec())).collect();
        files.push(("spec.json".into(), spec_text.as_bytes().to_vec()));
        let job = Job {
            files,
            command: vec!["python3".into(), engine.into(), "spec.json".into(), "out".into()],
            timeout: Duration::from_secs(300),
            memory_mb: 3072,
            ..Default::default()
        };
        // Made again in the same reply (a model fixing what the check found) is a new version
        // of the same thing, not a second card.
        let (id, again) = match into {
            Some(id) => (id, false),
            None => {
                self.db(move |s| match s.artifact_in_turn(kind, &title, turn)? {
                    Some(id) => Ok((id, true)),
                    None => Ok((s.artifact_new(kind, &title, turn)?, false)),
                })
                .await?
            }
        };
        let note = if again { "Made again" } else { note };
        let n = self.read(move |s| s.artifact_next(id)).await?;
        let scratch = self.artifact_dir(id, n).with_extension("run");
        let _ = std::fs::remove_dir_all(&scratch);
        let outcome = self.runner().run(job, &scratch, cancel).await?;
        let made = scratch.join("out");
        let report: Value = std::fs::read(made.join("report.json"))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or(Value::Null);
        if report.is_null() {
            let _ = std::fs::remove_dir_all(&scratch);
            return Err(anyhow!(
                "The {} could not be made: {}",
                if kind == Kind::Deck { "deck" } else { "document" },
                failure(&outcome)
            ));
        }
        self.keep(id, n, kind, &spec_text, note, &made, &report).await
    }

    /// Records version `n` from the files the run made in `made`.
    async fn keep(
        &self,
        id: i64,
        n: i64,
        kind: Kind,
        spec: &str,
        note: &str,
        made: &Path,
        report: &Value,
    ) -> Result<Value> {
        let folder = self.artifact_dir(id, n);
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(folder.parent().unwrap())?;
        std::fs::rename(made, &folder)?;
        let _ = std::fs::remove_dir_all(folder.with_extension("run"));
        let _ = std::fs::remove_dir_all(folder.join(".build"));
        let strings = |v: &Value| -> Vec<String> {
            v.as_array()
                .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
                .unwrap_or_default()
        };
        let main = strings(&report["files"]);
        let preview = strings(&report["preview"]);
        let problems = strings(&report["problems"]);
        let pages = report["pages"].as_i64().unwrap_or(0);
        let mut all = main.clone();
        all.extend(preview.iter().cloned());
        let (title, before) = {
            let title = self.read(move |s| Ok(s.artifact(id)?.title)).await?;
            let before = self.read(move |s| s.artifact_latest(id)).await.map(|l| l.1).unwrap_or_default();
            (title, before)
        };
        // A kept version never changes: the owner edits the copy in Creations.
        for name in &all {
            let p = folder.join(name);
            if let Ok(meta) = std::fs::metadata(&p) {
                let mut perms = meta.permissions();
                perms.set_readonly(true);
                let _ = std::fs::set_permissions(&p, perms);
            }
        }
        let creations = self.homes().creations()?;
        let (v, m, t) = (folder.clone(), main.clone(), title.clone());
        let written =
            tokio::task::spawn_blocking(move || publish(&v, &m, &creations, &t, &before)).await??;
        let (spec, note, folder_s) = (spec.to_owned(), note.to_owned(), folder.display().to_string());
        let (files, probs) = (all.clone(), problems.clone());
        self.db(move |s| s.artifact_add(id, n, &spec, &note, &folder_s, &files, &probs, pages, &written))
            .await?;
        self.emit(crate::event::Event::Artifact { id });
        Ok(json!({
            "artifact": id, "version": n, "kind": kind.as_str(), "title": title,
            "files": main, "pages": pages, "problems": problems,
            "checked": if problems.is_empty() { "rendered and checked: no overflow, overlap or empty pages" } else { "rendered and checked: fix the problems listed" },
            // The card under the reply shows the thing itself; the reply only reports these facts.
            "reply": "The owner sees this as a card under your reply. Say what was made in a sentence or two, using only the facts here (pages, files, problems), and say plainly if it misses what was asked. Never repeat its content in the reply.",
        }))
    }

    /// Changes one named part of an artifact's newest spec and makes a new version.
    pub async fn revise_artifact(
        &self,
        id: i64,
        part: &str,
        replacement: Value,
        cancel: &CancellationToken,
    ) -> Result<Value> {
        let artifact = self.read(move |s| s.artifact(id)).await?;
        let (spec, _) = self.read(move |s| s.artifact_latest(id)).await?;
        let mut spec: Value = serde_json::from_str(&spec)?;
        let note = revise(artifact.kind, &mut spec, part, replacement)?;
        self.make(artifact.kind, spec, &note, Some(id), artifact.turn, cancel).await
    }

    /// Runs code in the runner; what it makes becomes an artifact.
    pub async fn run_code(
        &self,
        language: Language,
        code: String,
        inputs: Vec<(String, Vec<u8>)>,
        network: bool,
        turn: Option<i64>,
        cancel: &CancellationToken,
    ) -> Result<Value> {
        let job = Job {
            files: inputs,
            code: Some((language, code)),
            network,
            ..Default::default()
        };
        let scratch = self
            .homes()
            .insides
            .join("artifacts")
            .join(format!("run-{}", uuid::Uuid::new_v4().simple()));
        let outcome = self.runner().run(job, &scratch, cancel).await?;
        let mut result = json!({
            "exit": outcome.exit, "timed_out": outcome.timed_out,
            "stdout": crate::text::truncate(&outcome.stdout, 4000),
            "stderr": crate::text::truncate(&outcome.stderr, 2000),
        });
        if outcome.files.is_empty() {
            let _ = std::fs::remove_dir_all(&scratch);
            return Ok(result);
        }
        // What the run made is kept like any creation: the files flat, at the top.
        let made = scratch.join("made");
        std::fs::create_dir_all(&made)?;
        let mut names = vec![];
        for rel in &outcome.files {
            let from = scratch.join(rel);
            let name = rel.rsplit('/').next().unwrap_or(rel).to_owned();
            let to = free_name(&made, &name);
            std::fs::rename(&from, &to)?;
            names.push(to.file_name().unwrap().to_string_lossy().into_owned());
        }
        let title = format!("Run {}", chrono::Local::now().format("%Y-%m-%d %H.%M"));
        let id = self.db(move |s| s.artifact_new(Kind::Run, &title, turn)).await?;
        let report = json!({"files": names, "problems": [], "preview": [], "pages": 0});
        let kept = self.keep(id, 1, Kind::Run, "", "From code", &made, &report).await?;
        let _ = std::fs::remove_dir_all(&scratch);
        result["artifact"] = kept["artifact"].clone();
        result["files"] = kept["files"].clone();
        Ok(result)
    }

    /// The owner's copy of a file in Creations.
    pub async fn creation_of(&self, id: i64, name: &str) -> Option<PathBuf> {
        let title = self.read(move |s| Ok(s.artifact(id)?.title)).await.ok()?;
        let (_, written) = self.read(move |s| s.artifact_latest(id)).await.ok()?;
        written.contains_key(name).then(|| {
            self.homes().folder.join("Creations").join(crate::home::safe_name(&title)).join(name)
        })
    }
    /// One of a version's files, for the panel.
    pub async fn artifact_file(&self, id: i64, n: i64, name: &str) -> Result<PathBuf> {
        let artifact = self.read(move |s| s.artifact(id)).await?;
        let v = artifact
            .versions
            .iter()
            .find(|v| v.n == n)
            .ok_or_else(|| anyhow!("There is no version {n}."))?;
        if !v.files.iter().chain(v.preview.iter()).any(|f| f == name) {
            return Err(anyhow!("That file is not part of this version."));
        }
        Ok(PathBuf::from(&v.folder).join(name))
    }
}

/// Why a run made nothing, in a sentence or two.
fn failure(o: &Outcome) -> String {
    if o.timed_out {
        return "it ran out of time.".into();
    }
    let err = o.stderr.trim();
    let tail: String = err.lines().rev().take(6).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
    if tail.is_empty() {
        format!("the engine stopped (exit {:?}).", o.exit)
    } else {
        tail
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_revision_changes_only_the_named_part() {
        let mut spec = json!({"title": "T", "theme": "paper", "slides": [{"layout": "title"}, {"layout": "points", "points": ["a"]}, {"layout": "closing"}]});
        let before = spec.clone();
        revise(Kind::Deck, &mut spec, "slide 2", json!({"layout": "quote", "quote": "q"})).unwrap();
        assert_eq!(spec["slides"][1]["layout"], "quote");
        assert_eq!(spec["slides"][0], before["slides"][0]);
        assert_eq!(spec["slides"][2], before["slides"][2]);
        assert_eq!(spec["theme"], "paper");
        revise(Kind::Deck, &mut spec, "Theme", json!("graphite")).unwrap();
        assert_eq!(spec["theme"], "graphite");
        revise(Kind::Deck, &mut spec, "new slide 2", json!({"layout": "statement"})).unwrap();
        assert_eq!(spec["slides"].as_array().unwrap().len(), 4);
        revise(Kind::Deck, &mut spec, "slide 2", Value::Null).unwrap();
        assert_eq!(spec["slides"].as_array().unwrap().len(), 3);
        assert!(revise(Kind::Deck, &mut spec, "slide 9", json!({})).is_err());
        let mut doc = json!({"title": "D", "sections": [{"heading": "a"}, {"heading": "b"}]});
        revise(Kind::Doc, &mut doc, "section 2", json!({"heading": "B"})).unwrap();
        assert_eq!(doc["sections"][1]["heading"], "B");
        assert_eq!(doc["sections"][0]["heading"], "a");
    }

    #[test]
    fn the_latest_made_things_list_their_newest_parts() {
        let d = tempfile::tempdir().unwrap();
        let s = Store::open(&d.path().join("oscar.sqlite")).unwrap();
        let deck = s.artifact_new(Kind::Deck, "Sleep", None).unwrap();
        let v1 = json!({"slides": [{"layout": "title", "title": "Sleep"}, {"layout": "points", "title": "Habits"}]});
        s.artifact_add(deck, 1, &v1.to_string(), "", "f", &[], &[], 2, &BTreeMap::new()).unwrap();
        let v2 = json!({"slides": [{"layout": "title", "title": "Sleep"}, {"layout": "quote", "quote": "Rest"}, {"layout": "closing", "title": "Thanks"}]});
        s.artifact_add(deck, 2, &v2.to_string(), "", "f", &[], &[], 3, &BTreeMap::new()).unwrap();
        let doc = s.artifact_new(Kind::Doc, "Herbs", None).unwrap();
        s.artifact_add(doc, 1, &json!({"sections": [{"heading": "Pots"}]}).to_string(), "", "f", &[], &[], 1, &BTreeMap::new()).unwrap();
        let made = s.artifacts_recent(5).unwrap();
        assert_eq!(made[0]["artifact"], doc);
        assert_eq!(made[0]["parts"], json!(["section 1: Pots"]));
        assert_eq!(made[1]["version"], 2);
        assert_eq!(made[1]["parts"], json!(["slide 1: Sleep (title)", "slide 2: Rest (quote)", "slide 3: Thanks (closing)"]));
        // Made again in the same reply finds the first; another reply or kind does not.
        let t = s.artifact_new(Kind::Doc, "Herb Guide", Some(7)).unwrap();
        assert_eq!(s.artifact_in_turn(Kind::Doc, "herb guide ", Some(7)).unwrap(), Some(t));
        assert_eq!(s.artifact_in_turn(Kind::Doc, "Herb Guide", Some(8)).unwrap(), None);
        assert_eq!(s.artifact_in_turn(Kind::Deck, "Herb Guide", Some(7)).unwrap(), None);
        assert_eq!(s.artifact_in_turn(Kind::Doc, "Herb Guide", None).unwrap(), None);
    }

    #[test]
    fn creations_never_overwrite_the_owners_changes() {
        let dir = tempfile::tempdir().unwrap();
        let (v, c) = (dir.path().join("v"), dir.path().join("c"));
        std::fs::create_dir_all(&v).unwrap();
        std::fs::write(v.join("a.pdf"), b"one").unwrap();
        let w1 = publish(&v, &["a.pdf".into()], &c, "Plan", &BTreeMap::new()).unwrap();
        std::fs::write(v.join("a.pdf"), b"two").unwrap();
        let w2 = publish(&v, &["a.pdf".into()], &c, "Plan", &w1).unwrap();
        assert_eq!(std::fs::read(c.join("Plan/a.pdf")).unwrap(), b"two");
        // The owner edits it; the next version goes beside it.
        std::fs::write(c.join("Plan/a.pdf"), b"mine").unwrap();
        std::fs::write(v.join("a.pdf"), b"three").unwrap();
        publish(&v, &["a.pdf".into()], &c, "Plan", &w2).unwrap();
        assert_eq!(std::fs::read(c.join("Plan/a.pdf")).unwrap(), b"mine");
        assert_eq!(std::fs::read_dir(c.join("Plan")).unwrap().count(), 2);
    }
}
