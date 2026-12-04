//! The `fly-sprites` provider: Sprites on the person's own Sprites organization.
//!
//! The person pastes a Sprites organization token, created at sprites.dev. It
//! is a different credential from a Fly.io token, which Sprites refuses; one
//! pasted by mistake is recognised before anything is sent. The token is
//! checked with `GET /v1/sprites` and kept in protected storage with the
//! organization's name from that answer.
//!
//! This version connects the account only. [`Provider`] refuses every
//! computer operation until Sprites are implemented here.

use super::{
    accounts::{
        self, Account, Connect, Connection, Info, ProviderView, TokenField, TokenRefusal, Usage,
    },
    remote, Computer, MachineState, Provider, Transport,
};
use crate::commands::{account_storage, http};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    path::{Path, PathBuf},
    time::Duration,
};

const API: &str = "https://api.sprites.dev/v1";

static INFO: Info = Info {
    id: super::SPRITES,
    label: "Fly.io Sprites",
    connect: Connect::Token,
    pitch: "Linux machines on your own Sprites organization that sleep when idle and wake on use.",
    pricing: "About $0.039 per CPU-hour + $0.022 per GB-hour of memory, for what is used · nothing while asleep",
    regions: "Global",
    sizes: &[],
    default_size: None,
    token: Some(TokenField {
        label: "Sprites token",
        placeholder: "org-name/…",
        help: "A Sprites token, created at sprites.dev for an organization. A Fly.io token does not work here. Jackalope checks it with Sprites before saving it.",
        url: "https://sprites.dev/",
        url_label: "Get a token at sprites.dev",
        refuse: Some(FLY_TOKEN),
    }),
    creates_computers: false,
};

pub(crate) struct Sprites;

#[derive(Serialize, Deserialize)]
struct Saved {
    token: String,
    /// The organization's name, from the answer that accepted the token.
    #[serde(default)]
    organization: Option<String>,
}

fn token_path(root: &Path) -> PathBuf {
    root.join("secrets").join("fly-sprites.bin")
}

fn load(root: &Path) -> Result<Option<Saved>, String> {
    account_storage::read_json(
        &token_path(root),
        "The saved Sprites token could not be read. Connect Fly.io Sprites again in Settings → Computers.",
    )
}

fn save(root: &Path, token: &str, organization: Option<String>) -> Result<(), String> {
    std::fs::create_dir_all(root.join("secrets")).map_err(|e| e.to_string())?;
    account_storage::write_json(
        &token_path(root),
        &Saved {
            token: token.to_owned(),
            organization,
        },
    )
}

/// The saved Sprites token, for requests to the Sprites API.
pub(crate) fn token(root: &Path) -> Result<String, String> {
    load(root)?
        .map(|saved| saved.token)
        .ok_or_else(|| accounts::connect_first(&INFO))
}

/// Fly.io tokens (`FlyV1 …` or a bare macaroon), which Sprites does not accept.
const FLY_TOKEN: TokenRefusal = TokenRefusal {
    prefixes: &["FlyV1 ", "fm2_", "fo1_", "fm1r_"],
    message: "That's a Fly.io token. Create a Sprites token at sprites.dev instead.",
};

pub(crate) fn is_fly_token(token: &str) -> bool {
    FLY_TOKEN.check(token).is_err()
}

/// Refuses only what cannot be a Sprites token. The format is otherwise left
/// to Sprites, whose own answer is shown.
pub(crate) fn validate_token(token: &str) -> Result<&str, String> {
    let token = token.trim();
    if token.is_empty() {
        return Err("Paste a Sprites token.".into());
    }
    FLY_TOKEN.check(token)?;
    Ok(token)
}

/// Sprites' error body in the person's terms.
fn api_error(status: u16, body: &Value) -> String {
    let detail: String = body["error"]
        .as_str()
        .or(body["error"]["message"].as_str())
        .or(body["message"].as_str())
        .unwrap_or("")
        .chars()
        .take(300)
        .collect();
    match (status, detail.is_empty()) {
        (401 | 403, true) => "Sprites did not accept this token.".into(),
        (401 | 403, false) => format!(
            "Sprites did not accept this token: {detail}. Use a Sprites token from sprites.dev, not a Fly.io token."
        ),
        (_, true) => format!("Sprites returned {status}."),
        (_, false) => format!("Sprites returned {status}: {detail}"),
    }
}

/// The organization a `GET /v1/sprites` answer names.
fn organization(body: &Value) -> Option<String> {
    body["name"]
        .as_str()
        .or(body["org"]["name"].as_str())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
}

/// Asks Sprites to accept the token and returns its organization's name.
async fn verify(token: &str) -> Result<Option<String>, String> {
    let response = http::client(Duration::from_secs(30))?
        .get(format!("{API}/sprites?max_results=1"))
        .bearer_auth(token)
        .header("accept", "application/json")
        .send()
        .await
        .map_err(|e| format!("Sprites did not answer: {}", e.without_url()))?;
    let status = response.status();
    let body: Value = response.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        return Err(api_error(status.as_u16(), &body));
    }
    Ok(organization(&body))
}

fn connection(root: &Path) -> Connection {
    match load(root) {
        Ok(Some(saved)) => Connection::connected(saved.organization),
        Ok(None) => Connection::default(),
        Err(error) => Connection::problem(error),
    }
}

impl Account for Sprites {
    fn info(&self) -> &'static Info {
        &INFO
    }

    fn view(&self, root: &Path) -> ProviderView {
        accounts::view(&INFO, root, connection(root))
    }

    /// Asks Sprites whether the saved token still works, and for its organization.
    fn check(&self, root: &Path) -> ProviderView {
        let connection = match load(root) {
            Ok(Some(_)) => match token(root).and_then(|token| {
                let organization = remote::block(verify(&token))?;
                save(root, &token, organization)
            }) {
                Ok(()) => connection(root),
                Err(error) => Connection::problem(error),
            },
            _ => connection(root),
        };
        accounts::view(&INFO, root, connection)
    }

    fn set_token(&self, root: &Path, token: &str) -> Result<(), String> {
        let token = validate_token(token)?;
        let organization = remote::block(verify(token))?;
        save(root, token, organization)
    }

    fn disconnect(&self, root: &Path) -> Result<(), String> {
        account_storage::remove(&token_path(root))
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

impl Provider for Sprites {
    fn label(&self) -> &'static str {
        INFO.label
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

    /// No Sprite can exist yet, so a saved record has nothing to remove.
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
    fn a_fly_token_is_refused_before_anything_is_sent() {
        for fly in [
            "FlyV1 fm2_lJPECAAAAAAAfixture",
            "fm2_lJPECAAAAAAAfixture",
            "fo1_fixture",
            "fm1r_fixture",
            "  fm2_fixture\n",
        ] {
            assert!(is_fly_token(fly), "{fly}");
            let error = validate_token(fly).unwrap_err();
            assert_eq!(
                error,
                "That's a Fly.io token. Create a Sprites token at sprites.dev instead."
            );
            assert!(error.contains("sprites.dev"));
            // The message never repeats what was pasted.
            assert!(!error.contains("fixture"));
        }
        // Set-token stops at the same check, with no request and nothing saved.
        let root = std::env::temp_dir().join(format!("jackalope-sprites-{}", uuid::Uuid::new_v4()));
        assert_eq!(
            Sprites.set_token(&root, "FlyV1 fm2_fixture").unwrap_err(),
            FLY_TOKEN.message
        );
        assert!(!root.exists());
        // The app gets the same prefixes, to refuse the token as it is pasted.
        let view = serde_json::to_value(Sprites.view(&root)).unwrap();
        assert_eq!(view["token"]["refuse"]["prefixes"][0], "FlyV1 ");
        assert_eq!(view["token"]["refuse"]["message"], FLY_TOKEN.message);
    }

    #[test]
    fn other_tokens_are_trimmed_and_left_to_sprites() {
        assert_eq!(
            validate_token("  acme/1234/abcd/secret \n"),
            Ok("acme/1234/abcd/secret")
        );
        // The format may change, so an unfamiliar shape is not refused here.
        assert_eq!(
            validate_token("some-future-format"),
            Ok("some-future-format")
        );
        assert!(!is_fly_token("acme/1234/abcd/secret"));
        assert_eq!(validate_token("   ").unwrap_err(), "Paste a Sprites token.");
    }

    #[test]
    fn the_organization_and_errors_come_from_sprites_answers() {
        assert_eq!(
            organization(&json!({"name": "acme", "sprites": []})).as_deref(),
            Some("acme")
        );
        assert_eq!(
            organization(&json!({"org": {"name": "acme"}})).as_deref(),
            Some("acme")
        );
        assert_eq!(organization(&json!({"sprites": []})), None);
        assert_eq!(
            api_error(401, &json!({"error": "authentication failed"})),
            "Sprites did not accept this token: authentication failed. Use a Sprites token from sprites.dev, not a Fly.io token."
        );
        assert_eq!(
            api_error(403, &Value::Null),
            "Sprites did not accept this token."
        );
        assert_eq!(
            api_error(503, &json!({"error": "try later"})),
            "Sprites returned 503: try later"
        );
    }

    #[test]
    fn the_field_asks_for_a_sprites_token() {
        let field = INFO.token.unwrap();
        assert_eq!(field.label, "Sprites token");
        assert!(field.help.contains("sprites.dev"));
        assert!(field.url.contains("sprites.dev"));
    }
}
