//! The loopback redirect for desktop sign-in (RFC 8252): a one-shot listener on 127.0.0.1 at a
//! port the system picks. The browser brings the code back here; nothing else is served.
use anyhow::{anyhow, Result};
use std::time::Duration;
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
};
use tokio_util::sync::CancellationToken;

/// How long the owner has to finish signing in.
pub const SIGN_IN_WAIT: Duration = Duration::from_secs(300);

pub struct Loopback {
    listener: TcpListener,
    pub redirect: String,
}

const DONE: &str = "<!doctype html><meta charset=utf-8><title>OSCAR</title><body style=\"font:16px system-ui;margin:3rem;color:#191B1D;background:#FCF8F5\"><p>Connected. You can close this tab and go back to OSCAR.</p>";
const FAILED: &str = "<!doctype html><meta charset=utf-8><title>OSCAR</title><body style=\"font:16px system-ui;margin:3rem;color:#191B1D;background:#FCF8F5\"><p>That didn't connect. Go back to OSCAR to try again.</p>";

impl Loopback {
    pub async fn open() -> Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let port = listener.local_addr()?.port();
        Ok(Self {
            listener,
            redirect: format!("http://127.0.0.1:{port}/callback"),
        })
    }
    /// Waits for the browser to come back, and returns the full redirect URL it brought.
    /// Requests for anything but /callback (a favicon) are answered 404 and ignored.
    pub async fn wait(self, cancel: &CancellationToken, wait: Duration) -> Result<String> {
        let deadline = tokio::time::Instant::now() + wait;
        loop {
            let accepted = tokio::select! {
                _ = cancel.cancelled() => return Err(anyhow!("Stopped")),
                _ = tokio::time::sleep_until(deadline) => return Err(anyhow!("Signing in took too long. Try again when you're ready.")),
                a = self.listener.accept() => a,
            };
            let Ok((mut socket, _)) = accepted else {
                continue;
            };
            let mut buffer = vec![0u8; 8192];
            let read = tokio::time::timeout(Duration::from_secs(5), socket.read(&mut buffer)).await;
            let Ok(Ok(n)) = read else { continue };
            let head = String::from_utf8_lossy(&buffer[..n]);
            let path = head
                .lines()
                .next()
                .and_then(|l| l.strip_prefix("GET "))
                .and_then(|l| l.split(' ').next())
                .unwrap_or("");
            if !path.starts_with("/callback") {
                let _ = socket
                    .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n")
                    .await;
                continue;
            }
            let full = format!("{}{}", self.redirect.trim_end_matches("/callback"), path);
            let ok = url::Url::parse(&full)
                .map(|u| u.query_pairs().any(|(k, _)| k == "code"))
                .unwrap_or(false);
            let body = if ok { DONE } else { FAILED };
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = socket.write_all(reply.as_bytes()).await;
            let _ = socket.shutdown().await;
            if !ok {
                let said = url::Url::parse(&full)
                    .ok()
                    .and_then(|u| u.query_pairs().find(|(k, _)| k == "error").map(|(_, v)| v.to_string()))
                    .unwrap_or_else(|| "no code".into());
                return Err(anyhow!(if said == "access_denied" {
                    "Signing in was cancelled.".to_string()
                } else {
                    format!("Signing in didn't finish ({}).", crate::text::truncate(&said, 60))
                }));
            }
            return Ok(full);
        }
    }
}

/// A PKCE verifier and its S256 challenge, and a random state.
pub fn pkce() -> (String, String, String) {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    use sha2::{Digest, Sha256};
    let random = |n: usize| {
        let mut bytes = vec![];
        while bytes.len() < n {
            bytes.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
        }
        URL_SAFE_NO_PAD.encode(&bytes[..n])
    };
    let verifier = random(48);
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    (verifier, challenge, random(24))
}
