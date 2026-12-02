//! Reaching the owner's files from any chat: where a path points, which paths are secrets, and
//! when OSCAR must ask before reading or writing. All pure, so the rules are tested in one place.
//!
//! - Full access reads anywhere without asking.
//! - Ask for changes reads the chat's folder freely; outside it, it asks once per folder (the
//!   owner can allow that folder for this chat until OSCAR restarts).
//! - Ask every time asks for every read and every write.
//! - A secret (keys, tokens, password stores, OSCAR's own insides) always asks, in every mode,
//!   and an answer to it never carries over.
use crate::permission::Mode;
use anyhow::{anyhow, Result};
use std::path::{Component, Path, PathBuf};

/// The owner's home folder.
pub fn home() -> PathBuf {
    // Desktop tests point the file tools at a stand-in home, so real file names stay out.
    std::env::var_os("OSCAR_TEST_HOME")
        .or_else(|| std::env::var_os("USERPROFILE")).or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// Where a path the model gave points: `~` is home, an absolute path is itself, and a relative
/// one is inside the chat's folder (without a folder it is refused). `..` is resolved, and links
/// are followed as far as the path exists.
pub fn resolve(raw: &str, folder: Option<&Path>, home: &Path) -> Result<PathBuf> {
    let raw = raw.trim();
    let p = if raw == "~" {
        home.to_owned()
    } else if let Some(rest) = raw.strip_prefix("~/").or_else(|| raw.strip_prefix("~\\")) {
        home.join(rest)
    } else if Path::new(raw).is_absolute() {
        PathBuf::from(raw)
    } else {
        match folder {
            Some(f) => f.join(raw.trim_start_matches("./")),
            None => return Err(anyhow!("This chat has no folder, so give a full path (like C:\\Users\\…) or one starting with ~ for the home folder.")),
        }
    };
    Ok(real(&p))
}

/// A path with `..` taken away and links followed as far as it exists.
pub fn real(p: &Path) -> PathBuf {
    let mut clean = PathBuf::new();
    for c in p.components() {
        match c {
            Component::ParentDir => {
                clean.pop();
            }
            Component::CurDir => {}
            c => clean.push(c),
        }
    }
    let mut probe = clean.clone();
    let mut rest = vec![];
    while !probe.exists() {
        match (probe.file_name().map(|n| n.to_owned()), probe.pop()) {
            (Some(n), true) => rest.push(n),
            _ => return clean,
        }
    }
    let mut out = std::fs::canonicalize(&probe).map(plain).unwrap_or(probe);
    for n in rest.into_iter().rev() {
        out.push(n);
    }
    out
}

/// Windows' canonical form starts with `\\?\`; the owner never needs to see that.
fn plain(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC\\") => PathBuf::from(rest),
        _ => p,
    }
}

/// Whether `path` is the folder or inside it (both already real).
pub fn within(path: &Path, folder: &Path) -> bool {
    let key = |p: &Path| p.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
    let (p, f) = (key(path), key(folder));
    p == f || p.starts_with(&format!("{f}/"))
}

/// File names that hold secrets wherever they are.
const SECRET_NAMES: &[&str] = &["credentials", "credentials.json", ".npmrc", ".pypirc", ".netrc", "_netrc", ".git-credentials", ".pgpass", "secrets.json", "token.json", "login data", "cookies", "key3.db", "key4.db", "logins.json"];
const SECRET_PREFIXES: &[&str] = &[".env", "id_rsa", "id_ed25519", "id_ecdsa", "id_dsa"];
const SECRET_ENDINGS: &[&str] = &[".pem", ".key", ".p12", ".pfx", ".ppk", ".kdbx", ".keystore", ".jks", ".gpg", ".asc"];
/// Folders under home that hold keys and tokens.
const HOME_SECRETS: &[&str] = &[".ssh", ".gnupg", ".aws", ".azure", ".kube", ".docker/config.json", ".config/gcloud", ".password-store", ".oscar"];
/// Places anywhere in a path: browser profiles, password managers, Windows' credential stores.
const SECRET_PLACES: &[&str] = &[
    "google/chrome/user data",
    "microsoft/edge/user data",
    "bravesoftware/brave-browser/user data",
    "vivaldi/user data",
    "opera software",
    "mozilla/firefox",
    "1password",
    "bitwarden",
    "keepass",
    "microsoft/credentials",
    "microsoft/protect",
    "microsoft/vault",
    "microsoft/crypto",
];

/// Whether a path is (or is inside) a secret. `insides` is OSCAR's own data folder.
pub fn is_secret(path: &Path, home: &Path, insides: &Path) -> bool {
    let key = |p: &Path| p.to_string_lossy().replace('\\', "/").trim_end_matches('/').to_lowercase();
    let (p, h) = (key(path), key(home));
    let under = |base: &str| p == base || p.starts_with(&format!("{base}/"));
    if under(&key(insides)) || HOME_SECRETS.iter().any(|s| under(&format!("{h}/{s}"))) {
        return true;
    }
    if SECRET_PLACES.iter().any(|s| p.contains(&format!("/{s}/")) || p.ends_with(&format!("/{s}"))) {
        return true;
    }
    let name = p.rsplit('/').next().unwrap_or("");
    SECRET_NAMES.contains(&name) || SECRET_PREFIXES.iter().any(|s| name.starts_with(s)) || SECRET_ENDINGS.iter().any(|s| name.ends_with(s))
}

/// What OSCAR must do before touching a path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    /// Go ahead.
    Run,
    /// Ask; the owner may allow the whole folder for this chat.
    AskFolder,
    /// Ask, and the answer covers this one call only.
    AskOnce,
    /// Ask through the ordinary write gate (a change inside the chat's folder).
    Gate,
}

/// Before a read (a file, a folder listing or a search).
pub fn read_need(mode: Mode, inside: bool, secret: bool) -> Need {
    match (secret, mode) {
        (true, _) => Need::AskOnce,
        (_, Mode::Full) => Need::Run,
        (_, Mode::Ask) => Need::AskOnce,
        (_, Mode::Secure) if inside => Need::Run,
        (_, Mode::Secure) => Need::AskFolder,
    }
}

/// Before a write.
pub fn write_need(mode: Mode, inside: bool, secret: bool) -> Need {
    match (secret, inside, mode) {
        (true, _, _) => Need::AskOnce,
        (_, true, _) => Need::Gate,
        (_, false, Mode::Full) => Need::Run,
        (_, false, _) => Need::AskOnce,
    }
}

/// The places a search looks when it is not told where: home's usual folders.
pub fn usual_places(home: &Path) -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = ["Desktop", "Documents", "Downloads", "Pictures", "Music", "Videos"].iter().map(|n| home.join(n)).collect();
    if let Some(od) = std::env::var_os("OneDrive").map(PathBuf::from) {
        out.push(od);
    } else {
        out.push(home.join("OneDrive"));
    }
    out.push(home.to_owned());
    out.into_iter().filter(|p| p.is_dir()).collect()
}

/// Folders a search never walks into: tools' heavy folders, hidden ones and app data.
fn skipped(name: &str) -> bool {
    name.starts_with('.') || crate::runner::HEAVY.contains(&name) || ["AppData", "Application Data", "Library", "$Recycle.Bin", "System Volume Information"].contains(&name)
}

/// Files and folders whose name holds `query` (any case; `*` matches anything), under `places`.
/// Secrets are left out. At most `limit` results, folders six deep.
pub fn find(query: &str, places: &[PathBuf], home: &Path, insides: &Path, limit: usize) -> Vec<String> {
    let parts: Vec<String> = query.to_lowercase().split('*').map(str::to_owned).collect();
    let hit = |name: &str| {
        let n = name.to_lowercase();
        let mut at = 0;
        parts.iter().filter(|p| !p.is_empty()).all(|p| match n[at..].find(p.as_str()) {
            Some(i) => {
                at += i + p.len();
                true
            }
            None => false,
        })
    };
    let mut out = vec![];
    let mut seen = std::collections::HashSet::new();
    let mut visited = 0usize;
    for place in places {
        let mut stack = vec![(place.clone(), 0usize)];
        while let Some((dir, depth)) = stack.pop() {
            if !seen.insert(dir.clone()) {
                continue;
            }
            let Ok(entries) = std::fs::read_dir(&dir) else { continue };
            for e in entries.flatten() {
                visited += 1;
                if out.len() >= limit || visited > 60_000 {
                    return out;
                }
                let name = e.file_name().to_string_lossy().into_owned();
                let path = e.path();
                if is_secret(&path, home, insides) {
                    continue;
                }
                let dir = e.file_type().map(|t| t.is_dir()).unwrap_or(false);
                if hit(&name) {
                    out.push(format!("{}{}", path.display(), if dir { "\\" } else { "" }));
                }
                if dir && depth < 6 && !skipped(&name) {
                    stack.push((path, depth + 1));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn h() -> PathBuf {
        PathBuf::from("C:/Users/sam")
    }
    fn ins() -> PathBuf {
        PathBuf::from("C:/Users/sam/.oscar")
    }
    fn secret(p: &str) -> bool {
        is_secret(Path::new(p), &h(), &ins())
    }

    #[test]
    fn secrets_are_known_wherever_they_are() {
        for p in [
            "D:/code/app/.env",
            "D:/code/app/.env.local",
            "C:/Users/sam/.ssh",
            "C:/Users/sam/.ssh/known_hosts",
            "D:/keys/server.pem",
            "D:/x/id_ed25519.pub",
            "C:/Users/sam/.aws/config",
            "C:/Users/sam/.docker/config.json",
            "C:/Users/sam/.oscar/oscar.sqlite",
            "C:/Users/sam/.oscar",
            "C:/Users/sam/AppData/Local/Google/Chrome/User Data/Default/Login Data",
            "C:/Users/sam/AppData/Roaming/Mozilla/Firefox/Profiles/a.default",
            "C:/Users/sam/AppData/Roaming/Bitwarden",
            "C:/Users/sam/AppData/Roaming/Microsoft/Credentials/ABC",
            "C:/Users/sam/AppData/Local/Microsoft/Vault",
            "D:/x/credentials.json",
            "D:/x/vault.kdbx",
            "C:\\Users\\sam\\.ssh\\id_rsa",
        ] {
            assert!(secret(p), "{p}");
        }
        for p in [
            "C:/Users/sam/Downloads",
            "C:/Users/sam/Downloads/report.pdf",
            "D:/code/app/.oscar/rules.md",
            "D:/code/app/src/env.rs",
            "D:/code/app/environment.md",
            "C:/Users/sam/Documents/keys-to-success.txt",
            "C:/Users/sam/.sshconfig-notes",
        ] {
            assert!(!secret(p), "{p}");
        }
    }

    #[test]
    fn the_mode_decides_reads_and_secrets_always_ask() {
        use Need::*;
        assert_eq!(read_need(Mode::Full, false, false), Run);
        assert_eq!(read_need(Mode::Secure, true, false), Run);
        assert_eq!(read_need(Mode::Secure, false, false), AskFolder);
        assert_eq!(read_need(Mode::Ask, true, false), AskOnce);
        assert_eq!(read_need(Mode::Ask, false, false), AskOnce);
        for m in [Mode::Full, Mode::Secure, Mode::Ask] {
            for inside in [true, false] {
                assert_eq!(read_need(m, inside, true), AskOnce);
                assert_eq!(write_need(m, inside, true), AskOnce);
            }
        }
        assert_eq!(write_need(Mode::Full, false, false), Run);
        assert_eq!(write_need(Mode::Secure, false, false), AskOnce);
        assert_eq!(write_need(Mode::Ask, false, false), AskOnce);
        assert_eq!(write_need(Mode::Secure, true, false), Gate);
        assert_eq!(write_need(Mode::Full, true, false), Gate);
    }

    #[test]
    fn paths_resolve_from_home_the_folder_or_whole() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().join("home");
        let folder = d.path().join("proj");
        std::fs::create_dir_all(home.join("Downloads")).unwrap();
        std::fs::create_dir_all(folder.join("src")).unwrap();
        let r = |raw: &str, f: Option<&Path>| resolve(raw, f, &home);
        assert!(within(&r("~/Downloads", None).unwrap(), &real(&home)));
        assert!(within(&r("src/main.rs", Some(&folder)).unwrap(), &real(&folder)));
        assert!(!within(&r("../home/Downloads", Some(&folder)).unwrap(), &real(&folder)));
        assert!(r("src/main.rs", None).is_err());
        let abs = folder.join("src").to_string_lossy().into_owned();
        assert!(within(&r(&abs, None).unwrap(), &real(&folder)));
        assert!(!within(&real(&d.path().join("proj-other")), &real(&folder)));
    }

    #[test]
    fn find_looks_by_name_and_leaves_secrets_out() {
        let d = tempfile::tempdir().unwrap();
        let home = d.path().to_owned();
        std::fs::create_dir_all(home.join("Documents/taxes")).unwrap();
        std::fs::create_dir_all(home.join(".ssh")).unwrap();
        std::fs::create_dir_all(home.join("node_modules/report")).unwrap();
        std::fs::write(home.join("Documents/taxes/Report 2026.pdf"), "x").unwrap();
        std::fs::write(home.join("Documents/.env.report"), "x").unwrap();
        std::fs::write(home.join(".ssh/report"), "x").unwrap();
        let found = find("report", &[home.clone()], &home, &home.join(".oscar"), 20);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].ends_with("Report 2026.pdf"));
        assert_eq!(find("rep*2026", &[home.clone()], &home, &home.join(".oscar"), 20).len(), 1);
    }
}
