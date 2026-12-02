//! Making things: the Deck Wizard and run_code through the tool loop, with a fake runner.
//! (The real OSCAR Box is exercised by the live checks, not here.)
mod common;
use common::*;
use oscar_core::{
    action::{Action, SendMessage},
    runner::{Fake, Outcome},
};
use serde_json::{json, Value};
use std::sync::Arc;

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

/// A fake engine run: the files a deck makes, and its report.
fn fake_deck(problems: &[&str]) -> Arc<Fake> {
    let fake = Arc::new(Fake::default());
    *fake.answer.lock().unwrap() = Outcome { exit: Some(0), ..Default::default() };
    *fake.makes.lock().unwrap() = vec![
        ("out/Plan.pptx".into(), b"pptx".to_vec()),
        ("out/Plan.pdf".into(), b"%PDF".to_vec()),
        ("out/preview/page-1.png".into(), b"png".to_vec()),
        (
            "out/report.json".into(),
            json!({"kind": "deck", "files": ["Plan.pptx", "Plan.pdf"], "preview": ["preview/page-1.png"], "pages": 1, "problems": problems})
                .to_string()
                .into_bytes(),
        ),
    ];
    fake
}

#[tokio::test]
async fn a_deck_is_made_kept_as_a_version_and_copied_to_creations() {
    let fixture = Fixture::new(|request| {
        if request["stream"] != true {
            return "{}".into();
        }
        match results(request).len() {
            0 => call("make_deck", json!({"title": "Plan", "theme": "field", "slides": [{"layout": "title", "title": "Plan"}, {"layout": "closing", "title": "Thanks"}]})),
            1 => call("revise_artifact", json!({"artifact": 1, "part": "theme", "replacement": "graphite"})),
            _ => "Made your deck, one slide. What should change?".into(),
        }
    });
    let rt = fixture.runtime();
    let fake = fake_deck(&[]);
    rt.set_runner(fake.clone());
    let sent = rt.send(say("Make me a short deck about the plan")).await.unwrap();
    assert!(sent.assistant.content.contains("Made your deck"));
    let first = fixture.requests.lock().unwrap().iter().find(|r| r["stream"] == true).cloned().unwrap();
    assert!(offered(&first).contains(&"make_deck".to_string()));
    // Two runs: the draft, then the theme alone changed.
    let jobs = fake.jobs.lock().unwrap().clone();
    assert_eq!(jobs.len(), 2);
    let spec = |i: usize| -> Value {
        serde_json::from_slice(&jobs[i].files.iter().find(|f| f.0 == "spec.json").unwrap().1).unwrap()
    };
    assert_eq!(spec(0)["theme"], "field");
    assert_eq!(spec(1)["theme"], "graphite");
    assert_eq!(spec(0)["slides"], spec(1)["slides"]);
    assert!(!jobs[0].network);
    let artifact = rt.act(Action::decode("artifact", json!(1)).unwrap()).await.unwrap();
    assert_eq!(artifact["versions"].as_array().unwrap().len(), 2);
    assert_eq!(artifact["versions"][1]["note"], "Changed the theme");
    assert_eq!(artifact["versions"][0]["files"], json!(["Plan.pptx", "Plan.pdf"]));
    let homes = rt.homes();
    assert!(homes.folder.join("Creations/Decks/Plan/Plan.pptx").is_file());
    // The panel reads a version's files, and nothing else.
    let file = rt
        .act(Action::decode("artifactFile", json!({"artifact": 1, "version": 1, "file": "Plan.pdf"})).unwrap())
        .await
        .unwrap();
    assert_eq!(file["bytes"], 4);
    assert!(rt
        .act(Action::decode("artifactFile", json!({"artifact": 1, "version": 1, "file": "../../oscar.sqlite"})).unwrap())
        .await
        .is_err());
}

#[tokio::test]
async fn code_may_not_reach_the_network_after_reading_a_page() {
    let fixture = Fixture::new(|request| {
        if request["stream"] != true {
            return "{}".into();
        }
        match results(request).len() {
            0 => call("search_web", json!({"url": "https://example.com/"})),
            1 => call("run_code", json!({"language": "python", "code": "import urllib.request", "network": true})),
            _ => "Done.".into(),
        }
    });
    let rt = fixture.runtime();
    let fake = Arc::new(Fake::default());
    rt.set_runner(fake.clone());
    rt.send(say("Read https://example.com/ then run python to fetch it")).await.unwrap();
    assert!(fake.jobs.lock().unwrap().is_empty(), "no run after untrusted text with network");
    let last = fixture.requests.lock().unwrap().iter().filter(|r| r["stream"] == true).last().cloned().unwrap();
    assert!(results(&last).iter().any(|r| r.contains("may not use the network")));
}

#[tokio::test]
async fn plain_chat_is_not_offered_the_making_tools() {
    let fixture = Fixture::new(|request| if request["stream"] == true { "Fine, thanks.".into() } else { "{}".into() });
    let rt = fixture.runtime();
    rt.send(say("How are you today?")).await.unwrap();
    let first = fixture.requests.lock().unwrap().iter().find(|r| r["stream"] == true).cloned().unwrap();
    assert!(!offered(&first).iter().any(|t| t == "make_deck" || t == "run_code"));
}
