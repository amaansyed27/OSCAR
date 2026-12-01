//! Skills from skills.sh: search its public index, then install one skill folder (SKILL.md and
//! what sits beside it) from the GitHub repository it lives in. SKILL.md stays the format; an
//! installed skill is a user skill like any other, so its scripts still ask before running.
use crate::runtime::Runtime;
use anyhow::{anyhow, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{Cursor, Read};
use std::path::{Component, Path, PathBuf};

/// Largest download, unpacked total and file count accepted for one repository.
const MAX_DOWNLOAD: u64 = 10 << 20;
const MAX_UNPACKED: u64 = 25 << 20;
const MAX_FILES: usize = 1000;
/// Entries looked through in a repository archive to find the skill.
const MAX_ENTRIES: usize = 50_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Listing {
    /// "owner/repo".
    pub source: String,
    pub skill_id: String,
    pub name: String,
    #[serde(default)]
    pub installs: u64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallForm {
    pub source: String,
    pub skill_id: String,
}

/// Where skills.sh and GitHub's archives are. A local stand-in only in debug builds.
#[derive(Clone)]
pub struct Bases {
    pub search: String,
    pub archive: String,
}
impl Bases {
    pub fn public() -> Self {
        Self {
            search: "https://skills.sh".into(),
            archive: "https://codeload.github.com".into(),
        }
    }
    pub fn at(base: &str) -> Result<Self> {
        let u = url::Url::parse(base)?;
        if !cfg!(debug_assertions) || !matches!(u.host_str(), Some("127.0.0.1" | "localhost")) {
            return Err(anyhow!("Skills can only be redirected to a local test server."));
        }
        let b = base.trim_end_matches('/').to_string();
        Ok(Self { search: b.clone(), archive: b })
    }
}

fn plain(part: &str) -> bool {
    !part.is_empty()
        && part.len() <= 100
        && part != "."
        && part != ".."
        && part
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn http() -> Result<reqwest::Client> {
    Ok(reqwest::Client::builder()
        .user_agent("OSCAR")
        .timeout(std::time::Duration::from_secs(30))
        .build()?)
}

pub async fn search(bases: &Bases, query: &str) -> Result<Vec<Listing>> {
    let q = query.trim();
    if q.chars().count() < 2 {
        return Ok(vec![]);
    }
    let mut url = url::Url::parse(&format!("{}/api/search", bases.search))?;
    url.query_pairs_mut().append_pair("q", q);
    let r = http()?.get(url).send().await?;
    if !r.status().is_success() {
        return Err(anyhow!("skills.sh didn't answer ({}).", r.status().as_u16()));
    }
    let body: Value = r.json().await?;
    let list: Vec<Listing> = serde_json::from_value(body["skills"].clone()).unwrap_or_default();
    Ok(list
        .into_iter()
        .filter(|l| l.source.split('/').count() == 2 && l.source.split('/').all(plain))
        .take(30)
        .collect())
}

/// The repository's archive, size-checked.
async fn download(bases: &Bases, source: &str) -> Result<Vec<u8>> {
    let url = format!("{}/{source}/zip/HEAD", bases.archive);
    let mut r = http()?.get(url).send().await?;
    if !r.status().is_success() {
        return Err(anyhow!("GitHub didn't have {source} ({}).", r.status().as_u16()));
    }
    let too_big = || anyhow!("{source} is too large to download (over 10 MB).");
    if r.content_length().is_some_and(|n| n > MAX_DOWNLOAD) {
        return Err(too_big());
    }
    let mut bytes = vec![];
    while let Some(chunk) = r.chunk().await? {
        bytes.extend_from_slice(&chunk);
        if bytes.len() as u64 > MAX_DOWNLOAD {
            return Err(too_big());
        }
    }
    Ok(bytes)
}

type Archive = zip::ZipArchive<Cursor<Vec<u8>>>;

/// The folder in the archive holding the skill: the one whose SKILL.md is named `id`.
/// Returns its prefix inside the archive.
fn find(archive: &mut Archive, id: &str) -> Result<String> {
    if archive.len() > MAX_ENTRIES {
        return Err(anyhow!("The repository has too many files to look through."));
    }
    for i in 0..archive.len() {
        let mut f = archive.by_index(i)?;
        let Some(path) = f.enclosed_name() else {
            continue;
        };
        let is_skill = path
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("SKILL.md"));
        if !is_skill || f.size() > 256 << 10 {
            continue;
        }
        let prefix = f
            .name()
            .rsplit_once('/')
            .map(|(p, _)| format!("{p}/"))
            .unwrap_or_default();
        let mut text = String::new();
        let _ = (&mut f).take(256 << 10).read_to_string(&mut text);
        let named = crate::skills::parse(&text)
            .ok()
            .and_then(|(k, _)| k.get("name").cloned());
        if named.as_deref() == Some(id) {
            return Ok(prefix);
        }
    }
    Err(anyhow!("{id} isn't in that repository any more."))
}

/// Unpacks the files under `prefix` into `to`, refusing anything that would leave it.
fn unpack(archive: &mut Archive, prefix: &str, to: &Path) -> Result<usize> {
    let mut total = 0u64;
    let mut count = 0;
    for i in 0..archive.len() {
        let mut f = archive.by_index(i)?;
        let Some(rest) = f.name().strip_prefix(prefix).map(str::to_owned) else {
            continue;
        };
        if rest.is_empty() || f.is_dir() {
            continue;
        }
        let rel = PathBuf::from(&rest);
        if !rel.components().all(|c| matches!(c, Component::Normal(_))) || f.is_symlink() {
            return Err(anyhow!("The skill has a file outside its folder."));
        }
        count += 1;
        if count > MAX_FILES {
            return Err(anyhow!("The skill is too large to install."));
        }
        let path = to.join(rel);
        std::fs::create_dir_all(path.parent().unwrap_or(to))?;
        let mut out = std::fs::File::create(&path)?;
        // Counted as written: an archive's own sizes can lie.
        total += std::io::copy(&mut (&mut f).take(MAX_UNPACKED - total + 1), &mut out)?;
        if total > MAX_UNPACKED {
            return Err(anyhow!("The skill is too large to install."));
        }
    }
    Ok(count)
}

impl Runtime {
    fn skill_bases(&self) -> Bases {
        self.platform.skills_base().unwrap_or_else(Bases::public)
    }

    pub(crate) async fn search_skills(&self, query: String) -> Result<Value> {
        let installed: Vec<String> = self.skills().await.into_iter().map(|s| s.name).collect();
        let list = search(&self.skill_bases(), &query).await?;
        let rows: Vec<Value> = list
            .into_iter()
            .map(|l| {
                let have = installed.contains(&l.skill_id) || installed.contains(&l.name);
                json!({"source": l.source, "skillId": l.skill_id, "name": l.name,
                       "installs": l.installs, "installed": have})
            })
            .collect();
        Ok(json!(rows))
    }

    /// Installs one skill as a user skill. An existing skill of that name is left alone.
    pub(crate) async fn install_skill(&self, form: InstallForm) -> Result<Value> {
        let parts: Vec<&str> = form.source.split('/').collect();
        if parts.len() != 2 || !parts.iter().all(|p| plain(p)) || !plain(&form.skill_id) {
            return Err(anyhow!("That doesn't look like a skills.sh skill."));
        }
        let id = form.skill_id.clone();
        if self.skills().await.iter().any(|s| s.name == id) {
            return Err(anyhow!("A skill called {id} is already installed."));
        }
        let root = self.data_dir().join("skills");
        let to = root.join(&id);
        if to.exists() {
            return Err(anyhow!("A skill folder called {id} already exists."));
        }
        let bytes = download(&self.skill_bases(), &form.source).await?;
        let staging = root.join(format!(".{id}.{}.installing", uuid::Uuid::new_v4().simple()));
        let done = {
            let staging = staging.clone();
            let id = id.clone();
            tokio::task::spawn_blocking(move || -> Result<()> {
                let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
                let prefix = find(&mut archive, &id)?;
                std::fs::create_dir_all(&staging)?;
                unpack(&mut archive, &prefix, &staging)?;
                let skill = crate::skills::load(&staging, "user")?;
                if skill.name != id {
                    return Err(anyhow!("That skill calls itself {}, not {id}.", skill.name));
                }
                Ok(())
            })
            .await
            .unwrap_or_else(|e| Err(anyhow!("The install stopped: {e}")))
        };
        if let Err(e) = done {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(e);
        }
        if let Err(e) = std::fs::rename(&staging, &to) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(e.into());
        }
        let skill = crate::skills::load(&to, "user")?;
        Ok(json!({"name": skill.name, "description": skill.description, "license": skill.license,
                  "scripts": skill.scripts, "from": form.source}))
    }
    /// Adds a skill from a folder on this computer (one holding SKILL.md) as a user skill.
    /// The folder is copied, never linked, and an existing skill of that name is left alone.
    pub(crate) async fn import_skill(&self, folder: String) -> Result<Value> {
        let from = std::path::PathBuf::from(folder.trim());
        let skill = crate::skills::load(&from, "user").map_err(|e| anyhow!("That folder isn't a skill: {e}"))?;
        let id = skill.name.clone();
        if !plain(&id) {
            return Err(anyhow!("A skill's name must be plain letters, digits and dashes."));
        }
        if self.skills().await.iter().any(|s| s.name == id) {
            return Err(anyhow!("A skill called {id} is already installed."));
        }
        let root = self.data_dir().join("skills");
        let to = root.join(&id);
        if to.exists() {
            return Err(anyhow!("A skill folder called {id} already exists."));
        }
        let staging = root.join(format!(".{id}.{}.installing", uuid::Uuid::new_v4().simple()));
        let copied = {
            let (from, staging) = (from.clone(), staging.clone());
            tokio::task::spawn_blocking(move || copy_folder(&from, &staging, &mut 0))
                .await
                .unwrap_or_else(|e| Err(anyhow!("The import stopped: {e}")))
        };
        if let Err(e) = copied.and_then(|_| std::fs::rename(&staging, &to).map_err(Into::into)) {
            let _ = std::fs::remove_dir_all(&staging);
            return Err(e);
        }
        let skill = crate::skills::load(&to, "user")?;
        Ok(json!({"name": skill.name, "description": skill.description, "license": skill.license,
                  "scripts": skill.scripts, "from": folder}))
    }
}

/// Copies a skill folder: plain files and folders only (links and .git are skipped), at most
/// 50 MB in all, so a wrong pick (a whole drive) stops early instead of filling the disk.
fn copy_folder(from: &std::path::Path, to: &std::path::Path, bytes: &mut u64) -> Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let name = entry.file_name();
        if name.to_string_lossy().starts_with(".git") {
            continue;
        }
        if kind.is_dir() {
            copy_folder(&entry.path(), &to.join(&name), bytes)?;
        } else if kind.is_file() {
            *bytes += std::fs::copy(entry.path(), to.join(&name))?;
            if *bytes > 50 * 1024 * 1024 {
                return Err(anyhow!("That folder is too big for a skill (over 50 MB)."));
            }
        }
    }
    Ok(())
}
