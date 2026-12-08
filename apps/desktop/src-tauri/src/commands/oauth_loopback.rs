//! Signing in through a provider's public OAuth client: authorization code with
//! PKCE (S256) and no client secret. The browser returns to a temporary listener
//! on this computer's loopback interface; nothing is exposed beyond it.
//!
//! Each [`Client`] has at most one sign-in waiting at a time, so several
//! providers can be signed in independently. Providers that rotate refresh
//! tokens (a refresh returns a new one and the old one stops working) must
//! save the new tokens before using the access token, and refresh from one
//! place at a time: [`fresh`] does both.

use crate::commands::http;
use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine as _};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
};

const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(300);
/// Refresh this long before expiry so a slow request never carries a stale token.
const REFRESH_MARGIN_SECONDS: i64 = 300;

/// Which loopback ports the redirect may use.
pub(crate) enum Ports {
    /// Any free port; the provider matches the redirect without its port.
    Any,
    /// One of these, in order; the provider registered each exactly.
    #[allow(
        dead_code,
        reason = "no provider using the shared flow registers exact ports yet"
    )]
    Fixed(&'static [u16]),
}

/// A provider's public OAuth client.
pub(crate) struct Client {
    /// Key for the waiting sign-in, such as `boat`.
    pub name: &'static str,
    /// The provider's name in messages, such as `Boat`.
    pub label: &'static str,
    pub client_id: &'static str,
    pub authorize_url: &'static str,
    pub token_url: &'static str,
    pub revoke_url: Option<&'static str>,
    /// Space-separated scopes to request.
    pub scopes: &'static str,
    /// `localhost` or `127.0.0.1`, as registered.
    pub redirect_host: &'static str,
    pub ports: Ports,
    pub callback_path: &'static str,
}

/// A signed-in grant. Saved only in protected storage.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Tokens {
    pub access: String,
    pub refresh: String,
    /// Unix seconds when the access token expires.
    pub expires_at: i64,
    /// Space-separated scopes the provider reported granting, which can be fewer
    /// than requested. `None` when it did not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub scopes: Option<String>,
}

impl std::fmt::Debug for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tokens")
            .field("expires_at", &self.expires_at)
            .field("scopes", &self.scopes)
            .finish_non_exhaustive()
    }
}

impl Tokens {
    /// The scopes of `wanted` the provider reported not granting. Empty when it
    /// did not report its scopes.
    pub fn missing(&self, wanted: &str) -> Vec<String> {
        let Some(granted) = self.scopes.as_deref() else {
            return Vec::new();
        };
        let granted: Vec<&str> = granted.split_whitespace().collect();
        wanted
            .split_whitespace()
            .filter(|scope| !granted.contains(scope))
            .map(str::to_owned)
            .collect()
    }
}

pub(crate) fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

/// `bytes` random bytes, URL-safe base64 without padding.
pub(crate) fn random(bytes: usize) -> String {
    let mut data = Vec::with_capacity(bytes + 16);
    while data.len() < bytes {
        data.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
    }
    data.truncate(bytes);
    URL_SAFE_NO_PAD.encode(data)
}

/// The S256 code challenge for `verifier`.
pub(crate) fn challenge(verifier: &str) -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()))
}

/// An `application/x-www-form-urlencoded` body.
pub(crate) fn form(pairs: &[(&str, &str)]) -> String {
    let mut url = reqwest::Url::parse("http://form.invalid/").expect("static URL");
    url.query_pairs_mut().extend_pairs(pairs);
    url.query().unwrap_or_default().to_owned()
}

/// A complete HTTP response with a small page the browser shows after sign-in.
pub(crate) fn page(title: &str, detail: &str) -> String {
    let body = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>{title}</title><style>body{{font-family:system-ui,sans-serif;display:grid;place-items:center;min-height:90vh;margin:0;background:#f7f7f8;color:#1d1d22}}main{{max-width:28rem;text-align:center}}@media (prefers-color-scheme:dark){{body{{background:#141418;color:#ececf1}}}}</style></head><body><main><h1>{title}</h1><p>{detail}</p></main></body></html>"
    );
    format!(
        "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// Reads one request line and returns its path and query, if it is a GET.
pub(crate) async fn read_target(stream: &mut TcpStream) -> Option<String> {
    let mut buffer = vec![0u8; 8192];
    let mut read = 0;
    while read < buffer.len() {
        let count = tokio::time::timeout(Duration::from_secs(10), stream.read(&mut buffer[read..]))
            .await
            .ok()?
            .ok()?;
        if count == 0 {
            break;
        }
        read += count;
        if buffer[..read].windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    let text = String::from_utf8_lossy(&buffer[..read]);
    let line = text.lines().next()?;
    let mut parts = line.split_whitespace();
    (parts.next()? == "GET").then(|| parts.next().map(str::to_owned))?
}

pub(crate) fn redirect_uri(client: &Client, port: u16) -> String {
    format!(
        "http://{}:{port}{}",
        client.redirect_host, client.callback_path
    )
}

/// The consent page address for one sign-in.
pub(crate) fn authorize_url(
    client: &Client,
    redirect_uri: &str,
    state: &str,
    verifier: &str,
) -> Result<String, String> {
    let mut url = reqwest::Url::parse(client.authorize_url).map_err(|e| e.to_string())?;
    url.query_pairs_mut().extend_pairs([
        ("response_type", "code"),
        ("client_id", client.client_id),
        ("redirect_uri", redirect_uri),
        ("scope", client.scopes),
        ("state", state),
        ("code_challenge", challenge(verifier).as_str()),
        ("code_challenge_method", "S256"),
    ]);
    Ok(url.to_string())
}

/// What one request to the loopback listener carries.
#[derive(Debug, PartialEq)]
pub(crate) enum Callback {
    /// The authorization code for this sign-in.
    Code(String),
    /// The provider's refusal for this sign-in: `error` and its description.
    Refused(String, Option<String>),
    /// A callback whose state is not this sign-in's.
    Foreign,
    /// Anything else, such as a favicon request.
    Other,
}

/// Reads a request target (`/path?query`) against the waiting sign-in's state.
pub(crate) fn callback(client: &Client, target: &str, state: &str) -> Callback {
    let Ok(url) = reqwest::Url::parse(&format!("http://127.0.0.1{target}")) else {
        return Callback::Other;
    };
    if url.path() != client.callback_path {
        return Callback::Other;
    }
    let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
    if query.get("state").map(String::as_str) != Some(state) {
        return Callback::Foreign;
    }
    if let Some(error) = query.get("error") {
        return Callback::Refused(error.clone(), query.get("error_description").cloned());
    }
    match query.get("code") {
        Some(code) if !code.is_empty() => Callback::Code(code.clone()),
        _ => Callback::Other,
    }
}

struct Pending {
    generation: u64,
    state: String,
    verifier: String,
    redirect_uri: String,
    listeners: Option<Vec<TcpListener>>,
}

fn pending() -> &'static Mutex<HashMap<&'static str, Pending>> {
    static PENDING: OnceLock<Mutex<HashMap<&'static str, Pending>>> = OnceLock::new();
    PENDING.get_or_init(Default::default)
}

static GENERATION: AtomicU64 = AtomicU64::new(0);

fn waiting(client: &Client, generation: u64) -> bool {
    pending().lock().is_ok_and(|map| {
        map.get(client.name)
            .is_some_and(|p| p.generation == generation)
    })
}

async fn bind(client: &Client) -> Result<(Vec<TcpListener>, u16), String> {
    let candidates: Vec<u16> = match client.ports {
        Ports::Any => vec![0],
        Ports::Fixed(ports) => ports.to_vec(),
    };
    for candidate in candidates {
        let Ok(first) = TcpListener::bind(("127.0.0.1", candidate)).await else {
            continue;
        };
        let port = first.local_addr().map_err(|e| e.to_string())?.port();
        let mut listeners = vec![first];
        // Browsers may resolve `localhost` to ::1 first.
        if client.redirect_host == "localhost" {
            if let Ok(second) = TcpListener::bind(("::1", port)).await {
                listeners.push(second);
            }
        }
        return Ok((listeners, port));
    }
    Err(match client.ports {
        Ports::Fixed(ports) => format!(
            "Ports {} on this computer are in use, so {} cannot return to Jackalope. Close the program using them and try again.",
            ports
                .iter()
                .map(u16::to_string)
                .collect::<Vec<_>>()
                .join(", "),
            client.label
        ),
        Ports::Any => format!(
            "Jackalope could not listen for {}'s sign-in on this computer.",
            client.label
        ),
    })
}

/// Prepares a sign-in, replacing any waiting one for this client, and returns
/// the consent page address to open.
pub(crate) async fn begin(client: &Client) -> Result<String, String> {
    let (listeners, port) = bind(client).await?;
    let state = random(24);
    let verifier = random(48);
    let redirect_uri = redirect_uri(client, port);
    let url = authorize_url(client, &redirect_uri, &state, &verifier)?;
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    pending().lock().map_err(|e| e.to_string())?.insert(
        client.name,
        Pending {
            generation,
            state,
            verifier,
            redirect_uri,
            listeners: Some(listeners),
        },
    );
    Ok(url)
}

/// Stops a waiting sign-in; its `complete` returns [`canceled`].
pub(crate) fn cancel(client: &Client) {
    if let Ok(mut map) = pending().lock() {
        map.remove(client.name);
    }
}

pub(crate) fn canceled(client: &Client) -> String {
    format!("{} sign-in was canceled.", client.label)
}

async fn accept(listeners: &[TcpListener]) -> std::io::Result<(TcpStream, std::net::SocketAddr)> {
    match listeners {
        [one] => one.accept().await,
        [first, second, ..] => tokio::select! {
            accepted = first.accept() => accepted,
            accepted = second.accept() => accepted,
        },
        [] => std::future::pending().await,
    }
}

/// Waits for the browser to return to this sign-in and exchanges the code.
pub(crate) async fn complete(client: &Client) -> Result<Tokens, String> {
    let (generation, listeners, state, verifier, redirect_uri) = {
        let mut map = pending().lock().map_err(|e| e.to_string())?;
        let pending = map
            .get_mut(client.name)
            .ok_or_else(|| format!("Start signing in to {} again.", client.label))?;
        (
            pending.generation,
            pending
                .listeners
                .take()
                .ok_or("A sign-in is already waiting.")?,
            pending.state.clone(),
            pending.verifier.clone(),
            pending.redirect_uri.clone(),
        )
    };
    let deadline = tokio::time::Instant::now() + SIGN_IN_TIMEOUT;
    let code = loop {
        if !waiting(client, generation) {
            return Err(canceled(client));
        }
        let accepted = tokio::time::timeout_at(
            deadline.min(tokio::time::Instant::now() + Duration::from_millis(500)),
            accept(&listeners),
        )
        .await;
        if tokio::time::Instant::now() >= deadline {
            cancel(client);
            return Err(format!(
                "{} sign-in timed out. Start it again.",
                client.label
            ));
        }
        let Ok(Ok((mut stream, peer))) = accepted else {
            continue;
        };
        if !peer.ip().is_loopback() {
            continue;
        }
        let Some(target) = read_target(&mut stream).await else {
            continue;
        };
        match callback(client, &target, &state) {
            Callback::Other => {
                let _ = stream
                    .write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    )
                    .await;
            }
            Callback::Foreign => {
                let _ = stream
                    .write_all(page("Sign-in not recognized", "This response did not come from the sign-in Jackalope started. Return to Jackalope and try again.").as_bytes())
                    .await;
            }
            Callback::Refused(error, description) => {
                let _ = stream
                    .write_all(
                        page(
                            &format!("{} was not connected", client.label),
                            "You can close this tab and return to Jackalope.",
                        )
                        .as_bytes(),
                    )
                    .await;
                cancel(client);
                return Err(refused(client, &error, description.as_deref()));
            }
            Callback::Code(code) => {
                let _ = stream
                    .write_all(
                        page(
                            &format!("{} connected", client.label),
                            "You can close this tab and return to Jackalope.",
                        )
                        .as_bytes(),
                    )
                    .await;
                break code;
            }
        }
    };
    drop(listeners);
    let tokens = token_request(
        client,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &redirect_uri),
            ("client_id", client.client_id),
            ("code_verifier", &verifier),
        ],
        None,
    )
    .await;
    if !waiting(client, generation) {
        if let Ok(tokens) = &tokens {
            revoke(client, &tokens.refresh).await;
        }
        return Err(canceled(client));
    }
    cancel(client);
    tokens
}

/// The provider's refusal in the redirect, in the person's terms.
pub(crate) fn refused(client: &Client, error: &str, description: Option<&str>) -> String {
    match error {
        "access_denied" => format!("{} access was not approved.", client.label),
        _ => format!(
            "{} sign-in failed: {}",
            client.label,
            description
                .unwrap_or(error)
                .chars()
                .take(200)
                .collect::<String>()
        ),
    }
}

/// What a token request answers once the provider no longer accepts the grant.
pub(crate) fn expired(client: &Client) -> String {
    format!(
        "Your {} sign-in expired or was revoked. Connect {} again in Settings → Computers.",
        client.label, client.label
    )
}

/// Reads a token endpoint answer. `previous_scopes` is kept when a refresh
/// does not report them again.
pub(crate) fn parse_tokens(
    client: &Client,
    status: u16,
    body: &Value,
    previous_scopes: Option<&str>,
) -> Result<Tokens, String> {
    if !(200..300).contains(&status) {
        let detail = body["error_description"]
            .as_str()
            .or(body["error"].as_str())
            .unwrap_or("");
        return Err(match body["error"].as_str() {
            Some("invalid_grant") => expired(client),
            _ if detail.is_empty() => format!("{} sign-in failed ({status}).", client.label),
            _ => format!(
                "{} sign-in failed: {}",
                client.label,
                detail.chars().take(200).collect::<String>()
            ),
        });
    }
    let access = body["access_token"]
        .as_str()
        .filter(|token| !token.is_empty())
        .ok_or_else(|| format!("{} did not return an access token.", client.label))?;
    let refresh = body["refresh_token"]
        .as_str()
        .filter(|token| !token.is_empty())
        .ok_or_else(|| format!("{} did not return a refresh token.", client.label))?;
    Ok(Tokens {
        access: access.to_owned(),
        refresh: refresh.to_owned(),
        expires_at: now() + body["expires_in"].as_i64().unwrap_or(3600),
        scopes: body["scope"]
            .as_str()
            .filter(|scopes| !scopes.trim().is_empty())
            .or(previous_scopes)
            .map(str::to_owned),
    })
}

fn http_client() -> Result<reqwest::Client, String> {
    http::client(Duration::from_secs(30))
}

async fn token_request(
    client: &Client,
    pairs: &[(&str, &str)],
    previous_scopes: Option<&str>,
) -> Result<Tokens, String> {
    let response = http_client()?
        .post(client.token_url)
        .header("content-type", "application/x-www-form-urlencoded")
        .header("accept", "application/json")
        .body(form(pairs))
        .send()
        .await
        .map_err(|_| {
            format!(
                "Could not reach {}. Check your connection and retry.",
                client.label
            )
        })?;
    let status = response.status().as_u16();
    let body: Value = response.json().await.unwrap_or(Value::Null);
    parse_tokens(client, status, &body, previous_scopes)
}

pub(crate) fn needs_refresh(tokens: &Tokens) -> bool {
    tokens.expires_at - now() < REFRESH_MARGIN_SECONDS
}

/// Exchanges the refresh token. Rotating providers answer with a new refresh
/// token and stop accepting the old one, so save the result before using it.
pub(crate) async fn refresh(client: &Client, tokens: &Tokens) -> Result<Tokens, String> {
    token_request(
        client,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", &tokens.refresh),
            ("client_id", client.client_id),
        ],
        tokens.scopes.as_deref(),
    )
    .await
}

/// Best effort: a failed revocation must not keep the person connected locally.
pub(crate) async fn revoke(client: &Client, refresh_token: &str) {
    let Some(url) = client.revoke_url else {
        return;
    };
    if let Ok(http) = http_client() {
        let _ = http
            .post(url)
            .header("content-type", "application/x-www-form-urlencoded")
            .body(form(&[
                ("token", refresh_token),
                ("token_type_hint", "refresh_token"),
                ("client_id", client.client_id),
            ]))
            .send()
            .await;
    }
}

/// The lock every refresh of `client`'s saved grant holds, so only one runs at a time.
pub(crate) fn refresh_lock(client: &Client) -> Arc<tokio::sync::Mutex<()>> {
    static LOCKS: OnceLock<Mutex<HashMap<&'static str, Arc<tokio::sync::Mutex<()>>>>> =
        OnceLock::new();
    LOCKS
        .get_or_init(Default::default)
        .lock()
        .map(|mut map| map.entry(client.name).or_default().clone())
        .unwrap_or_default()
}

/// The saved grant with a usable access token. When it is about to expire, it
/// is refreshed under the client's lock (another caller may have refreshed it
/// meanwhile, so `load` is read again inside), and the new grant is saved
/// before it is returned; if saving fails the access token is not used.
pub(crate) async fn fresh<Load, Save, Refresh, Answer>(
    client: &Client,
    load: Load,
    save: Save,
    refresh: Refresh,
) -> Result<Tokens, String>
where
    Load: Fn() -> Result<Option<Tokens>, String>,
    Save: Fn(&Tokens) -> Result<(), String>,
    Refresh: FnOnce(Tokens) -> Answer,
    Answer: std::future::Future<Output = Result<Tokens, String>>,
{
    let signed_out = || format!("Connect {} in Settings → Computers.", client.label);
    let saved = load()?.ok_or_else(signed_out)?;
    if !needs_refresh(&saved) {
        return Ok(saved);
    }
    let lock = refresh_lock(client);
    let _refreshing = lock.lock().await;
    let latest = load()?.ok_or_else(signed_out)?;
    if !needs_refresh(&latest) {
        return Ok(latest);
    }
    let next = refresh(latest).await?;
    save(&next)?;
    Ok(next)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLIENT: Client = Client {
        name: "fixture",
        label: "Fixture",
        client_id: "fixture_client",
        authorize_url: "https://fixture.invalid/oauth2/authorize",
        token_url: "https://fixture.invalid/oauth2/token",
        revoke_url: None,
        scopes: "account.read sandbox.create",
        redirect_host: "localhost",
        ports: Ports::Any,
        callback_path: "/fixture/callback",
    };

    fn tokens(access: &str, refresh: &str, expires_in: i64) -> Tokens {
        Tokens {
            access: access.into(),
            refresh: refresh.into(),
            expires_at: now() + expires_in,
            scopes: None,
        }
    }

    #[test]
    fn pkce_uses_s256_and_url_safe_values() {
        // Expected value computed independently with Python's hashlib and base64.
        assert_eq!(
            challenge("jackalope-pkce-fixture-verifier-0123456789abcdef"),
            "FVXx3u5FuFDtoF7NftOGnQngolU2gBfYDKX_jd4wQzI"
        );
        let verifier = random(48);
        assert_eq!(verifier.len(), 64);
        assert!(verifier
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        assert_ne!(random(24), random(24));
    }

    #[test]
    fn the_consent_url_carries_the_client_scopes_state_and_challenge() {
        let redirect = redirect_uri(&CLIENT, 51234);
        assert_eq!(redirect, "http://localhost:51234/fixture/callback");
        let url = authorize_url(&CLIENT, &redirect, "st", "verifier").unwrap();
        let parsed = reqwest::Url::parse(&url).unwrap();
        assert_eq!(parsed.path(), "/oauth2/authorize");
        let query: HashMap<_, _> = parsed.query_pairs().into_owned().collect();
        assert_eq!(query["response_type"], "code");
        assert_eq!(query["client_id"], "fixture_client");
        assert_eq!(query["redirect_uri"], redirect);
        assert_eq!(query["scope"], "account.read sandbox.create");
        assert_eq!(query["state"], "st");
        assert_eq!(query["code_challenge"], challenge("verifier"));
        assert_eq!(query["code_challenge_method"], "S256");
        assert!(!url.contains("client_secret"));
    }

    #[test]
    fn callbacks_must_carry_this_sign_ins_state() {
        assert_eq!(
            callback(&CLIENT, "/fixture/callback?code=abc&state=st", "st"),
            Callback::Code("abc".into())
        );
        assert_eq!(
            callback(&CLIENT, "/fixture/callback?code=abc&state=other", "st"),
            Callback::Foreign
        );
        assert_eq!(
            callback(&CLIENT, "/fixture/callback?code=abc", "st"),
            Callback::Foreign
        );
        assert_eq!(
            callback(
                &CLIENT,
                "/fixture/callback?error=access_denied&state=st",
                "st"
            ),
            Callback::Refused("access_denied".into(), None)
        );
        assert_eq!(callback(&CLIENT, "/favicon.ico", "st"), Callback::Other);
        assert_eq!(
            refused(&CLIENT, "access_denied", None),
            "Fixture access was not approved."
        );
        assert_eq!(
            refused(&CLIENT, "server_error", Some("boom")),
            "Fixture sign-in failed: boom"
        );
    }

    #[test]
    fn forms_encode_reserved_characters() {
        assert_eq!(
            form(&[
                ("redirect_uri", "http://127.0.0.1:47851/cb"),
                ("a", "b c&d")
            ]),
            "redirect_uri=http%3A%2F%2F127.0.0.1%3A47851%2Fcb&a=b+c%26d"
        );
    }

    #[test]
    fn token_answers_report_granted_scopes_and_errors() {
        let body = serde_json::json!({"access_token":"a","refresh_token":"r","expires_in":3600,"scope":"account.read"});
        let tokens = parse_tokens(&CLIENT, 200, &body, None).unwrap();
        assert_eq!(tokens.access, "a");
        assert_eq!(tokens.refresh, "r");
        assert!(!needs_refresh(&tokens));
        assert_eq!(tokens.missing(CLIENT.scopes), vec!["sandbox.create"]);
        // A refresh that does not repeat the scopes keeps the previous ones.
        let body = serde_json::json!({"access_token":"a2","refresh_token":"r2"});
        let refreshed = parse_tokens(&CLIENT, 200, &body, Some("account.read")).unwrap();
        assert_eq!(refreshed.scopes.as_deref(), Some("account.read"));
        // Unreported scopes are unknown, not missing.
        assert!(tokens_without_scopes().missing(CLIENT.scopes).is_empty());
        let expired = serde_json::json!({"error":"invalid_grant"});
        assert_eq!(
            parse_tokens(&CLIENT, 400, &expired, None).unwrap_err(),
            super::expired(&CLIENT)
        );
        assert!(super::expired(&CLIENT).contains("Connect Fixture again"));
        let no_refresh = serde_json::json!({"access_token":"a"});
        assert!(parse_tokens(&CLIENT, 200, &no_refresh, None).is_err());
        // Debug output never shows a token.
        assert!(!format!("{tokens:?}").contains("\"a\""));
    }

    fn tokens_without_scopes() -> Tokens {
        tokens("a", "r", 3600)
    }

    #[test]
    fn a_rotated_refresh_token_is_saved_before_the_access_token_is_used() {
        let saved = Mutex::new(Some(tokens("old", "r1", 10)));
        let order = Mutex::new(Vec::<String>::new());
        let result = tauri::async_runtime::block_on(fresh(
            &CLIENT,
            || Ok(saved.lock().unwrap().clone()),
            |next: &Tokens| {
                order.lock().unwrap().push(format!("save {}", next.refresh));
                *saved.lock().unwrap() = Some(next.clone());
                Ok(())
            },
            |current: Tokens| {
                order
                    .lock()
                    .unwrap()
                    .push(format!("refresh {}", current.refresh));
                async { Ok(tokens("new", "r2", 3600)) }
            },
        ))
        .unwrap();
        assert_eq!(result.access, "new");
        assert_eq!(*order.lock().unwrap(), vec!["refresh r1", "save r2"]);
        assert_eq!(saved.lock().unwrap().as_ref().unwrap().refresh, "r2");

        // A failed save means the new access token is never handed out.
        let saved = Mutex::new(Some(tokens("old", "r1", 10)));
        let error = tauri::async_runtime::block_on(fresh(
            &CLIENT,
            || Ok(saved.lock().unwrap().clone()),
            |_: &Tokens| Err("disk full".to_string()),
            |_: Tokens| async { Ok(tokens("new", "r2", 3600)) },
        ))
        .unwrap_err();
        assert_eq!(error, "disk full");

        // A fresh grant is used as saved, without a refresh.
        let saved = Mutex::new(Some(tokens("current", "r1", 3600)));
        let result = tauri::async_runtime::block_on(fresh(
            &CLIENT,
            || Ok(saved.lock().unwrap().clone()),
            |_: &Tokens| panic!("nothing to save"),
            |_: Tokens| async { Err::<Tokens, _>("no refresh expected".to_string()) },
        ))
        .unwrap();
        assert_eq!(result.access, "current");
        let none = tauri::async_runtime::block_on(fresh(
            &CLIENT,
            || Ok(None),
            |_: &Tokens| Ok(()),
            |_: Tokens| async { Err::<Tokens, _>(String::new()) },
        ))
        .unwrap_err();
        assert!(none.contains("Connect Fixture"));
    }

    #[test]
    fn concurrent_callers_share_one_refresh() {
        let client = Client {
            name: "fixture-concurrent",
            ..CLIENT
        };
        let saved = Mutex::new(Some(tokens("old", "r1", 10)));
        let refreshes = AtomicU64::new(0);
        let load = || Ok(saved.lock().unwrap().clone());
        let save = |next: &Tokens| {
            *saved.lock().unwrap() = Some(next.clone());
            Ok(())
        };
        let refresh = |current: Tokens| {
            refreshes.fetch_add(1, Ordering::SeqCst);
            async move {
                assert_eq!(
                    current.refresh, "r1",
                    "a used refresh token is never sent again"
                );
                tokio::time::sleep(Duration::from_millis(50)).await;
                Ok(tokens("new", "r2", 3600))
            }
        };
        let (first, second) = tauri::async_runtime::block_on(async {
            tokio::join!(
                fresh(&client, load, save, refresh),
                fresh(&client, load, save, refresh)
            )
        });
        assert_eq!(first.unwrap().access, "new");
        assert_eq!(second.unwrap().access, "new");
        assert_eq!(refreshes.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn sign_ins_wait_per_client_and_cancel_independently() {
        tauri::async_runtime::block_on(async {
            let other = Client {
                name: "fixture-other",
                ..CLIENT
            };
            let first = begin(&CLIENT).await.unwrap();
            let second = begin(&other).await.unwrap();
            assert!(first.contains("redirect_uri=http%3A%2F%2Flocalhost%3A"));
            assert_ne!(first, second);
            cancel(&CLIENT);
            assert_eq!(
                complete(&CLIENT).await.unwrap_err(),
                "Start signing in to Fixture again."
            );
            assert!(pending().lock().unwrap().contains_key("fixture-other"));
            cancel(&other);
        });
    }
}
