//! OSCAR's own SearXNG, run in Docker. One click on the Search page writes a small settings
//! file (JSON on, limiter off, a fresh secret), starts the official image on a loopback port,
//! waits for it to answer, and points OSCAR Search at it. `--restart unless-stopped` brings it
//! back whenever Docker starts. Nothing here is required: without Docker, OSCAR Search uses
//! its other sources.
use anyhow::{anyhow, Result};
use serde_json::{json, Value};
use std::path::Path;
use std::time::Duration;

pub const CONTAINER: &str = "oscar-searxng";
const IMAGE: &str = "docker.io/searxng/searxng:latest";

async fn docker(args: &[&str]) -> Result<String> {
    let mut command = tokio::process::Command::new("docker");
    command.args(args).kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(0x08000000); // no console window
    let out = command.output().await.map_err(|_| anyhow!("Docker isn't installed."))?;
    if !out.status.success() {
        return Err(anyhow!("{}", String::from_utf8_lossy(&out.stderr).trim().lines().last().unwrap_or("Docker failed.").to_owned()));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Where Docker and OSCAR's container stand: docker is missing, stopped or ready; the
/// container is none, stopped or running, and at which address.
pub async fn status() -> Value {
    let docker_state = match docker(&["info", "--format", "{{.ServerVersion}}"]).await {
        Ok(_) => "ready",
        Err(e) if e.to_string().contains("isn't installed") => "missing",
        Err(_) => "stopped",
    };
    let (container, url) = if docker_state == "ready" {
        match docker(&["inspect", "-f", "{{.State.Running}} {{range $p, $b := .NetworkSettings.Ports}}{{range $b}}{{.HostPort}}{{end}}{{end}}", CONTAINER]).await {
            Ok(s) => {
                let mut parts = s.split_whitespace();
                let running = parts.next() == Some("true");
                let port = parts.next().unwrap_or("").to_owned();
                (if running { "running" } else { "stopped" }, if port.is_empty() { None } else { Some(format!("http://127.0.0.1:{port}")) })
            }
            Err(_) => ("none", None),
        }
    } else {
        ("unknown", None)
    };
    json!({"docker": docker_state, "container": container, "url": url})
}

/// The first free loopback port from 8888.
fn free_port() -> Result<u16> {
    (8888..8900)
        .find(|p| std::net::TcpListener::bind(("127.0.0.1", *p)).is_ok())
        .ok_or_else(|| anyhow!("Ports 8888–8899 are all in use."))
}

fn settings_yml() -> String {
    let secret = format!("{}{}", uuid::Uuid::new_v4().simple(), uuid::Uuid::new_v4().simple());
    format!(
        "# Written by OSCAR for its own SearXNG. Safe to edit; OSCAR only needs json in formats.\n\
         use_default_settings: true\n\
         server:\n  secret_key: \"{secret}\"\n  limiter: false\n  image_proxy: false\n\
         search:\n  formats:\n    - html\n    - json\n"
    )
}

/// Sets up (or restarts) OSCAR's SearXNG and returns its address once it answers JSON.
/// `dir` holds its settings; an existing settings file is kept.
pub async fn setup(dir: &Path) -> Result<String> {
    if docker(&["info", "--format", "{{.ServerVersion}}"]).await.is_err() {
        return Err(anyhow!("Docker isn't running. Start Docker Desktop, then try again."));
    }
    let current = status().await;
    let url = match current["container"].as_str() {
        Some("running") => current["url"].as_str().map(String::from),
        Some("stopped") => {
            docker(&["start", CONTAINER]).await?;
            current["url"].as_str().map(String::from)
        }
        _ => None,
    };
    let url = match url {
        Some(u) => u,
        None => {
            std::fs::create_dir_all(dir)?;
            let file = dir.join("settings.yml");
            if !file.exists() {
                std::fs::write(&file, settings_yml())?;
            }
            let port = free_port()?;
            let publish = format!("127.0.0.1:{port}:8080");
            let mount = format!("{}:/etc/searxng", dir.display());
            // A container left from an earlier setup with no port goes first.
            let _ = docker(&["rm", "-f", CONTAINER]).await;
            docker(&["run", "-d", "--name", CONTAINER, "--restart", "unless-stopped", "-p", &publish, "-v", &mount, IMAGE]).await?;
            format!("http://127.0.0.1:{port}")
        }
    };
    wait_ready(&url).await?;
    Ok(url)
}

/// SearXNG takes a few seconds to start; wait up to a minute for a JSON answer.
async fn wait_ready(url: &str) -> Result<()> {
    let client = reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).timeout(Duration::from_secs(5)).build()?;
    let probe = format!("{url}/search?q=oscar&format=json");
    for _ in 0..30 {
        if let Ok(r) = client.get(&probe).send().await {
            match r.status().as_u16() {
                200 => return Ok(()),
                403 => return Err(anyhow!("SearXNG is up but refuses JSON. Add json to search.formats in its settings.yml.")),
                _ => {}
            }
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    Err(anyhow!("SearXNG started but didn't answer within a minute. Check `docker logs {CONTAINER}`."))
}

/// Stops and removes OSCAR's container. Its settings file stays for next time.
pub async fn remove() -> Result<()> {
    docker(&["rm", "-f", CONTAINER]).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    #[test]
    fn settings_turn_json_on_and_limiter_off() {
        let s = super::settings_yml();
        assert!(s.contains("    - json\n") && s.contains("limiter: false") && s.contains("use_default_settings: true"));
        assert_ne!(super::settings_yml(), s, "each setup gets its own secret");
    }
}
