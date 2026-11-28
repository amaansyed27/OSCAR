//! Change triggers. A folder watch runs its automation when files change (debounced, and not
//! for OSCAR's own writes). A poll checks a page, a search or a read-only tool on its interval
//! and runs the automation only when the result's digest changes.
use super::{Automation, PollSource, Trigger};
use crate::runtime::Runtime;
use anyhow::{anyhow, Result};
use notify_debouncer_mini::{new_debouncer, notify::RecursiveMode, DebounceEventResult, Debouncer};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::{Duration, Instant},
};

/// How long a burst of file events settles before one run.
const SETTLE: Duration = Duration::from_secs(2);
/// A change to a path OSCAR itself wrote this recently is OSCAR's own.
const OWN_WRITE: Duration = Duration::from_secs(10);
/// Most text a watched page or result may carry into a run.
const NOTE_CHARS: usize = 4000;

pub struct Watch {
    _debouncer: Debouncer<notify_debouncer_mini::notify::RecommendedWatcher>,
}

/// Paths OSCAR wrote through a tool, so their change events are not mistaken for the owner's.
static OWN: Mutex<Vec<(PathBuf, Instant)>> = Mutex::new(Vec::new());

/// Remembers the paths a write call names (any string argument that looks like a path).
pub fn note_own_writes(arguments: &str) {
    let Ok(Value::Object(map)) = serde_json::from_str::<Value>(arguments) else {
        return;
    };
    let mut own = OWN.lock().unwrap();
    own.retain(|(_, at)| at.elapsed() < OWN_WRITE);
    for v in map.values() {
        if let Some(text) = v.as_str() {
            if text.len() < 400 && (text.contains('/') || text.contains('\\')) {
                own.push((PathBuf::from(text), Instant::now()));
            }
        }
    }
}
fn own_write(path: &Path) -> bool {
    let own = OWN.lock().unwrap();
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_owned());
    let path = canon(path);
    own.iter()
        .any(|(p, at)| at.elapsed() < OWN_WRITE && canon(p) == path)
}

pub fn digest(text: &str) -> String {
    let hash = Sha256::digest(text.as_bytes());
    hash.iter().take(16).map(|b| format!("{b:02x}")).collect()
}

impl Runtime {
    /// Starts the folder watch an automation needs, if it has one.
    pub(crate) fn watch(&self, a: &Automation) {
        let Trigger::Files { folder } = &a.draft.trigger else {
            return;
        };
        let (id, folder) = (a.id, PathBuf::from(folder));
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Vec<PathBuf>>();
        let whole = folder.clone();
        let made = new_debouncer(SETTLE, move |res: DebounceEventResult| {
            use notify_debouncer_mini::DebouncedEventBatch as Batch;
            let paths = match res {
                Ok(Batch::Events(events)) => events.into_iter().map(|e| e.path).collect(),
                // Events were lost: the folder as a whole changed.
                Ok(_) => vec![whole.clone()],
                Err(_) => return,
            };
            let _ = tx.send(paths);
        });
        let Ok(mut debouncer) = made else { return };
        if debouncer
            .watcher()
            .watch(&folder, RecursiveMode::Recursive)
            .is_err()
        {
            return;
        }
        self.automations.watches.lock().unwrap().insert(
            id,
            Watch {
                _debouncer: debouncer,
            },
        );
        let Some(me) = self.me.upgrade() else { return };
        let data = self.data_dir().to_owned();
        tokio::spawn(async move {
            while let Some(paths) = rx.recv().await {
                let mut changed: Vec<PathBuf> = paths
                    .into_iter()
                    .filter(|p| !own_write(p) && !p.starts_with(&data))
                    .collect();
                changed.sort();
                changed.dedup();
                // Changes while this automation runs, or just after, are its own doing; a run on
                // them would only see its own work and could loop.
                if changed.is_empty() || me.automations.busy(id, SETTLE * 3) {
                    continue;
                }
                if !me.automations.watches.lock().unwrap().contains_key(&id) {
                    break;
                }
                let names: Vec<String> = changed
                    .iter()
                    .take(20)
                    .map(|p| p.strip_prefix(&folder).unwrap_or(p).display().to_string())
                    .collect();
                let note = format!(
                    "Files changed in {}: {}{}",
                    folder.display(),
                    names.join(", "),
                    if changed.len() > 20 {
                        format!(" and {} more", changed.len() - 20)
                    } else {
                        String::new()
                    }
                );
                me.spawn_run(id, "change", Some(note));
            }
        });
    }
    pub(crate) fn unwatch(&self, id: i64) {
        self.automations.watches.lock().unwrap().remove(&id);
    }

    /// Checks a poll's source; runs the automation when the result changed since last time.
    /// The first check only records what is there.
    pub(crate) fn spawn_poll(&self, a: Automation, cause: &'static str) {
        let Some(me) = self.me.upgrade() else { return };
        tokio::spawn(async move {
            let _ = me.poll(a, cause).await;
        });
    }
    pub async fn poll(&self, a: Automation, cause: &'static str) -> Result<bool> {
        let Trigger::Poll { source, .. } = &a.draft.trigger else {
            return Ok(false);
        };
        // The same limits as a run, before anything is fetched or searched.
        if self.held_back(&a).await.is_some() {
            return Ok(false);
        }
        if matches!(source, PollSource::Search { .. }) && !self.web_allowed().await {
            return Ok(false); // Search is off: nothing is spent until it is on again.
        }
        let text = match super::engine::checking(&a, self.read_source(source)).await {
            Ok(text) => text,
            Err(e) => {
                // A failed check is a failed run without a model call; three in a row pause it.
                self.failed_check(&a, cause, &format!("The check failed: {e}"))
                    .await?;
                return Ok(true);
            }
        };
        let (id, now) = (a.id, digest(&text));
        let before = self.read(move |s| s.digest(id)).await?;
        let n = now.clone();
        self.db(move |s| s.set_digest(id, &n)).await?;
        if before.is_empty() || before == now {
            return Ok(false);
        }
        let note = crate::text::truncate(&text, NOTE_CHARS / 3);
        self.run_automation(id, "change", Some(format!("New content:\n{note}")))
            .await?;
        Ok(true)
    }
    async fn read_source(&self, source: &PollSource) -> Result<String> {
        match source {
            PollSource::Url { url } => fetch_page(url).await,
            PollSource::Search { query } => {
                let decision = crate::providers::routing::Decision {
                    task: "research".into(),
                    search: true,
                    complex: false,
                    vision: false,
                    reasoning: "low".into(),
                    explanation: String::new(),
                };
                let cancel = tokio_util::sync::CancellationToken::new();
                let found =
                    crate::providers::research::research(&self.platform, query, &decision, &cancel)
                        .await?;
                let mut lines: Vec<String> = found
                    .sources
                    .iter()
                    .map(|s| {
                        format!(
                            "{} — {}",
                            s["title"].as_str().unwrap_or(""),
                            s["url"].as_str().unwrap_or("")
                        )
                    })
                    .collect();
                lines.sort();
                Ok(lines.join("\n"))
            }
            PollSource::Tool { tool, arguments } => {
                let mut tainted = false;
                let cancel = tokio_util::sync::CancellationToken::new();
                let result = self
                    .mcp_call(tool, &arguments.to_string(), 0, &mut tainted, &cancel)
                    .await?;
                Ok(result["content"].as_str().unwrap_or_default().to_owned())
            }
        }
    }
}

/// Fetches a page through the same guard as provider calls: public addresses only, no
/// redirects, a bounded body. Query strings are allowed here; the host check ignores them.
pub async fn fetch_page(raw: &str) -> Result<String> {
    let full = url::Url::parse(raw).map_err(|_| anyhow!("{raw} isn't a web address."))?;
    let mut bare = full.clone();
    bare.set_query(None);
    bare.set_fragment(None);
    let client = crate::providers::network::client_for(bare.as_str()).await?;
    // The site's robots.txt is asked first; a missing or unreadable one allows the check.
    let mut robots_url = bare.clone();
    robots_url.set_path("/robots.txt");
    if let Ok(r) = client
        .get(robots_url)
        .header("user-agent", AGENT)
        .send()
        .await
    {
        if r.status().is_success() {
            if let Ok(bytes) = crate::providers::network::bounded(r, 500_000).await {
                if !robots_allow(&String::from_utf8_lossy(&bytes), bare.path()) {
                    return Err(anyhow!(
                        "{} asks robots not to read {}, so OSCAR won't watch it.",
                        bare.host_str().unwrap_or("The site"),
                        bare.path()
                    ));
                }
            }
        }
    }
    let response = client.get(full).header("user-agent", AGENT).send().await?;
    if !response.status().is_success() {
        return Err(anyhow!("The page answered {}.", response.status()));
    }
    let bytes = crate::providers::network::bounded(response, 2_000_000).await?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(visible_text(&text))
}

const AGENT: &str = "OSCAR page watch";
/// One robots.txt group: its user agents, then its rules as (allow, path prefix).
type Group = (Vec<String>, Vec<(bool, String)>);

/// Whether robots.txt lets OSCAR read `path`: the rules for "oscar" if there are any, else
/// those for "*"; the longest matching Allow or Disallow wins, Allow on a tie.
fn robots_allow(robots: &str, path: &str) -> bool {
    let mut groups: Vec<Group> = vec![];
    let mut in_agents = false;
    for line in robots.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let (key, value) = (key.trim().to_ascii_lowercase(), value.trim().to_owned());
        match key.as_str() {
            "user-agent" => {
                if !in_agents {
                    groups.push((vec![], vec![]));
                }
                in_agents = true;
                groups
                    .last_mut()
                    .unwrap()
                    .0
                    .push(value.to_ascii_lowercase());
            }
            "allow" | "disallow" => {
                in_agents = false;
                if let Some(g) = groups.last_mut() {
                    if !value.is_empty() {
                        g.1.push((key == "allow", value));
                    }
                }
            }
            _ => in_agents = false,
        }
    }
    let pick = |name: &str| {
        groups
            .iter()
            .filter(|g| g.0.iter().any(|a| a == name))
            .flat_map(|g| g.1.clone())
            .collect::<Vec<_>>()
    };
    let mut rules = pick("oscar");
    if rules.is_empty() && !groups.iter().any(|g| g.0.iter().any(|a| a == "oscar")) {
        rules = pick("*");
    }
    let matches = |pattern: &str| {
        let anchored = pattern.ends_with('$');
        let pattern = pattern.trim_end_matches('$');
        let mut rest = path;
        for (i, part) in pattern.split('*').enumerate() {
            match (i, rest.find(part)) {
                (0, _) if !rest.starts_with(part) => return false,
                (0, _) => rest = &rest[part.len()..],
                (_, Some(at)) => rest = &rest[at + part.len()..],
                (_, None) => return false,
            }
        }
        !anchored || rest.is_empty()
    };
    let best = rules
        .iter()
        .filter(|(_, p)| matches(p))
        .max_by_key(|(allow, p)| (p.len(), *allow));
    best.is_none_or(|(allow, _)| *allow)
}

/// Page text without markup, scripts or styles, so a rotating ad id isn't a "change".
fn visible_text(html: &str) -> String {
    let re = |p: &str| regex::Regex::new(p).unwrap();
    let text = re(r"(?is)<(script|style|noscript)[^>]*>.*?</(script|style|noscript)>")
        .replace_all(html, " ");
    let text = re(r"(?s)<[^>]+>").replace_all(&text, " ");
    let text = text.replace("&nbsp;", " ").replace("&amp;", "&");
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn page_text_ignores_markup_and_scripts() {
        let a = visible_text("<html><script>var t=123</script><p>Price: <b>10</b></p></html>");
        let b = visible_text("<html><script>var t=456</script><p>Price:  <b>10</b></p></html>");
        assert_eq!(a, "Price: 10");
        assert_eq!(digest(&a), digest(&b));
    }
    #[test]
    fn robots_rules_are_read_like_crawlers_read_them() {
        let r = "User-agent: *\nDisallow: /private\nAllow: /private/open\n\nUser-agent: other\nDisallow: /";
        assert!(robots_allow(r, "/news"));
        assert!(!robots_allow(r, "/private/x"));
        assert!(robots_allow(r, "/private/open/page"));
        assert!(!robots_allow("User-agent: *\nDisallow: /", "/anything"));
        assert!(
            robots_allow("User-agent: *\nDisallow:", "/anything"),
            "an empty Disallow allows all"
        );
        assert!(!robots_allow(
            "User-agent: *\nDisallow: /*.pdf$",
            "/a/b.pdf"
        ));
        assert!(robots_allow(
            "User-agent: *\nDisallow: /*.pdf$",
            "/a/b.pdf.html"
        ));
        // A group for OSCAR replaces the "*" rules.
        assert!(robots_allow(
            "User-agent: *\nDisallow: /\n\nUser-agent: oscar\nAllow: /",
            "/x"
        ));
        assert!(robots_allow("", "/x"));
    }
    #[test]
    fn own_writes_are_recognised_for_a_short_while() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("notes.md");
        std::fs::write(&file, "x").unwrap();
        assert!(!own_write(&file));
        note_own_writes(
            &serde_json::json!({"path": file.to_string_lossy(), "content": "x"}).to_string(),
        );
        assert!(own_write(&file));
    }
}
