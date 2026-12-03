//! skills.sh search and install against a local stand-in for skills.sh and GitHub archives.
use crate::common;
use oscar_core::action::Action;
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::net::TcpListener;

/// A repository archive the way GitHub serves one: everything under "repo-HEAD/".
fn archive() -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opts = zip::write::SimpleFileOptions::default();
    let mut put = |name: &str, text: &str| {
        zip.start_file(name, opts).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    };
    put("repo-HEAD/README.md", "A repo of skills.");
    put(
        "repo-HEAD/skills/tidy-notes/SKILL.md",
        "---\nname: tidy-notes\ndescription: Tidy meeting notes into decisions and actions.\nlicense: MIT\n---\n\n# Tidy notes\nList decisions first.\n",
    );
    put("repo-HEAD/skills/tidy-notes/reference/style.md", "Short lines.");
    put(
        "repo-HEAD/skills/escape/SKILL.md",
        "---\nname: escape\ndescription: Tries to write outside its folder.\n---\nhi\n",
    );
    put("repo-HEAD/skills/escape/../../../outside.txt", "gotcha");
    zip.finish().unwrap().into_inner()
}

/// Serves /api/search and /<owner>/<repo>/zip/HEAD. Returns the base address.
fn stand_in() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let zip = archive();
    std::thread::spawn(move || {
        for socket in listener.incoming() {
            let mut socket = socket.unwrap();
            let mut buf = [0u8; 4096];
            let n = socket.read(&mut buf).unwrap_or(0);
            let head = String::from_utf8_lossy(&buf[..n]).to_string();
            let path = head.split_whitespace().nth(1).unwrap_or("/").to_string();
            let (kind, body): (&str, Vec<u8>) = if path.starts_with("/api/search") {
                let list = json!({"skills": [
                    {"id": "someone/notes/tidy-notes", "source": "someone/notes", "skillId": "tidy-notes", "name": "tidy-notes", "installs": 120},
                    {"id": "x/../y", "source": "x/../y", "skillId": "bad", "name": "bad", "installs": 1},
                ]});
                ("application/json", list.to_string().into_bytes())
            } else if path == "/someone/notes/zip/HEAD" {
                ("application/zip", zip.clone())
            } else {
                let _ = write!(socket, "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                continue;
            };
            let _ = write!(
                socket,
                "HTTP/1.1 200 OK\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = socket.write_all(&body);
        }
    });
    base
}

async fn act(rt: &oscar_core::runtime::Runtime, name: &str, arg: Value) -> anyhow::Result<Value> {
    rt.act(Action::decode(name, arg).unwrap()).await
}

#[tokio::test]
async fn a_skill_from_skills_sh_is_found_installed_and_contained() {
    let base = stand_in();
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join(".env.local"), format!("OSCAR_SKILLS_BASE={base}\n")).unwrap();
    let rt = common::runtime(&dir);

    let found = act(&rt, "searchSkills", json!("notes")).await.unwrap();
    let list = found.as_array().unwrap();
    assert_eq!(list.len(), 1, "a listing with an odd source is dropped: {found}");
    assert_eq!(list[0]["skillId"], "tidy-notes");
    assert_eq!(list[0]["installed"], false);

    let installed = act(&rt, "installSkill", json!({"source": "someone/notes", "skillId": "tidy-notes"}))
        .await
        .unwrap();
    assert_eq!(installed["license"], "MIT");
    let folder = dir.path().join("skills/tidy-notes");
    assert!(folder.join("SKILL.md").is_file());
    assert!(folder.join("reference/style.md").is_file());
    assert!(!folder.join("README.md").exists(), "only the skill's own folder");
    let skills = act(&rt, "skills", Value::Null).await.unwrap();
    assert!(skills.as_array().unwrap().iter().any(|s| s["name"] == "tidy-notes"));
    let again = act(&rt, "searchSkills", json!("notes")).await.unwrap();
    assert_eq!(again[0]["installed"], true);
    assert!(act(&rt, "installSkill", json!({"source": "someone/notes", "skillId": "tidy-notes"})).await.is_err());

    // A file that would land outside the skill's folder stops the install, and nothing stays.
    let escape = act(&rt, "installSkill", json!({"source": "someone/notes", "skillId": "escape"})).await;
    assert!(escape.unwrap_err().to_string().contains("outside its folder"));
    assert!(!dir.path().join("skills/escape").exists());
    assert!(!dir.path().join("outside.txt").exists());
    assert!(!dir.path().join("skills/.escape.installing").exists());

    // Odd names never reach the network or the disk.
    assert!(act(&rt, "installSkill", json!({"source": "a/../b", "skillId": "x"})).await.is_err());
    assert!(act(&rt, "installSkill", json!({"source": "a/b", "skillId": ".."})).await.is_err());
}

/// Live: the real skills.sh and GitHub, into a temporary folder. Run with --ignored.
#[tokio::test]
#[ignore]
async fn live_skills_sh_search_and_install() {
    let dir = tempfile::tempdir().unwrap();
    let rt = common::runtime(&dir);
    let found = act(&rt, "searchSkills", json!("pdf")).await.unwrap();
    let pick = found.as_array().unwrap().iter().find(|s| s["source"] == "anthropics/skills").cloned().unwrap();
    let installed = act(&rt, "installSkill", json!({"source": pick["source"], "skillId": pick["skillId"]})).await.unwrap();
    println!("installed {installed}");
    assert!(dir.path().join("skills").join(pick["skillId"].as_str().unwrap()).join("SKILL.md").is_file());
}

#[tokio::test]
async fn a_skill_folder_on_this_computer_is_copied_in() {
    let dir = tempfile::tempdir().unwrap();
    let rt = common::runtime(&dir);
    let away = tempfile::tempdir().unwrap();
    let src = away.path().join("release-notes");
    std::fs::create_dir_all(src.join("reference")).unwrap();
    std::fs::create_dir_all(src.join(".git")).unwrap();
    std::fs::write(src.join("SKILL.md"), "---\nname: release-notes\ndescription: Write release notes from a changelog.\nlicense: MIT\n---\n\nShort lines.\n").unwrap();
    std::fs::write(src.join("reference/style.md"), "Plain words.").unwrap();
    std::fs::write(src.join(".git/HEAD"), "ref").unwrap();

    let added = act(&rt, "importSkill", json!(src.to_string_lossy())).await.unwrap();
    assert_eq!(added["name"], "release-notes");
    let to = dir.path().join("skills/release-notes");
    assert!(to.join("SKILL.md").is_file() && to.join("reference/style.md").is_file());
    assert!(!to.join(".git").exists(), ".git stays behind");
    assert!(src.join("SKILL.md").is_file(), "a copy: the original stays");
    let skills = act(&rt, "skills", Value::Null).await.unwrap();
    assert!(skills.as_array().unwrap().iter().any(|s| s["name"] == "release-notes"));

    // The same skill twice, or a folder that isn't a skill, adds nothing.
    assert!(act(&rt, "importSkill", json!(src.to_string_lossy())).await.unwrap_err().to_string().contains("already"));
    let err = act(&rt, "importSkill", json!(away.path().to_string_lossy())).await.unwrap_err().to_string();
    assert!(err.contains("isn't a skill"), "{err}");
    let left: Vec<_> = std::fs::read_dir(dir.path().join("skills")).unwrap().flatten().map(|e| e.file_name()).collect();
    assert_eq!(left.len(), 1, "no staging folder left: {left:?}");
}
