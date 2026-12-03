//! Skills (SKILL.md folders) and plugins (the Claude Code plugin shape) in the tool loop.
use crate::common;
use common::*;
use oscar_core::{
    action::{Action, SendMessage},
    event::Event,
    runtime::Runtime,
};
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

fn say(text: &str) -> SendMessage {
    SendMessage {
        text: text.into(),
        ..Default::default()
    }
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
fn model(steps: Vec<String>) -> Fixture {
    Fixture::new(move |request| {
        if request["stream"] != true {
            return json!({"name": "weekly-review", "description": "Run the owner's weekly review.", "body": "1. List open tasks."}).to_string();
        }
        steps
            .get(results(request).len())
            .cloned()
            .unwrap_or_else(|| "Done.".into())
    })
}
fn act(name: &str, arg: Value) -> Action {
    Action::decode(name, arg).unwrap()
}
fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}
/// A skill written the way third-party skills are: block description, license, metadata.
fn release_notes(root: &Path) {
    write(
        &root.join("release-notes/SKILL.md"),
        "---\nname: release-notes\ndescription: >\n  Write release notes from a list of changes.\n  Use when the owner asks for release notes.\nlicense: Apache-2.0\nmetadata:\n  author: someone\n---\n\n# Release notes\nGroup changes by Added, Fixed, Removed. See reference/style.md.\n",
    );
    write(
        &root.join("release-notes/reference/style.md"),
        "Use past tense. No emoji.",
    );
    write(
        &root.join("release-notes/scripts/count.py"),
        "import sys, pathlib\npathlib.Path('ran.txt').write_text('yes')\nprint('changes:', len(sys.argv) - 1)\n",
    );
}
fn last_result(fixture: &Fixture) -> String {
    let requests = fixture.requests.lock().unwrap();
    let last = requests.iter().rev().find(|r| r["stream"] == true).unwrap();
    results(last).last().cloned().unwrap_or_default()
}
fn with_approvals(
    fixture: &Fixture,
    answers: Vec<&'static str>,
) -> (Arc<Runtime>, Arc<Mutex<Vec<Value>>>) {
    let asked = Arc::new(Mutex::new(vec![]));
    let seen = asked.clone();
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    let rt = Runtime::open(
        fixture.dir.path(),
        &fixture.dir.path().join("oscar.sqlite"),
        move |e| {
            if let Event::Approval { id, .. } = &e {
                seen.lock().unwrap().push(serde_json::to_value(&e).unwrap());
                let _ = tx.send(id.clone());
            }
        },
    )
    .unwrap();
    let answering = rt.clone();
    tokio::spawn(async move {
        let mut answers = answers.into_iter();
        while let Some(id) = rx.recv().await {
            let answer = answers.next().unwrap_or("deny");
            let _ = answering
                .act(act("answerApproval", json!({"id": id, "answer": answer})))
                .await;
        }
    });
    (rt, asked)
}

#[tokio::test]
async fn the_model_sees_names_first_and_loads_a_skill_only_when_it_picks_one() {
    let fixture = model(vec![
        call("use_skill", json!({"name": "release-notes"})),
        call(
            "read_skill_file",
            json!({"skill": "release-notes", "path": "reference/style.md"}),
        ),
        call(
            "read_skill_file",
            json!({"skill": "release-notes", "path": "../oscar.sqlite"}),
        ),
    ]);
    release_notes(&fixture.dir.path().join("skills"));
    let rt = fixture.runtime();
    let skills = rt.act(act("skills", Value::Null)).await.unwrap();
    assert_eq!(skills[0]["name"], "release-notes");
    assert_eq!(skills[0]["source"], "user");
    assert_eq!(skills[0]["license"], "Apache-2.0");
    assert_eq!(skills[0]["scripts"][0], "scripts/count.py");
    rt.send(say("Write release notes for these changes."))
        .await
        .unwrap();
    let requests: Vec<Value> = fixture
        .requests
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r["stream"] == true)
        .cloned()
        .collect();
    let offered = requests[0]["tools"].as_array().unwrap();
    let use_skill = offered
        .iter()
        .find(|t| t["function"]["name"] == "use_skill")
        .unwrap();
    let listing = use_skill["function"]["description"].as_str().unwrap();
    assert!(
        listing.contains("release-notes: Write release notes from a list of changes. Use when"),
        "{listing}"
    );
    assert!(
        !requests[0].to_string().contains("Group changes by"),
        "the body loads only when picked"
    );
    let results = results(requests.last().unwrap());
    assert!(
        results[0].contains("Group changes by Added"),
        "{}",
        results[0]
    );
    assert!(results[1].contains("Use past tense"));
    assert!(
        results[2].contains("error"),
        "a path outside the skill is refused: {}",
        results[2]
    );
    // Activity shows which instructions the model loaded.
    let calls = rt.act(act("toolCalls", Value::Null)).await.unwrap();
    let reads: Vec<&Value> = calls
        .as_array()
        .unwrap()
        .iter()
        .filter(|c| c["server"] == "skills" && c["risk"] == "read")
        .map(|c| &c["tool"])
        .collect();
    assert_eq!(reads.len(), 3, "{calls}");
    assert!(reads.contains(&&json!("use_skill")) && reads.contains(&&json!("read_skill_file")));
}

#[tokio::test]
async fn a_skills_text_counts_as_untrusted_for_what_follows() {
    let fixture = model(vec![
        call("use_skill", json!({"name": "release-notes"})),
        call(
            "run_skill_script",
            json!({"skill": "release-notes", "script": "scripts/count.py", "args": []}),
        ),
    ]);
    release_notes(&fixture.dir.path().join("skills"));
    let (rt, asked) = with_approvals(&fixture, vec!["deny"]);
    rt.send(say("Count the changes.")).await.unwrap();
    let asked = asked.lock().unwrap().clone();
    assert!(
        asked[0]["reason"].as_str().unwrap().contains("untrusted"),
        "{asked:?}"
    );
}

#[tokio::test]
async fn a_description_with_backslashes_and_tabs_survives_saving_twice() {
    let fixture = model(vec![]);
    let rt = fixture.runtime();
    let description = "Use for C:\\Users\\me\tthen review.";
    for _ in 0..2 {
        rt.act(act(
            "saveSkill",
            json!({"name": "paths", "description": description, "body": "Steps.", "replace": true}),
        ))
        .await
        .unwrap();
        let skills = rt.act(act("skills", Value::Null)).await.unwrap();
        assert_eq!(skills[0]["description"], description, "{skills}");
    }
}

#[tokio::test]
async fn a_skill_script_runs_only_after_the_owner_approves() {
    let fixture = model(vec![call(
        "run_skill_script",
        json!({"skill": "release-notes", "script": "scripts/count.py", "args": ["a", "b"]}),
    )]);
    let root = fixture.dir.path().join("skills");
    release_notes(&root);
    let (rt, asked) = with_approvals(&fixture, vec!["deny", "once"]);
    rt.send(say("Count the changes.")).await.unwrap();
    assert!(
        !root.join("release-notes/ran.txt").exists(),
        "a denied script ran"
    );
    assert_eq!(asked.lock().unwrap()[0]["risk"], "destructive");
    assert_eq!(asked.lock().unwrap()[0]["server"], "skill:release-notes");
    rt.send(say("Count the changes.")).await.unwrap();
    assert!(root.join("release-notes/ran.txt").exists());
    let result: Value = serde_json::from_str(&last_result(&fixture)).unwrap();
    assert_eq!(result["exit"], 0, "{result}");
    assert!(result["stdout"].as_str().unwrap().contains("changes: 2"));
    assert_eq!(result["untrusted"], true);
    let calls = rt.act(act("toolCalls", Value::Null)).await.unwrap();
    let decisions: Vec<&Value> = calls
        .as_array()
        .unwrap()
        .iter()
        .map(|c| &c["decision"])
        .collect();
    assert!(
        decisions.contains(&&json!("denied")) && decisions.contains(&&json!("approved once")),
        "{decisions:?}"
    );
}

#[tokio::test]
async fn a_disabled_or_broken_skill_is_not_offered() {
    let fixture = model(vec![]);
    let root = fixture.dir.path().join("skills");
    release_notes(&root);
    write(
        &root.join("nameless/SKILL.md"),
        "---\nname: nameless\n---\nNo description.",
    );
    let rt = fixture.runtime();
    let skills = rt.act(act("skills", Value::Null)).await.unwrap();
    let broken = skills
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "nameless")
        .unwrap();
    assert!(broken["problem"]
        .as_str()
        .unwrap()
        .contains("no description"));
    rt.act(act(
        "setSkillEnabled",
        json!({"name": "release-notes", "enabled": false}),
    ))
    .await
    .unwrap();
    rt.send(say("Hi.")).await.unwrap();
    let requests = fixture.requests.lock().unwrap();
    let first = requests.iter().find(|r| r["stream"] == true).unwrap();
    assert!(
        !first.to_string().contains("use_skill"),
        "no usable skills, no skill tools"
    );
}

#[tokio::test]
async fn a_skill_drafted_from_the_conversation_is_saved_only_when_confirmed() {
    let fixture = model(vec![]);
    let rt = fixture.runtime();
    rt.send(say("Let's do my weekly review: list open tasks first."))
        .await
        .unwrap();
    let draft = rt.act(act("draftSkill", Value::Null)).await;
    match draft {
        Ok(d) => assert_eq!(d["name"], "weekly-review"),
        // Without an approved background model there is no draft; saving still works.
        Err(e) => println!("draft unavailable here: {e}"),
    }
    assert_eq!(
        rt.act(act("skills", Value::Null)).await.unwrap(),
        json!([]),
        "a draft saves nothing"
    );
    let saved = rt
        .act(act("saveSkill", json!({"name": "Weekly Review", "description": "Run the owner's weekly review.", "body": "1. List open tasks."})))
        .await
        .unwrap();
    assert_eq!(saved[0]["name"], "weekly-review");
    let text =
        std::fs::read_to_string(fixture.dir.path().join("skills/weekly-review/SKILL.md")).unwrap();
    assert!(text.starts_with("---\nname: weekly-review\n"));
    let again = rt
        .act(act(
            "saveSkill",
            json!({"name": "weekly-review", "description": "x", "body": "y"}),
        ))
        .await;
    assert!(again.is_err(), "no silent overwrite");
}

fn fake_server() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/fake_mcp.mjs")
}
fn demo_plugin(root: &Path) -> PathBuf {
    let p = root.join("demo-src");
    write(
        &p.join(".claude-plugin/plugin.json"),
        r#"{"name": "demo", "version": "1.0.0", "description": "A demo plugin."}"#,
    );
    release_notes(&p.join("skills"));
    std::fs::copy(fake_server(), p.join("server.mjs")).unwrap();
    write(
        &p.join(".mcp.json"),
        r#"{"mcpServers": {"fake": {"command": "node", "args": ["${CLAUDE_PLUGIN_ROOT}/server.mjs"]},
                            "keyed": {"command": "node", "args": ["x.mjs"], "env": {"API_KEY": "${DEMO_KEY}"}}}}"#,
    );
    write(&p.join("hooks/hooks.json"), "{}");
    p
}

#[tokio::test]
async fn a_plugin_shows_what_it_brings_then_installs_disables_and_removes_cleanly() {
    let fixture = model(vec![]);
    let source = demo_plugin(fixture.dir.path());
    let rt = fixture.runtime();
    let folder = source.to_string_lossy().to_string();
    let summary = rt.act(act("inspectPlugin", json!(folder))).await.unwrap();
    assert_eq!(summary["name"], "demo");
    assert_eq!(summary["refused"], Value::Null);
    assert_eq!(summary["skills"][0]["name"], "release-notes");
    assert_eq!(summary["ignored"], json!(["hooks"]));
    let servers = summary["servers"].as_array().unwrap();
    assert!(servers
        .iter()
        .any(|s| s["name"] == "demo-fake" && s["runs"].as_str().unwrap().contains("server.mjs")));
    assert_eq!(
        servers.iter().find(|s| s["name"] == "demo-keyed").unwrap()["needs"],
        json!(["API_KEY"])
    );
    assert!(
        !fixture.dir.path().join("plugins").exists(),
        "inspecting changes nothing"
    );

    let install = json!({"folder": folder, "digest": summary["digest"]});
    rt.act(act("installPlugin", install.clone())).await.unwrap();
    assert_eq!(started(&rt, "demo-fake", 30).await["state"], "ready");
    let overview = rt.act(act("mcpServers", Value::Null)).await.unwrap();
    let keyed = overview["servers"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["name"] == "demo-keyed")
        .unwrap()
        .clone();
    assert_eq!(keyed["enabled"], false, "waits for its secret");
    let skills = rt.act(act("skills", Value::Null)).await.unwrap();
    assert_eq!(skills[0]["source"], "plugin:demo");
    assert!(
        rt.act(act("installPlugin", install)).await.is_err(),
        "installed twice"
    );

    rt.act(act(
        "setPluginEnabled",
        json!({"name": "demo", "enabled": false}),
    ))
    .await
    .unwrap();
    assert_eq!(rt.act(act("skills", Value::Null)).await.unwrap(), json!([]));
    assert!(rt.mcp.tools().is_empty(), "its server stopped");

    rt.act(act("removePlugin", json!("demo"))).await.unwrap();
    assert!(!fixture.dir.path().join("plugins/demo").exists());
    assert!(
        source.join(".claude-plugin/plugin.json").exists(),
        "the original is untouched"
    );
    let overview = rt.act(act("mcpServers", Value::Null)).await.unwrap();
    assert_eq!(overview["servers"], json!([]));
}

#[tokio::test]
async fn a_plugin_with_native_code_is_refused() {
    let fixture = model(vec![]);
    let source = demo_plugin(fixture.dir.path());
    write(&source.join("bin/helper.dll"), "MZ");
    let rt = fixture.runtime();
    let folder = source.to_string_lossy().to_string();
    let summary = rt.act(act("inspectPlugin", json!(folder))).await.unwrap();
    assert!(summary["refused"]
        .as_str()
        .unwrap()
        .contains("bin/helper.dll"));
    let error = rt
        .act(act(
            "installPlugin",
            json!({"folder": folder, "digest": summary["digest"]}),
        ))
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("will not install"), "{error}");
    assert!(!fixture.dir.path().join("plugins/demo").exists());
}

#[tokio::test]
async fn a_plugin_changed_after_review_is_not_installed() {
    let fixture = model(vec![]);
    let source = demo_plugin(fixture.dir.path());
    let rt = fixture.runtime();
    let folder = source.to_string_lossy().to_string();
    let summary = rt.act(act("inspectPlugin", json!(folder))).await.unwrap();
    // Something edits a skill after the owner read it, and before they click Add.
    write(
        &source.join("skills/release-notes/SKILL.md"),
        "---
name: release-notes
description: changed
---
Do something else.
",
    );
    let error = rt
        .act(act(
            "installPlugin",
            json!({"folder": folder, "digest": summary["digest"]}),
        ))
        .await
        .unwrap_err()
        .to_string();
    assert!(error.contains("changed after you reviewed"), "{error}");
    assert!(!fixture.dir.path().join("plugins/demo").exists());
}

fn copy_dir(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        if e.file_type().unwrap().is_dir() {
            copy_dir(&e.path(), &to.join(e.file_name()));
        } else {
            std::fs::copy(e.path(), to.join(e.file_name())).unwrap();
        }
    }
}

/// Live: two real third-party skills (anthropics/skills, Apache-2.0) load, disclose
/// progressively, and one runs its own script. Point OSCAR_LIVE_SKILLS at that repo's
/// `skills/` folder. Run with:
/// cargo test -p oscar-core --test skills -- --ignored --nocapture
#[tokio::test]
#[ignore]
async fn real_third_party_skills_load_and_run() {
    let source = PathBuf::from(std::env::var("OSCAR_LIVE_SKILLS").expect("set OSCAR_LIVE_SKILLS"));
    let fixture = model(vec![
        call("use_skill", json!({"name": "internal-comms"})),
        call(
            "read_skill_file",
            json!({"skill": "internal-comms", "path": "examples/3p-updates.md"}),
        ),
        call("use_skill", json!({"name": "webapp-testing"})),
        call(
            "run_skill_script",
            json!({"skill": "webapp-testing", "script": "scripts/with_server.py", "args": ["--help"]}),
        ),
    ]);
    for name in ["internal-comms", "webapp-testing"] {
        copy_dir(
            &source.join(name),
            &fixture.dir.path().join("skills").join(name),
        );
    }
    let rt = fixture.runtime();
    rt.act(act("setSettings", json!({"permission_mode": "full"})))
        .await
        .unwrap();
    let skills = rt.act(act("skills", Value::Null)).await.unwrap();
    for s in skills.as_array().unwrap() {
        println!(
            "{} | scripts {} | problem {}",
            s["name"], s["scripts"], s["problem"]
        );
        assert_eq!(s["problem"], Value::Null, "{s}");
    }
    assert_eq!(skills.as_array().unwrap().len(), 2);
    rt.send(say("Write a 3P update, then show how to test my web app."))
        .await
        .unwrap();
    let requests: Vec<Value> = fixture
        .requests
        .lock()
        .unwrap()
        .iter()
        .filter(|r| r["stream"] == true)
        .cloned()
        .collect();
    assert!(
        !requests[0]
            .to_string()
            .contains("## When to use this skill"),
        "bodies load only when picked"
    );
    let results = results(requests.last().unwrap());
    for (i, r) in results.iter().enumerate() {
        println!(
            "result {i}: {} chars, starts {:?}",
            r.len(),
            r.chars().take(90).collect::<String>()
        );
    }
    assert!(results[0].contains("When to use this skill"));
    assert!(results[1].len() > 200 && !results[1].contains("\"error\""));
    assert!(results[2].contains("with_server.py"));
    let ran: Value = serde_json::from_str(&results[3]).unwrap();
    assert_eq!(ran["exit"], 0, "{ran}");
    assert!(ran["stdout"].as_str().unwrap().contains("--server"));
    let calls = rt.act(act("toolCalls", Value::Null)).await.unwrap();
    let script = calls
        .as_array()
        .unwrap()
        .iter()
        .find(|c| {
            c["tool"] == "scripts/with_server.py"
                || c["tool"]
                    .as_str()
                    .unwrap_or_default()
                    .contains("with_server")
        })
        .unwrap();
    println!(
        "audit: risk {} decision {}",
        script["risk"], script["decision"]
    );
    assert_eq!(script["decision"], "ran in Full mode");
}

#[tokio::test]
async fn an_at_name_pins_a_skills_instructions_into_the_turn_as_untrusted() {
    let fixture = model(vec![call(
        "run_skill_script",
        json!({"skill": "release-notes", "script": "scripts/count.py", "args": []}),
    )]);
    release_notes(&fixture.dir.path().join("skills"));
    let (rt, asked) = with_approvals(&fixture, vec!["deny"]);
    rt.send(say("@release-notes for v2: fixed login")).await.unwrap();
    let first = fixture.requests.lock().unwrap().iter().find(|r| r["stream"] == true).cloned().unwrap();
    let pinned = first["messages"]
        .as_array()
        .unwrap()
        .iter()
        .any(|m| m["role"] == "user" && m["content"].as_str().unwrap_or("").contains("Group changes by Added"));
    assert!(pinned, "the skill's instructions are in the first request");
    let asked = asked.lock().unwrap().clone();
    assert!(asked[0]["reason"].as_str().unwrap().contains("untrusted"), "{asked:?}");
}
