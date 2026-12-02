//! OSCAR's two homes. Its insides (`~/.oscar`: settings, the database, sealed tokens, skills,
//! cache, logs, the box) and the OSCAR folder (`~/OSCAR`), which holds the owner's things.
//!
//! `OSCAR_DATA_DIR` points the insides somewhere else for tests; the OSCAR folder then defaults
//! to a folder inside it, so a test never touches the real homes.
use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// Where the owner moved things to, kept in the insides.
const PLACES: &str = "places.json";
/// Written once the move out of `%APPDATA%\oscar` has run, so it never runs twice.
pub const MIGRATED: &str = "migrated-from-appdata.json";

/// The folders a slice uses inside the OSCAR folder. Each slice adds only its own.
pub const FOLDERS: &[&str] = &["Creations", "Received"];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct Places {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    folder: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    r#box: Option<PathBuf>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Homes {
    /// OSCAR's insides.
    pub insides: PathBuf,
    /// The owner's OSCAR folder.
    pub folder: PathBuf,
    /// Where the box's disk and its clean snapshot live.
    pub r#box: PathBuf,
}

fn user_home() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .or_else(|| std::env::var_os("HOME"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `~/.oscar`, unless a test points elsewhere.
pub fn default_insides() -> PathBuf {
    std::env::var_os("OSCAR_DATA_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| user_home().join(".oscar"))
}

impl Homes {
    /// The homes for the insides at `insides`, with any place the owner moved.
    pub fn at(insides: &Path) -> Self {
        let places: Places = std::fs::read(insides.join(PLACES))
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        // Only the real insides get the real OSCAR folder; any other (a test) keeps its own.
        let real = std::env::var_os("OSCAR_DATA_DIR").is_none()
            && insides == user_home().join(".oscar");
        let folder = places.folder.unwrap_or_else(|| {
            std::env::var_os("OSCAR_FOLDER").map(PathBuf::from).unwrap_or_else(|| {
                if real {
                    user_home().join("OSCAR")
                } else {
                    insides.join("OSCAR folder")
                }
            })
        });
        Self {
            r#box: places.r#box.unwrap_or_else(|| insides.join("box")),
            insides: insides.to_owned(),
            folder,
        }
    }
    pub fn resolve() -> Self {
        Self::at(&default_insides())
    }
    pub fn database(&self) -> PathBuf {
        self.insides.join("oscar.sqlite")
    }
    pub fn models(&self) -> PathBuf {
        self.insides.join("models")
    }
    /// A registered folder inside the OSCAR folder, made when first used.
    pub fn place(&self, name: &str) -> Result<PathBuf> {
        if !FOLDERS.contains(&name) {
            return Err(anyhow!("No folder named {name} in the OSCAR folder."));
        }
        let dir = self.folder.join(name);
        std::fs::create_dir_all(&dir)?;
        Ok(dir)
    }
    pub fn creations(&self) -> Result<PathBuf> {
        self.place("Creations")
    }
    pub fn received(&self) -> Result<PathBuf> {
        self.place("Received")
    }
    /// Remembers where the OSCAR folder and the box now live.
    pub fn save(&self) -> Result<()> {
        let places = Places {
            folder: Some(self.folder.clone()),
            r#box: Some(self.r#box.clone()),
        };
        std::fs::create_dir_all(&self.insides)?;
        let tmp = self.insides.join(format!("{PLACES}.tmp"));
        std::fs::write(&tmp, serde_json::to_vec_pretty(&places)?)?;
        std::fs::rename(&tmp, self.insides.join(PLACES))?;
        Ok(())
    }
}

/// A name that is safe on Windows: no reserved characters or device names.
pub fn safe_name(name: &str) -> String {
    let clean: String = name
        .chars()
        .map(|c| if c.is_control() || "<>:\"/\\|?*".contains(c) { '_' } else { c })
        .take(120)
        .collect();
    let clean = clean.trim().trim_matches('.');
    let clean = if clean.is_empty() { "file" } else { clean };
    let (stem, ext) = match clean.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_owned(), format!(".{e}")),
        _ => (clean.to_owned(), String::new()),
    };
    let device = stem.split('.').next().unwrap_or("").to_ascii_uppercase();
    let stem = if ["CON", "PRN", "AUX", "NUL"].contains(&device.as_str())
        || ((device.starts_with("COM") || device.starts_with("LPT"))
            && device.len() == 4
            && device.as_bytes()[3].is_ascii_digit())
    {
        format!("oscar {stem}")
    } else {
        stem
    };
    format!("{stem}{ext}")
}

/// A file name that is safe on Windows and does not overwrite anything in `dir`.
pub fn free_name(dir: &Path, name: &str) -> PathBuf {
    let clean = safe_name(name);
    let (stem, ext) = match clean.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_owned(), format!(".{e}")),
        _ => (clean.clone(), String::new()),
    };
    let mut n = 1;
    loop {
        let candidate = if n == 1 {
            dir.join(format!("{stem}{ext}"))
        } else {
            dir.join(format!("{stem} ({n}){ext}"))
        };
        if !candidate.exists() || n > 9999 {
            return candidate;
        }
        n += 1;
    }
}

/// The size of a file or folder in bytes. Links are not followed.
pub fn size_of(path: &Path) -> u64 {
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if meta.is_file() {
        return meta.len();
    }
    if !meta.is_dir() {
        return 0;
    }
    std::fs::read_dir(path)
        .map(|entries| entries.flatten().map(|e| size_of(&e.path())).sum())
        .unwrap_or(0)
}

/// WebView data an older OSCAR (Electron) left in `%APPDATA%\oscar`. It is not OSCAR's
/// own, so it is left where it is.
const BROWSER_LEFTOVERS: &[&str] = &[
    "blob_storage",
    "Cache",
    "Code Cache",
    "DawnGraphiteCache",
    "DawnWebGPUCache",
    "Extension State",
    "GPUCache",
    "GPUPersistentCache",
    "GrShaderCache",
    "Local Storage",
    "Network",
    "Session Storage",
    "ShaderCache",
    "Shared Dictionary",
    "declarative_performance_observer.db",
    "declarative_performance_observer.db-journal",
    "DevToolsActivePort",
    "DIPS",
    "DIPS-journal",
    "DIPS-wal",
    "Local State",
    "Preferences",
    "EBWebView",
    "webview",
];

#[derive(Debug, Serialize, Deserialize)]
pub struct Migration {
    pub at: String,
    pub from: PathBuf,
    pub backup: PathBuf,
    pub moved: Vec<String>,
    pub left: Vec<String>,
}

fn copy_tree(from: &Path, to: &Path) -> Result<()> {
    let meta = std::fs::symlink_metadata(from)?;
    if meta.is_dir() {
        std::fs::create_dir_all(to)?;
        for entry in std::fs::read_dir(from)? {
            let entry = entry?;
            copy_tree(&entry.path(), &to.join(entry.file_name()))?;
        }
    } else if meta.is_file() {
        std::fs::copy(from, to).with_context(|| format!("copy {}", from.display()))?;
    }
    Ok(())
}

pub(crate) fn move_item(from: &Path, to: &Path) -> Result<()> {
    if std::fs::rename(from, to).is_ok() {
        return Ok(());
    }
    // Another volume: copy, then remove the original.
    copy_tree(from, to)?;
    if from.is_dir() {
        std::fs::remove_dir_all(from)?;
    } else {
        std::fs::remove_file(from)?;
    }
    Ok(())
}

/// Moves OSCAR out of `old` into `insides`, once. Backs `old` up first (a full copy, kept in
/// `insides/backups`). Returns None when there is nothing to do: already done, a test home, or
/// no old data.
pub fn migrate(old: &Path, insides: &Path) -> Result<Option<Migration>> {
    if insides.join(MIGRATED).exists() || !old.join("oscar.sqlite").exists() {
        return Ok(None);
    }
    if insides.join("oscar.sqlite").exists() {
        return Err(anyhow!(
            "Both {} and {} hold an OSCAR database. Nothing was moved.",
            old.display(),
            insides.display()
        ));
    }
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let backup = insides.join("backups").join(format!("appdata-oscar-{stamp}"));
    copy_tree(old, &backup).context("backing up the old OSCAR folder")?;
    let (mut moved, mut left) = (vec![], vec![]);
    for entry in std::fs::read_dir(old)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if BROWSER_LEFTOVERS.contains(&name.as_str()) {
            left.push(name);
            continue;
        }
        let target = insides.join(&name);
        if name == "backups" && target.exists() {
            // The insides already hold a backups folder (this move's own backup): merge.
            for item in std::fs::read_dir(entry.path())? {
                let item = item?;
                let into = target.join(item.file_name());
                if !into.exists() {
                    move_item(&item.path(), &into)?;
                }
            }
            let _ = std::fs::remove_dir(entry.path());
        } else {
            move_item(&entry.path(), &target)?;
        }
        moved.push(name);
    }
    let migration = Migration {
        at: chrono::Local::now().to_rfc3339(),
        from: old.to_owned(),
        backup,
        moved,
        left,
    };
    std::fs::write(insides.join(MIGRATED), serde_json::to_vec_pretty(&migration)?)?;
    let _ = std::fs::write(
        old.join("OSCAR MOVED.txt"),
        format!(
            "OSCAR now lives in {}. A backup of this folder is in {}.\r\nWhat is left here is old browser cache from an earlier OSCAR.\r\n",
            insides.display(),
            migration.backup.display()
        ),
    );
    Ok(Some(migration))
}

/// Opens the homes for this run: on the real home, moves OSCAR out of `%APPDATA%\oscar`
/// first (once). Tests (`OSCAR_DATA_DIR`) never migrate.
pub fn settle() -> Result<(Homes, Option<Migration>)> {
    let homes = Homes::resolve();
    if std::env::var_os("OSCAR_DATA_DIR").is_some() {
        return Ok((homes, None));
    }
    let Some(appdata) = std::env::var_os("APPDATA") else {
        return Ok((homes, None));
    };
    let old = PathBuf::from(appdata).join("oscar");
    std::fs::create_dir_all(&homes.insides)?;
    let migration = migrate(&old, &homes.insides)?;
    if migration.is_some() {
        let db = rusqlite::Connection::open(homes.database())?;
        repoint_attachments(&db, &old, &homes.insides)?;
    }
    Ok((homes, migration))
}

/// Attachment paths are stored whole; after the move they point into the new home.
pub fn repoint_attachments(db: &rusqlite::Connection, old: &Path, insides: &Path) -> Result<usize> {
    let (old, new) = (old.to_string_lossy(), insides.to_string_lossy());
    Ok(db.execute(
        "UPDATE attachments SET path = ?2 || substr(path, length(?1) + 1) WHERE substr(path, 1, length(?1)) = ?1",
        rusqlite::params![old, new],
    )?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_moves_once_and_leaves_browser_cache() {
        let dir = tempfile::tempdir().unwrap();
        let old = dir.path().join("appdata-oscar");
        let new = dir.path().join(".oscar");
        std::fs::create_dir_all(old.join("models/potion")).unwrap();
        std::fs::create_dir_all(old.join("backups/before-x")).unwrap();
        std::fs::create_dir_all(old.join("GPUCache")).unwrap();
        std::fs::write(old.join("oscar.sqlite"), b"db").unwrap();
        std::fs::write(old.join("oscar.sqlite-wal"), b"wal").unwrap();
        std::fs::write(old.join("models/potion/m"), b"m").unwrap();
        let m = migrate(&old, &new).unwrap().unwrap();
        assert_eq!(std::fs::read(new.join("oscar.sqlite")).unwrap(), b"db");
        assert_eq!(std::fs::read(new.join("oscar.sqlite-wal")).unwrap(), b"wal");
        assert!(new.join("models/potion/m").exists());
        assert!(new.join("backups/before-x").exists());
        assert!(m.backup.join("oscar.sqlite").exists());
        assert!(old.join("GPUCache").exists() && !old.join("oscar.sqlite").exists());
        assert_eq!(m.left, vec!["GPUCache".to_string()]);
        // Never twice.
        std::fs::write(old.join("oscar.sqlite"), b"again").unwrap();
        assert!(migrate(&old, &new).unwrap().is_none());
        assert_eq!(std::fs::read(new.join("oscar.sqlite")).unwrap(), b"db");
    }

    #[test]
    fn a_test_home_never_gets_the_real_folder() {
        let dir = tempfile::tempdir().unwrap();
        let homes = Homes::at(dir.path());
        assert!(homes.folder.starts_with(dir.path()));
        assert!(homes.r#box.starts_with(dir.path()));
        assert!(homes.place("Secrets").is_err());
        let made = homes.creations().unwrap();
        assert!(made.ends_with("Creations") && made.is_dir());
    }

    #[test]
    fn free_names_never_overwrite() {
        let dir = tempfile::tempdir().unwrap();
        let first = free_name(dir.path(), "Report.pdf");
        std::fs::write(&first, b"1").unwrap();
        assert!(free_name(dir.path(), "Report.pdf").ends_with("Report (2).pdf"));
        assert!(free_name(dir.path(), "con.txt").ends_with("oscar con.txt"));
        assert!(free_name(dir.path(), "a/b:c.txt").ends_with("a_b_c.txt"));
    }
}
