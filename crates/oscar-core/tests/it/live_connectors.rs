//! Live: every catalog connector starts through OSCAR, offers the tools the catalog names,
//! and answers one read. Downloads the pinned packages with npx/uvx. (Web pages are OSCAR Search's.)
//! Run with: cargo test -p oscar-core --test live_connectors -- --ignored --nocapture --test-threads=1
use crate::common;
use common::*;
use oscar_core::{
    action::{Action, SendMessage},
    catalog::CONNECTORS,
};
use serde_json::{json, Value};

fn add(id: &str, folder: Option<&str>) -> Action {
    Action::decode(
        "addConnector",
        json!({"id": id, "name": id, "folder": folder}),
    )
    .unwrap()
}

#[tokio::test]
#[ignore]
async fn every_catalog_connector_starts_and_offers_its_known_tools() {
    let folder = tempfile::tempdir().unwrap();
    std::fs::write(
        folder.path().join("note.txt"),
        "The spare key is under the blue pot.",
    )
    .unwrap();
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    for c in CONNECTORS {
        let clock = std::time::Instant::now();
        let path = folder.path().to_string_lossy().to_string();
        rt.act(add(c.id, c.needs_folder.then_some(path.as_str())))
            .await
            .unwrap();
        let status = started(&rt, c.id, 320).await;
        assert_eq!(status["state"], "ready", "{}: {status}", c.id);
        let offered: Vec<String> = status["tools"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t.as_str().unwrap().to_owned())
            .collect();
        let missing: Vec<_> = c
            .risks
            .iter()
            .filter(|(t, _)| !offered.iter().any(|o| o == t))
            .map(|(t, _)| *t)
            .collect();
        let unknown: Vec<_> = offered
            .iter()
            .filter(|o| !c.risks.iter().any(|(t, _)| t == o))
            .collect();
        println!(
            "{}: ready in {:.1}s, {} tools, reports {:?}, missing {missing:?}, not in catalog {unknown:?}",
            c.id,
            clock.elapsed().as_secs_f64(),
            offered.len(),
            status["reports"]
        );
        assert!(
            missing.is_empty(),
            "{}: catalog names tools the server lacks: {missing:?}",
            c.id
        );
    }

    // A known read runs without asking in Secure mode; the file's text reaches the model.
    let fixture = Fixture::new(move |request| {
        if request["stream"] != true {
            return "{}".into();
        }
        let has_result = request["messages"]
            .as_array()
            .unwrap()
            .iter()
            .any(|m| m["role"] == "tool");
        if has_result {
            "Done.".into()
        } else {
            json!({"call": "mcp__filesystem__read_text_file", "arguments": {"path": folder_note()}})
                .to_string()
        }
    });
    let rt = fixture.runtime();
    let path = folder.path().to_string_lossy().to_string();
    std::env::set_var("OSCAR_LIVE_NOTE", folder.path().join("note.txt"));
    rt.act(add("filesystem", Some(&path))).await.unwrap();
    assert_eq!(started(&rt, "filesystem", 120).await["state"], "ready");
    rt.send(SendMessage {
        text: "Where is the spare key?".into(),
        ..Default::default()
    })
    .await
    .unwrap();
    let calls = rt
        .act(Action::decode("toolCalls", Value::Null).unwrap())
        .await
        .unwrap();
    let read = calls
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["tool"] == "read_text_file")
        .unwrap()
        .clone();
    println!("read_text_file: {read}");
    assert_eq!(read["risk"], "read");
    assert_eq!(read["decision"], "read");
    assert_eq!(read["ok"], true);
    assert!(read["result"].as_str().unwrap().contains("blue pot"));
}

fn folder_note() -> String {
    std::env::var("OSCAR_LIVE_NOTE").unwrap()
}

/// Live: a streamable-HTTP server (the reference "everything" server on loopback).
#[tokio::test]
#[ignore]
async fn a_streamable_http_server_connects_and_answers() {
    use tokio::io::AsyncBufReadExt;
    let port = 3900 + (std::process::id() % 90) as u16;
    let mut command = rmcp::transport::which_command("npx").unwrap();
    command
        .args([
            "-y",
            "@modelcontextprotocol/server-everything@2.4.0",
            "streamableHttp",
        ])
        .env("PORT", port.to_string())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped());
    let mut wrapped = process_wrap::tokio::CommandWrap::from(command);
    #[cfg(windows)]
    wrapped.wrap(process_wrap::tokio::JobObject);
    wrapped.wrap(process_wrap::tokio::KillOnDrop);
    let mut server = wrapped.spawn().unwrap();
    let mut lines = tokio::io::BufReader::new(server.stderr().take().unwrap()).lines();
    tokio::time::timeout(std::time::Duration::from_secs(300), async {
        while let Some(line) = lines.next_line().await.unwrap() {
            if line.contains("listening") {
                break;
            }
        }
    })
    .await
    .expect("the server did not start");

    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    rt.act(
        Action::decode(
            "saveMcpServer",
            json!({"server": {"name": "everything", "transport": {"kind": "http", "url": format!("http://127.0.0.1:{port}/mcp")}}}),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let status = started(&rt, "everything", 60).await;
    println!("http: {status}");
    assert_eq!(status["state"], "ready", "{status}");
    let tool = rt.mcp.tool("mcp__everything__echo").expect("echo offered");
    let mut args = serde_json::Map::new();
    args.insert("message".into(), json!("over http"));
    let result = rt.mcp.call(&tool, args, &Default::default()).await.unwrap();
    let text = oscar_core::mcp::result_text(&result);
    println!("echo: {text}");
    assert!(text.contains("over http"), "{text}");
    // A rename keeps the owner's approval of what the server offers.
    let first = rt.mcp.fingerprint("everything").unwrap();
    let url = format!("http://127.0.0.1:{port}/mcp");
    rt.act(
        Action::decode(
            "saveMcpServer",
            json!({"server": {"name": "renamed", "transport": {"kind": "http", "url": url}}, "previous": "everything"}),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let status = started(&rt, "renamed", 60).await;
    let second = rt.mcp.fingerprint("renamed").unwrap_or_default();
    assert_eq!(status["state"], "ready", "{status}");
    assert_eq!(first, second, "the approval follows the rename");
    drop(server);
}

/// Measures what MCP tool schemas add to each request with every catalog connector plus the
/// reference "everything" server, before and after the budget (blocked tools left out,
/// long descriptions cut, only relevant servers above the budget).
#[tokio::test]
#[ignore]
async fn tool_schema_tokens_before_and_after_the_budget() {
    let folder = tempfile::tempdir().unwrap();
    let d = tempfile::tempdir().unwrap();
    let rt = runtime(&d);
    let path = folder.path().to_string_lossy().to_string();
    for c in CONNECTORS {
        rt.act(add(c.id, c.needs_folder.then_some(path.as_str())))
            .await
            .unwrap();
        assert_eq!(started(&rt, c.id, 320).await["state"], "ready", "{}", c.id);
    }
    rt.act(
        Action::decode(
            "saveMcpServer",
            json!({"server": {"name": "everything", "transport": {"kind": "stdio", "command": "npx",
                   "args": ["-y", "@modelcontextprotocol/server-everything@2.4.0"], "env": {}}}}),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(started(&rt, "everything", 320).await["state"], "ready");
    let budget = |ask: &'static str| {
        let rt = rt.clone();
        async move {
            rt.act(Action::decode("toolBudget", json!(ask)).unwrap())
                .await
                .unwrap()
        }
    };
    let all = budget("Summarise my notes folder").await;
    println!("all servers, no rules: {all}");
    rt.act(
        Action::decode(
            "setToolRule",
            json!({"scope": "server:everything", "rule": "block"}),
        )
        .unwrap(),
    )
    .await
    .unwrap();
    let blocked = budget("Summarise my notes folder").await;
    println!("with everything blocked: {blocked}");
    assert!(all["after"].as_u64() < all["before"].as_u64());
    assert!(
        !all["held"].to_string().contains("filesystem"),
        "the folder's server goes out"
    );
    assert!(
        !blocked["held"].to_string().contains("everything"),
        "a blocked server is not offered at all"
    );
    let web = budget("Open this page and tell me what it says").await;
    println!("a web question: {web}");
    assert!(!web["held"].to_string().contains("fetch"));
}
