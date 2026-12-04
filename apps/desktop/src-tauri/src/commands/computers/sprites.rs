//! The `fly-sprites` provider: Sprites on the person's own Sprites organization.
//!
//! The person pastes a Sprites organization token, created at sprites.dev. It
//! is a different credential from a Fly.io token, which Sprites refuses; one
//! pasted by mistake is recognised before anything is sent. The token is
//! checked with `GET /v1/sprites` and kept in protected storage with the
//! organization's name from that answer.
//!
//! Each computer is one Sprite, `jackalope-<name>-<id>`, created with a public
//! URL. Sprites have no Docker, so the first start installs the agent with
//! [`super::linux::script`] over the Sprites API: the secrets go to a root-only
//! file with `fs/write` (never into a request address), and the install runs
//! detached under a Tasks API hold that keeps the Sprite awake until it ends.
//! The agent then runs as the Sprites service `jackalope` with `http_port`
//! 8765, so the Sprite's URL routes to it and a request wakes the Sprite and
//! starts the service. The URL is public because Sprites' own URL
//! authentication takes the `Authorization` header the agent's pairing secret
//! needs; the agent refuses every request without that secret, as on a cloud
//! machine. The Sprites proxy reaches the service over the Sprite's network,
//! so the agent listens on all of the Sprite's addresses; nothing else routes
//! to the Sprite from outside.
//!
//! A Sprite pauses by itself about 30 seconds after its last use and costs
//! only its storage while paused, so there is no Stop and no idle stop. A warm
//! Sprite keeps its processes and resumes in under a second, so it counts as
//! running; a cold one restarts its service on the next request, so it counts
//! as stopped and starts again before agent work. The Sprite URL serves one
//! port, so there is no viewer.

use super::{
    accounts::{
        self, Account, Connect, Connection, Info, ProviderView, TokenField, TokenRefusal, Usage,
    },
    linux, remote, Capabilities, Computer, MachineState, Provider, Transport,
};
use crate::commands::{account_storage, http};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest as _, Sha256};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const API: &str = "https://api.sprites.dev/v1";
/// The Sprites service that runs the agent.
const SERVICE: &str = "jackalope";
const SETUP: &str = "/opt/jackalope/setup.sh";
/// Root-only; holds the secrets until the install reads and removes it.
const INSTALL_ENV: &str = "/etc/jackalope/install.env";
const INSTALLER: &str = "/opt/jackalope/sprite-install.sh";
const INSTALL_LOG: &str = "/var/log/jackalope-install.log";
const INSTALL_EXIT: &str = "/var/log/jackalope-install.exit";
const SERVICE_LOG: &str = "/.sprite/logs/services/jackalope.log";
/// The packages, Chrome and the agent CLIs take minutes on a new Sprite.
const INSTALL_WAIT: Duration = Duration::from_secs(25 * 60);
const BOOT_WAIT: Duration = Duration::from_secs(3 * 60);

/// List prices, applied to the usage Sprites reports.
const CPU_HOUR_USD: f64 = 0.0385;
const MEMORY_GB_HOUR_USD: f64 = 0.021875;
const HOT_STORAGE_GB_HOUR_USD: f64 = 0.000683;
const STORAGE_GB_HOUR_USD: f64 = 0.000027;

static INFO: Info = Info {
    id: super::SPRITES,
    label: "Fly.io Sprites",
    connect: Connect::Token,
    pitch: "Linux machines with 8 vCPUs on your own Sprites organization that sleep seconds after use and wake on the next request.",
    pricing: "$0.0385 per CPU-hour + $0.022 per GB-hour of memory while active · asleep: storage only",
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
    creates_computers: true,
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

#[cfg(test)]
fn is_fly_token(token: &str) -> bool {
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

fn text(value: &Value) -> Option<&str> {
    value
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
}

/// Sprites' error body in the person's terms.
fn api_error(status: u16, body: &Value) -> String {
    let code = text(&body["code"]).or(text(&body["error"])).unwrap_or("");
    let message = text(&body["message"])
        .or(text(&body["detail"]))
        .or(text(&body["error"]))
        .or(text(&body["error"]["message"]))
        .unwrap_or("");
    let detail: String = message.chars().take(300).collect();
    let retry = body["retry_after_seconds"].as_u64();
    let again = |seconds: u64| {
        if seconds < 120 {
            format!("Try again in {seconds} seconds.")
        } else {
            format!("Try again in {} minutes.", seconds.div_ceil(60))
        }
    };
    match (status, code) {
        (_, "concurrent_sprite_limit_exceeded") => format!(
            "Your Sprites organization already runs as many Sprites as its plan allows{}. Wait for one to go to sleep, or raise the limit at sprites.dev.",
            body["limit"].as_u64().map(|limit| format!(" ({limit})")).unwrap_or_default()
        ),
        (_, "sprite_creation_rate_limited") => format!(
            "Sprites are being created faster than your Sprites plan allows. {}",
            again(retry.unwrap_or(60))
        ),
        (401 | 403, _) if detail.is_empty() => "Sprites did not accept this token.".into(),
        (401 | 403, _) => format!(
            "Sprites did not accept this token: {detail}. Use a Sprites token from sprites.dev, not a Fly.io token."
        ),
        // Billing and plan problems: Sprites' own text says what to do and where.
        (402, _) if !detail.is_empty() => detail,
        _ => match (retry, detail.is_empty()) {
            (Some(seconds), false) => format!("The Sprite could not start: {detail}. {}", again(seconds)),
            (Some(seconds), true) => format!("The Sprite could not start. {}", again(seconds)),
            (None, true) => format!("Sprites returned {status}."),
            (None, false) => format!("Sprites returned {status}: {detail}"),
        },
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

// ---- requests ----

enum Body {
    None,
    Json(Value),
    Bytes(Vec<u8>),
}

/// One Sprites API request: its status and raw body.
async fn send(
    token: &str,
    method: reqwest::Method,
    path: &str,
    query: &[(&str, &str)],
    body: Body,
    timeout: Duration,
) -> Result<(u16, Vec<u8>), String> {
    let url = reqwest::Url::parse_with_params(&format!("{API}{path}"), query)
        .map_err(|e| e.to_string())?;
    let mut request = http::client(timeout)?
        .request(method, url)
        .bearer_auth(token);
    request = match body {
        Body::None => request,
        Body::Json(value) => request.json(&value),
        Body::Bytes(bytes) => request
            .header("Content-Type", "application/octet-stream")
            .body(bytes),
    };
    let response = request
        .send()
        .await
        .map_err(|e| format!("Sprites did not answer: {}", e.without_url()))?;
    let status = response.status().as_u16();
    let bytes = response
        .bytes()
        .await
        .map_err(|e| format!("Sprites did not answer: {}", e.without_url()))?;
    Ok((status, bytes.to_vec()))
}

/// A request whose answer is JSON. `Ok(None)` is a 404.
fn call(
    token: &str,
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
) -> Result<Option<Value>, String> {
    let body = body.map_or(Body::None, Body::Json);
    let (status, bytes) = remote::block(send(
        token,
        method,
        path,
        &[],
        body,
        Duration::from_secs(120),
    ))?;
    answer(status, &bytes)
}

fn answer(status: u16, bytes: &[u8]) -> Result<Option<Value>, String> {
    let body: Value = serde_json::from_slice(bytes).unwrap_or(Value::Null);
    match status {
        404 => Ok(None),
        200..=299 => Ok(Some(body)),
        _ => Err(api_error(status, &body)),
    }
}

/// A file on the Sprite; `None` when it does not exist.
fn read_file(token: &str, sprite: &str, path: &str) -> Result<Option<Vec<u8>>, String> {
    let (status, bytes) = remote::block(send(
        token,
        reqwest::Method::GET,
        &format!("/sprites/{sprite}/fs/read"),
        &[("path", path)],
        Body::None,
        Duration::from_secs(60),
    ))?;
    if (200..300).contains(&status) {
        return Ok(Some(bytes));
    }
    let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    if status == 404 || body["code"] == "ENOENT" {
        return Ok(None);
    }
    Err(api_error(status, &body))
}

/// Writes a root-owned file with `mode` on the Sprite.
fn write_file(
    token: &str,
    sprite: &str,
    path: &str,
    mode: &str,
    bytes: Vec<u8>,
) -> Result<(), String> {
    let (status, body) = remote::block(send(
        token,
        reqwest::Method::PUT,
        &format!("/sprites/{sprite}/fs/write"),
        &[
            ("path", path),
            ("mode", mode),
            ("asRoot", "true"),
            ("mkdirParents", "true"),
        ],
        Body::Bytes(bytes),
        Duration::from_secs(120),
    ))?;
    answer(status, &body)?
        .map(|_| ())
        .ok_or_else(|| "The Sprite disappeared while it was being set up.".into())
}

/// The exit code at the end of an HTTP exec answer: Sprites ends the body
/// with the exit frame, stream byte 3 and the code.
pub(crate) fn exec_exit(body: &[u8]) -> Option<u8> {
    match body {
        [.., 3, code] => Some(*code),
        _ => None,
    }
}

/// Runs a short shell command on the Sprite and returns its exit code.
fn exec(token: &str, sprite: &str, command: &str) -> Result<u8, String> {
    let (status, body) = remote::block(send(
        token,
        reqwest::Method::POST,
        &format!("/sprites/{sprite}/exec"),
        &[
            ("path", "/bin/sh"),
            ("cmd", "/bin/sh"),
            ("cmd", "-c"),
            ("cmd", command),
        ],
        Body::None,
        Duration::from_secs(120),
    ))?;
    if !(200..300).contains(&status) {
        let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        return Err(api_error(status, &body));
    }
    exec_exit(&body).ok_or_else(|| "The Sprite did not report how the command ended.".into())
}

/// `command` run by `sh` as root: Sprites run commands as the `sprite` user,
/// which has password-less sudo.
pub(crate) fn as_root(command: &str) -> String {
    let quoted = format!("'{}'", command.replace('\'', r"'\''"));
    format!("if [ \"$(id -u)\" = 0 ]; then sh -c {quoted}; else sudo -n sh -c {quoted}; fi")
}

// ---- what this device remembers ----

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
struct Record {
    /// The Sprite's name in the organization.
    name: String,
    #[serde(default)]
    url: Option<String>,
    /// Sprites' id for it, which changes when the name is reused by a new Sprite.
    #[serde(default)]
    id: Option<String>,
    /// [`install_key`] of the agent installed there, once its install finished.
    #[serde(default)]
    installed: Option<String>,
}

#[derive(Default, Serialize, Deserialize)]
struct Records {
    /// Computer id to its Sprite.
    #[serde(default)]
    sprites: BTreeMap<String, Record>,
}

#[derive(Serialize, Deserialize)]
struct SpriteSecret {
    token: String,
    vnc_password: String,
}

fn lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(Default::default)
}

fn records_path(root: &Path) -> PathBuf {
    root.join("fly-sprites.json")
}

fn secret_path(root: &Path, computer: &str) -> PathBuf {
    root.join("secrets")
        .join(format!("fly-sprites-{computer}.bin"))
}

fn read_records(root: &Path) -> Records {
    std::fs::read(records_path(root))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn record(root: &Path, computer: &Computer) -> Option<Record> {
    let _guard = lock().lock().ok()?;
    read_records(root).sprites.get(&computer.id).cloned()
}

fn remember(root: &Path, computer: &Computer, record: Option<&Record>) -> Result<(), String> {
    let _guard = lock().lock().map_err(|e| e.to_string())?;
    let mut saved = read_records(root);
    match record {
        Some(record) => saved.sprites.insert(computer.id.clone(), record.clone()),
        None => saved.sprites.remove(&computer.id),
    };
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    crate::commands::history::write_atomic(
        &records_path(root),
        &serde_json::to_vec_pretty(&saved).map_err(|e| e.to_string())?,
    )
}

fn secret(root: &Path, computer: &Computer) -> Result<SpriteSecret, String> {
    let path = secret_path(root, &computer.id);
    if let Some(bytes) = account_storage::read(&path)? {
        if let Ok(secret) = serde_json::from_slice(&bytes) {
            return Ok(secret);
        }
    }
    let secret = SpriteSecret {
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

/// The Sprite's name: recognisable in the Sprites dashboard, unique per
/// computer, and short enough for its URL's host name.
pub(crate) fn sprite_name(computer: &Computer) -> String {
    let mut slug = String::new();
    for c in computer.name.chars() {
        if c.is_ascii_alphanumeric() {
            slug.push(c.to_ascii_lowercase());
        } else if !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug: String = slug.trim_matches('-').chars().take(20).collect();
    let id: String = computer
        .id
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .take(8)
        .collect::<String>()
        .to_ascii_lowercase();
    match slug.trim_end_matches('-') {
        "" => format!("jackalope-{id}"),
        slug => format!("jackalope-{slug}-{id}"),
    }
}

// ---- setting a Sprite up ----

pub(crate) fn create_body(name: &str) -> Value {
    json!({"name": name, "url_settings": {"auth": "public"}})
}

/// The secrets and settings the install reads, as a shell environment file.
/// The agent listens on all of the Sprite's addresses for the Sprites proxy.
pub(crate) fn install_env(token: &str, vnc_password: &str) -> String {
    format!(
        "JACKALOPE_COMPUTER_TOKEN={token}\nJACKALOPE_VNC_PASSWORD={vnc_password}\nJACKALOPE_AGENT_HOST=0.0.0.0\nJACKALOPE_COMPUTER_SERVICE=1\n"
    )
}

/// Runs [`SETUP`] once at a time with the secrets from [`INSTALL_ENV`], which
/// it removes, holding the Sprite awake with the Tasks API until it ends and
/// leaving its exit code in [`INSTALL_EXIT`].
pub(crate) fn installer() -> String {
    format!(
        r#"#!/bin/sh
# Sets this Sprite up as a Jackalope computer. Started detached by Jackalope.
exec 9>/var/lock/jackalope-install
if ! flock -n 9; then
  rm -f {INSTALL_ENV}
  exit 0
fi
hold() {{
  curl -fsS --unix-socket /.sprite/api.sock -H 'Content-Type: application/json' \
    -X "$1" http://sprite/v1/tasks/jackalope-install ${{2:+-d "$2"}} >/dev/null 2>&1 || true
}}
hold PUT '{{"expire":"30m"}}'
(
  set -a
  . {INSTALL_ENV}
  set +a
  rm -f {INSTALL_ENV}
  exec sh {SETUP}
) >{INSTALL_LOG} 2>&1
echo "$?" >{INSTALL_EXIT}.tmp && mv {INSTALL_EXIT}.tmp {INSTALL_EXIT}
hold DELETE
"#
    )
}

/// The command that starts [`installer`] detached, after clearing an earlier exit.
fn launch_command() -> String {
    as_root(&format!(
        "rm -f {INSTALL_EXIT} && setsid -f sh {INSTALLER} </dev/null >/dev/null 2>&1"
    ))
}

/// The service that runs the agent: `run.sh` as root, which runs it as `bot`.
pub(crate) fn service_body() -> Value {
    let run = linux::RUN_SCRIPT;
    json!({
        "cmd": "/bin/sh",
        "args": ["-c", format!("if [ \"$(id -u)\" = 0 ]; then exec {run}; fi; exec sudo -n {run}")],
        "http_port": linux::AGENT_PORT,
    })
}

/// Whether a saved service runs what [`service_body`] asks for.
pub(crate) fn same_service(service: &Value) -> bool {
    let wanted = service_body();
    service["cmd"] == wanted["cmd"]
        && service["args"] == wanted["args"]
        && service["http_port"] == wanted["http_port"]
}

/// What a service start's answer reports: nothing wrong, or why it stopped.
/// Sprites answers with JSON when the service already runs, otherwise with
/// its first seconds as NDJSON events.
pub(crate) fn service_started(body: &[u8]) -> Result<(), String> {
    for line in String::from_utf8_lossy(body).lines() {
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        match event["type"].as_str() {
            Some("error") => {
                return Err(format!(
                    "The computer's service on the Sprite did not start: {}",
                    text(&event["data"]).unwrap_or("no reason given")
                ))
            }
            Some("exit") => {
                return Err(format!(
                    "The computer's service on the Sprite stopped at once (exit {}).",
                    event["exit_code"].as_i64().unwrap_or(-1)
                ))
            }
            _ => {}
        }
    }
    Ok(())
}

/// Everything that decides what an install leaves on the Sprite, so a new
/// Jackalope version installs its own agent again.
pub(crate) fn install_key(setup: &str) -> String {
    let mut digest = Sha256::new();
    for part in [setup, &installer(), &service_body().to_string()] {
        digest.update((part.len() as u64).to_le_bytes());
        digest.update(part.as_bytes());
    }
    super::artifacts::hex(&digest.finalize()[..8])
}

/// This version's setup script and its [`install_key`].
fn setup() -> Result<&'static (String, String), String> {
    static SETUP_SCRIPT: OnceLock<(String, String)> = OnceLock::new();
    if let Some(cached) = SETUP_SCRIPT.get() {
        return Ok(cached);
    }
    let script = linux::script(&super::image_directory()?, env!("CARGO_PKG_VERSION"))?;
    let key = install_key(&script);
    Ok(SETUP_SCRIPT.get_or_init(|| (script, key)))
}

/// The last lines of a log on the Sprite, for an error message.
fn log_tail(token: &str, sprite: &str, path: &str) -> Option<String> {
    let bytes = read_file(token, sprite, path).ok()??;
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let tail = lines[lines.len().saturating_sub(3)..].join(" / ");
    let skip = tail.chars().count().saturating_sub(400);
    let tail: String = tail.chars().skip(skip).collect();
    (!tail.is_empty()).then_some(tail)
}

fn install(
    token: &str,
    sprite: &str,
    secret: &SpriteSecret,
    progress: &dyn Fn(&str),
) -> Result<(), String> {
    let (script, _) = setup()?;
    progress("Setting the computer up on the Sprite");
    write_file(token, sprite, SETUP, "0700", script.clone().into_bytes())?;
    write_file(token, sprite, INSTALLER, "0700", installer().into_bytes())?;
    let env = install_env(&secret.token, &secret.vnc_password);
    write_file(token, sprite, INSTALL_ENV, "0600", env.into_bytes())?;
    match exec(token, sprite, &launch_command())? {
        0 => {}
        code => {
            return Err(format!(
                "The setup could not be started on the Sprite (exit {code}). Its user needs password-less sudo."
            ))
        }
    }
    let started = Instant::now();
    loop {
        std::thread::sleep(Duration::from_secs(5));
        if let Some(bytes) = read_file(token, sprite, INSTALL_EXIT)? {
            let code = String::from_utf8_lossy(&bytes).trim().to_string();
            if code == "0" {
                return Ok(());
            }
            let tail = log_tail(token, sprite, INSTALL_LOG)
                .map(|tail| format!(": {tail}"))
                .unwrap_or_default();
            return Err(format!(
                "Setting the computer up on the Sprite failed (exit {code}){tail}. Start it again to retry; the full log is {INSTALL_LOG} on the Sprite."
            ));
        }
        let minutes = started.elapsed().as_secs() / 60;
        progress(&format!(
            "Installing the desktop, browser and agent tools on the Sprite ({}; the first start takes several minutes)",
            if minutes == 0 {
                "just started".to_string()
            } else {
                format!("{minutes} min")
            }
        ));
        if started.elapsed() >= INSTALL_WAIT {
            return Err(format!(
                "Setting the computer up on the Sprite is taking too long. See {INSTALL_LOG} on the Sprite, then start it again."
            ));
        }
    }
}

/// Creates or updates the agent's service; `restart` after a new install.
fn ensure_service(token: &str, sprite: &str, restart: bool) -> Result<(), String> {
    let path = format!("/sprites/{sprite}/services/{SERVICE}");
    let existing = call(token, reqwest::Method::GET, &path, None)?;
    let (method, path, body) = match &existing {
        Some(service) if same_service(service) => {
            let running = matches!(
                service["state"]["status"].as_str(),
                Some("running" | "starting")
            );
            if running && !restart {
                return Ok(());
            }
            let action = if running { "restart" } else { "start" };
            (
                reqwest::Method::POST,
                format!("{path}/{action}"),
                Body::None,
            )
        }
        Some(_) => {
            // A changed definition replaces the old one.
            call(token, reqwest::Method::DELETE, &path, None)?;
            (reqwest::Method::PUT, path, Body::Json(service_body()))
        }
        None => (reqwest::Method::PUT, path, Body::Json(service_body())),
    };
    let (status, bytes) = remote::block(send(
        token,
        method,
        &path,
        &[],
        body,
        Duration::from_secs(120),
    ))?;
    if !(200..300).contains(&status) {
        let body: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        return Err(api_error(status, &body));
    }
    service_started(&bytes).map_err(|error| match log_tail(token, sprite, SERVICE_LOG) {
        Some(tail) => format!("{error} Its log ends: {tail}"),
        None => error,
    })
}

/// The Sprite's details, `None` when it no longer exists.
fn sprite(token: &str, name: &str) -> Result<Option<Value>, String> {
    call(
        token,
        reqwest::Method::GET,
        &format!("/sprites/{name}"),
        None,
    )
}

/// Creates the Sprite unless it exists, with a public URL, and returns it.
fn ensure_sprite(token: &str, name: &str, progress: &dyn Fn(&str)) -> Result<Value, String> {
    let found = match sprite(token, name)? {
        Some(found) => found,
        None => {
            progress("Creating the computer on Sprites");
            let (status, bytes) = remote::block(send(
                token,
                reqwest::Method::POST,
                "/sprites",
                &[],
                Body::Json(create_body(name)),
                Duration::from_secs(180),
            ))?;
            if status == 409 {
                // Created by an earlier start that ended before it was remembered.
                sprite(token, name)?.ok_or("Sprites could not create the computer.")?
            } else {
                answer(status, &bytes)?.ok_or("Sprites could not create the computer.")?
            }
        }
    };
    if found["url_settings"]["auth"] == "public" {
        return Ok(found);
    }
    call(
        token,
        reqwest::Method::PUT,
        &format!("/sprites/{name}"),
        Some(json!({"url_settings": {"auth": "public"}})),
    )?
    .ok_or_else(|| "The computer's Sprite disappeared while it was being set up.".into())
}

/// What a Sprite's status means for its computer.
pub(crate) fn state_for(status: Option<&str>, installed: bool) -> Result<MachineState, String> {
    match status {
        None | Some("deleting") => Ok(MachineState::Missing),
        Some("error") => Err(
            "Sprites reports a problem with this computer's Sprite. Start it again, or delete the computer and create it again."
                .into(),
        ),
        Some("running" | "warm") if installed => Ok(MachineState::Running),
        Some(_) => Ok(MachineState::Stopped),
    }
}

/// Estimated cost of one usage bucket at list prices.
pub(crate) fn bucket_usd(bucket: &Value) -> f64 {
    const GB_HOUR: f64 = 1024.0 * 1024.0 * 1024.0 * 3600.0;
    let number = |key: &str| bucket[key].as_f64().unwrap_or(0.0);
    number("cpu_time_sec") / 3600.0 * CPU_HOUR_USD
        + number("reserved_memory_byte_sec") / GB_HOUR * MEMORY_GB_HOUR_USD
        + number("hot_storage_byte_sec") / GB_HOUR * HOT_STORAGE_GB_HOUR_USD
        + number("storage_byte_sec") / GB_HOUR * STORAGE_GB_HOUR_USD
}

/// This month's usage by Sprite name, from a `GET /v1/usage?group_by=sprite` answer.
pub(crate) fn usage_by_sprite(body: &Value) -> (f64, BTreeMap<String, f64>) {
    let mut total = 0.0;
    let mut sprites = BTreeMap::new();
    for bucket in body["usage"].as_array().into_iter().flatten() {
        let usd = bucket_usd(bucket);
        total += usd;
        if let Some(reference) = bucket["sprite_ref"].as_str() {
            let name = reference.rsplit('/').next().unwrap_or(reference);
            *sprites.entry(name.to_string()).or_insert(0.0) += usd;
        }
    }
    (total, sprites)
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

    /// This month's usage at list prices. Plan allowances are not subtracted.
    fn usage(&self, root: &Path) -> Result<Option<Usage>, String> {
        let Some(Saved { token, .. }) = load(root)? else {
            return Ok(None);
        };
        let period_start = accounts::month_start();
        let start = format!("{period_start}T00:00:00Z");
        let (status, bytes) = remote::block(send(
            &token,
            reqwest::Method::GET,
            "/usage",
            &[("start", &start), ("group_by", "sprite")],
            Body::None,
            Duration::from_secs(60),
        ))?;
        let body = answer(status, &bytes)?.unwrap_or(Value::Null);
        let (total_usd, by_name) = usage_by_sprite(&body);
        let records = {
            let _guard = lock().lock().map_err(|e| e.to_string())?;
            read_records(root).sprites
        };
        let computers = records
            .into_iter()
            .filter_map(|(computer, record)| by_name.get(&record.name).map(|usd| (computer, *usd)))
            .collect();
        Ok(Some(Usage {
            total_usd,
            period_start,
            computers,
        }))
    }
}

impl Provider for Sprites {
    fn label(&self) -> &'static str {
        INFO.label
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            stop: false,
            idle_stop: false,
            viewer: false,
            resources: INFO.sizes,
        }
    }

    fn check(&self, root: &Path, _: Option<&str>) -> Result<(), String> {
        token(root).map(|_| ())
    }

    fn available(&self, root: &Path, _: &Computer) -> Result<(), String> {
        token(root).map(|_| ())
    }

    fn state(&self, root: &Path, computer: &Computer) -> Result<MachineState, String> {
        let Some(record) = record(root, computer) else {
            return Ok(MachineState::Missing);
        };
        let found = sprite(&token(root)?, &record.name)?;
        let current = record.installed.as_deref() == Some(setup()?.1.as_str());
        state_for(
            found
                .as_ref()
                .map(|found| found["status"].as_str().unwrap_or("")),
            current && record.url.is_some(),
        )
    }

    fn start(
        &self,
        root: &Path,
        computer: &Computer,
        progress: &dyn Fn(&str),
    ) -> Result<(), String> {
        let token = token(root)?;
        let secret = secret(root, computer)?;
        let mut record = record(root, computer).unwrap_or_else(|| Record {
            name: sprite_name(computer),
            ..Default::default()
        });
        let found = ensure_sprite(&token, &record.name, progress)?;
        let url = found["url"]
            .as_str()
            .filter(|url| url.starts_with("https://"))
            .ok_or("Sprites did not give the computer an address.")?
            .trim_end_matches('/')
            .to_string();
        let id = found["id"].as_str().map(str::to_owned);
        if record.id != id {
            // A new Sprite under this name has nothing installed.
            record.installed = None;
            record.id = id;
        }
        record.url = Some(url.clone());
        remember(root, computer, Some(&record))?;
        let key = setup()?.1.clone();
        let fresh = record.installed.as_deref() != Some(key.as_str());
        if fresh {
            install(&token, &record.name, &secret, progress)?;
        }
        progress("Starting the computer's agent on the Sprite");
        ensure_service(&token, &record.name, fresh)?;
        if fresh {
            record.installed = Some(key);
            remember(root, computer, Some(&record))?;
        }
        progress("Waiting for the computer's agent");
        let deadline = Instant::now() + BOOT_WAIT;
        loop {
            match remote::block(remote::hello_with(&url, &secret.token, &[])) {
                Ok(_) => return Ok(()),
                Err(error) if Instant::now() >= deadline => {
                    let tail = log_tail(&token, &record.name, SERVICE_LOG)
                        .map(|tail| format!(" Its log ends: {tail}"))
                        .unwrap_or_default();
                    return Err(format!(
                        "The Sprite started but its agent did not answer ({error}).{tail}"
                    ));
                }
                Err(_) => std::thread::sleep(Duration::from_secs(2)),
            }
        }
    }

    /// Sprites pause by themselves; there is nothing to stop.
    fn stop(&self, _: &Path, _: &Computer) -> Result<(), String> {
        Err("A Sprite goes to sleep by itself about 30 seconds after its last use, and then costs only its storage.".into())
    }

    fn delete(&self, root: &Path, computer: &Computer) -> Result<(), String> {
        if let Some(record) = record(root, computer) {
            call(
                &token(root)?,
                reqwest::Method::DELETE,
                &format!("/sprites/{}", record.name),
                None,
            )?;
        }
        remember(root, computer, None)?;
        let _ = account_storage::remove(&secret_path(root, &computer.id));
        Ok(())
    }

    fn transport(&self, root: &Path, computer: &Computer) -> Result<Box<dyn Transport>, String> {
        let url = record(root, computer)
            .and_then(|record| record.url)
            .ok_or("This Sprites computer has not started yet.")?;
        Ok(remote::http(url, secret(root, computer)?.token, Vec::new()))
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

    fn computer(name: &str) -> Computer {
        Computer {
            id: "0123456789abcdef0123456789abcdef".into(),
            name: name.into(),
            owner_kind: "bot".into(),
            owner_id: "b".into(),
            provider: super::super::SPRITES.into(),
            machine_id: None,
            decisions: String::new(),
            created_at: String::new(),
            last_used_at: None,
            settings: Default::default(),
        }
    }

    #[cfg(unix)]
    fn valid_shell(text: &str) {
        let path =
            std::env::temp_dir().join(format!("jackalope-sprite-{}.sh", uuid::Uuid::new_v4()));
        std::fs::write(&path, text).unwrap();
        let checked = std::process::Command::new("/bin/sh")
            .arg("-n")
            .arg(&path)
            .output()
            .unwrap();
        std::fs::remove_file(&path).unwrap();
        assert!(
            checked.status.success(),
            "{}",
            String::from_utf8_lossy(&checked.stderr)
        );
    }

    #[test]
    fn sprites_are_named_after_the_computer_and_unique_to_it() {
        assert_eq!(
            sprite_name(&computer("Web App agents")),
            "jackalope-web-app-agents-01234567"
        );
        assert_eq!(sprite_name(&computer("  ✨  ")), "jackalope-01234567");
        let long = sprite_name(&computer("A very long computer name -- with symbols!!"));
        assert_eq!(long, "jackalope-a-very-long-computer-01234567");
        for name in [long, sprite_name(&computer("Scout's -- box"))] {
            assert!(name.len() <= 40, "{name}");
            assert!(name
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-'));
            assert!(!name.contains("--"), "{name}");
        }
        // The URL is public; the agent's own pairing secret guards it.
        assert_eq!(
            create_body("jackalope-x"),
            json!({"name": "jackalope-x", "url_settings": {"auth": "public"}})
        );
    }

    #[test]
    fn the_install_reads_its_secrets_from_a_root_only_file_and_removes_it() {
        let env = install_env("t".repeat(64).as_str(), "vncpass1");
        assert_eq!(
            env.lines().collect::<Vec<_>>(),
            [
                format!("JACKALOPE_COMPUTER_TOKEN={}", "t".repeat(64)).as_str(),
                "JACKALOPE_VNC_PASSWORD=vncpass1",
                "JACKALOPE_AGENT_HOST=0.0.0.0",
                "JACKALOPE_COMPUTER_SERVICE=1",
            ]
        );
        let script = installer();
        assert!(script.starts_with("#!/bin/sh\n"));
        assert!(script.contains("flock -n 9"));
        assert!(script.contains(&format!(". {INSTALL_ENV}")));
        assert!(script.contains(&format!("rm -f {INSTALL_ENV}")));
        assert!(script.contains(&format!("exec sh {SETUP}")));
        assert!(script.contains(&format!("mv {INSTALL_EXIT}.tmp {INSTALL_EXIT}")));
        // The Tasks API hold keeps the Sprite awake while nothing calls it.
        assert!(script.contains("--unix-socket /.sprite/api.sock"));
        assert!(script.contains("hold PUT '{\"expire\":\"30m\"}'"));
        assert!(script.contains("hold DELETE"));
        let launch = launch_command();
        assert!(launch.contains(&format!("rm -f {INSTALL_EXIT} && setsid -f sh {INSTALLER}")));
        assert!(launch.contains("sudo -n sh -c '"));
        #[cfg(unix)]
        for text in [script.as_str(), launch.as_str()] {
            valid_shell(text);
        }
    }

    #[cfg(unix)]
    #[test]
    fn root_commands_keep_their_quoting() {
        let command = as_root("echo 'it works' && id -u");
        assert_eq!(
            command,
            r#"if [ "$(id -u)" = 0 ]; then sh -c 'echo '\''it works'\'' && id -u'; else sudo -n sh -c 'echo '\''it works'\'' && id -u'; fi"#
        );
        let output = std::process::Command::new("/bin/sh")
            .arg("-c")
            .arg(as_root("echo 'it works'").replace("sudo -n ", ""))
            .output()
            .unwrap();
        assert_eq!(String::from_utf8_lossy(&output.stdout), "it works\n");
    }

    #[test]
    fn the_agent_runs_as_a_service_on_the_sprite_url_port() {
        let body = service_body();
        assert_eq!(body["cmd"], "/bin/sh");
        assert_eq!(body["http_port"], 8765);
        let line = body["args"][1].as_str().unwrap();
        assert!(line.contains(&format!("exec {}", linux::RUN_SCRIPT)));
        assert!(line.contains(&format!("exec sudo -n {}", linux::RUN_SCRIPT)));
        #[cfg(unix)]
        valid_shell(line);
        let mut saved = body.clone();
        saved["name"] = json!(SERVICE);
        saved["state"] = json!({"status": "running"});
        assert!(same_service(&saved));
        saved["http_port"] = json!(8080);
        assert!(!same_service(&saved));

        assert_eq!(
            service_started(br#"{"message":"service already running","name":"jackalope"}"#),
            Ok(())
        );
        assert_eq!(
            service_started(
                b"{\"type\":\"started\",\"timestamp\":1}\n{\"type\":\"stdout\",\"data\":\"hi\",\"timestamp\":2}\n{\"type\":\"complete\",\"timestamp\":3}\n"
            ),
            Ok(())
        );
        assert_eq!(
            service_started(b"{\"type\":\"started\",\"timestamp\":1}\n{\"type\":\"exit\",\"exit_code\":1,\"timestamp\":2}\n"),
            Err("The computer's service on the Sprite stopped at once (exit 1).".into())
        );
        assert_eq!(
            service_started(
                b"{\"type\":\"error\",\"data\":\"executable not found\",\"timestamp\":2}\n"
            ),
            Err("The computer's service on the Sprite did not start: executable not found".into())
        );
    }

    #[test]
    fn exec_answers_end_with_the_exit_frame() {
        assert_eq!(exec_exit(&[1, b'o', b'k', b'\n', 3, 0]), Some(0));
        assert_eq!(exec_exit(&[2, b'n', b'o', 3, 2]), Some(2));
        assert_eq!(exec_exit(&[3, 0]), Some(0));
        assert_eq!(exec_exit(&[1, b'o', b'k']), None);
        assert_eq!(exec_exit(&[]), None);
    }

    #[test]
    fn sprite_states_map_to_what_the_computer_can_do() {
        assert_eq!(state_for(None, true), Ok(MachineState::Missing));
        assert_eq!(state_for(Some("deleting"), true), Ok(MachineState::Missing));
        // A warm Sprite resumes with its processes in under a second.
        assert_eq!(state_for(Some("running"), true), Ok(MachineState::Running));
        assert_eq!(state_for(Some("warm"), true), Ok(MachineState::Running));
        // A cold Sprite restarts its service on the next request, so it starts first.
        assert_eq!(state_for(Some("cold"), true), Ok(MachineState::Stopped));
        assert_eq!(
            state_for(Some("suspended"), true),
            Ok(MachineState::Stopped)
        );
        // Without this version's agent installed, a start installs it.
        assert_eq!(state_for(Some("running"), false), Ok(MachineState::Stopped));
        assert!(state_for(Some("error"), true)
            .unwrap_err()
            .contains("delete the computer"));
    }

    #[test]
    fn plan_and_capacity_errors_say_what_to_do() {
        // As Sprites answers an organization without a card (seen live).
        let payment = json!({
            "error": "Add a credit card to start using Sprites. $30 in free trial credit lands as soon as you do. Add one here: https://fly.io/organizations/acme/checkout",
            "code": "payment_method_required",
            "message": "Add a credit card to start using Sprites. $30 in free trial credit lands as soon as you do. Add one here: https://fly.io/organizations/acme/checkout",
            "status": 402,
            "detail": "Add a credit card to start using Sprites. Ask the user to open resolve_url, then retry this request.",
            "resolve_url": "https://fly.io/organizations/acme/checkout",
        });
        assert_eq!(
            api_error(402, &payment),
            "Add a credit card to start using Sprites. $30 in free trial credit lands as soon as you do. Add one here: https://fly.io/organizations/acme/checkout"
        );
        assert_eq!(
            api_error(
                429,
                &json!({"error": "concurrent_sprite_limit_exceeded", "message": "limit", "limit": 10,
                    "upgrade_available": true, "upgrade_message": "", "upgrade_url": "https://sprites.dev"})
            ),
            "Your Sprites organization already runs as many Sprites as its plan allows (10). Wait for one to go to sleep, or raise the limit at sprites.dev."
        );
        assert_eq!(
            api_error(
                429,
                &json!({"error": "sprite_creation_rate_limited", "message": "slow down", "limit": 5,
                    "window_seconds": 60, "retry_after_seconds": 42, "tier": "free"})
            ),
            "Sprites are being created faster than your Sprites plan allows. Try again in 42 seconds."
        );
        assert_eq!(
            api_error(
                503,
                &json!({"error": "no_capacity", "sprite_id": "s", "message": "No capacity in this region", "retry_after_seconds": 300})
            ),
            "The Sprite could not start: No capacity in this region. Try again in 5 minutes."
        );
        assert_eq!(
            api_error(401, &json!({"error": "invalid token"})),
            "Sprites did not accept this token: invalid token. Use a Sprites token from sprites.dev, not a Fly.io token."
        );
    }

    #[test]
    fn usage_is_priced_from_what_sprites_measures() {
        const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
        let hour = json!({"cpu_time_sec": 3600.0, "reserved_memory_byte_sec": 2.0 * GIB * 3600.0,
            "hot_storage_byte_sec": 0.0, "storage_byte_sec": 10.0 * GIB * 3600.0});
        let expected = CPU_HOUR_USD + 2.0 * MEMORY_GB_HOUR_USD + 10.0 * STORAGE_GB_HOUR_USD;
        assert!((bucket_usd(&hour) - expected).abs() < 1e-9);
        let mut other = hour.clone();
        other["sprite_ref"] = json!("default/someone-else");
        let mut ours = hour.clone();
        ours["sprite_ref"] = json!("default/jackalope-scout-01234567");
        let (total, by_name) =
            usage_by_sprite(&json!({"usage": [ours.clone(), ours, other], "partial": true}));
        assert!((total - 3.0 * expected).abs() < 1e-9);
        assert!((by_name["jackalope-scout-01234567"] - 2.0 * expected).abs() < 1e-9);
        assert_eq!(usage_by_sprite(&json!({"usage": []})).0, 0.0);
    }

    #[test]
    fn a_new_version_installs_its_own_agent_again() {
        assert_eq!(install_key("script"), install_key("script"));
        assert_ne!(install_key("script"), install_key("script v2"));
        assert_eq!(install_key("script").len(), 16);
        // This version's script installs and starts nothing without the service.
        let (script, key) = setup().unwrap();
        assert_eq!(key, &install_key(script));
        assert!(script.contains(env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn sprites_sleep_by_themselves_and_have_one_shape() {
        let capabilities = Sprites.capabilities();
        assert!(!capabilities.stop && !capabilities.idle_stop && !capabilities.viewer);
        assert!(capabilities.resources.is_empty());
        assert!(INFO.creates_computers);
        let root = std::env::temp_dir().join(format!("jackalope-sprites-{}", uuid::Uuid::new_v4()));
        assert!(Sprites
            .stop(&root, &computer("x"))
            .unwrap_err()
            .contains("by itself"));
        // Without a token nothing is created and the reason says where to connect.
        assert_eq!(
            Provider::check(&Sprites, &root, None).unwrap_err(),
            "Connect Fly.io Sprites in Settings → Computers."
        );
        assert_eq!(
            Sprites.state(&root, &computer("x")),
            Ok(MachineState::Missing)
        );
        assert!(Sprites
            .transport(&root, &computer("x"))
            .err()
            .unwrap()
            .contains("not started"));
        assert!(!root.exists());
    }

    /// Creates a real Sprite on the organization of the token in
    /// `scratch/compute-providers/sprites-token` (or `JACKALOPE_SPRITES_TOKEN_FILE`),
    /// installs the agent, calls it, lets the Sprite sleep, wakes it with a
    /// request and deletes it. Run with `JACKALOPE_SPRITES_LIVE=1 cargo test --lib
    /// sprites_live -- --ignored --nocapture`.
    #[test]
    #[ignore = "Creates and deletes a real Sprite; needs JACKALOPE_SPRITES_LIVE=1 and a Sprites token"]
    fn sprites_live_round_trip() {
        if std::env::var("JACKALOPE_SPRITES_LIVE").as_deref() != Ok("1") {
            eprintln!("Set JACKALOPE_SPRITES_LIVE=1 to run this test.");
            return;
        }
        let file = std::env::var("JACKALOPE_SPRITES_TOKEN_FILE").unwrap_or_else(|_| {
            format!(
                "{}/../../../scratch/compute-providers/sprites-token",
                env!("CARGO_MANIFEST_DIR")
            )
        });
        let pasted = std::fs::read_to_string(&file).expect("the Sprites token file");
        let root =
            std::env::temp_dir().join(format!("jackalope-sprites-live-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let mut computer = computer("Live check");
        computer.id = uuid::Uuid::new_v4().simple().to_string();
        let name = sprite_name(&computer);

        /// Deletes the Sprite however the test ends.
        struct Cleanup(String, String);
        impl Drop for Cleanup {
            fn drop(&mut self) {
                let deleted = call(
                    &self.0,
                    reqwest::Method::DELETE,
                    &format!("/sprites/{}", self.1),
                    None,
                );
                println!("cleanup: delete {} -> {:?}", self.1, deleted.map(|_| ()));
                let left = call(&self.0, reqwest::Method::GET, "/sprites", None)
                    .ok()
                    .flatten()
                    .unwrap_or(Value::Null);
                let names: Vec<&str> = left["sprites"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|sprite| sprite["name"].as_str())
                    .collect();
                println!("cleanup: Sprites left in the organization: {names:?}");
            }
        }

        let begun = Instant::now();
        let lap = |label: &str, since: Instant| {
            println!("[{:>6.1}s] {label}", since.elapsed().as_secs_f64())
        };
        Sprites
            .set_token(&root, &pasted)
            .expect("Sprites accepts the token");
        let token = token(&root).unwrap();
        let _cleanup = Cleanup(token.clone(), name.clone());
        lap("token accepted", begun);

        let started = Instant::now();
        let result = Sprites.start(&root, &computer, &|line| lap(line, started));
        lap("first start (create + install + service + hello)", started);
        result.expect("the first start");
        assert_eq!(Sprites.state(&root, &computer), Ok(MachineState::Running));

        let canceled = std::sync::atomic::AtomicBool::new(false);
        let mut transport = Sprites.transport(&root, &computer).unwrap();
        let exec = transport
            .call(
                &json!({"action": "exec", "command": "id -un; uname -m; chromium --version", "timeout_ms": 20000}),
                Duration::from_secs(60),
                &canceled,
            )
            .expect("an agent call");
        println!("exec: {}", exec["stdout"]);
        assert!(exec["stdout"].as_str().unwrap().starts_with("bot\n"));
        let shot = transport
            .call(
                &json!({"action": "screenshot", "thumb": 160}),
                Duration::from_secs(60),
                &canceled,
            )
            .expect("a screenshot");
        assert!(shot["png"].as_str().is_some_and(|png| png.len() > 100));
        lap("agent calls answered", begun);

        // A second start of an installed Sprite only checks the service.
        let again = Instant::now();
        Sprites
            .start(&root, &computer, &|line| lap(line, again))
            .expect("the second start");
        lap("second start", again);

        // Left alone, the Sprite goes to sleep; a request wakes it.
        let idle = Instant::now();
        let mut status = String::new();
        while idle.elapsed() < Duration::from_secs(240) {
            std::thread::sleep(Duration::from_secs(10));
            status = sprite(&token, &name).unwrap().unwrap()["status"]
                .as_str()
                .unwrap_or("")
                .to_string();
            lap(&format!("idle, Sprite status {status}"), idle);
            if status != "running" {
                break;
            }
        }
        let wake = Instant::now();
        let hello = remote::block(remote::hello_with(
            &record(&root, &computer).unwrap().url.unwrap(),
            &secret(&root, &computer).unwrap().token,
            &[],
        ));
        lap(
            &format!("woke from {status} with a request: {}", hello.is_ok()),
            wake,
        );
        hello.expect("hello after sleeping");

        Sprites.delete(&root, &computer).expect("delete");
        assert_eq!(sprite(&token, &name), Ok(None));
        assert!(record(&root, &computer).is_none());
        lap("deleted", begun);
        std::fs::remove_dir_all(&root).ok();
    }
}
