//! Making things: the Deck Wizard and run_code through the tool loop, with a fake runner.
//! (The real OSCAR Box is exercised by the live checks, not here.)
use crate::common;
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

/// The owner's "make slide 3 a quote" bug: the model must not need a number. Unnamed, a
/// change goes to the thing open in the panel, else the newest of its kind made in this chat.
#[tokio::test]
async fn a_change_with_no_number_finds_the_thing_meant() {
    let fixture = Fixture::new(|request| {
        if request["stream"] != true {
            return "{}".into();
        }
        let asked = request["messages"]
            .as_array()
            .unwrap()
            .iter()
            .rev()
            .find(|m| m["role"] == "user")
            .and_then(|m| m["content"].as_str())
            .unwrap_or("")
            .to_owned();
        if !results(request).is_empty() {
            return "Done.".into();
        }
        if let Some(title) = asked.strip_prefix("Make a deck called ") {
            return call("make_deck", json!({"title": title, "slides": [{"layout": "title", "title": title}, {"layout": "points", "title": "Why", "points": ["a"]}, {"layout": "closing", "title": "Thanks"}]}));
        }
        if asked.contains("section") {
            return call("revise_artifact", json!({"part": "section 1", "replacement": {"heading": "New"}}));
        }
        call("revise_artifact", json!({"part": "slide 2", "replacement": {"layout": "quote", "quote": "Less is more"}}))
    });
    let rt = fixture.runtime();
    rt.set_runner(fake_deck(&[]));
    let quote = |r: &oscar_core::runtime::Runtime, id: i64| {
        let (spec, _) = r.store.lock().unwrap().artifact_latest(id).unwrap();
        serde_json::from_str::<Value>(&spec).unwrap()["slides"][1]["quote"].as_str().unwrap_or("").to_owned()
    };
    // Home makes Plan (1). A project chat makes Trip (2), the newest overall.
    rt.send(say("Make a deck called Plan")).await.unwrap();
    let view = rt.act(Action::decode("createProject", json!("Goa")).unwrap()).await.unwrap();
    let goa_chat = view["chat"].as_i64().unwrap();
    rt.send(say("Make a deck called Trip")).await.unwrap();
    // Made in a project, it is filed under the project, in the library and on disk.
    let trip = rt.act(Action::decode("artifact", json!(2)).unwrap()).await.unwrap();
    assert_eq!(trip["project"], "Goa");
    assert!(rt.homes().folder.join("Creations/Goa/Decks").read_dir().unwrap().next().is_some());
    assert!(rt.homes().folder.join("Creations/Decks/Plan").is_dir());
    // Back home, "make slide 2 a quote" changes Plan, made here, not the newer Trip.
    rt.send(SendMessage { chat: Some(0), ..say("make slide 2 a quote") }).await.unwrap();
    assert_eq!(quote(&rt, 1), "Less is more");
    assert_eq!(quote(&rt, 2), "");
    // With Trip open in the panel, the same words change Trip.
    rt.send(SendMessage { chat: Some(0), open_artifact: Some(2), ..say("make slide 2 a quote") }).await.unwrap();
    assert_eq!(quote(&rt, 2), "Less is more");
    // Nothing of the kind made: the tool says so, nothing changes, no number is asked for.
    rt.send(SendMessage { chat: Some(goa_chat), ..say("change section 1") }).await.unwrap();
    let last = fixture.requests.lock().unwrap().iter().rev().find(|r| r["stream"] == true && !results(r).is_empty()).cloned().unwrap();
    assert!(results(&last)[0].contains("Nothing OSCAR made fits"), "{:?}", results(&last));
    let versions = rt.act(Action::decode("artifact", json!(1)).unwrap()).await.unwrap();
    assert_eq!(versions["versions"].as_array().unwrap().len(), 2);
}
