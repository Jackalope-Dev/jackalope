//! The `boat` provider: sandboxes on the person's own Boat account.
//!
//! The person signs in with Boat through Jackalope's public OAuth client
//! (authorization code with PKCE, no secret). The grant is kept in protected
//! storage. Boat's access tokens last an hour and every refresh returns a new
//! refresh token, after which the old one disconnects the app, so
//! [`access_token`] is the only place a token is read: it refreshes under the
//! client's lock and saves the new grant before handing out its access token.
//!
//! This version connects the account only. [`Provider`] refuses every
//! computer operation until sandboxes are implemented here.

use super::{
    accounts::{self, Account, Connect, Connection, Info, ProviderView, Usage},
    remote, Capabilities, Computer, MachineState, Provider, Size, Transport,
};
use crate::commands::{
    account_storage, http,
    oauth_loopback::{self, Client, Ports, Tokens},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

const API: &str = "https://boat.dev/api/v1";

/// The scopes computers need. A person can untick scopes on Boat's consent
/// page, so the grant is checked against these before it is saved.
const SCOPES: &str =
    "account.read sandbox.read sandbox.create sandbox.resume sandbox.stop sandbox.delete-own exec host";

/// Boat matches the registered `http://localhost/boat/callback` without its
/// port, so any free loopback port serves the redirect.
pub(crate) static CLIENT: Client = Client {
    name: super::BOAT,
    label: "Boat",
    client_id: "boatapp_F6js7P2CTdxWFVtic9MRgJ4C",
    authorize_url: "https://boat.dev/api/boat/oauth2/authorize",
    token_url: "https://boat.dev/api/boat/oauth2/token",
    revoke_url: Some("https://boat.dev/api/boat/oauth2/revoke"),
    scopes: SCOPES,
    redirect_host: "localhost",
    ports: Ports::Any,
    callback_path: "/boat/callback",
};

/// Boat's sizes at list price while running. `xlarge` (16 vCPU, 32 GB,
/// $0.20/h) needs Boat's $100 plan and is not offered.
const SIZES: &[Size] = &[
    Size {
        id: "small",
        label: "2 vCPU · 4 GB",
        cpus: 2,
        memory_gb: 4,
        usd_per_hour: 0.018,
    },
    Size {
        id: "default",
        label: "4 vCPU · 8 GB",
        cpus: 4,
        memory_gb: 8,
        usd_per_hour: 0.036,
    },
    Size {
        id: "large",
        label: "8 vCPU · 16 GB",
        cpus: 8,
        memory_gb: 16,
        usd_per_hour: 0.072,
    },
];

static INFO: Info = Info {
    id: super::BOAT,
    label: "Boat",
    connect: Connect::Oauth,
    pitch: "Linux sandboxes on your own Boat account that keep their disk when stopped.",
    pricing: "From $0.018/h · $20 a month minimum plan · 7-day trial",
    regions: "EU: Germany, Finland, France",
    sizes: SIZES,
    default_size: Some("default"),
    token: None,
    creates_computers: false,
};

pub(crate) struct Boat;

/// The saved sign-in: the grant and who it belongs to.
#[derive(Clone, Serialize, Deserialize)]
struct Grant {
    tokens: Tokens,
    /// The Boat account's login, from `GET /me` when the grant was saved.
    #[serde(default)]
    account: Option<String>,
}

fn grant_path(root: &Path) -> PathBuf {
    root.join("secrets").join("boat.bin")
}

fn load(root: &Path) -> Result<Option<Grant>, String> {
    account_storage::read_json(
        &grant_path(root),
        "The saved Boat sign-in could not be read. Connect Boat again in Settings → Computers.",
    )
}

fn save(root: &Path, grant: &Grant) -> Result<(), String> {
    std::fs::create_dir_all(root.join("secrets")).map_err(|e| e.to_string())?;
    account_storage::write_json(&grant_path(root), grant)
}

/// A usable access token for the saved sign-in, refreshed when it is about to
/// expire. Every Boat request takes its token from here, never from the
/// record, so a rotated refresh token is always saved before its access token
/// is used and only one refresh runs at a time.
pub(crate) fn access_token(root: &Path) -> Result<String, String> {
    let result = remote::block(oauth_loopback::fresh(
        &CLIENT,
        || Ok(load(root)?.map(|grant| grant.tokens)),
        |tokens| {
            let account = load(root)?.and_then(|grant| grant.account);
            save(
                root,
                &Grant {
                    tokens: tokens.clone(),
                    account,
                },
            )
        },
        |tokens| async move { oauth_loopback::refresh(&CLIENT, &tokens).await },
    ));
    match result {
        Ok(tokens) => Ok(tokens.access),
        Err(error) => {
            // Boat no longer accepts this grant; keeping it would show a
            // connection that cannot work.
            if error == oauth_loopback::expired(&CLIENT) {
                let _ = account_storage::remove(&grant_path(root));
            }
            Err(error)
        }
    }
}

/// Refuses a grant that lacks a scope computers need, naming what is missing.
fn granted(tokens: &Tokens) -> Result<(), String> {
    let missing = tokens.missing(SCOPES);
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "Boat did not grant {}. Sign in again and leave every permission ticked.",
        missing.join(", ")
    ))
}

/// Boat's error envelope in the person's terms.
fn api_error(status: u16, body: &Value) -> String {
    let detail: String = body["error"]["message"]
        .as_str()
        .or(body["message"].as_str())
        .or(body["code"].as_str())
        .unwrap_or("")
        .chars()
        .take(300)
        .collect();
    if detail.is_empty() {
        format!("Boat returned {status}.")
    } else {
        format!("Boat returned {status}: {detail}")
    }
}

/// The login `GET /me` reports.
fn login(body: &Value) -> Option<String> {
    body["user"]["login"]
        .as_str()
        .filter(|login| !login.is_empty())
        .map(str::to_owned)
}

async fn me(access: &str) -> Result<Option<String>, String> {
    let response = http::client(Duration::from_secs(30))?
        .get(format!("{API}/me"))
        .bearer_auth(access)
        .send()
        .await
        .map_err(|e| format!("Boat did not answer: {}", e.without_url()))?;
    let status = response.status();
    let body: Value = response.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        return Err(api_error(status.as_u16(), &body));
    }
    Ok(login(&body))
}

fn connection(root: &Path) -> Connection {
    match load(root) {
        Ok(Some(grant)) => Connection::connected(grant.account),
        Ok(None) => Connection::default(),
        Err(error) => Connection::problem(error),
    }
}

impl Account for Boat {
    fn info(&self) -> &'static Info {
        &INFO
    }

    fn view(&self, root: &Path) -> ProviderView {
        accounts::view(&INFO, root, connection(root))
    }

    /// Uses the sign-in once, which also refreshes it, and reads the account again.
    fn check(&self, root: &Path) -> ProviderView {
        let checked = match load(root) {
            Ok(Some(_)) => access_token(root)
                .and_then(|access| remote::block(me(&access)))
                .and_then(|account| {
                    let lock = oauth_loopback::refresh_lock(&CLIENT);
                    let _refreshing = remote::block(lock.lock());
                    let mut grant = load(root)?.ok_or_else(|| accounts::connect_first(&INFO))?;
                    grant.account = account;
                    save(root, &grant)
                }),
            _ => Ok(()),
        };
        let connection = match checked {
            Ok(()) => connection(root),
            Err(error) => Connection::problem(error),
        };
        accounts::view(&INFO, root, connection)
    }

    fn oauth(&self) -> Option<&'static Client> {
        Some(&CLIENT)
    }

    fn signed_in(&self, root: &Path, tokens: Tokens) -> Result<(), String> {
        let saved = granted(&tokens)
            .and_then(|()| remote::block(me(&tokens.access)))
            .and_then(|account| {
                save(
                    root,
                    &Grant {
                        tokens: tokens.clone(),
                        account,
                    },
                )
            });
        if saved.is_err() {
            // Nothing was kept, so the grant must not stay live at Boat.
            remote::block(oauth_loopback::revoke(&CLIENT, &tokens.refresh));
        }
        saved
    }

    fn disconnect(&self, root: &Path) -> Result<(), String> {
        let lock = oauth_loopback::refresh_lock(&CLIENT);
        let _refreshing = remote::block(lock.lock());
        if let Ok(Some(grant)) = load(root) {
            remote::block(oauth_loopback::revoke(&CLIENT, &grant.tokens.refresh));
        }
        account_storage::remove(&grant_path(root))
    }

    fn usage(&self, _: &Path) -> Result<Option<Usage>, String> {
        Ok(None)
    }
}

fn unavailable(root: &Path) -> String {
    match connection(root) {
        Connection {
            connected: true, ..
        } => accounts::not_available_yet(&INFO),
        Connection {
            detail: Some(detail),
            ..
        } => detail,
        _ => accounts::connect_first(&INFO),
    }
}

impl Provider for Boat {
    fn label(&self) -> &'static str {
        INFO.label
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            resources: SIZES,
            ..Default::default()
        }
    }

    fn check(&self, root: &Path, _: Option<&str>) -> Result<(), String> {
        Err(unavailable(root))
    }

    fn available(&self, root: &Path, _: &Computer) -> Result<(), String> {
        Err(unavailable(root))
    }

    fn state(&self, root: &Path, _: &Computer) -> Result<MachineState, String> {
        Err(unavailable(root))
    }

    fn start(&self, root: &Path, _: &Computer, _: &dyn Fn(&str)) -> Result<(), String> {
        Err(unavailable(root))
    }

    fn stop(&self, root: &Path, _: &Computer) -> Result<(), String> {
        Err(unavailable(root))
    }

    /// No sandbox can exist yet, so a saved record has nothing to remove.
    fn delete(&self, _: &Path, _: &Computer) -> Result<(), String> {
        Ok(())
    }

    fn transport(&self, root: &Path, _: &Computer) -> Result<Box<dyn Transport>, String> {
        Err(unavailable(root))
    }

    fn viewer(&self, _: &Path, _: &Computer, _: bool) -> Result<Option<String>, String> {
        Ok(None)
    }

    fn devtools(&self, _: &Path, _: &Computer) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn the_sign_in_uses_boats_public_client_on_any_localhost_port() {
        let redirect = oauth_loopback::redirect_uri(&CLIENT, 53127);
        assert_eq!(redirect, "http://localhost:53127/boat/callback");
        let url = oauth_loopback::authorize_url(&CLIENT, &redirect, "state", "verifier").unwrap();
        assert!(url.starts_with("https://boat.dev/api/boat/oauth2/authorize?"));
        let query: std::collections::HashMap<_, _> = reqwest::Url::parse(&url)
            .unwrap()
            .query_pairs()
            .into_owned()
            .collect();
        assert_eq!(query["client_id"], "boatapp_F6js7P2CTdxWFVtic9MRgJ4C");
        assert_eq!(query["scope"], SCOPES);
        assert_eq!(query["code_challenge_method"], "S256");
        assert!(matches!(CLIENT.ports, Ports::Any));
        assert!(CLIENT.revoke_url.is_some());
        assert_eq!(CLIENT.name, INFO.id);
    }

    #[test]
    fn a_grant_missing_a_needed_scope_is_refused_by_name() {
        let tokens = |scopes: Option<&str>| Tokens {
            access: "a".into(),
            refresh: "r".into(),
            expires_at: 0,
            scopes: scopes.map(str::to_owned),
        };
        assert!(granted(&tokens(Some(SCOPES))).is_ok());
        // A token answer without `scope` granted what was asked.
        assert!(granted(&tokens(None)).is_ok());
        assert_eq!(
            granted(&tokens(Some(
                "account.read sandbox.read sandbox.create sandbox.resume sandbox.stop exec"
            )))
            .unwrap_err(),
            "Boat did not grant sandbox.delete-own, host. Sign in again and leave every permission ticked."
        );
    }

    #[test]
    fn the_account_and_errors_come_from_boats_answers() {
        let body = json!({"ok": true, "type": "user.info", "user": {"login": "octocat"}});
        assert_eq!(login(&body).as_deref(), Some("octocat"));
        assert_eq!(login(&json!({"user": {}})), None);
        let refused = json!({"ok": false, "status": 401, "code": "unauthorized",
            "message": "Unauthorized", "error": {"code": "unauthorized", "message": "Unauthorized"}});
        assert_eq!(api_error(401, &refused), "Boat returned 401: Unauthorized");
        assert_eq!(api_error(502, &Value::Null), "Boat returned 502.");
    }

    #[test]
    fn saved_grants_keep_the_rotating_tokens_and_the_account() {
        let grant = Grant {
            tokens: Tokens {
                access: "a".into(),
                refresh: "r".into(),
                expires_at: 42,
                scopes: Some("account.read".into()),
            },
            account: Some("octocat".into()),
        };
        let text = serde_json::to_string(&grant).unwrap();
        let read: Grant = serde_json::from_str(&text).unwrap();
        assert_eq!(read.tokens, grant.tokens);
        assert_eq!(read.account.as_deref(), Some("octocat"));
        let older: Grant =
            serde_json::from_str(r#"{"tokens":{"access":"a","refresh":"r","expiresAt":1}}"#)
                .unwrap();
        assert_eq!(older.account, None);
    }

    #[test]
    fn sizes_carry_boats_list_prices() {
        let prices: Vec<(&str, f64)> = SIZES.iter().map(|s| (s.id, s.usd_per_hour)).collect();
        assert_eq!(
            prices,
            [("small", 0.018), ("default", 0.036), ("large", 0.072)]
        );
    }
}
