//! How a request reaches a paired computer: directly over HTTPS, through the end-to-end
//! encrypted relay, or directly first with the relay behind it. A request is sent a
//! second way only when the first way provably never delivered it, so nothing that
//! changes work on the computer can run twice.

use crate::pairing;
use jackalope_relay::{ClientError, ClientOptions, RelayClient, RelayOffer};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

/// A computer's relay mailbox and the key its sessions must prove they hold.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RelayRoute {
    pub relay: String,
    pub host_id: String,
    /// The computer's static X25519 public key from the pairing code, base64url.
    pub host_key: String,
}

impl RelayRoute {
    pub fn from_offer(offer: &RelayOffer) -> Self {
        Self {
            relay: offer.relay.clone(),
            host_id: offer.host_id.clone(),
            host_key: offer.host_key.clone(),
        }
    }
    fn options(&self) -> Result<ClientOptions, ClientError> {
        let key = jackalope_relay::proto::from_base64url(&self.host_key)
            .ok()
            .and_then(|key| <[u8; 32]>::try_from(key).ok())
            .ok_or(ClientError::Untrusted)?;
        Ok(ClientOptions::new(
            self.relay.clone(),
            self.host_id.clone(),
            key,
        ))
    }
}

/// Everything needed to reach one paired computer.
pub struct Target<'a> {
    pub id: &'a str,
    /// Its HTTPS address; empty when it was paired through the relay alone.
    pub origin: &'a str,
    pub relay: Option<&'a RelayRoute>,
    pub token: &'a str,
    /// What the person calls it, for errors about its replies.
    pub label: &'a str,
}

/// How long a direct address gets to accept a connection before the relay is used.
const DIRECT_FIRST: Duration = Duration::from_secs(3);
/// How long a direct address that did not answer is skipped.
const DIRECT_RETRY: Duration = Duration::from_secs(60);

pub enum DirectError {
    /// No connection was made, so the computer never saw the request.
    NotSent,
    Failed(String),
}

/// One POST to a computer's HTTPS address. `name` is what the person calls it.
pub async fn direct(
    origin: &str,
    name: &str,
    route: &str,
    token: Option<&str>,
    body: &Value,
    connect_timeout: Option<Duration>,
) -> Result<Value, DirectError> {
    let failed = |message: &str| DirectError::Failed(message.to_string());
    let mut builder = reqwest::Client::builder()
        .timeout(pairing::TIMEOUT)
        .redirect(reqwest::redirect::Policy::none());
    if let Some(limit) = connect_timeout {
        builder = builder.connect_timeout(limit);
    }
    let client = builder
        .build()
        .map_err(|error| DirectError::Failed(error.to_string()))?;
    let mut request = client.post(format!("{origin}{route}")).json(body);
    if let Some(token) = token {
        request = request.bearer_auth(token);
    }
    let mut response = request.send().await.map_err(|error| {
        if error.is_connect() {
            DirectError::NotSent
        } else {
            failed(pairing::UNREACHABLE)
        }
    })?;
    let status = response.status();
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| failed("Connection interrupted. Try again."))?
    {
        if bytes.len() + chunk.len() > pairing::RESPONSE_LIMIT {
            return Err(failed(pairing::TOO_LARGE));
        }
        bytes.extend_from_slice(&chunk);
    }
    pairing::reply(status.as_u16(), content_type.as_deref(), &bytes, name)
        .map_err(DirectError::Failed)
}

/// A relay failure in the words a direct one uses, so the screens treat both alike.
fn explain(error: &ClientError) -> String {
    match error {
        ClientError::Timeout | ClientError::Closed(_) | ClientError::NotSent => {
            pairing::UNREACHABLE.to_string()
        }
        other => other.message().to_string(),
    }
}

/// A relay answer read the way a direct one is: the body, or the computer's refusal.
fn relayed(status: u16, body: Value, name: &str) -> Result<Value, String> {
    if (200..300).contains(&status) {
        return Ok(body);
    }
    match body["error"].as_str() {
        Some(error) => Err(error.to_string()),
        None => Err(format!(
            "{name} could not complete this request (status {status})."
        )),
    }
}

type Slot = Arc<tokio::sync::Mutex<Option<Arc<RelayClient>>>>;

/// Open relay sessions, one per computer, kept while the app is in the foreground, and
/// which direct addresses recently did not answer.
#[derive(Default)]
pub struct Sessions {
    open: Mutex<HashMap<String, Slot>>,
    direct_down: Mutex<HashMap<String, Instant>>,
}

impl Sessions {
    fn slot(&self, host_id: &str) -> Slot {
        self.open
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .entry(host_id.to_owned())
            .or_default()
            .clone()
    }
    /// Ends a computer's session; its next request opens a new one.
    pub fn close(&self, host_id: &str) {
        self.open
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .remove(host_id);
    }
    /// Ends every session, as when the app leaves the foreground. A session cannot
    /// outlive a suspended socket, so each computer's next request handshakes again.
    pub fn close_all(&self) {
        self.open
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clear();
    }
    /// The computer's open session, connecting when there is none. Each computer has its
    /// own slot, so one that is offline never holds up another.
    async fn session(&self, route: &RelayRoute) -> Result<Arc<RelayClient>, ClientError> {
        let slot = self.slot(&route.host_id);
        let mut held = slot.lock().await;
        if let Some(client) = held.as_ref().filter(|client| client.is_open()) {
            return Ok(client.clone());
        }
        *held = None;
        let client = Arc::new(RelayClient::connect(route.options()?).await?);
        *held = Some(client.clone());
        Ok(client)
    }
    /// One request through the relay, with the session's verification code.
    async fn through_relay(
        &self,
        route: &RelayRoute,
        name: &str,
        path: &str,
        token: Option<&str>,
        body: &Value,
    ) -> Result<(Value, String), String> {
        let mut retried = false;
        loop {
            let client = self.session(route).await.map_err(|error| explain(&error))?;
            match client
                .request(path, token, body.clone(), pairing::TIMEOUT)
                .await
            {
                Ok(response) => {
                    return relayed(response.status, response.body, name)
                        .map(|value| (value, client.short_code().to_owned()))
                }
                // The session had already ended, so the request never left this phone.
                Err(ClientError::NotSent) if !retried => {
                    retried = true;
                    self.close(&route.host_id);
                }
                Err(error) => {
                    self.close(&route.host_id);
                    return Err(explain(&error));
                }
            }
        }
    }
    fn direct_is_down(&self, id: &str) -> bool {
        self.direct_down
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .get(id)
            .is_some_and(|since| since.elapsed() < DIRECT_RETRY)
    }
    fn set_direct_down(&self, id: &str, down: bool) {
        let mut marked = self
            .direct_down
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if down {
            marked.insert(id.to_owned(), Instant::now());
        } else {
            marked.remove(id);
        }
    }
    /// Sends one request to a paired computer by the way it was paired. A computer with
    /// both gets its direct address first, briefly, and the relay only when no connection
    /// to that address could be made.
    pub async fn send(
        &self,
        target: &Target<'_>,
        path: &str,
        body: &Value,
    ) -> Result<Value, String> {
        let token = Some(target.token);
        let unpaired = || "This computer needs pairing again.".to_string();
        let Some(route) = target.relay else {
            if target.origin.is_empty() {
                return Err(unpaired());
            }
            return direct(target.origin, target.label, path, token, body, None)
                .await
                .map_err(|error| match error {
                    DirectError::NotSent => pairing::UNREACHABLE.to_string(),
                    DirectError::Failed(message) => message,
                });
        };
        if !target.origin.is_empty() && !self.direct_is_down(target.id) {
            match direct(
                target.origin,
                target.label,
                path,
                token,
                body,
                Some(DIRECT_FIRST),
            )
            .await
            {
                Ok(value) => return Ok(value),
                Err(DirectError::Failed(message)) => return Err(message),
                Err(DirectError::NotSent) => self.set_direct_down(target.id, true),
            }
        }
        self.through_relay(route, target.label, path, token, body)
            .await
            .map(|(value, _)| value)
    }
    /// Redeems a relay offer's one-time code inside the encrypted channel. Returns the
    /// computer's reply and the six digits its session shows there too.
    pub async fn pair(&self, offer: &RelayOffer, name: &str) -> Result<(Value, String), String> {
        let expired = offer.expires_at.is_some_and(|at| {
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .is_ok_and(|now| now.as_millis() > at.max(0) as u128)
        });
        if expired {
            return Err("This pairing code expired. Create a new one on the computer.".into());
        }
        let code = offer
            .code
            .as_deref()
            .and_then(pairing::pairing_code)
            .ok_or("This code has no pairing code in it. Create a new one on the computer.")?;
        let route = RelayRoute::from_offer(offer);
        let label = offer.name.as_deref().unwrap_or("The computer");
        self.through_relay(
            &route,
            label,
            pairing::PAIR_ROUTE,
            None,
            &json!({"code": code, "name": name}),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relay_answers_read_like_direct_ones() {
        assert_eq!(relayed(200, json!({"ok": 1}), "Desk").unwrap()["ok"], 1);
        assert_eq!(
            relayed(401, json!({"error": "Pair this device again."}), "Desk").unwrap_err(),
            "Pair this device again."
        );
        assert_eq!(
            relayed(500, Value::Null, "Desk").unwrap_err(),
            "Desk could not complete this request (status 500)."
        );
    }

    #[test]
    fn a_route_needs_a_whole_host_key() {
        let route = |key: &str| RelayRoute {
            relay: "wss://relay.example".into(),
            host_id: "nEWxV7Xsxw67PWwZA3TM6w".into(),
            host_key: key.into(),
        };
        assert!(route("ZLEBsdC-WocEvQePmJUAH8A-jp-VIvGI3RKNmEbUhGY")
            .options()
            .is_ok());
        assert!(route("c2hvcnQ").options().is_err());
    }

    #[test]
    fn a_direct_address_that_did_not_answer_is_skipped_for_a_while() {
        let sessions = Sessions::default();
        assert!(!sessions.direct_is_down("a"));
        sessions.set_direct_down("a", true);
        assert!(sessions.direct_is_down("a"));
        assert!(!sessions.direct_is_down("b"));
        sessions.set_direct_down("a", false);
        assert!(!sessions.direct_is_down("a"));
    }
}
