//! Live: every catalog connector starts through OSCAR, offers the tools the catalog names,
//! and answers one read. Downloads the pinned packages with npx/uvx; fetch reads example.com once.
//! Run with: cargo test -p oscar-core --test live_connectors -- --ignored --nocapture --test-threads=1
mod common;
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
    drop(server);
}
