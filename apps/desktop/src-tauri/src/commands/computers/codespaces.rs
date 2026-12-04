//! The `github-codespaces` provider: codespaces on the person's GitHub account.
//!
//! There is no account to add: the connection is the person's existing GitHub
//! CLI sign-in. `gh auth token` is read when it is needed and never saved, and
//! `GET /user` reports the token's scopes in `X-OAuth-Scopes`. Codespaces need
//! the `codespace` scope, which `gh auth login` does not ask for, so a sign-in
//! without it is reported with the command that adds it.
//!
//! This version checks the connection only. [`Provider`] refuses every
//! computer operation until codespaces are implemented here.

use super::{
    accounts::{self, Account, Connect, Connection, Info, ProviderView, Usage},
    remote, Capabilities, Computer, MachineState, Provider, Size, Transport,
};
use crate::commands::{http, process_control};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    path::Path,
    process::Command,
    sync::Mutex,
    time::{Duration, Instant},
};

const SCOPE: &str = "codespace";
/// Adds the scope to an existing sign-in.
pub(crate) const ADD_SCOPE: &str = "gh auth refresh -h github.com -s codespace";
const SIGN_IN: &str = "gh auth login -h github.com -s codespace";
/// How long an answer from GitHub about one token is reused by [`Account::view`].
const REMEMBER: Duration = Duration::from_secs(10 * 60);

/// GitHub's machine types at list price while running, billed by GitHub.
const SIZES: &[Size] = &[
    Size {
        id: "basicLinux32gb",
        label: "2 cores · 8 GB",
        cpus: 2,
        memory_gb: 8,
        usd_per_hour: 0.18,
    },
    Size {
        id: "standardLinux32gb",
        label: "4 cores · 16 GB",
        cpus: 4,
        memory_gb: 16,
        usd_per_hour: 0.36,
    },
    Size {
        id: "premiumLinux",
        label: "8 cores · 32 GB",
        cpus: 8,
        memory_gb: 32,
        usd_per_hour: 0.72,
    },
];

static INFO: Info = Info {
    id: super::CODESPACES,
    label: "GitHub Codespaces",
    connect: Connect::GithubCli,
    pitch: "Codespaces on your GitHub account, through the GitHub CLI sign-in you already have.",
    pricing: "From $0.18/h · billed by GitHub · free monthly hours on personal accounts",
    regions: "US, Europe, Asia, Australia",
    sizes: SIZES,
    default_size: Some("basicLinux32gb"),
    token: None,
    creates_computers: false,
};

pub(crate) struct Codespaces;

/// The person's GitHub CLI token for github.com, read now and never saved.
pub(crate) fn token() -> Result<String, Connection> {
    let mut command = Command::new("gh");
    command
        .args(["auth", "token", "-h", "github.com"])
        .env("GH_PROMPT_DISABLED", "1");
    process_control::hidden(&mut command);
    let Ok(result) = process_control::run(command, Duration::from_secs(10)) else {
        return Err(Connection {
            detail: Some(
                "The GitHub CLI (gh) is not installed. Install it from cli.github.com, then sign in."
                    .into(),
            ),
            command: Some(SIGN_IN.into()),
            ..Default::default()
        });
    };
    let token = result.stdout.trim();
    if !result.success || token.is_empty() {
        return Err(Connection {
            detail: Some("The GitHub CLI is not signed in to github.com.".into()),
            command: Some(SIGN_IN.into()),
            ..Default::default()
        });
    }
    Ok(token.to_owned())
}

/// What a `GET /user` answer says about the sign-in: `scopes` is the
/// `X-OAuth-Scopes` header, which fine-grained and app tokens do not send.
pub(crate) fn connection(status: u16, scopes: Option<&str>, body: &Value) -> Connection {
    let login = body["login"].as_str().map(str::to_owned);
    if status == 401 {
        return Connection {
            detail: Some(
                "GitHub no longer accepts the GitHub CLI's sign-in. Sign in again.".into(),
            ),
            command: Some(SIGN_IN.into()),
            ..Default::default()
        };
    }
    if !(200..300).contains(&status) {
        let detail: String = body["message"]
            .as_str()
            .unwrap_or("")
            .chars()
            .take(300)
            .collect();
        return Connection::problem(if detail.is_empty() {
            format!("GitHub returned {status}.")
        } else {
            format!("GitHub returned {status}: {detail}")
        });
    }
    let Some(scopes) = scopes else {
        return Connection {
            account: login,
            detail: Some(
                "This GitHub sign-in does not report its scopes, so Jackalope cannot tell whether it may use Codespaces. Sign in with the GitHub CLI's own sign-in and the codespace scope."
                    .into(),
            ),
            command: Some(SIGN_IN.into()),
            ..Default::default()
        };
    };
    if scopes.split(',').any(|scope| scope.trim() == SCOPE) {
        return Connection::connected(login);
    }
    Connection {
        account: login,
        detail: Some(format!(
            "Your GitHub CLI sign-in cannot use Codespaces yet. Run {ADD_SCOPE} in a terminal, then check again."
        )),
        command: Some(ADD_SCOPE.into()),
        ..Default::default()
    }
}

async fn ask(token: &str) -> Connection {
    let client = match http::client(Duration::from_secs(10)) {
        Ok(client) => client,
        Err(error) => return Connection::problem(error),
    };
    let response = client
        .get("https://api.github.com/user")
        .bearer_auth(token)
        .header("accept", "application/vnd.github+json")
        .header("user-agent", "Jackalope")
        .send()
        .await;
    let response = match response {
        Ok(response) => response,
        Err(error) => {
            return Connection::problem(format!("GitHub did not answer: {}", error.without_url()))
        }
    };
    let status = response.status().as_u16();
    let scopes = response
        .headers()
        .get("x-oauth-scopes")
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned);
    let body: Value = response.json().await.unwrap_or(Value::Null);
    connection(status, scopes.as_deref(), &body)
}

struct Remembered {
    /// SHA-256 of the token the answer was for, so a new sign-in asks again.
    token: [u8; 32],
    at: Instant,
    connection: Connection,
}

static REMEMBERED: Mutex<Option<Remembered>> = Mutex::new(None);

fn current(ask_again: bool) -> Connection {
    let token = match token() {
        Ok(token) => token,
        Err(connection) => return connection,
    };
    let digest: [u8; 32] = Sha256::digest(token.as_bytes()).into();
    if !ask_again {
        if let Ok(remembered) = REMEMBERED.lock() {
            if let Some(remembered) = remembered
                .as_ref()
                .filter(|r| r.token == digest && r.at.elapsed() < REMEMBER)
            {
                return remembered.connection.clone();
            }
        }
    }
    let connection = remote::block(ask(&token));
    // Only GitHub's own answers are remembered; a failed request asks again.
    if connection.connected || connection.command.is_some() {
        if let Ok(mut remembered) = REMEMBERED.lock() {
            *remembered = Some(Remembered {
                token: digest,
                at: Instant::now(),
                connection: connection.clone(),
            });
        }
    }
    connection
}

impl Account for Codespaces {
    fn info(&self) -> &'static Info {
        &INFO
    }

    fn view(&self, root: &Path) -> ProviderView {
        accounts::view(&INFO, root, current(false))
    }

    fn check(&self, root: &Path) -> ProviderView {
        accounts::view(&INFO, root, current(true))
    }

    fn disconnect(&self, _: &Path) -> Result<(), String> {
        Err(
            "Jackalope saves nothing for GitHub Codespaces: it uses your GitHub CLI sign-in. To sign out, run gh auth logout."
                .into(),
        )
    }

    fn usage(&self, _: &Path) -> Result<Option<Usage>, String> {
        Ok(None)
    }
}

fn unavailable() -> String {
    match current(false) {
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

impl Provider for Codespaces {
    fn label(&self) -> &'static str {
        INFO.label
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            resources: SIZES,
            ..Default::default()
        }
    }

    fn check(&self, _: &Path, _: Option<&str>) -> Result<(), String> {
        Err(unavailable())
    }

    fn available(&self, _: &Path, _: &Computer) -> Result<(), String> {
        Err(unavailable())
    }

    fn state(&self, _: &Path, _: &Computer) -> Result<MachineState, String> {
        Err(unavailable())
    }

    fn start(&self, _: &Path, _: &Computer, _: &dyn Fn(&str)) -> Result<(), String> {
        Err(unavailable())
    }

    fn stop(&self, _: &Path, _: &Computer) -> Result<(), String> {
        Err(unavailable())
    }

    /// No codespace can exist yet, so a saved record has nothing to remove.
    fn delete(&self, _: &Path, _: &Computer) -> Result<(), String> {
        Ok(())
    }

    fn transport(&self, _: &Path, _: &Computer) -> Result<Box<dyn Transport>, String> {
        Err(unavailable())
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
    fn a_sign_in_with_the_codespace_scope_is_connected_as_its_login() {
        let body = json!({"login": "octocat"});
        let connected = connection(200, Some("codespace, gist, read:org, repo"), &body);
        assert_eq!(connected, Connection::connected(Some("octocat".into())));
    }

    #[test]
    fn a_missing_scope_names_the_exact_command() {
        let body = json!({"login": "octocat"});
        // `codespace:secrets` is another scope, not this one.
        let missing = connection(200, Some("gist, repo, codespace:secrets"), &body);
        assert!(!missing.connected);
        assert_eq!(missing.account.as_deref(), Some("octocat"));
        assert_eq!(
            missing.command.as_deref(),
            Some("gh auth refresh -h github.com -s codespace")
        );
        assert!(missing
            .detail
            .unwrap()
            .contains("gh auth refresh -h github.com -s codespace"));
        let none = connection(200, Some(""), &body);
        assert_eq!(none.command.as_deref(), Some(ADD_SCOPE));
    }

    #[test]
    fn other_answers_say_what_github_said() {
        let unknown = connection(200, None, &json!({"login": "octocat"}));
        assert!(!unknown.connected);
        assert!(unknown
            .detail
            .unwrap()
            .contains("does not report its scopes"));
        assert_eq!(unknown.command.as_deref(), Some(SIGN_IN));
        let expired = connection(401, None, &json!({"message": "Bad credentials"}));
        assert_eq!(expired.command.as_deref(), Some(SIGN_IN));
        let limited = connection(403, None, &json!({"message": "API rate limit exceeded"}));
        assert_eq!(
            limited.detail.as_deref(),
            Some("GitHub returned 403: API rate limit exceeded")
        );
        assert_eq!(limited.command, None);
    }

    #[test]
    fn nothing_is_saved_so_nothing_is_disconnected() {
        assert!(Codespaces
            .disconnect(Path::new("/nonexistent"))
            .unwrap_err()
            .contains("gh auth logout"));
        assert_eq!(Codespaces.usage(Path::new("/nonexistent")), Ok(None));
    }
}
