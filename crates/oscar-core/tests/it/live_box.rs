//! The real OSCAR Box (WSL2). Ignored: run by hand, one at a time, after `box/build.ps1`.
//!   cargo test -p oscar-core --test live_box -- --ignored --test-threads=1 --nocapture
//! `set_up` imports the built image into ~/.oscar/box (back that folder up first).
//! Evidence (made files, page images) goes to .oscar/evidence/slice07/live/.
use crate::common;
use common::*;
use oscar_core::{
    action::{Action, SendMessage},
    home::Homes,
    runner::{Job, Language, Runner, WslBox},
    sandbox,
};
use serde_json::{json, Value};
use std::{path::PathBuf, time::Duration};
use tokio_util::sync::CancellationToken;

fn repo() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn evidence() -> PathBuf {
    let p = repo().join(".oscar/evidence/slice07/live");
    std::fs::create_dir_all(&p).unwrap();
    p
}
fn real_homes() -> Homes {
    Homes::at(&dirs_home().join(".oscar"))
}
fn dirs_home() -> PathBuf {
    PathBuf::from(std::env::var("USERPROFILE").unwrap())
}

#[tokio::test]
#[ignore]
async fn set_up() {
    let homes = real_homes();
    let image = sandbox::find_image(&homes, &repo()).expect("build the image first");
    sandbox::install(&homes, &image).await.unwrap();
    let status = sandbox::status(&homes, &repo()).await;
    println!("{}", serde_json::to_string_pretty(&status).unwrap());
    assert!(status.registered && !status.version.is_empty());
}

async fn sh(code: &str, network: bool) -> oscar_core::runner::Outcome {
    let out = tempfile::tempdir().unwrap();
    let job = Job {
        code: Some((Language::Shell, code.into())),
        network,
        timeout: Duration::from_secs(120),
        ..Default::default()
    };
    let o = WslBox.run(job, out.path(), &CancellationToken::new()).await.unwrap();
    println!("--- {code}\nexit {:?}\n{}\n{}", o.exit, o.stdout, o.stderr);
    o
}

#[tokio::test]
#[ignore]
async fn the_box_is_sealed() {
    let o = sh("id -un; id -u; cat /proc/self/status | grep -E 'CapEff|NoNewPrivs'", false).await;
    assert!(o.stdout.starts_with("box\n"));
    assert!(o.stdout.contains("CapEff:\t0000000000000000") && o.stdout.contains("NoNewPrivs:\t1"));
    // No Windows drives, no Windows programs.
    let o = sh("ls /mnt; ls /mnt/c 2>&1; command -v cmd.exe powershell.exe explorer.exe || echo none", false).await;
    assert!(!o.stdout.contains("Windows") && o.stdout.contains("none"));
    // Can't mount, can't become root.
    let o = sh("mkdir -p m; mount -t tmpfs t m 2>&1 || echo nomount; su -c id root </dev/null 2>&1 || echo nosu", false).await;
    assert!(o.stdout.contains("nomount") && o.stdout.contains("nosu"));
    // No network unless asked.
    let o = sh("python3 -c \"import urllib.request as u; u.urlopen('http://deb.debian.org', timeout=8)\" 2>&1 | tail -1; ip -o link 2>/dev/null | wc -l", false).await;
    assert!(o.stdout.contains("Error") || o.stdout.contains("unreachable") || o.stdout.contains("resolution"));
    // The tools run under the limits.
    let o = sh("node -e \"require('pptxgenjs'); require('docx'); console.log('node ok')\" && python3 -c 'import pptx, docx, PIL, pandas, matplotlib; print(\"py ok\")' && typst --version && soffice --version | head -1 && pdflatex --version | head -1", false).await;
    assert!(o.stdout.contains("node ok") && o.stdout.contains("py ok") && o.stdout.contains("typst") && o.stdout.contains("LibreOffice"), "{}", o.stderr);
    // The wall clock ends a runaway run.
    let out = tempfile::tempdir().unwrap();
    let job = Job { code: Some((Language::Shell, "sleep 60".into())), timeout: Duration::from_secs(3), ..Default::default() };
    let o = WslBox.run(job, out.path(), &CancellationToken::new()).await.unwrap();
    assert!(o.timed_out, "{o:?}");
}

#[tokio::test]
#[ignore]
async fn network_when_asked() {
    let o = sh("python3 -c \"import urllib.request as u; print(u.urlopen('http://deb.debian.org', timeout=15).status)\" 2>&1 | tail -1", true).await;
    println!("with network: {}", o.stdout.trim());
}

fn call(name: &str, arguments: Value) -> String {
    json!({"call": name, "arguments": arguments}).to_string()
}
fn tools_answered(request: &Value) -> usize {
    request["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "tool").count()
}

/// A real deck and a real document through the tool loop (fixture model, real box).
#[tokio::test]
#[ignore]
async fn makes_a_real_deck_and_doc() {
    let deck = json!({
        "title": "OSCAR Box", "subtitle": "A sealed place to make things", "theme": "dawnlight",
        "slides": [
            {"layout": "title", "title": "OSCAR Box", "subtitle": "A sealed place to make things"},
            {"layout": "statement", "title": "The idea", "text": "Code runs in a box that can't see your PC."},
            {"layout": "points", "title": "What it holds", "points": ["Python: pandas, matplotlib, python-pptx", "Node: pptxgenjs, docx", "Typst and LaTeX for documents", "LibreOffice to turn Office files into PDF"]},
            {"layout": "numbers", "title": "Limits per run", "numbers": [{"value": "300 s", "label": "wall clock"}, {"value": "3 GB", "label": "memory"}, {"value": "0", "label": "network, unless asked"}]},
            {"layout": "columns", "title": "Three places", "columns": [{"heading": "Insides", "text": "Memory, history and kept versions"}, {"heading": "Box", "text": "A WSL2 Debian disk you can move"}, {"heading": "OSCAR folder", "text": "Creations and Received"}]},
            {"layout": "quote", "quote": "Draft first, then change only the part you name.", "by": "Deck Wizard"},
            {"layout": "closing", "title": "Thanks", "subtitle": "Ask for a change to any slide"}
        ]
    });
    let doc = json!({
        "title": "The OSCAR Box", "subtitle": "How making things stays safe", "theme": "paper", "author": "Owner",
        "formats": ["pdf", "docx", "md", "tex"],
        "sections": [
            {"heading": "Why a box", "text": "OSCAR writes and runs code to make documents, decks and charts. That code runs in a **sealed** Debian system, not on Windows.\n\n- No Windows drives inside\n- No network unless you allow it\n- An unprivileged user with no capabilities"},
            {"heading": "What it holds", "text": "Python with *pandas* and *matplotlib*, Node with `pptxgenjs` and `docx`, Typst, LaTeX and LibreOffice.", "table": {"head": ["Tool", "Use"], "rows": [["Typst", "PDF documents"], ["python-pptx", "Decks"], ["LibreOffice", "Office to PDF"]]}},
            {"heading": "Versions", "text": "Every change makes a new version. Old versions are kept read-only, and the newest is copied to your OSCAR folder.\n\n> Edits change only the part you name."},
            // What a free model wrote in a live LaTeX ask: math, a narrow no-break space, a price.
            {"heading": "Math", "text": "Legs \\(a = 3\\)\u{202f}cm and $b = 4$ cm give $$c^2 = 3^2 + 4^2 = 25$$ so \\(c = \\sqrt{25}\\). Paper costs $5 and $10."},
            // A smaller free model wrote amsmath (\boxed, \text): the preamble must carry it.
            {"heading": "Boxed", "text": "Always\\n\\[\\boxed{a^{2}+b^{2}=c^{2}}\\] for every \\(a \\neq 0\\) and \\[c=\\sqrt{25}=5\\,\\text{cm}.\\]"}
        ]
    });
    let (d1, d2) = (deck.clone(), doc.clone());
    let fixture = Fixture::new(move |request| {
        if request["stream"] != true {
            return "{}".into();
        }
        match tools_answered(request) {
            0 => call("make_deck", d1.clone()),
            1 => call("make_document", d2.clone()),
            2 => call("revise_artifact", json!({"artifact": 1, "part": "slide 2", "replacement": {"layout": "statement", "title": "The idea", "text": "Code runs in a box that cannot see your files."}})),
            _ => "Made both.".into(),
        }
    });
    let rt = fixture.runtime();
    let sent = rt
        .send(SendMessage { text: "Make me a short deck and a document about the OSCAR Box".into(), ..Default::default() })
        .await
        .unwrap();
    println!("{}", sent.assistant.content);
    let last = fixture.requests.lock().unwrap().iter().filter(|r| r["stream"] == true).last().cloned().unwrap();
    for m in last["messages"].as_array().unwrap().iter().filter(|m| m["role"] == "tool") {
        println!("TOOL: {}", m["content"].as_str().unwrap_or_default());
    }
    let ev = evidence();
    for id in [1, 2] {
        let a = rt.act(Action::decode("artifact", json!(id)).unwrap()).await.unwrap();
        std::fs::write(ev.join(format!("artifact-{id}.json")), serde_json::to_string_pretty(&a).unwrap()).unwrap();
        for v in a["versions"].as_array().unwrap() {
            let folder = PathBuf::from(v["folder"].as_str().unwrap());
            let to = ev.join(format!("artifact-{id}-v{}", v["n"]));
            copy(&folder, &to);
        }
    }
    // The LaTeX path compiles with only the fonts the box has (a missing tgpagella once broke it).
    let doc = rt.act(Action::decode("artifact", json!(2)).unwrap()).await.unwrap();
    let v = &doc["versions"][0];
    let files: Vec<&str> = v["files"].as_array().unwrap().iter().filter_map(|f| f.as_str()).collect();
    assert!(files.iter().any(|f| f.ends_with(".tex")) && files.iter().any(|f| f.ends_with(".pdf")), "{files:?}");
    assert_eq!(v["problems"], json!([]), "the paper theme compiles in LaTeX");
}

/// run_code through the turn answers from wherever the box now lives (after a move from the UI).
/// Prints where the box is registered, then the code's output.
#[tokio::test]
#[ignore]
async fn run_code_answers_where_the_box_is() {
    let at = std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", "(Get-ChildItem HKCU:\\Software\\Microsoft\\Windows\\CurrentVersion\\Lxss | Get-ItemProperty | ? DistributionName -eq 'oscar-box').BasePath"])
        .output()
        .unwrap();
    println!("oscar-box is at {}", String::from_utf8_lossy(&at.stdout).trim());
    let fixture = Fixture::new(|request| {
        if request["stream"] != true {
            return "{}".into();
        }
        match tools_answered(request) {
            0 => call("run_code", json!({"language": "python", "code": "import platform, pptx, docx, openpyxl\nprint('box answers', platform.machine(), 6 * 7)"})),
            _ => "Ran it.".into(),
        }
    });
    let rt = fixture.runtime();
    rt.send(SendMessage { text: "run python to work out 6 times 7".into(), ..Default::default() }).await.unwrap();
    let last = fixture.requests.lock().unwrap().iter().filter(|r| r["stream"] == true).last().cloned().unwrap();
    let tool = last["messages"].as_array().unwrap().iter().find(|m| m["role"] == "tool").unwrap()["content"].as_str().unwrap().to_owned();
    println!("TOOL: {tool}");
    assert!(tool.contains("box answers x86_64 42"), "{tool}");
}

/// A page limit: a little over one page is tightened onto one; far too much says so plainly.
#[tokio::test]
#[ignore]
async fn a_page_limit_tightens_or_says_so() {
    let para = "Basil, mint, parsley and chives grow well in pots on a sunny balcony. Water them in the morning, feed them lightly every two weeks, and pinch the tips so they branch out instead of flowering early. ";
    let doc = |n: usize, paras: usize| {
        json!({"title": format!("Herbs {n}"), "theme": "field", "formats": ["pdf", "docx"], "pages": 1,
               "sections": (0..n).map(|i| json!({"heading": format!("Step {}", i + 1), "text": para.repeat(paras)})).collect::<Vec<_>>()})
    };
    let (near, far) = (doc(7, 2), doc(20, 4));
    let mut loose = near.clone();
    loose.as_object_mut().unwrap().remove("pages");
    let fixture = Fixture::new(move |request| {
        if request["stream"] != true {
            return "{}".into();
        }
        match tools_answered(request) {
            0 => call("make_document", near.clone()),
            1 => call("make_document", far.clone()),
            2 => call("make_document", loose.clone()),
            _ => "Made them.".into(),
        }
    });
    let rt = fixture.runtime();
    rt.send(SendMessage { text: "write two one-page docs on balcony herbs".into(), ..Default::default() })
        .await
        .unwrap();
    let last = fixture.requests.lock().unwrap().iter().filter(|r| r["stream"] == true).last().cloned().unwrap();
    let results: Vec<Value> = last["messages"].as_array().unwrap().iter()
        .filter(|m| m["role"] == "tool")
        .map(|m| serde_json::from_str(m["content"].as_str().unwrap()).unwrap())
        .collect();
    for r in &results {
        println!("TOOL: {r}");
    }
    assert!(results[2]["pages"].as_i64().unwrap() > 1, "without a limit it runs over: {}", results[2]);
    assert_eq!(results[0]["pages"], 1, "tightened onto one page: {}", results[0]);
    assert_eq!(results[0]["problems"], json!([]));
    assert!(results[0]["reply"].as_str().unwrap().contains("Never repeat its content"));
    assert!(results[1]["pages"].as_i64().unwrap() > 1);
    assert!(results[1]["problems"].to_string().contains("the owner asked for 1"), "{}", results[1]);
}

fn copy(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let t = to.join(e.file_name());
        if e.file_type().unwrap().is_dir() {
            copy(&e.path(), &t);
        } else {
            std::fs::copy(e.path(), &t).unwrap();
            let mut p = std::fs::metadata(&t).unwrap().permissions();
            #[allow(clippy::permissions_set_readonly_false)]
            p.set_readonly(false);
            std::fs::set_permissions(&t, p).unwrap();
        }
    }
}

/// The real box moves to another drive and back: WSL moves the disk, the snapshot is copied,
/// checked, then removed, and the box answers from its new place each time.
#[tokio::test]
#[ignore]
async fn the_box_moves_and_comes_back() {
    let home = real_homes();
    let away = repo().join(".oscar").join(format!("box-move-{}", std::process::id()));
    let before = sandbox::status(&home, &repo()).await;
    assert!(before.registered);
    let started = std::time::Instant::now();
    let moved = sandbox::relocate(&home, &away).await.unwrap();
    println!("moved to {} in {:?}", away.display(), started.elapsed());
    let there = sandbox::status(&moved, &repo()).await;
    assert_eq!(there.version, before.version);
    assert_eq!(there.snapshot_bytes, before.snapshot_bytes);
    assert!(there.disk_bytes > 0 && !home.r#box.exists(), "nothing is left behind");
    sh("echo answers", false).await;
    let started = std::time::Instant::now();
    let back = sandbox::relocate(&moved, &home.r#box).await.unwrap();
    println!("back in {:?}", started.elapsed());
    let again = sandbox::status(&back, &repo()).await;
    assert_eq!(again.version, before.version);
    assert_eq!(again.location, before.location);
    assert!(!away.exists());
    std::fs::write(
        evidence().join("../box-move.txt"),
        format!("box moved C: -> D: -> C:, version {:?}, disk {} bytes, snapshot {} bytes, answers after each move\n", again.version, again.disk_bytes, again.snapshot_bytes),
    )
    .unwrap();
}
