//! The `github-codespaces` provider: computers in codespaces on the person's
//! GitHub account, billed by GitHub.
//!
//! There is no account to add: the connection is the person's existing GitHub
//! CLI sign-in. `gh auth token` is read when it is needed and never saved, and
//! `GET /user` reports the token's scopes in `X-OAuth-Scopes`. Codespaces need
//! the `codespace` scope, which `gh auth login` does not ask for, so a sign-in
//! without it is reported with the command that adds it.
//!
//! A codespace is made from a repository: a project's computer uses the
//! project's GitHub `origin`, and a bot's computer the repository the person
//! chose ([`Provider::prepare`]). Each computer is one codespace created
//! through the REST API with the chosen machine type and GitHub's idle
//! timeout. Inside it, the computer image runs in the codespace's Docker with
//! the agent and viewer ports bound to the codespace's loopback; when this
//! version's image is not published, the bundled build context is built there
//! under the same tag. The codespace's `https://<name>-<port>.app.github.dev`
//! addresses need a browser sign-in, so this device reaches both ports through
//! one supervised `gh codespace ports forward` child per running computer
//! ([`Forward`]), which [`Provider::close`] ends.

use super::{
    accounts::{self, Account, Connect, Connection, Info, ProviderView, Repository, Usage},
    linux, remote, AgentError, Capabilities, Computer, ComputerSettings, MachineState, Provider,
    Size, Transport,
};
use crate::commands::{account_storage, http, process_control};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    io::Read,
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};

const SCOPE: &str = "codespace";
/// Adds the scope to an existing sign-in.
pub(crate) const ADD_SCOPE: &str = "gh auth refresh -h github.com -s codespace";
const SIGN_IN: &str = "gh auth login -h github.com -s codespace";
/// How long an answer from GitHub about one token is reused by [`Account::view`].
const REMEMBER: Duration = Duration::from_secs(10 * 60);
const API: &str = "https://api.github.com";
/// The container that runs the computer image inside the codespace.
const CONTAINER: &str = "jackalope-computer";
/// Its home folder, kept across container updates.
const HOME_VOLUME: &str = "jackalope-computer-home";
/// GitHub's longest retention for a stopped codespace, 30 days. A codespace
/// GitHub removed after it is made again from the repository at the next start.
const RETENTION_MINUTES: u32 = 43_200;
/// Codespaces made by tests are removed by GitHub within an hour of stopping,
/// should a test fail to delete one.
fn retention_minutes() -> u32 {
    if cfg!(test) {
        60
    } else {
        RETENTION_MINUTES
    }
}
/// A codespace becomes available in seconds when GitHub has one prepared and
/// in a few minutes otherwise.
const AVAILABLE_WAIT: Duration = Duration::from_secs(10 * 60);
/// Setting the computer up includes a first image build when the image is not published.
const SETUP_WAIT: Duration = Duration::from_secs(40 * 60);
const AGENT_WAIT: Duration = Duration::from_secs(3 * 60);
/// How long a new port forward has to start listening.
const FORWARD_WAIT: Duration = Duration::from_secs(30);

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
const DEFAULT_SIZE: &str = "basicLinux32gb";

static INFO: Info = Info {
    id: super::CODESPACES,
    label: "GitHub Codespaces",
    connect: Connect::GithubCli,
    pitch: "Codespaces on your GitHub account, through the GitHub CLI sign-in you already have.",
    pricing: "From $0.18/h · billed by GitHub · free monthly hours on personal accounts",
    regions: "US, Europe, Asia, Australia",
    sizes: SIZES,
    default_size: Some(DEFAULT_SIZE),
    token: None,
    creates_computers: true,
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
            detail: Some(NO_GH.into()),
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

const NO_GH: &str =
    "The GitHub CLI (gh) is not installed. Install it from cli.github.com, then sign in.";

/// [`token`] for an operation, with the fix in the message.
fn token_for_use() -> Result<String, String> {
    token().map_err(|connection| problem(&connection))
}

fn problem(connection: &Connection) -> String {
    match (&connection.detail, &connection.command) {
        (Some(detail), Some(command)) if !detail.contains(command.as_str()) => {
            format!("{detail} Run {command} in a terminal.")
        }
        (Some(detail), _) => detail.clone(),
        _ => accounts::connect_first(&INFO),
    }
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
        .get(format!("{API}/user"))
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

/// The sign-in may create codespaces, or why not.
fn connected() -> Result<(), String> {
    let connection = current(false);
    if connection.connected {
        Ok(())
    } else {
        Err(problem(&connection))
    }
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

    /// GitHub reports Codespaces billing only to sign-ins with billing
    /// scopes, so the app shows the list price per hour instead.
    fn usage(&self, _: &Path) -> Result<Option<Usage>, String> {
        Ok(None)
    }

    fn chooses_repository(&self) -> bool {
        true
    }

    fn repositories(&self, _: &Path) -> Result<Vec<Repository>, String> {
        let token = token_for_use()?;
        let (status, body) = api(
            &token,
            reqwest::Method::GET,
            "/user/repos?sort=pushed&per_page=100&affiliation=owner,collaborator,organization_member",
            None,
        )?;
        if !(200..300).contains(&status) {
            return Err(api_error(status, &body, None));
        }
        Ok(repositories_from(&body))
    }
}

pub(crate) fn repositories_from(body: &Value) -> Vec<Repository> {
    body.as_array()
        .into_iter()
        .flatten()
        .filter_map(|repository| {
            Some(Repository {
                name: repository["full_name"].as_str()?.to_owned(),
                private: repository["private"].as_bool().unwrap_or(false),
                description: repository["description"]
                    .as_str()
                    .map(|text| text.chars().take(200).collect()),
                pushed_at: repository["pushed_at"].as_str().map(str::to_owned),
            })
        })
        .collect()
}

// ---- repositories ----

fn owner_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '-'
}

fn name_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')
}

/// `owner/name` when `value` is one GitHub could hold.
pub(crate) fn repository_name(value: &str) -> Option<String> {
    let (owner, name) = value.trim().split_once('/')?;
    let valid = !owner.is_empty()
        && owner.len() <= 39
        && owner.chars().all(owner_character)
        && !owner.starts_with('-')
        && !name.is_empty()
        && name.len() <= 100
        && name.chars().all(name_character)
        && name != "."
        && name != "..";
    valid.then(|| format!("{owner}/{name}"))
}

/// The `owner/name` of a GitHub remote address, in any form Git accepts for
/// github.com: HTTPS, SSH, `git@github.com:` and `ssh.github.com:443`.
pub(crate) fn remote_repository(remote: &str) -> Result<String, String> {
    let remote = remote.trim();
    let (host, path) = if let Some((user_host, path)) = remote
        .split_once(':')
        .filter(|(before, _)| !before.contains('/') && before.contains('@'))
    {
        // scp-like: git@github.com:owner/name.git
        (user_host.rsplit('@').next().unwrap_or(""), path)
    } else {
        let parsed = reqwest::Url::parse(remote).map_err(|_| {
            "This project's origin is not an address Jackalope can read.".to_string()
        })?;
        if !matches!(
            parsed.scheme(),
            "https" | "http" | "ssh" | "git" | "git+ssh"
        ) {
            return Err("This project's origin is not an address Jackalope can read.".into());
        }
        let host = parsed.host_str().unwrap_or("").to_owned();
        let path = parsed.path().trim_start_matches('/').to_owned();
        return finish(&host, &path);
    };
    finish(host, path)
}

fn finish(host: &str, path: &str) -> Result<String, String> {
    let host = host.to_ascii_lowercase();
    if host != "github.com" && host != "www.github.com" && host != "ssh.github.com" {
        return Err(format!(
            "This project's origin is on {host}, not GitHub. Codespaces are made from a repository on github.com."
        ));
    }
    let path = path.trim_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    repository_name(path).ok_or_else(|| {
        "This project's origin does not name a GitHub repository. Codespaces are made from a repository on github.com.".into()
    })
}

/// The project's GitHub repository, from its `origin` remote.
fn project_repository(folder: &Path) -> Result<String, String> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(folder)
        .args(["remote", "get-url", "origin"]);
    process_control::hidden(&mut command);
    let result = process_control::run(command, Duration::from_secs(10))
        .map_err(|_| "Git is not installed, so Jackalope cannot read this project's origin.")?;
    let remote = result.stdout.trim();
    if !result.success || remote.is_empty() {
        return Err(
            "This project has no origin remote. Codespaces are made from a repository on github.com: push the project to GitHub first."
                .into(),
        );
    }
    remote_repository(remote)
}

// ---- GitHub's API ----

/// One REST call with the GitHub CLI's token: the status and JSON body.
fn api(
    token: &str,
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
) -> Result<(u16, Value), String> {
    remote::block(async {
        let mut call = http::client(Duration::from_secs(60))?
            .request(method, format!("{API}{path}"))
            .bearer_auth(token)
            .header("accept", "application/vnd.github+json")
            .header("x-github-api-version", "2022-11-28")
            .header("user-agent", "Jackalope");
        if let Some(body) = body {
            call = call.json(&body);
        }
        let response = call
            .send()
            .await
            .map_err(|e| format!("GitHub did not answer: {}", e.without_url()))?;
        let status = response.status().as_u16();
        Ok((status, response.json().await.unwrap_or(Value::Null)))
    })
}

/// GitHub's refusal in the person's terms. `repository` names the repository
/// the request was about.
pub(crate) fn api_error(status: u16, body: &Value, repository: Option<&str>) -> String {
    let message = body["message"].as_str().unwrap_or("");
    let lower = message.to_ascii_lowercase();
    let repository = repository.unwrap_or("this repository");
    if status == 401 {
        return format!(
            "GitHub no longer accepts the GitHub CLI's sign-in. Run {SIGN_IN} in a terminal."
        );
    }
    if lower.contains("spending limit")
        || lower.contains("billing")
        || lower.contains("payment")
        || status == 402
    {
        return "GitHub Codespaces has reached your spending limit or used up this month's included hours. Raise the limit in your GitHub billing settings, or wait for the next month.".into();
    }
    if lower.contains("scope") || lower.contains("oauth app access") {
        return format!(
            "Your GitHub CLI sign-in cannot use Codespaces. Run {ADD_SCOPE} in a terminal."
        );
    }
    if lower.contains("machine") && (lower.contains("not") || lower.contains("invalid")) {
        return format!(
            "GitHub does not allow that machine type for {repository}. Choose another size."
        );
    }
    if lower.contains("codespace")
        && (lower.contains("disabled")
            || lower.contains("not enabled")
            || lower.contains("not allowed")
            || lower.contains("not available")
            || lower.contains("policy"))
    {
        return format!(
            "Codespaces are turned off for {repository} or its organization. An organization owner can allow them in the organization's Codespaces settings, or choose another repository."
        );
    }
    if lower.contains("limit") && lower.contains("codespace") {
        return "Your GitHub account has as many codespaces as it may. Delete one at github.com/codespaces, then try again.".into();
    }
    if status == 404 {
        return format!(
            "GitHub cannot find {repository}, or your GitHub CLI sign-in cannot see it."
        );
    }
    if status == 403 && lower.contains("rate limit") {
        return "GitHub is limiting requests from your sign-in. Try again in a few minutes.".into();
    }
    let detail: String = message.chars().take(300).collect();
    if detail.is_empty() {
        format!("GitHub returned {status}.")
    } else {
        format!("GitHub returned {status}: {detail}")
    }
}

/// The machine type for a computer's size; records without a size get the smallest.
pub(crate) fn machine(settings: &ComputerSettings) -> &'static Size {
    settings
        .size
        .as_deref()
        .and_then(|id| SIZES.iter().find(|size| size.id == id))
        .unwrap_or(&SIZES[0])
}

/// GitHub's own idle timeout, from the computer's idle stop: GitHub accepts 5
/// to 240 minutes, so Never becomes its longest.
pub(crate) fn idle_timeout(minutes: u32) -> u32 {
    if minutes == 0 {
        240
    } else {
        minutes.clamp(5, 240)
    }
}

/// The codespace's display name: GitHub refuses punctuation such as `:`, so
/// the computer's name becomes lowercase words joined by `-`, and it ends
/// with the start of the computer's id so a codespace whose creation answer
/// was lost can be found again ([`created_earlier`]).
pub(crate) fn display_name(computer: &Computer) -> String {
    let words: Vec<String> = computer
        .name
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    let id: String = computer
        .id
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(8)
        .collect::<String>()
        .to_ascii_lowercase();
    let words: String = format!("jackalope-{}", words.join("-"))
        .chars()
        .take(48 - id.len() - 1)
        .collect();
    format!("{}-{id}", words.trim_end_matches('-'))
}

pub(crate) fn create_body(computer: &Computer, retention_minutes: u32) -> Value {
    json!({
        "machine": machine(&computer.settings).id,
        "idle_timeout_minutes": idle_timeout(computer.settings.idle_stop_minutes),
        "retention_period_minutes": retention_minutes,
        "display_name": display_name(computer),
    })
}

/// Whether GitHub offers the machine type for the repository; the error
/// names the sizes it does offer.
pub(crate) fn machine_allowed(body: &Value, size: &Size, repository: &str) -> Result<(), String> {
    let offered: Vec<&str> = body["machines"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|machine| machine["name"].as_str())
        .collect();
    if offered.contains(&size.id) {
        return Ok(());
    }
    let labels: Vec<&str> = SIZES
        .iter()
        .filter(|known| offered.contains(&known.id))
        .map(|known| known.label)
        .collect();
    Err(if labels.is_empty() {
        format!("GitHub offers no codespace machine for {repository}.")
    } else {
        format!(
            "GitHub does not offer {} for {repository}. Choose {}.",
            size.label,
            labels.join(" or ")
        )
    })
}

fn check_machine(token: &str, repository: &str, size: &Size) -> Result<(), String> {
    let (status, body) = api(
        token,
        reqwest::Method::GET,
        &format!("/repos/{repository}/codespaces/machines"),
        None,
    )?;
    if !(200..300).contains(&status) {
        return Err(api_error(status, &body, Some(repository)));
    }
    machine_allowed(&body, size, repository)
}

/// A codespace's state: `None` when GitHub no longer has it.
fn codespace_state(token: &str, name: &str) -> Result<Option<String>, String> {
    let (status, body) = api(
        token,
        reqwest::Method::GET,
        &format!("/user/codespaces/{name}"),
        None,
    )?;
    match status {
        404 => Ok(None),
        200..=299 => Ok(Some(body["state"].as_str().unwrap_or("").to_owned())),
        _ => Err(api_error(status, &body, None)),
    }
}

pub(crate) fn state_for(state: Option<&str>) -> MachineState {
    match state {
        None | Some("Deleted") => MachineState::Missing,
        Some("Available") => MachineState::Running,
        Some(_) => MachineState::Stopped,
    }
}

// ---- saved codespaces and secrets ----

#[derive(Default, Serialize, Deserialize)]
struct Saved {
    /// Computer id to codespace name.
    #[serde(default)]
    codespaces: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize)]
struct Secret {
    token: String,
    vnc_password: String,
}

fn lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(Default::default)
}

fn saved_path(root: &Path) -> PathBuf {
    root.join("codespaces.json")
}

fn secret_path(root: &Path, computer: &str) -> PathBuf {
    root.join("secrets")
        .join(format!("codespaces-{computer}.bin"))
}

fn read_saved(root: &Path) -> Saved {
    std::fs::read(saved_path(root))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn codespace(root: &Path, computer: &Computer) -> Option<String> {
    let _guard = lock().lock().ok()?;
    read_saved(root).codespaces.get(&computer.id).cloned()
}

fn remember(root: &Path, computer: &Computer, name: Option<&str>) -> Result<(), String> {
    let _guard = lock().lock().map_err(|e| e.to_string())?;
    let mut saved = read_saved(root);
    match name {
        Some(name) => saved.codespaces.insert(computer.id.clone(), name.into()),
        None => saved.codespaces.remove(&computer.id),
    };
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    crate::commands::history::write_atomic(
        &saved_path(root),
        &serde_json::to_vec_pretty(&saved).map_err(|e| e.to_string())?,
    )
}

fn secret(root: &Path, computer: &Computer) -> Result<Secret, String> {
    let path = secret_path(root, &computer.id);
    if let Some(bytes) = account_storage::read(&path)? {
        if let Ok(secret) = serde_json::from_slice(&bytes) {
            return Ok(secret);
        }
    }
    let secret = Secret {
        token: format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        ),
        vnc_password: super::vnc_password(),
    };
    std::fs::create_dir_all(root.join("secrets")).map_err(|e| e.to_string())?;
    account_storage::write_json(&path, &secret)?;
    Ok(secret)
}

// ---- the GitHub CLI ----

fn gh(args: &[String]) -> Command {
    let mut command = Command::new("gh");
    command
        .args(args)
        .env("GH_PROMPT_DISABLED", "1")
        .env("NO_COLOR", "1");
    command
}

/// `gh codespace ssh` running a script read from standard input, so neither
/// the script nor the secrets in it appear in a process's arguments.
pub(crate) fn ssh_args(name: &str) -> Vec<String> {
    ["codespace", "ssh", "-c", name, "--", "bash", "-s"]
        .map(str::to_owned)
        .to_vec()
}

/// `gh codespace ports forward` for the agent and viewer ports to these local ports.
pub(crate) fn forward_args(name: &str, agent: u16, viewer: u16) -> Vec<String> {
    vec![
        "codespace".into(),
        "ports".into(),
        "forward".into(),
        format!("{}:{agent}", linux::AGENT_PORT),
        format!("{}:{viewer}", linux::VIEWER_PORT),
        "-c".into(),
        name.into(),
    ]
}

/// What the script reports as it goes, on lines of its own.
const PHASE: &str = "JACKALOPE-PHASE ";
/// Exit codes of [`setup_script`].
const NO_DOCKER: i32 = 3;
const BUILD_FAILED: i32 = 4;

/// The environment file holding the computer's secrets inside the codespace.
pub(crate) fn environment(secret_token: &str, vnc_password: &str) -> String {
    format!("JACKALOPE_COMPUTER_TOKEN={secret_token}\nJACKALOPE_VNC_PASSWORD={vnc_password}\n")
}

/// The script that makes the computer image's container run in the
/// codespace: it writes the secrets to a file only its user reads, waits for
/// Docker, keeps a container that already runs this image with these secrets,
/// and otherwise pulls the published image, or builds `context` (a base64
/// gzipped tar of the build context) under the same tag when it cannot.
pub(crate) fn setup_script(image: &str, environment: &str, context: &str) -> String {
    let label = super::artifacts::hex(&Sha256::digest(format!("{image}\n{environment}"))[..8]);
    format!(
        r#"set -eu
main() {{
image='{image}'
want='{label}'
mkdir -p "$HOME/.jackalope"
(umask 077 && cat > "$HOME/.jackalope/computer.env" <<'JACKALOPE_ENV'
{environment}JACKALOPE_ENV
)
if ! command -v docker >/dev/null 2>&1; then
  echo "This codespace has no Docker." >&2
  exit {NO_DOCKER}
fi
waited=0
until docker info >/dev/null 2>&1; do
  if [ "$waited" -ge 90 ]; then
    echo "Docker in this codespace did not start." >&2
    exit {NO_DOCKER}
  fi
  sleep 2
  waited=$((waited + 2))
done
have=$(docker inspect -f '{{{{index .Config.Labels "jackalope.setup"}}}} {{{{.State.Running}}}}' {CONTAINER} 2>/dev/null || true)
if [ "$have" = "$want true" ]; then
  exit 0
fi
if [ "$have" = "$want false" ]; then
  echo "{PHASE}Starting the computer"
  docker start {CONTAINER} >/dev/null
  exit 0
fi
if ! docker image inspect "$image" >/dev/null 2>&1; then
  echo "{PHASE}Downloading the computer image"
  if ! docker pull -q "$image" >/dev/null 2>&1; then
    echo "{PHASE}Building the computer image in the codespace (the first start takes several minutes)"
    dir="$HOME/.jackalope/image"
    rm -rf "$dir"
    mkdir -p "$dir"
    base64 -d <<'JACKALOPE_CONTEXT' | tar -xzf - -C "$dir"
{context}
JACKALOPE_CONTEXT
    if ! docker build -q -t "$image" "$dir" >"$HOME/.jackalope/build.log" 2>&1; then
      tail -n 20 "$HOME/.jackalope/build.log" >&2
      exit {BUILD_FAILED}
    fi
  fi
fi
echo "{PHASE}Starting the computer"
docker rm -f {CONTAINER} >/dev/null 2>&1 || true
docker run -d --name {CONTAINER} --label "jackalope.setup=$want" --restart unless-stopped --init --shm-size 1g \
  -p 127.0.0.1:{agent}:{agent} -p 127.0.0.1:{viewer}:{viewer} \
  -v {HOME_VOLUME}:/home/bot --env-file "$HOME/.jackalope/computer.env" "$image" >/dev/null
}}
main
"#,
        agent = linux::AGENT_PORT,
        viewer = linux::VIEWER_PORT,
    )
}

/// The setup failure in the person's terms, from the script's exit code and
/// the end of what it wrote to standard error.
pub(crate) fn setup_error(code: Option<i32>, stderr: &str) -> String {
    let tail: String = stderr
        .lines()
        .rev()
        .filter(|line| !line.trim().is_empty())
        .take(6)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<Vec<_>>()
        .join("\n")
        .chars()
        .take(600)
        .collect();
    match code {
        Some(NO_DOCKER) => "This codespace has no working Docker, which Jackalope computers run in. The repository's dev container must include Docker (the docker-in-docker feature), or choose a repository without its own dev container.".into(),
        Some(BUILD_FAILED) => format!("The computer image could not be built in the codespace: {tail}"),
        _ if tail.is_empty() => "Jackalope could not set the computer up in the codespace.".into(),
        _ => format!("Jackalope could not set the computer up in the codespace: {tail}"),
    }
}

/// Runs the setup script over `gh codespace ssh`, reporting its phases.
fn setup(name: &str, secret: &Secret, progress: &dyn Fn(&str)) -> Result<(), String> {
    let directory = super::image_directory()?;
    let image = super::image::published(&directory)?;
    let context = base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        super::agent37::build_context(&directory)?,
    );
    let context = context
        .as_bytes()
        .chunks(76)
        .map(|line| String::from_utf8_lossy(line).into_owned())
        .collect::<Vec<_>>()
        .join("\n");
    let script = setup_script(
        &image,
        &environment(&secret.token, &secret.vnc_password),
        &context,
    );
    let mut last = String::new();
    // A codespace that just became available can refuse its first connection.
    for attempt in 0..3 {
        if attempt > 0 {
            std::thread::sleep(Duration::from_secs(5));
        }
        let (sender, phases) = std::sync::mpsc::channel::<String>();
        let mut command = gh(&ssh_args(name));
        process_control::hidden(&mut command);
        let input = script.clone().into_bytes();
        let worker = std::thread::spawn(move || {
            let pending = Mutex::new(String::new());
            let sender = Mutex::new(sender);
            process_control::run_observed(command, SETUP_WAIT, Some(input), move |bytes, error| {
                if error {
                    return;
                }
                let Ok(mut pending) = pending.lock() else {
                    return;
                };
                pending.push_str(&String::from_utf8_lossy(bytes));
                while let Some(end) = pending.find('\n') {
                    let line: String = pending.drain(..=end).collect();
                    if let Some(phase) = line.trim().strip_prefix(PHASE.trim_end()) {
                        if let Ok(sender) = sender.lock() {
                            let _ = sender.send(phase.trim().to_owned());
                        }
                    }
                }
            })
        });
        while !worker.is_finished() {
            if let Ok(phase) = phases.recv_timeout(Duration::from_millis(300)) {
                progress(&phase);
            }
        }
        let result = worker
            .join()
            .map_err(|_| "Setting the computer up stopped unexpectedly.")?
            .map_err(|_| NO_GH.to_string())?;
        if result.success {
            return Ok(());
        }
        if result.timed_out {
            return Err(
                "Setting the computer up in the codespace took too long. Start it again to continue."
                    .into(),
            );
        }
        let code = result.exit_code;
        last = setup_error(code, &result.stderr);
        // The script's own failures are final; a lost connection is retried.
        if matches!(code, Some(NO_DOCKER | BUILD_FAILED)) || result.stdout.contains(PHASE) {
            return Err(last);
        }
    }
    Err(last)
}

// ---- port forwards ----

/// The supervised `gh codespace ports forward` of one running computer. Its
/// local ports stay the same while it lives, so a viewer address keeps
/// working when the child is restarted.
struct Forward {
    codespace: String,
    agent: u16,
    viewer: u16,
    /// Set by [`close`]; the supervisor then stops restarting the child.
    closed: Arc<AtomicBool>,
    /// The supervisor gave up after repeated quick failures.
    failed: Arc<Mutex<Option<String>>>,
    /// The running child's process group, ended by [`close`].
    tree: Arc<Mutex<Option<process_control::ProcessTree>>>,
}

fn forwards() -> &'static Mutex<HashMap<String, Forward>> {
    static FORWARDS: OnceLock<Mutex<HashMap<String, Forward>>> = OnceLock::new();
    FORWARDS.get_or_init(Default::default)
}

/// Two free loopback ports, reserved together so they differ.
fn free_ports() -> Result<(u16, u16), String> {
    let first = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    let second = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).map_err(|e| e.to_string())?;
    let ports = (
        first.local_addr().map_err(|e| e.to_string())?.port(),
        second.local_addr().map_err(|e| e.to_string())?.port(),
    );
    Ok(ports)
}

/// How long the supervisor waits before restarting a child that exited
/// after `failures` quick exits in a row.
pub(crate) fn restart_delay(failures: u32) -> Duration {
    Duration::from_secs(1u64 << failures.min(5)).min(Duration::from_secs(30))
}

/// Quick exits in a row after which the forward is given up; the next use
/// starts a new one.
const GIVE_UP_AFTER: u32 = 5;

fn supervise(
    codespace: String,
    agent: u16,
    viewer: u16,
    closed: Arc<AtomicBool>,
    failed: Arc<Mutex<Option<String>>>,
    tree: Arc<Mutex<Option<process_control::ProcessTree>>>,
) {
    let mut failures = 0;
    loop {
        if closed.load(Ordering::SeqCst) {
            return;
        }
        let mut command = gh(&forward_args(&codespace, agent, viewer));
        process_control::isolated(&mut command);
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(_) => {
                *failed.lock().unwrap_or_else(|e| e.into_inner()) = Some(NO_GH.into());
                return;
            }
        };
        match process_control::ProcessTree::attach(&child) {
            Ok(attached) => {
                let mut slot = tree.lock().unwrap_or_else(|e| e.into_inner());
                if closed.load(Ordering::SeqCst) {
                    drop(slot);
                    attached.terminate();
                    let _ = child.wait();
                    return;
                }
                *slot = Some(attached);
            }
            Err(error) => {
                let _ = child.kill();
                let _ = child.wait();
                *failed.lock().unwrap_or_else(|e| e.into_inner()) = Some(error);
                return;
            }
        }
        let stderr = child.stderr.take();
        let reader = std::thread::spawn(move || {
            let mut text = String::new();
            if let Some(stderr) = stderr {
                let _ = stderr.take(16_000).read_to_string(&mut text);
            }
            text
        });
        let started = Instant::now();
        let _ = child.wait();
        let ended = tree.lock().unwrap_or_else(|e| e.into_inner()).take();
        drop(ended);
        let said = reader.join().unwrap_or_default();
        if closed.load(Ordering::SeqCst) {
            return;
        }
        failures = if started.elapsed() < Duration::from_secs(20) {
            failures + 1
        } else {
            0
        };
        if failures >= GIVE_UP_AFTER {
            let said: String = said.trim().chars().take(400).collect();
            *failed.lock().unwrap_or_else(|e| e.into_inner()) = Some(if said.is_empty() {
                "The connection to the codespace keeps closing.".into()
            } else {
                format!("The connection to the codespace keeps closing: {said}")
            });
            return;
        }
        let until = Instant::now() + restart_delay(failures);
        while Instant::now() < until {
            if closed.load(Ordering::SeqCst) {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

/// The local agent and viewer ports of the computer's forward, starting the
/// forward when it is not running.
fn forward(computer: &Computer, codespace: &str) -> Result<(u16, u16), String> {
    let (agent, viewer, failed) = {
        let mut map = forwards().lock().map_err(|e| e.to_string())?;
        let reusable = map.get(&computer.id).is_some_and(|existing| {
            existing.codespace == codespace
                && !existing.closed.load(Ordering::SeqCst)
                && existing.failed.lock().map(|f| f.is_none()).unwrap_or(false)
        });
        if reusable {
            let existing = &map[&computer.id];
            return Ok((existing.agent, existing.viewer));
        }
        if let Some(old) = map.remove(&computer.id) {
            end(old);
        }
        let (agent, viewer) = free_ports()?;
        let entry = Forward {
            codespace: codespace.into(),
            agent,
            viewer,
            closed: Arc::new(AtomicBool::new(false)),
            failed: Arc::new(Mutex::new(None)),
            tree: Arc::new(Mutex::new(None)),
        };
        let (name, closed, failed, tree) = (
            codespace.to_owned(),
            entry.closed.clone(),
            entry.failed.clone(),
            entry.tree.clone(),
        );
        let failed_view = entry.failed.clone();
        std::thread::Builder::new()
            .name("codespace-forward".into())
            .spawn(move || supervise(name, agent, viewer, closed, failed, tree))
            .map_err(|e| e.to_string())?;
        map.insert(computer.id.clone(), entry);
        (agent, viewer, failed_view)
    };
    let deadline = Instant::now() + FORWARD_WAIT;
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, agent));
    loop {
        if let Some(error) = failed.lock().map_err(|e| e.to_string())?.clone() {
            close_forward(&computer.id);
            return Err(error);
        }
        if TcpStream::connect_timeout(&address, Duration::from_millis(500)).is_ok() {
            return Ok((agent, viewer));
        }
        if Instant::now() >= deadline {
            close_forward(&computer.id);
            return Err("The GitHub CLI did not open a connection to the codespace.".into());
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

fn end(forward: Forward) {
    forward.closed.store(true, Ordering::SeqCst);
    let tree = forward
        .tree
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(tree) = tree {
        tree.terminate();
    }
}

fn close_forward(computer: &str) {
    let removed = forwards()
        .lock()
        .ok()
        .and_then(|mut map| map.remove(computer));
    if let Some(forward) = removed {
        end(forward);
    }
}

fn agent_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}")
}

/// The agent over the computer's forward. Each call makes sure the forward
/// runs, so a forward that was given up or closed opens again on use.
struct Forwarded {
    computer: Computer,
    codespace: String,
    token: String,
    inner: Option<(u16, Box<dyn Transport>)>,
}

impl Transport for Forwarded {
    fn call(
        &mut self,
        payload: &Value,
        timeout: Duration,
        canceled: &AtomicBool,
    ) -> Result<Value, AgentError> {
        let (agent, _) = forward(&self.computer, &self.codespace)?;
        if self.inner.as_ref().map(|(port, _)| *port) != Some(agent) {
            self.inner = Some((
                agent,
                remote::http(agent_url(agent), self.token.clone(), Vec::new()),
            ));
        }
        let (_, transport) = self.inner.as_mut().expect("set above");
        transport.call(payload, timeout, canceled)
    }
}

// ---- the provider ----

/// Waits for GitHub to report the codespace available, starting it when it
/// is stopped.
fn wait_available(token: &str, name: &str, progress: &dyn Fn(&str)) -> Result<(), String> {
    let deadline = Instant::now() + AVAILABLE_WAIT;
    let mut asked = false;
    loop {
        let state = codespace_state(token, name)?.ok_or(
            "GitHub removed the codespace while it was starting. Start the computer again.",
        )?;
        match state.as_str() {
            "Available" => return Ok(()),
            "Shutdown" | "Archived" if !asked => {
                progress("Starting the codespace");
                let (status, body) = api(
                    token,
                    reqwest::Method::POST,
                    &format!("/user/codespaces/{name}/start"),
                    None,
                )?;
                // 409: it is already starting.
                if !(200..300).contains(&status) && status != 409 {
                    return Err(api_error(status, &body, None));
                }
                asked = true;
            }
            "Failed" | "Unavailable" => {
                return Err(
                    "GitHub could not start the codespace. Try again, or delete the computer and create it again."
                        .into(),
                )
            }
            "ShuttingDown" => progress("Waiting for the codespace to finish stopping"),
            _ => progress("Waiting for GitHub to start the codespace"),
        }
        if Instant::now() >= deadline {
            return Err(
                "GitHub is taking too long to start the codespace. Try again later.".into(),
            );
        }
        std::thread::sleep(Duration::from_secs(3));
    }
}

/// The codespace in a `GET /user/codespaces` answer that was made for this
/// computer from this repository, by its display name.
pub(crate) fn made_for(body: &Value, computer: &Computer, repository: &str) -> Option<String> {
    let display = display_name(computer);
    body["codespaces"].as_array()?.iter().find(|codespace| {
        codespace["display_name"].as_str() == Some(display.as_str())
            && codespace["repository"]["full_name"]
                .as_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(repository))
            && codespace["state"].as_str() != Some("Deleted")
    })?["name"]
        .as_str()
        .map(str::to_owned)
}

/// A codespace already made for this computer whose creation answer never
/// arrived, such as when the connection dropped after GitHub created it.
fn created_earlier(token: &str, computer: &Computer, repository: &str) -> Option<String> {
    let (status, body) = api(
        token,
        reqwest::Method::GET,
        "/user/codespaces?per_page=100",
        None,
    )
    .ok()?;
    (200..300)
        .contains(&status)
        .then(|| made_for(&body, computer, repository))
        .flatten()
}

fn create(token: &str, root: &Path, computer: &Computer) -> Result<String, String> {
    let repository = computer
        .settings
        .repository
        .as_deref()
        .ok_or("Choose the repository this computer's codespace is made from.")?;
    if let Some(name) = created_earlier(token, computer, repository) {
        remember(root, computer, Some(&name))?;
        return Ok(name);
    }
    check_machine(token, repository, machine(&computer.settings))?;
    let answer = api(
        token,
        reqwest::Method::POST,
        &format!("/repos/{repository}/codespaces"),
        Some(create_body(computer, retention_minutes())),
    );
    let (status, body) = match answer {
        Ok((status, body)) if status < 500 => (status, body),
        // GitHub may have created it before the answer was lost.
        failed => match created_earlier(token, computer, repository) {
            Some(name) => {
                remember(root, computer, Some(&name))?;
                return Ok(name);
            }
            None => failed?,
        },
    };
    if !(200..300).contains(&status) {
        return Err(api_error(status, &body, Some(repository)));
    }
    let name = body["name"]
        .as_str()
        .ok_or("GitHub did not return the codespace.")?;
    remember(root, computer, Some(name))?;
    Ok(name.to_owned())
}

impl Provider for Codespaces {
    fn label(&self) -> &'static str {
        INFO.label
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            stop: true,
            idle_stop: true,
            viewer: true,
            resources: SIZES,
        }
    }

    fn check(&self, _: &Path, _: Option<&str>) -> Result<(), String> {
        connected()
    }

    fn prepare(
        &self,
        _: &Path,
        settings: &mut ComputerSettings,
        project: Option<&Path>,
    ) -> Result<(), String> {
        let repository = match settings.repository.as_deref() {
            Some(chosen) => repository_name(chosen.trim_end_matches(".git"))
                .ok_or("Choose a repository as owner/name.")?,
            None => match project {
                Some(folder) => project_repository(folder)?,
                None => {
                    return Err(
                        "Choose the repository this computer's codespace is made from.".into(),
                    )
                }
            },
        };
        connected()?;
        check_machine(&token_for_use()?, &repository, machine(settings))?;
        settings.repository = Some(repository);
        Ok(())
    }

    fn close(&self, _: &Path, computer: &Computer) {
        close_forward(&computer.id);
    }

    fn available(&self, _: &Path, _: &Computer) -> Result<(), String> {
        connected()
    }

    fn state(&self, root: &Path, computer: &Computer) -> Result<MachineState, String> {
        let Some(name) = codespace(root, computer) else {
            return Ok(MachineState::Missing);
        };
        Ok(state_for(
            codespace_state(&token_for_use()?, &name)?.as_deref(),
        ))
    }

    fn start(
        &self,
        root: &Path,
        computer: &Computer,
        progress: &dyn Fn(&str),
    ) -> Result<(), String> {
        let token = token_for_use()?;
        let secret = secret(root, computer)?;
        let existing = match codespace(root, computer) {
            Some(name) => codespace_state(&token, &name)?.map(|_| name),
            None => None,
        };
        let name = match existing {
            Some(name) => name,
            None => {
                progress("Creating the codespace on GitHub");
                create(&token, root, computer)?
            }
        };
        wait_available(&token, &name, progress)?;
        progress("Setting the computer up in the codespace");
        setup(&name, &secret, progress)?;
        progress("Connecting to the computer's agent");
        let deadline = Instant::now() + AGENT_WAIT;
        loop {
            let answered = forward(computer, &name).and_then(|(agent, _)| {
                remote::block(remote::hello(&agent_url(agent), &secret.token))
            });
            match answered {
                Ok(_) => return Ok(()),
                Err(error) if Instant::now() >= deadline => {
                    return Err(format!(
                        "The codespace started but the computer's agent did not answer: {error}"
                    ))
                }
                Err(_) => std::thread::sleep(Duration::from_secs(2)),
            }
        }
    }

    fn stop(&self, root: &Path, computer: &Computer) -> Result<(), String> {
        close_forward(&computer.id);
        let Some(name) = codespace(root, computer) else {
            return Ok(());
        };
        let (status, body) = api(
            &token_for_use()?,
            reqwest::Method::POST,
            &format!("/user/codespaces/{name}/stop"),
            None,
        )?;
        match status {
            200..=299 | 404 => Ok(()),
            _ => Err(api_error(status, &body, None)),
        }
    }

    fn delete(&self, root: &Path, computer: &Computer) -> Result<(), String> {
        close_forward(&computer.id);
        if let Some(name) = codespace(root, computer) {
            let (status, body) = api(
                &token_for_use()?,
                reqwest::Method::DELETE,
                &format!("/user/codespaces/{name}"),
                None,
            )?;
            if !(200..300).contains(&status) && status != 404 {
                return Err(api_error(status, &body, None));
            }
        }
        remember(root, computer, None)?;
        let _ = account_storage::remove(&secret_path(root, &computer.id));
        Ok(())
    }

    fn transport(&self, root: &Path, computer: &Computer) -> Result<Box<dyn Transport>, String> {
        let codespace =
            codespace(root, computer).ok_or("This codespace computer has not started yet.")?;
        Ok(Box::new(Forwarded {
            computer: computer.clone(),
            codespace,
            token: secret(root, computer)?.token,
            inner: None,
        }))
    }

    fn viewer(
        &self,
        root: &Path,
        computer: &Computer,
        interactive: bool,
    ) -> Result<Option<String>, String> {
        let codespace =
            codespace(root, computer).ok_or("This codespace computer has not started yet.")?;
        let (_, viewer) = forward(computer, &codespace)?;
        Ok(Some(super::docker::viewer_url(
            viewer,
            interactive,
            &secret(root, computer)?.vnc_password,
        )))
    }

    fn devtools(&self, _: &Path, _: &Computer) -> Option<String> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
            .clone()
            .unwrap()
            .contains("gh auth refresh -h github.com -s codespace"));
        // An operation refused for it carries the command once.
        assert_eq!(problem(&missing).matches(ADD_SCOPE).count(), 1);
        let none = connection(200, Some(""), &body);
        assert_eq!(none.command.as_deref(), Some(ADD_SCOPE));
        let not_signed_in = Connection {
            detail: Some("The GitHub CLI is not signed in to github.com.".into()),
            command: Some(SIGN_IN.into()),
            ..Default::default()
        };
        assert_eq!(
            problem(&not_signed_in),
            "The GitHub CLI is not signed in to github.com. Run gh auth login -h github.com -s codespace in a terminal."
        );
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
        assert!(Codespaces.chooses_repository());
        assert!(INFO.creates_computers);
    }

    #[test]
    fn github_remotes_name_their_repository() {
        for remote in [
            "https://github.com/Ghosts/job-hunting-resources.git",
            "https://github.com/Ghosts/job-hunting-resources",
            "https://github.com/Ghosts/job-hunting-resources/",
            "http://github.com/Ghosts/job-hunting-resources.git",
            "https://user@github.com/Ghosts/job-hunting-resources.git",
            "git@github.com:Ghosts/job-hunting-resources.git",
            "git@github.com:Ghosts/job-hunting-resources",
            "ssh://git@github.com/Ghosts/job-hunting-resources.git",
            "ssh://git@ssh.github.com:443/Ghosts/job-hunting-resources.git",
            "git://github.com/Ghosts/job-hunting-resources.git",
            "  https://GitHub.com/Ghosts/job-hunting-resources.git\n",
        ] {
            assert_eq!(
                remote_repository(remote).as_deref(),
                Ok("Ghosts/job-hunting-resources"),
                "{remote}"
            );
        }
        assert_eq!(
            remote_repository("git@github.com:acme/site.github.io.git").as_deref(),
            Ok("acme/site.github.io")
        );
    }

    #[test]
    fn other_remotes_are_refused_plainly() {
        assert_eq!(
            remote_repository("git@gitlab.com:acme/app.git").unwrap_err(),
            "This project's origin is on gitlab.com, not GitHub. Codespaces are made from a repository on github.com."
        );
        assert!(remote_repository("https://github.example.com/acme/app.git")
            .unwrap_err()
            .contains("github.example.com, not GitHub"));
        for unreadable in ["/Users/me/repos/app.git", "file:///srv/app.git", "app", ""] {
            assert!(remote_repository(unreadable).is_err(), "{unreadable}");
        }
        for incomplete in [
            "https://github.com/acme",
            "https://github.com/acme/app/extra",
            "git@github.com:acme/..",
            "https://github.com/-acme/app",
        ] {
            assert!(
                remote_repository(incomplete)
                    .unwrap_err()
                    .contains("does not name a GitHub repository"),
                "{incomplete}"
            );
        }
    }

    #[test]
    fn chosen_repositories_are_owner_and_name() {
        assert_eq!(
            repository_name(" octo-cat/hello_world.js ").as_deref(),
            Some("octo-cat/hello_world.js")
        );
        for invalid in ["octocat", "octo cat/x", "a/b/c", "/x", "x/", "a/b;rm"] {
            assert_eq!(repository_name(invalid), None, "{invalid}");
        }
    }

    #[test]
    fn a_project_without_a_github_origin_is_refused() {
        let folder =
            std::env::temp_dir().join(format!("jackalope-codespaces-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(&folder)
                .args(args)
                .output()
                .unwrap()
        };
        git(&["init", "-q"]);
        assert!(project_repository(&folder)
            .unwrap_err()
            .contains("no origin remote"));
        git(&["remote", "add", "origin", "git@bitbucket.org:acme/app.git"]);
        assert!(project_repository(&folder)
            .unwrap_err()
            .contains("bitbucket.org, not GitHub"));
        git(&[
            "remote",
            "set-url",
            "origin",
            "https://github.com/acme/app.git",
        ]);
        assert_eq!(project_repository(&folder).as_deref(), Ok("acme/app"));
        let _ = std::fs::remove_dir_all(&folder);
    }

    fn computer() -> Computer {
        Computer {
            id: "c1".into(),
            name: "Scout computer".into(),
            owner_kind: "bot".into(),
            owner_id: "b".into(),
            provider: super::super::CODESPACES.into(),
            machine_id: None,
            decisions: String::new(),
            created_at: String::new(),
            last_used_at: None,
            settings: ComputerSettings {
                repository: Some("acme/app".into()),
                ..Default::default()
            },
        }
    }

    #[test]
    fn codespaces_are_created_with_the_size_idle_timeout_and_retention() {
        let mut computer = computer();
        let body = create_body(&computer, RETENTION_MINUTES);
        assert_eq!(
            body,
            json!({"machine": "basicLinux32gb", "idle_timeout_minutes": 10,
                "retention_period_minutes": 43_200, "display_name": "jackalope-scout-computer-c1"})
        );
        computer.settings.size = Some("standardLinux32gb".into());
        computer.settings.idle_stop_minutes = 0;
        computer.name = "A computer whose name is longer than GitHub allows".into();
        let body = create_body(&computer, 60);
        assert_eq!(body["machine"], "standardLinux32gb");
        assert_eq!(body["idle_timeout_minutes"], 240);
        assert_eq!(body["retention_period_minutes"], 60);
        assert!(body["display_name"].as_str().unwrap().chars().count() <= 48);
        computer.id = "0123456789abcdef".into();
        computer.name = "Web App: agents!".into();
        assert_eq!(display_name(&computer), "jackalope-web-app-agents-01234567");
        computer.name = "日本".into();
        assert_eq!(display_name(&computer), "jackalope-01234567");
        computer.name = "a ".repeat(40);
        let long = display_name(&computer);
        assert!(long.len() <= 48 && long.ends_with("a-01234567"), "{long}");
    }

    #[test]
    fn a_codespace_whose_creation_answer_was_lost_is_found_again() {
        let computer = computer();
        let display = display_name(&computer);
        let listed = |display: &str, repository: &str, state: &str| {
            json!({"codespaces": [
                {"name": "other-1", "display_name": "jackalope-other-c2",
                    "repository": {"full_name": "acme/app"}, "state": "Available"},
                {"name": "mine-1", "display_name": display,
                    "repository": {"full_name": repository}, "state": state},
            ]})
        };
        assert_eq!(
            made_for(
                &listed(&display, "Acme/App", "Provisioning"),
                &computer,
                "acme/app"
            )
            .as_deref(),
            Some("mine-1")
        );
        assert_eq!(
            made_for(
                &listed(&display, "acme/other", "Available"),
                &computer,
                "acme/app"
            ),
            None
        );
        assert_eq!(
            made_for(
                &listed(&display, "acme/app", "Deleted"),
                &computer,
                "acme/app"
            ),
            None
        );
        assert_eq!(made_for(&Value::Null, &computer, "acme/app"), None);
    }

    #[test]
    fn sizes_map_to_machine_types() {
        let mut settings = ComputerSettings::default();
        assert_eq!(machine(&settings).id, "basicLinux32gb");
        assert_eq!(INFO.default_size, Some(machine(&settings).id));
        settings.size = Some("premiumLinux".into());
        assert_eq!(machine(&settings).cpus, 8);
        settings.size = Some("unknown".into());
        assert_eq!(machine(&settings).id, "basicLinux32gb");
        assert_eq!(idle_timeout(1), 5);
        assert_eq!(idle_timeout(60), 60);
        assert_eq!(idle_timeout(10_000), 240);
    }

    #[test]
    fn machine_types_github_does_not_offer_are_named() {
        let offered =
            json!({"machines": [{"name": "basicLinux32gb"}, {"name": "standardLinux32gb"}]});
        assert!(machine_allowed(&offered, &SIZES[1], "acme/app").is_ok());
        assert_eq!(
            machine_allowed(&offered, &SIZES[2], "acme/app").unwrap_err(),
            "GitHub does not offer 8 cores · 32 GB for acme/app. Choose 2 cores · 8 GB or 4 cores · 16 GB."
        );
        assert_eq!(
            machine_allowed(&json!({"machines": []}), &SIZES[0], "acme/app").unwrap_err(),
            "GitHub offers no codespace machine for acme/app."
        );
    }

    #[test]
    fn codespace_states_map_to_machine_states() {
        assert_eq!(state_for(None), MachineState::Missing);
        assert_eq!(state_for(Some("Deleted")), MachineState::Missing);
        assert_eq!(state_for(Some("Available")), MachineState::Running);
        for stopped in [
            "Shutdown",
            "ShuttingDown",
            "Starting",
            "Queued",
            "Provisioning",
            "Archived",
            "Failed",
        ] {
            assert_eq!(state_for(Some(stopped)), MachineState::Stopped, "{stopped}");
        }
    }

    #[test]
    fn githubs_refusals_read_plainly() {
        let repository = Some("acme/app");
        assert!(api_error(401, &json!({}), None).contains(SIGN_IN));
        assert!(api_error(
            403,
            &json!({"message": "You've reached your spending limit for Codespaces"}),
            repository
        )
        .contains("spending limit"));
        assert!(api_error(402, &json!({}), repository).contains("spending limit"));
        assert!(api_error(
            403,
            &json!({"message": "Codespaces are disabled for this organization"}),
            repository
        )
        .contains("Codespaces are turned off for acme/app"));
        assert!(api_error(
            403,
            &json!({"message": "This user is not allowed to create codespaces for this repository"}),
            repository
        )
        .contains("turned off"));
        assert!(api_error(
            400,
            &json!({"message": "Machine type premiumLinux is not allowed"}),
            repository
        )
        .contains("does not allow that machine type for acme/app"));
        assert!(api_error(
            403,
            &json!({"message": "Requires the codespace OAuth scope"}),
            repository
        )
        .contains(ADD_SCOPE));
        assert_eq!(
            api_error(404, &json!({"message": "Not Found"}), repository),
            "GitHub cannot find acme/app, or your GitHub CLI sign-in cannot see it."
        );
        assert_eq!(
            api_error(500, &json!({"message": "boom"}), None),
            "GitHub returned 500: boom"
        );
        assert_eq!(api_error(500, &Value::Null, None), "GitHub returned 500.");
    }

    #[test]
    fn repositories_list_what_github_returned() {
        let body = json!([
            {"full_name": "acme/app", "private": true, "description": "The app", "pushed_at": "2026-12-01T00:00:00Z"},
            {"full_name": "octocat/hello", "private": false, "description": null},
            {"name": "no-full-name"}
        ]);
        let repositories = repositories_from(&body);
        assert_eq!(repositories.len(), 2);
        assert_eq!(repositories[0].name, "acme/app");
        assert!(repositories[0].private);
        assert_eq!(repositories[1].description, None);
        assert!(repositories_from(&Value::Null).is_empty());
    }

    #[test]
    fn commands_keep_secrets_out_of_their_arguments() {
        assert_eq!(
            ssh_args("probe-abc"),
            ["codespace", "ssh", "-c", "probe-abc", "--", "bash", "-s"]
        );
        assert_eq!(
            forward_args("probe-abc", 50_001, 50_002),
            [
                "codespace",
                "ports",
                "forward",
                "8765:50001",
                "6080:50002",
                "-c",
                "probe-abc"
            ]
        );
        let (agent, viewer) = free_ports().unwrap();
        assert_ne!(agent, viewer);
        assert_eq!(restart_delay(0), Duration::from_secs(1));
        assert_eq!(restart_delay(3), Duration::from_secs(8));
        assert_eq!(restart_delay(9), Duration::from_secs(30));
    }

    #[test]
    fn the_setup_script_runs_the_image_with_its_secrets_from_a_private_file() {
        let env = environment("t".repeat(64).as_str(), "v1234567");
        let script = setup_script("ghcr.io/x/y:1-abc", &env, "Q09OVEVYVA==");
        assert!(script.contains("image='ghcr.io/x/y:1-abc'"));
        assert!(script.contains(&format!("<<'JACKALOPE_ENV'\n{env}JACKALOPE_ENV\n")));
        assert!(script.contains("(umask 077 && cat > \"$HOME/.jackalope/computer.env\""));
        assert!(script.contains("-p 127.0.0.1:8765:8765 -p 127.0.0.1:6080:6080"));
        assert!(script.contains("--env-file \"$HOME/.jackalope/computer.env\""));
        assert!(script.contains("-v jackalope-computer-home:/home/bot"));
        assert!(script.contains("--restart unless-stopped"));
        // A published image is pulled first, and the build is the fallback.
        assert!(script.find("docker pull").unwrap() < script.find("docker build").unwrap());
        assert!(script.contains("docker build -q -t \"$image\""));
        assert!(script.contains("Q09OVEVYVA==\nJACKALOPE_CONTEXT"));
        // New secrets or a new image make a new container.
        let other = setup_script("ghcr.io/x/y:1-abc", &environment("u", "v"), "");
        let label = |text: &str| {
            text.lines()
                .find(|line| line.starts_with("want="))
                .unwrap()
                .to_owned()
        };
        assert_ne!(label(&script), label(&other));
        assert!(!label(&script).contains("tttt"));
    }

    #[cfg(unix)]
    #[test]
    fn the_setup_script_is_valid_shell() {
        let folder =
            std::env::temp_dir().join(format!("jackalope-codespaces-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join("setup.sh");
        std::fs::write(
            &path,
            setup_script("ghcr.io/x/y:1-abc", &environment("t", "v"), "QQ=="),
        )
        .unwrap();
        let checked = std::process::Command::new("bash")
            .arg("-n")
            .arg(&path)
            .output()
            .unwrap();
        assert!(
            checked.status.success(),
            "{}",
            String::from_utf8_lossy(&checked.stderr)
        );
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// The `gh codespace ports forward` processes for a codespace still running.
    fn forward_processes(codespace: &str) -> usize {
        let output = std::process::Command::new("pgrep")
            .args(["-f", &format!("codespace ports forward .* -c {codespace}")])
            .output()
            .unwrap();
        String::from_utf8_lossy(&output.stdout).lines().count()
    }

    /// Creates a codespace on the signed-in account from a small public
    /// repository, reaches its agent over the forward, stops and starts it, and
    /// always deletes it.
    #[test]
    #[ignore = "Creates a real codespace on the GitHub CLI's account; set JACKALOPE_CODESPACES_LIVE=1"]
    fn live_codespace_round_trip() {
        if std::env::var("JACKALOPE_CODESPACES_LIVE").as_deref() != Ok("1") {
            eprintln!("Set JACKALOPE_CODESPACES_LIVE=1 to create a real codespace.");
            return;
        }
        use std::sync::atomic::AtomicBool;
        let root = std::env::temp_dir().join(format!(
            "jackalope-codespaces-live-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&root).unwrap();
        let mut computer = computer();
        computer.id = format!("live{}", uuid::Uuid::new_v4().simple());
        computer.name = "Live test".into();
        computer.settings.repository = Some("Ghosts/job-hunting-resources".into());
        computer.settings.size = Some("basicLinux32gb".into());
        let provider = Codespaces;
        let begun = Instant::now();
        let mut timings: Vec<(String, Duration)> = Vec::new();
        let mut mark = |label: &str, since: &mut Instant| {
            timings.push((label.into(), since.elapsed()));
            println!("{label}: {:.1}s", since.elapsed().as_secs_f64());
            *since = Instant::now();
        };
        let result =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<(), String> {
                let mut since = Instant::now();
                let mut settings = computer.settings.clone();
                provider.prepare(&root, &mut settings, None)?;
                if settings.repository.as_deref() != Some("Ghosts/job-hunting-resources") {
                    return Err("prepare changed the repository".into());
                }
                mark("prepare (sign-in and machine types)", &mut since);
                provider.start(&root, &computer, &|line| println!("  {line}"))?;
                mark("create, set up and first hello", &mut since);
                if provider.state(&root, &computer)? != MachineState::Running {
                    return Err("not running after start".into());
                }
                let canceled = AtomicBool::new(false);
                let call = |payload: Value| {
                    super::super::call(
                        &root,
                        &computer,
                        payload,
                        Duration::from_secs(60),
                        &canceled,
                    )
                };
                let hello = call(json!({"action": "hello"}))?;
                if hello["protocol"] != 1 {
                    return Err(format!("unexpected hello: {hello}"));
                }
                let exec = call(json!({"action": "exec",
                "command": "uname -m && id -un && echo kept > ~/kept", "timeout_ms": 10000}))?;
                println!("  exec: {}", exec["stdout"]);
                if exec["stdout"]
                    .as_str()
                    .unwrap_or("")
                    .lines()
                    .collect::<Vec<_>>()
                    != ["x86_64", "bot"]
                {
                    return Err(format!("unexpected exec answer: {exec}"));
                }
                mark("agent calls over the forward", &mut since);
                let viewer = provider
                    .viewer(&root, &computer, false)?
                    .ok_or("no viewer address")?;
                let page = remote::block(async {
                    http::client(Duration::from_secs(20))?
                        .get(viewer.split('#').next().unwrap_or_default())
                        .send()
                        .await
                        .map_err(|e| e.to_string())?
                        .text()
                        .await
                        .map_err(|e| e.to_string())
                })?;
                if !page.contains("noVNC") {
                    return Err("the viewer address did not serve noVNC".into());
                }
                mark("viewer page over the forward", &mut since);
                let name = codespace(&root, &computer).ok_or("no codespace saved")?;
                super::super::usage::release_connections(&root, &computer);
                if forward_processes(&name) != 0 {
                    return Err("a port forward outlived close".into());
                }
                provider.stop(&root, &computer)?;
                let token = token_for_use()?;
                let deadline = Instant::now() + Duration::from_secs(300);
                while codespace_state(&token, &name)?.as_deref() != Some("Shutdown") {
                    if Instant::now() > deadline {
                        return Err("the codespace did not stop".into());
                    }
                    std::thread::sleep(Duration::from_secs(3));
                }
                if provider.state(&root, &computer)? != MachineState::Stopped {
                    return Err("not stopped after stop".into());
                }
                mark("stop until Shutdown", &mut since);
                provider.start(&root, &computer, &|line| println!("  {line}"))?;
                mark("start again and hello", &mut since);
                let kept = call(json!({"action": "exec", "command": "cat ~/kept"}))?;
                if kept["stdout"].as_str().unwrap_or("").trim() != "kept" {
                    return Err(format!("the home folder was not kept: {kept}"));
                }
                mark("agent call after restart", &mut since);
                Ok(())
            }));
        let name = codespace(&root, &computer);
        super::super::usage::release_connections(&root, &computer);
        let mut since = Instant::now();
        let deleted = provider.delete(&root, &computer);
        mark("delete", &mut since);
        if let Some(name) = &name {
            assert_eq!(forward_processes(name), 0, "no gh forward is left running");
            let left = codespace_state(&token_for_use().unwrap(), name).unwrap();
            assert!(
                matches!(left.as_deref(), None | Some("Deleted")),
                "the codespace {name} is left: {left:?}"
            );
        }
        println!("total: {:.1}s", begun.elapsed().as_secs_f64());
        let _ = std::fs::remove_dir_all(&root);
        deleted.unwrap();
        match result {
            Ok(outcome) => outcome.unwrap(),
            Err(panic) => std::panic::resume_unwind(panic),
        }
    }

    #[test]
    fn setup_failures_say_what_to_do() {
        assert!(setup_error(Some(NO_DOCKER), "").contains("docker-in-docker"));
        assert_eq!(
            setup_error(Some(BUILD_FAILED), "step 1\n\nE: Unable to locate package\n"),
            "The computer image could not be built in the codespace: step 1\nE: Unable to locate package"
        );
        assert_eq!(
            setup_error(Some(255), "connection closed\n"),
            "Jackalope could not set the computer up in the codespace: connection closed"
        );
        assert_eq!(
            setup_error(None, ""),
            "Jackalope could not set the computer up in the codespace."
        );
    }
}
