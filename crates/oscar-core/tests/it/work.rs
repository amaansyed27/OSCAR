//! Work mode: a project's folder, the work tools in the tool loop, the box and Full access.
//! (The real OSCAR Box is exercised by the live checks; here a fake runner plays it.)
use crate::common;
use common::*;
use oscar_core::{
    action::{Action, SendMessage},
    event::Event,
    runner::{Fake, Outcome},
    runtime::Runtime,
};
use serde_json::{json, Value};
use std::{
    path::Path,
    sync::{Arc, Mutex},
};

fn say(text: &str) -> SendMessage {
    SendMessage { text: text.into(), ..Default::default() }
}
fn call(name: &str, arguments: Value) -> String {
    json!({"call": name, "arguments": arguments}).to_string()
}
fn results(request: &Value) -> Vec<String> {
    request["messages"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|m| m["role"] == "tool")
        .map(|m| m["content"].as_str().unwrap_or_default().to_owned())
        .collect()
}
fn offered(request: &Value) -> Vec<String> {
    request["tools"]
        .as_array()
        .map(|t| t.iter().map(|t| t["function"]["name"].as_str().unwrap_or("").to_owned()).collect())
        .unwrap_or_default()
}
fn model(steps: Vec<String>) -> Fixture {
    Fixture::new(move |request| {
        if request["stream"] != true {
            return "{}".into();
        }
        steps.get(results(request).len()).cloned().unwrap_or_else(|| "Done.".into())
    })
}
fn act(name: &str, arg: Value) -> Action {
    Action::decode(name, arg).unwrap()
}
fn streamed(fixture: &Fixture) -> Vec<Value> {
    fixture.requests.lock().unwrap().iter().filter(|r| r["stream"] == true).cloned().collect()
}
fn with_approvals(fixture: &Fixture, answers: Vec<&'static str>) -> (Arc<Runtime>, Arc<Mutex<Vec<Value>>>) {
    let asked = Arc::new(Mutex::new(vec![]));
    let seen = asked.clone();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let rt = Runtime::open(fixture.dir.path(), &fixture.dir.path().join("oscar.sqlite"), move |e| {
        if let Event::Approval { id, .. } = &e {
            seen.lock().unwrap().push(serde_json::to_value(&e).unwrap());
            let _ = tx.send(id.clone());
        }
    })
    .unwrap();
    let answering = rt.clone();
    tokio::spawn(async move {
        let mut answers = answers.into_iter();
        while let Some(id) = rx.recv().await {
            let answer = answers.next().unwrap_or("deny");
            let _ = answering.act(act("answerApproval", json!({"id": id, "answer": answer}))).await;
        }
    });
    (rt, asked)
}
/// A small project folder with its own rules.
fn folder() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("src")).unwrap();
    std::fs::create_dir_all(d.path().join(".oscar")).unwrap();
    std::fs::write(d.path().join("src/a.txt"), "one\n").unwrap();
    std::fs::write(d.path().join(".oscar/rules.md"), "Keep lines short.").unwrap();
    d
}
fn read(p: &Path) -> String {
    std::fs::read_to_string(p).unwrap_or_default()
}

#[tokio::test]
async fn adding_a_folder_at_home_makes_a_project_and_offers_the_work_tools() {
    let fixture = model(vec![]);
    let rt = fixture.runtime();
    let work = folder();
    rt.send(say("hello at home")).await.unwrap();
    let home_tools = offered(&streamed(&fixture)[0]);
    assert!(home_tools.contains(&"read_file".to_string()) && home_tools.contains(&"find".to_string()), "every chat reaches files: {home_tools:?}");
    assert!(!home_tools.contains(&"run_command".to_string()), "commands need a folder");
    assert!(rt.act(act("workFiles", Value::Null)).await.is_err(), "home has no folder");
    let view = rt.act(act("useFolder", json!(work.path().to_string_lossy()))).await.unwrap();
    let name = work.path().file_name().unwrap().to_string_lossy().into_owned();
    assert_eq!(view["projects"][0]["name"], json!(name));
    assert_eq!(view["projects"][0]["folder"], json!(work.path().to_string_lossy()));
    let files = rt.act(act("workFiles", Value::Null)).await.unwrap();
    let names: Vec<&str> = files.as_array().unwrap().iter().map(|e| e["name"].as_str().unwrap()).collect();
    assert_eq!(names, vec![".oscar", "src"]);
    assert_eq!(rt.act(act("workRead", json!("src/a.txt"))).await.unwrap(), json!("one\n"));
    assert!(rt.act(act("workRead", json!("../x"))).await.is_err());
    rt.send(say("what is in the folder?")).await.unwrap();
    let last = streamed(&fixture).pop().unwrap();
    let tools = offered(&last);
    for t in ["list_dir", "read_file", "find", "write_file", "run_command"] {
        assert!(tools.contains(&t.to_string()), "{t} in {tools:?}");
    }
    // The folder's name, top level and its own rules are evidence, not instructions.
    let prompt = last["messages"].to_string();
    assert!(prompt.contains("work_folder") && prompt.contains("Keep lines short.") && prompt.contains("src/"), "{prompt}");
}

#[tokio::test]
async fn writes_and_commands_ask_first_and_their_changes_come_back_as_diffs() {
    let fixture = model(vec![
        call("list_dir", json!({"path": "src"})),
        call("read_file", json!({"path": "src/a.txt"})),
        call("write_file", json!({"path": "src/a.txt", "content": "one\ntwo\n"})),
        call("run_command", json!({"command": "make notes"})),
        call("write_file", json!({"path": "../escape.txt", "content": "no"})),
    ]);
    let (rt, asked) = with_approvals(&fixture, vec!["once", "once"]);
    let fake = Arc::new(Fake::default());
    *fake.answer.lock().unwrap() = Outcome { exit: Some(0), stdout: "made notes\n".into(), ..Default::default() };
    // The box hands back the folder: one file it made, one unchanged.
    *fake.makes.lock().unwrap() = vec![("work/notes.md".into(), b"# Notes\n".to_vec()), ("work/src/a.txt".into(), b"one\ntwo\n".to_vec())];
    rt.set_runner(fake.clone());
    let work = folder();
    rt.act(act("useFolder", json!(work.path().to_string_lossy()))).await.unwrap();
    let sent = rt.send(say("add a second line to a.txt, then make notes")).await.unwrap();
    assert_eq!(sent.assistant.content, "Done.");
    // Two approval cards (the write shows its diff), and a third for the write outside the
    // folder, which offers only "Allow once" and is denied here.
    let asked = asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert_eq!(asked[2]["once_only"], true, "{}", asked[2]);
    assert!(asked[0].to_string().contains("+two"), "{}", asked[0]);
    assert_eq!(read(&work.path().join("src/a.txt")), "one\ntwo\n");
    assert_eq!(read(&work.path().join("notes.md")), "# Notes\n");
    assert!(!work.path().parent().unwrap().join("escape.txt").exists());
    let results = results(&streamed(&fixture).pop().unwrap());
    assert!(results[3].contains("made notes") && results[3].contains("notes.md"), "{}", results[3]);
    assert!(results[4].contains("error"), "{}", results[4]);
    // The box ran the command from the folder's copy.
    let job = fake.jobs.lock().unwrap()[0].clone();
    assert_eq!(job.mount.as_deref(), Some(work.path()));
    assert_eq!(job.command.last().unwrap(), "cd work && make notes");
    // The side canvas reads the changes and the run.
    let changes = rt.act(act("workChanges", Value::Null)).await.unwrap();
    let paths: Vec<&str> = changes.as_array().unwrap().iter().map(|c| c["path"].as_str().unwrap()).collect();
    assert_eq!(paths, vec!["notes.md", "src/a.txt"]);
    assert!(changes[1]["diff"].as_str().unwrap().contains("+two"));
    assert_eq!(changes[0]["created_file"], true);
    let runs = rt.act(act("workRuns", Value::Null)).await.unwrap();
    assert_eq!((runs[0]["command"].as_str(), runs[0]["place"].as_str(), runs[0]["by"].as_str()), (Some("make notes"), Some("box"), Some("oscar")));
}

#[tokio::test]
async fn a_denied_write_changes_nothing() {
    let fixture = model(vec![call("write_file", json!({"path": "src/a.txt", "content": "gone\n"}))]);
    let (rt, asked) = with_approvals(&fixture, vec!["deny"]);
    let work = folder();
    rt.act(act("useFolder", json!(work.path().to_string_lossy()))).await.unwrap();
    rt.send(say("replace a.txt")).await.unwrap();
    assert_eq!(asked.lock().unwrap().len(), 1);
    assert_eq!(read(&work.path().join("src/a.txt")), "one\n");
    assert_eq!(rt.act(act("workChanges", Value::Null)).await.unwrap(), json!([]));
}

#[tokio::test]
async fn under_full_access_commands_run_in_the_folder_itself() {
    let fixture = model(vec![call("run_command", json!({"command": "echo hi> made.txt"}))]);
    let (rt, asked) = with_approvals(&fixture, vec![]);
    rt.act(act("setSettings", json!({"permission_mode": "full"}))).await.unwrap();
    let work = folder();
    rt.act(act("useFolder", json!(work.path().to_string_lossy()))).await.unwrap();
    rt.send(say("make a file")).await.unwrap();
    assert!(asked.lock().unwrap().is_empty(), "Full access does not ask");
    assert!(read(&work.path().join("made.txt")).starts_with("hi"));
    let runs = rt.act(act("workRuns", Value::Null)).await.unwrap();
    assert_eq!((runs[0]["place"].as_str(), runs[0]["exit"].as_i64()), (Some("here"), Some(0)));
    let changes = rt.act(act("workChanges", Value::Null)).await.unwrap();
    assert_eq!(changes[0]["path"], "made.txt");
    // The owner's own command from the terminal tab: recorded as theirs.
    let ran = rt.act(act("workRun", json!("echo owner"))).await.unwrap();
    assert!(ran["output"].as_str().unwrap().contains("owner"));
    let runs = rt.act(act("workRuns", Value::Null)).await.unwrap();
    assert_eq!(runs[1]["by"], "owner");
}

/// A place outside any folder: a file, a subfolder and a secret.
fn elsewhere() -> tempfile::TempDir {
    let d = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(d.path().join("photos")).unwrap();
    std::fs::write(d.path().join("list.txt"), "milk\n").unwrap();
    std::fs::write(d.path().join("photos/a.txt"), "beach\n").unwrap();
    std::fs::write(d.path().join(".env"), "TOKEN=never-shown\n").unwrap();
    d
}

/// Lists, reads in the same folder and a subfolder, then touches the secret; returns the cards.
async fn reach_in(mode: &str, answers: Vec<&'static str>) -> (Vec<Value>, Vec<String>) {
    let place = elsewhere();
    let p = |rel: &str| place.path().join(rel).to_string_lossy().into_owned();
    let fixture = model(vec![
        call("list_dir", json!({"path": p("")})),
        call("read_file", json!({"path": p("list.txt")})),
        call("read_file", json!({"path": p("photos/a.txt")})),
        call("read_file", json!({"path": p(".env")})),
    ]);
    let (rt, asked) = with_approvals(&fixture, answers);
    rt.act(act("setSettings", json!({"permission_mode": mode}))).await.unwrap();
    rt.send(say("what's in that folder?")).await.unwrap();
    let results = results(&streamed(&fixture).pop().unwrap());
    let asked = asked.lock().unwrap().clone();
    (asked, results)
}

#[tokio::test]
async fn the_main_chat_reaches_any_file_as_the_mode_allows_and_secrets_always_ask() {
    // Ask for changes: outside the chat's folder it asks once for that folder; "for this chat"
    // covers its files and subfolders. The secret asks again, offers only once, and is denied.
    let (asked, results) = reach_in("secure", vec!["session", "deny"]).await;
    assert_eq!(asked.len(), 2, "{asked:?}");
    assert!(asked[0]["folder"].is_string() && asked[0]["once_only"].is_null(), "{}", asked[0]);
    assert_eq!(asked[1]["once_only"], true);
    assert!(asked[1]["reason"].as_str().unwrap().contains("secret"));
    assert!(results[1].contains("milk") && results[2].contains("beach"), "{results:?}");
    assert!(!results[3].contains("never-shown"), "{}", results[3]);

    // Ask every time: every read asks, only once at a time.
    let (asked, results) = reach_in("ask", vec!["session", "once", "once", "deny"]).await;
    assert_eq!(asked.len(), 4, "{asked:?}");
    assert!(asked.iter().all(|a| a["once_only"] == true));
    assert!(results[2].contains("beach") && !results[3].contains("never-shown"));

    // Full access reads without asking, except the secret.
    let (asked, results) = reach_in("full", vec!["deny"]).await;
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(asked[0]["once_only"], true);
    assert!(asked[0]["arguments"].as_str().unwrap().ends_with(".env"));
    assert!(results[1].contains("milk") && !results[3].contains("never-shown"));
}

#[tokio::test]
async fn files_the_chat_touched_are_listed_for_the_panel() {
    let place = elsewhere();
    let file = place.path().join("list.txt").to_string_lossy().into_owned();
    let made = place.path().join("new.txt").to_string_lossy().into_owned();
    let fixture = model(vec![call("read_file", json!({"path": file})), call("write_file", json!({"path": made, "content": "hi\n"}))]);
    let (rt, _) = with_approvals(&fixture, vec![]);
    rt.act(act("setSettings", json!({"permission_mode": "full"}))).await.unwrap();
    rt.send(say("read it and write another")).await.unwrap();
    let touched = rt.act(act("workTouched", Value::Null)).await.unwrap();
    let hows: Vec<(&str, &str)> = touched.as_array().unwrap().iter().map(|t| (t["path"].as_str().unwrap(), t["how"].as_str().unwrap())).collect();
    assert_eq!(hows.len(), 2, "{hows:?}");
    assert!(hows.iter().any(|(p, h)| p.ends_with("list.txt") && *h == "read"));
    assert!(hows.iter().any(|(p, h)| p.ends_with("new.txt") && *h == "changed"));
    assert_eq!(read(&place.path().join("new.txt")), "hi\n");
}

#[tokio::test]
async fn open_page_shows_a_page_in_the_browser_tab_and_refuses_other_schemes() {
    let fixture = model(vec![call("open_page", json!({"url": "javascript:alert(1)"})), call("open_page", json!({"url": "example.com/docs"}))]);
    let opened = Arc::new(Mutex::new(vec![]));
    let seen = opened.clone();
    let rt = Runtime::open(fixture.dir.path(), &fixture.dir.path().join("oscar.sqlite"), move |e| {
        if let Event::OpenPage { url, .. } = &e {
            seen.lock().unwrap().push(url.clone());
        }
    })
    .unwrap();
    rt.send(say("open example.com/docs in your browser")).await.unwrap();
    assert_eq!(*opened.lock().unwrap(), vec!["https://example.com/docs".to_string()]);
    let last = streamed(&fixture).pop().unwrap();
    let r = results(&last);
    assert!(r[0].contains("isn't a web address"), "{r:?}");
    assert!(r[1].contains("Browser tab"), "{r:?}");
    assert!(offered(&last).contains(&"open_page".to_string()));
}