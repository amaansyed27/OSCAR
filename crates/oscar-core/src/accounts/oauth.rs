//! Sign-in for MCP servers that ask for it, per the MCP authorization spec: protected-resource
//! and authorization-server discovery, then a pre-registered client, a client metadata
//! document or dynamic registration, PKCE and a loopback redirect. rmcp does the protocol;
//! this keeps its tokens sealed in the accounts table.
use super::{loopback::Loopback, Account};
use crate::store::Store;
use anyhow::{anyhow, Result};
use rmcp::transport::auth::{
    AuthClient, AuthError, AuthorizationManager, AuthorizationRequest, AuthorizationSession,
    CredentialStore, OAuthClientConfig, StoredCredentials,
};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio_util::sync::CancellationToken;

/// rmcp's credential store, backed by one sealed accounts row.
pub struct Sealed {
    pub store: Arc<Mutex<Store>>,
    pub id: String,
}

fn store_error(e: impl std::fmt::Display) -> AuthError {
    AuthError::InternalError(format!("Saved sign-in unavailable: {e}"))
}

#[async_trait::async_trait]
impl CredentialStore for Sealed {
    async fn load(&self) -> Result<Option<StoredCredentials>, AuthError> {
        let raw = self
            .store
            .lock()
            .unwrap()
            .account_token(&self.id)
            .map_err(store_error)?;
        Ok(raw.and_then(|r| serde_json::from_str(&r).ok()))
    }
    async fn save(&self, credentials: StoredCredentials) -> Result<(), AuthError> {
        let raw = serde_json::to_string(&credentials).map_err(store_error)?;
        self.store
            .lock()
            .unwrap()
            .seal_account_token(&self.id, Some(&raw))
            .map_err(store_error)
    }
    async fn clear(&self) -> Result<(), AuthError> {
        let s = self.store.lock().unwrap();
        s.seal_account_token(&self.id, None).map_err(store_error)?;
        s.set_account_state(&self.id, "expired").map_err(store_error)
    }
    async fn on_refresh_token_rejected(&self, _: &StoredCredentials) -> Result<(), AuthError> {
        self.store
            .lock()
            .unwrap()
            .set_account_state(&self.id, "expired")
            .map_err(store_error)
    }
}

/// Plain words for what went wrong, never a token or a URL with one in it.
fn said(e: AuthError) -> anyhow::Error {
    anyhow!(match e {
        AuthError::AuthorizationRequired | AuthError::TokenRefreshRejected { .. } =>
            "The sign-in has lapsed. Connect again.".to_string(),
        AuthError::NoAuthorizationSupport =>
            "This server doesn't offer a sign-in. Add it with a key instead.".to_string(),
        AuthError::RegistrationFailed(_) =>
            "The server wouldn't register OSCAR as an app. Its owner may need to allow it.".to_string(),
        other => crate::text::truncate(&format!("Sign-in failed: {other}"), 160),
    })
}

/// An OAuth app the owner registered for a server that has no dynamic registration (GitHub).
/// From the loader only.
#[derive(Clone)]
pub struct Preset {
    pub id: String,
    pub secret: String,
    pub scopes: Vec<String>,
}
impl std::fmt::Debug for Preset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Preset").field("scopes", &self.scopes).finish_non_exhaustive()
    }
}

/// GitHub's remote MCP server: its sign-in is GitHub's OAuth, with no dynamic registration.
pub const GITHUB: &str = "https://api.githubcopilot.com/mcp/";
pub fn is_github(url: &str) -> bool {
    url.trim_end_matches('/') == GITHUB.trim_end_matches('/')
}
/// What OSCAR asks GitHub for: repositories, issues and pull requests, and who you are.
pub fn github_scopes() -> Vec<String> {
    ["repo", "read:org", "read:user"].map(String::from).to_vec()
}

/// Signs in to an MCP server at `url` and seals the result under the account `id`.
/// `open` shows the sign-in page to the owner (their browser).
pub async fn sign_in(
    store: Arc<Mutex<Store>>,
    id: &str,
    url: &str,
    preset: Option<&Preset>,
    open: impl FnOnce(String),
    cancel: &CancellationToken,
    wait: Duration,
) -> Result<()> {
    let loopback = Loopback::open().await?;
    let mut manager = AuthorizationManager::new(url).await.map_err(said)?;
    manager.set_credential_store(Sealed {
        store: store.clone(),
        id: id.to_string(),
    });
    let found = manager.resolve_metadata().await.map_err(said)?;
    manager.set_metadata(found.metadata);
    let mut request = AuthorizationRequest::new(&loopback.redirect)
        .with_client_name("OSCAR")
        .with_application_type("native");
    if let Some(p) = preset {
        request = request
            .with_preregistered_client(&p.id)
            .with_client_secret(&p.secret)
            .with_scopes(p.scopes.clone());
    }
    let session = AuthorizationSession::new(manager, request)
        .await
        .map_err(|(_, e)| said(e))?;
    open(session.get_authorization_url().to_string());
    let back = loopback.wait(cancel, wait).await?;
    session.handle_callback_url(&back).await.map_err(said)?;
    Ok(())
}

/// A transport client that adds the server's token and refreshes it when it lapses.
pub async fn client(
    store: Arc<Mutex<Store>>,
    id: &str,
    url: &str,
    preset: Option<&Preset>,
    http: reqwest::Client,
) -> Result<AuthClient<reqwest::Client>> {
    let mut manager = AuthorizationManager::new(url).await.map_err(said)?;
    manager.set_credential_store(Sealed {
        store,
        id: id.to_string(),
    });
    if !manager.initialize_from_store().await.map_err(said)? {
        return Err(anyhow!("The sign-in has lapsed. Connect again."));
    }
    // A registered app refreshes with its secret; the store only keeps its id.
    if let Some(p) = preset {
        let mut config = OAuthClientConfig::new(&p.id, "http://127.0.0.1/callback");
        config.client_secret = Some(p.secret.clone());
        config.scopes = p.scopes.clone();
        manager.configure_client(config).map_err(said)?;
    }
    Ok(AuthClient::new(http, manager))
}

/// A new MCP sign-in account, before its first token arrives.
pub fn account(id: &str, label: &str, server: &str) -> Account {
    Account {
        id: id.into(),
        kind: "mcp".into(),
        label: label.into(),
        servers: vec![server.into()],
        connected: chrono::Utc::now().to_rfc3339(),
        state: "connecting".into(),
        ..Default::default()
    }
}
