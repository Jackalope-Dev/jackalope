//! The `boat` provider: sandboxes on the person's own Boat account.
//!
//! The person signs in with Boat through Jackalope's public OAuth client
//! (authorization code with PKCE, no secret). The grant is kept in protected
//! storage. Boat's access tokens last an hour and every refresh returns a new
//! refresh token, after which the old one disconnects the app, so
//! [`access_token`] is the only place a token is read: it refreshes under the
//! client's lock and saves the new grant before handing out its access token.
//!
//! Each computer is one Boat sandbox, created with `noEnv` so it holds none of
//! the account's secrets. The sandbox runs this version's computer image with
//! Docker, its agent and viewer ports bound to the sandbox's loopback, and an
//! unpublished image (a development build) is built in the sandbox from the
//! bundled definition. Boat hosts both ports as private HTTPS addresses that
//! relay to loopback; Jackalope sends the port's token as Boat's
//! `_port_auth` cookie and the computer's pairing secret as `Authorization`,
//! which Boat passes through to the agent untouched.
//!
//! Boat's auto-stop counts from each start, not from the last use, so the
//! idle stop is Jackalope's ([`Capabilities::idle_stop`]); Boat's timer is
//! only a backstop for when Jackalope is not running.

use super::{
    accounts::{self, Account, Connect, Connection, Info, ProviderView, Usage},
    linux, remote, Capabilities, Computer, MachineState, Provider, Size, Transport,
};
use crate::commands::{
    account_storage, http,
    oauth_loopback::{self, Client, Ports, Tokens},
};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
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

/// Boat's sizes at list price while running. Their ids are Boat's machine
/// types. `xlarge` (16 vCPU, 32 GB, $0.20/h) needs Boat's $100 plan and is
/// not offered.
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
    creates_computers: true,
};

/// The image's agent port, published on the sandbox's loopback and hosted.
const AGENT_PORT: u16 = linux::AGENT_PORT;
/// Boat serves its own desktop on 6080 in every sandbox, so the image's
/// viewer port is published on this one instead.
const VIEWER_PORT: u16 = 16080;
/// The Docker volume holding the computer's home folder. Boat saves named
/// volumes with the sandbox's disk; a container's own layer is not kept.
const HOME_VOLUME: &str = "jackalope-computer-home";
/// Marks the container with the image definition it was created from, so a
/// changed definition replaces the container over the same home volume.
const DEFINITION_LABEL: &str = "dev.jackalope.definition";
/// The setup script's exit status when the image must be built in the sandbox.
const BUILD_NEEDED: i64 = 75;

/// Boat's auto-stop while Jackalope's idle stop is on: a backstop for when
/// Jackalope is not running to stop an idle sandbox.
const BACKSTOP_SECONDS: u64 = 8 * 60 * 60;
/// The longest auto-stop Boat's trial accepts; the trial requires one.
const TRIAL_AUTO_STOP_SECONDS: u64 = 2 * 60 * 60;

const API_WAIT: Duration = Duration::from_secs(60);
/// A synchronous command runs for at most Boat's 600 s cap.
const COMMAND_WAIT: Duration = Duration::from_secs(660);
const READY_WAIT: Duration = Duration::from_secs(10 * 60);
const STOPPING_WAIT: Duration = Duration::from_secs(5 * 60);
const BUILD_WAIT: Duration = Duration::from_secs(40 * 60);
const BOOT_WAIT: Duration = Duration::from_secs(5 * 60);

pub(crate) struct Boat;

/// The saved sign-in: the grant and who it belongs to.
#[derive(Clone, Serialize, Deserialize)]
struct Grant {
    tokens: Tokens,
    /// The Boat account's login, from `GET /me` when the grant was saved.
    #[serde(default)]
    account: Option<String>,
}

/// Which sandbox each computer is, in `computers/boat.json`.
#[derive(Default, Serialize, Deserialize)]
struct Sandboxes {
    /// Computer id to Boat sandbox id.
    #[serde(default)]
    sandboxes: BTreeMap<String, String>,
    /// Computer id to the `Idempotency-Key` of a create whose answer has not
    /// been seen yet, so a retried start gets the same sandbox.
    #[serde(default)]
    creating: BTreeMap<String, String>,
}

/// A hosted port: its address without the token, and the token Boat checks.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Hosted {
    url: String,
    token: String,
}

/// A computer's secrets, in protected storage.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SandboxSecret {
    token: String,
    vnc_password: String,
    #[serde(default)]
    agent: Option<Hosted>,
    #[serde(default)]
    viewer: Option<Hosted>,
}

fn grant_path(root: &Path) -> PathBuf {
    root.join("secrets").join("boat.bin")
}

fn sandboxes_path(root: &Path) -> PathBuf {
    root.join("boat.json")
}

fn secret_path(root: &Path, computer: &str) -> PathBuf {
    root.join("secrets").join(format!("boat-{computer}.bin"))
}

fn lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(Default::default)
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

/// Boat's billing page, where a lapsed trial or plan is restarted.
const BILLING_URL: &str = "https://boat.dev/dashboard?tab=billing";
const SIGN_IN_AGAIN: &str =
    "Boat no longer accepts Jackalope's sign-in. Sign in to Boat again in Settings → Computers.";
const MISSING_PERMISSION: &str = "Boat's sign-in for Jackalope lacks a permission this needs. Sign in to Boat again in Settings → Computers and leave every permission ticked.";

/// Boat's error envelope in the person's terms.
fn api_error(status: u16, body: &Value) -> String {
    let code = body["error"]["code"]
        .as_str()
        .or(body["code"].as_str())
        .unwrap_or("");
    let message: String = body["error"]["message"]
        .as_str()
        .or(body["message"].as_str())
        .unwrap_or("")
        .chars()
        .take(300)
        .collect();
    match code {
        "trial_machine_class_not_allowed" => {
            return "Boat's trial allows only the 2 vCPU · 4 GB and 4 vCPU · 8 GB sizes. Choose one of those, or end the trial in Boat's billing settings.".into()
        }
        "machine_class_plan_required" => return "This size needs Boat's $100 a month plan.".into(),
        "limit_reached" => {
            return "Your Boat account already runs as many sandboxes as its plan allows (Boat's trial allows 2 at once). Stop one, then try again.".into()
        }
        "trial_compute_limit_reached" => {
            return "Boat's trial allows 25 hours of compute and they are used up. End the trial in Boat's billing settings to continue.".into()
        }
        "rate_limited" => {
            return "Boat limits how often sandboxes start (Boat's trial allows 5 a minute and 25 an hour). Try again in a few minutes.".into()
        }
        "trial_auto_stop_required" => {
            return "Boat's trial requires an auto-stop of 2 hours or less. End the trial in Boat's billing settings to turn it off.".into()
        }
        "no_ready_machine" => return "Boat has no machine ready right now. Try again in a minute.".into(),
        _ => {}
    }
    if status == 401 {
        return SIGN_IN_AGAIN.into();
    }
    if status == 403 && (code.contains("scope") || code == "api_key_action_forbidden") {
        return MISSING_PERMISSION.into();
    }
    if status == 402 || matches!(code, "billing_required" | "subscription_required") {
        let reason = if message.is_empty() {
            "Boat needs an active plan for this.".to_string()
        } else {
            message
        };
        return format!("{reason} Check your plan at {BILLING_URL}, then try again.");
    }
    let detail = if message.is_empty() {
        code.to_string()
    } else {
        message
    };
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

/// Whether the account is connected, with what to do when it is not.
fn connected(root: &Path) -> Result<(), String> {
    match connection(root) {
        Connection {
            connected: true, ..
        } => Ok(()),
        Connection {
            detail: Some(detail),
            ..
        } => Err(detail),
        _ => Err(accounts::connect_first(&INFO)),
    }
}

// ---- API ----

/// One API request with the saved sign-in, answering Boat's status and body.
fn exchange(
    root: &Path,
    method: reqwest::Method,
    path: &str,
    body: Option<&Value>,
    headers: &[(&'static str, String)],
    timeout: Duration,
) -> Result<(u16, Value), String> {
    let access = access_token(root)?;
    remote::block(async {
        let mut request = http::client(timeout)?
            .request(method, format!("{API}{path}"))
            .bearer_auth(access);
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request
            .send()
            .await
            .map_err(|e| format!("Boat did not answer: {}", e.without_url()))?;
        let status = response.status().as_u16();
        Ok((status, response.json().await.unwrap_or(Value::Null)))
    })
}

/// One API request; `Ok(None)` is a 404.
fn call(
    root: &Path,
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
) -> Result<Option<Value>, String> {
    call_with(root, method, path, body, &[])
}

fn call_with(
    root: &Path,
    method: reqwest::Method,
    path: &str,
    body: Option<Value>,
    headers: &[(&'static str, String)],
) -> Result<Option<Value>, String> {
    let (status, answer) = exchange(root, method, path, body.as_ref(), headers, API_WAIT)?;
    match status {
        404 => Ok(None),
        200..=299 => Ok(Some(answer)),
        _ => Err(api_error(status, &answer)),
    }
}

// ---- saved sandboxes and secrets ----

fn read_sandboxes(root: &Path) -> Sandboxes {
    std::fs::read(sandboxes_path(root))
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

fn write_sandboxes(root: &Path, saved: &Sandboxes) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    crate::commands::history::write_atomic(
        &sandboxes_path(root),
        &serde_json::to_vec_pretty(saved).map_err(|e| e.to_string())?,
    )
}

fn sandbox(root: &Path, computer: &Computer) -> Option<String> {
    let _guard = lock().lock().ok()?;
    read_sandboxes(root).sandboxes.get(&computer.id).cloned()
}

/// Remembers the computer's sandbox (`None` forgets it), ending any pending create.
fn remember(root: &Path, computer: &Computer, id: Option<&str>) -> Result<(), String> {
    let _guard = lock().lock().map_err(|e| e.to_string())?;
    let mut saved = read_sandboxes(root);
    match id {
        Some(id) => saved.sandboxes.insert(computer.id.clone(), id.into()),
        None => saved.sandboxes.remove(&computer.id),
    };
    saved.creating.remove(&computer.id);
    write_sandboxes(root, &saved)
}

/// The `Idempotency-Key` for creating the computer's sandbox: kept until the
/// create is answered, so a retry after a lost answer finds the same sandbox,
/// and new for each sandbox the computer gets.
fn create_key(root: &Path, computer: &Computer) -> Result<String, String> {
    let _guard = lock().lock().map_err(|e| e.to_string())?;
    let mut saved = read_sandboxes(root);
    if let Some(key) = saved.creating.get(&computer.id) {
        return Ok(key.clone());
    }
    let key = format!(
        "jackalope-{}-{}",
        computer.id,
        &uuid::Uuid::new_v4().simple().to_string()[..12]
    );
    saved.creating.insert(computer.id.clone(), key.clone());
    write_sandboxes(root, &saved)?;
    Ok(key)
}

/// The computer's saved secrets, if it has started before.
fn saved_secret(root: &Path, computer: &Computer) -> Result<Option<SandboxSecret>, String> {
    Ok(account_storage::read(&secret_path(root, &computer.id))?
        .and_then(|bytes| serde_json::from_slice(&bytes).ok()))
}

/// The computer's secrets, made on its first start.
fn secret(root: &Path, computer: &Computer) -> Result<SandboxSecret, String> {
    if let Some(secret) = saved_secret(root, computer)? {
        return Ok(secret);
    }
    let secret = SandboxSecret {
        token: format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        ),
        vnc_password: super::vnc_password(),
        agent: None,
        viewer: None,
    };
    save_secret(root, computer, &secret)?;
    Ok(secret)
}

fn save_secret(root: &Path, computer: &Computer, secret: &SandboxSecret) -> Result<(), String> {
    std::fs::create_dir_all(root.join("secrets")).map_err(|e| e.to_string())?;
    account_storage::write_json(&secret_path(root, &computer.id), secret)
}

// ---- requests ----

/// The computer's Boat machine type: its chosen size, or Boat's default.
fn size_for(computer: &Computer) -> &'static Size {
    computer
        .settings
        .size
        .as_deref()
        .and_then(|id| SIZES.iter().find(|size| size.id == id))
        .or_else(|| SIZES.iter().find(|size| Some(size.id) == INFO.default_size))
        .unwrap_or(&SIZES[0])
}

/// Boat's auto-stop in seconds, or `None` for none. Jackalope's idle stop
/// stops an idle sandbox; this only bounds one left running while Jackalope
/// is closed. Never (0) turns it off, except on Boat's trial, which requires
/// one of 2 hours or less.
fn auto_stop(idle_minutes: u32, trial: bool) -> Option<u64> {
    match (idle_minutes, trial) {
        (_, true) => Some(TRIAL_AUTO_STOP_SECONDS.min(BACKSTOP_SECONDS)),
        (0, false) => None,
        (_, false) => Some(BACKSTOP_SECONDS),
    }
}

fn sandbox_name(computer: &Computer) -> String {
    let name: String = computer
        .name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .take(80)
        .collect();
    format!("jackalope-{}", name.trim_matches('-'))
}

fn create_body(computer: &Computer, trial: bool) -> Value {
    json!({
        "type": size_for(computer).id,
        "ttlSeconds": auto_stop(computer.settings.idle_stop_minutes, trial),
        "name": sandbox_name(computer),
        "labels": {"jackalope-computer": computer.id},
        // The sandbox gets none of the account's secrets and cannot act on
        // the account; Jackalope passes what the computer needs itself.
        "noEnv": true,
    })
}

/// The resume body: the current auto-stop, and the chosen size when the
/// sandbox has another (a resume moves it at no extra cost).
fn resume_body(computer: &Computer, current_type: Option<&str>, trial: bool) -> Value {
    let mut body = json!({
        "ttlSeconds": auto_stop(computer.settings.idle_stop_minutes, trial),
    });
    let size = size_for(computer).id;
    if current_type.is_some_and(|current| current != size) {
        body["type"] = json!(size);
    }
    body
}

/// What the account's `GET /limits` says about creating this size: whether
/// the trial's limits apply, and why the size is refused, if it is.
fn plan(limits: &Value, size: &Size) -> (bool, Option<String>) {
    let trial = limits["accessTier"] == "trial" || limits["trialLine"].is_string();
    let refused = limits["machineTypes"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|entry| entry["type"] == size.id && entry["available"] == false)
        .map(|entry| {
            let reason = entry["reason"].as_str().unwrap_or("not on this plan");
            format!(
                "Boat does not offer the {} size on your account ({reason}). Choose a smaller size.",
                size.label
            )
        });
    (trial, refused)
}

/// What a sandbox's state means here. A sandbox that is gone, cancelled or
/// whose stopped disk Boat deleted after its retention is missing; one that
/// is starting, stopping, stopped or failed is stopped, which a start resumes
/// or waits for.
fn state_for(sandbox: Option<&Value>) -> MachineState {
    let Some(sandbox) = sandbox else {
        return MachineState::Missing;
    };
    if gone(sandbox) {
        return MachineState::Missing;
    }
    match sandbox["state"].as_str().unwrap_or("") {
        "ready" | "idle" | "running" => MachineState::Running,
        _ => MachineState::Stopped,
    }
}

fn gone(sandbox: &Value) -> bool {
    sandbox["state"] == "cancelled" || sandbox["dataExpiredAt"].is_string()
}

/// A hosted port's address as Boat answers it, split into the address and
/// the token. The token goes in a cookie, never in the address: with
/// `_token` in the address Boat answers a redirect instead of the app.
fn hosted(url: &str) -> Result<Hosted, String> {
    let mut parsed = reqwest::Url::parse(url).map_err(|_| "Boat returned an invalid address.")?;
    let token = parsed
        .query_pairs()
        .find(|(name, _)| name == "_token")
        .map(|(_, value)| value.into_owned())
        .filter(|token| !token.is_empty())
        .ok_or("Boat hosted the port without its access token.")?;
    if parsed.scheme() != "https" {
        return Err("Boat returned an address that is not HTTPS.".into());
    }
    parsed.set_query(None);
    parsed.set_fragment(None);
    Ok(Hosted {
        url: parsed.as_str().trim_end_matches('/').to_string(),
        token,
    })
}

/// The headers that get a request past Boat's private port to the agent.
fn port_headers(port: &Hosted) -> Vec<(&'static str, String)> {
    vec![("Cookie", format!("_port_auth={}", port.token))]
}

/// The agent behind its hosted port, with the computer's pairing secret.
fn agent_transport(agent: &Hosted, pairing: &str) -> Box<dyn Transport> {
    remote::http(agent.url.clone(), pairing.into(), port_headers(agent))
}

/// The noVNC page on the hosted viewer port. Boat swaps `_token` for its
/// cookie with a redirect; the viewer's options and password stay in the
/// fragment, which a redirect keeps and the browser never sends, and which
/// noVNC reads like a query.
fn viewer_url(port: &Hosted, interactive: bool, password: &str) -> Result<String, String> {
    let mut url = reqwest::Url::parse(&format!("{}/vnc_lite.html", port.url))
        .map_err(|_| "The Boat viewer address is invalid.")?;
    url.query_pairs_mut().append_pair("_token", &port.token);
    url.set_fragment(Some(&format!(
        "&scale=true&view_only={}&password={password}",
        !interactive
    )));
    Ok(url.into())
}

/// Runs the computer image in the sandbox: reuses the container made from
/// this image definition, or pulls the published image, or exits with
/// [`BUILD_NEEDED`] when neither exists. Secrets come from the command's
/// environment, which Boat keeps out of its command history.
fn setup_script() -> String {
    let container = linux::CONTAINER;
    format!(
        r#"set -eu
waited=0
until docker info >/dev/null 2>&1; do
  waited=$((waited + 1))
  if [ "$waited" -ge 120 ]; then echo "Docker did not start in the sandbox." >&2; exit 1; fi
  sleep 1
done
current="$(docker container inspect --format '{{{{ index .Config.Labels "{DEFINITION_LABEL}" }}}}' {container} 2>/dev/null || true)"
if [ "$current" = "$JACKALOPE_LOCAL_IMAGE" ]; then
  docker start {container} >/dev/null
  exit 0
fi
if docker image inspect "$JACKALOPE_LOCAL_IMAGE" >/dev/null 2>&1; then
  image="$JACKALOPE_LOCAL_IMAGE"
elif docker pull --quiet "$JACKALOPE_COMPUTER_IMAGE" >/dev/null 2>&1; then
  image="$JACKALOPE_COMPUTER_IMAGE"
else
  echo "This version's computer image is not published." >&2
  exit {BUILD_NEEDED}
fi
docker rm -f {container} >/dev/null 2>&1 || true
docker run -d --name {container} --label "{DEFINITION_LABEL}=$JACKALOPE_LOCAL_IMAGE" \
  --restart unless-stopped --init --shm-size 1g --cap-drop ALL --security-opt no-new-privileges \
  --volume {HOME_VOLUME}:/home/bot \
  -p 127.0.0.1:{AGENT_PORT}:{AGENT_PORT} -p 127.0.0.1:{VIEWER_PORT}:{viewer} \
  -e JACKALOPE_COMPUTER_TOKEN -e JACKALOPE_VNC_PASSWORD "$image" >/dev/null
"#,
        viewer = linux::VIEWER_PORT,
    )
}

/// Unpacks the image's build context, read from standard input as base64.
const UNPACK: &str = r#"set -eu
rm -rf "$HOME/.jackalope-image"
mkdir -p "$HOME/.jackalope-image"
base64 -d | tar -xzf - -C "$HOME/.jackalope-image""#;

/// Builds the image under the definition's local tag, which names no registry,
/// so Boat keeps it with the sandbox's disk instead of pulling it again.
const BUILD: &str =
    r#"docker build --quiet --tag "$JACKALOPE_LOCAL_IMAGE" "$HOME/.jackalope-image""#;

/// Whether a failed command never ran or can safely be sent again.
fn retryable(status: u16, body: &Value) -> bool {
    let code = body["error"]["code"]
        .as_str()
        .or(body["code"].as_str())
        .unwrap_or("");
    matches!(code, "sandbox_starting" | "boat_starting")
        || (status == 502 && body["error"]["details"]["retryable"] == true)
}

/// Runs one command in the sandbox and answers Boat's result. The commands
/// sent here are safe to repeat, so a start that has not finished is waited for.
fn command(root: &Path, id: &str, request: &Value) -> Result<Value, String> {
    let path = format!("/sandboxes/{id}/commands");
    let mut attempt = 0;
    loop {
        let (status, body) = exchange(
            root,
            reqwest::Method::POST,
            &path,
            Some(request),
            &[],
            COMMAND_WAIT,
        )?;
        if (200..300).contains(&status) {
            return Ok(body);
        }
        attempt += 1;
        if attempt < 6 && retryable(status, &body) {
            std::thread::sleep(Duration::from_secs(3));
            continue;
        }
        return Err(api_error(status, &body));
    }
}

/// The last lines a failed command wrote, for its error.
fn output_tail(result: &Value) -> String {
    let text = format!(
        "{}\n{}",
        result["stdout"].as_str().unwrap_or(""),
        result["stderr"].as_str().unwrap_or("")
    );
    let text = text.trim();
    let start = text
        .char_indices()
        .rev()
        .nth(399)
        .map_or(0, |(index, _)| index);
    text[start..].to_string()
}

fn image_environment(directory: &Path) -> Result<BTreeMap<&'static str, String>, String> {
    Ok(BTreeMap::from([
        (
            "JACKALOPE_LOCAL_IMAGE",
            super::docker::image_tag(directory)?,
        ),
        (
            "JACKALOPE_COMPUTER_IMAGE",
            super::image::published(directory)?,
        ),
    ]))
}

/// Starts the computer image in a ready sandbox, building it there first when
/// this version's image was never published.
fn install(
    root: &Path,
    id: &str,
    secret: &SandboxSecret,
    progress: &dyn Fn(&str),
) -> Result<(), String> {
    let directory = super::image_directory()?;
    let mut environment = image_environment(&directory)?;
    environment.insert("JACKALOPE_COMPUTER_TOKEN", secret.token.clone());
    environment.insert("JACKALOPE_VNC_PASSWORD", secret.vnc_password.clone());
    let setup = json!({"command": setup_script(), "env": environment, "timeoutSeconds": 600});
    progress("Starting the computer image on Boat");
    let result = command(root, id, &setup)?;
    let code = result["exitCode"].as_i64();
    if code == Some(0) {
        return Ok(());
    }
    if code != Some(BUILD_NEEDED) {
        return Err(format!(
            "The computer image could not start on Boat: {}",
            output_tail(&result)
        ));
    }
    progress("Building the computer image on Boat (first use takes several minutes)");
    build(root, id, &directory)?;
    progress("Starting the computer image on Boat");
    let result = command(root, id, &setup)?;
    if result["exitCode"].as_i64() == Some(0) {
        Ok(())
    } else {
        Err(format!(
            "The computer image could not start on Boat: {}",
            output_tail(&result)
        ))
    }
}

/// Builds the image from the bundled definition in the sandbox, in the
/// background because it outlasts one command.
fn build(root: &Path, id: &str, directory: &Path) -> Result<(), String> {
    let context = super::agent37::build_context(directory)?;
    let unpacked = command(
        root,
        id,
        &json!({
            "command": UNPACK,
            "stdin": base64::engine::general_purpose::STANDARD.encode(context),
            "timeoutSeconds": 120,
        }),
    )?;
    if unpacked["exitCode"].as_i64() != Some(0) {
        return Err(format!(
            "The computer image could not be copied to Boat: {}",
            output_tail(&unpacked)
        ));
    }
    let started = command(
        root,
        id,
        &json!({"command": BUILD, "env": image_environment(directory)?, "detached": true}),
    )?;
    let process = started["processId"]
        .as_u64()
        .ok_or("Boat did not start the image build.")?;
    let deadline = Instant::now() + BUILD_WAIT;
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let status = call(
            root,
            reqwest::Method::GET,
            &format!("/sandboxes/{id}/commands/{process}?tailBytes=4000"),
            None,
        )?
        .ok_or("The image build on Boat disappeared.")?;
        if status["running"] != true {
            return if status["exitCode"].as_i64() == Some(0) {
                Ok(())
            } else {
                Err(format!(
                    "The computer image could not be built on Boat: {}",
                    output_tail(&status)
                ))
            };
        }
        if Instant::now() >= deadline {
            return Err(
                "Building the computer image on Boat is taking too long. Try again.".into(),
            );
        }
    }
}

/// Hosts a loopback port of the sandbox as a private HTTPS address.
fn host(root: &Path, id: &str, port: u16, title: &str) -> Result<Hosted, String> {
    let answer = call(
        root,
        reqwest::Method::POST,
        &format!("/sandboxes/{id}/host"),
        Some(json!({"port": port, "localhost": true, "title": title})),
    )?
    .ok_or("The Boat sandbox no longer exists.")?;
    hosted(
        answer["url"]
            .as_str()
            .ok_or("Boat did not host the port.")?,
    )
}

fn info(root: &Path, id: &str) -> Result<Option<Value>, String> {
    Ok(call(
        root,
        reqwest::Method::GET,
        &format!("/sandboxes/{id}"),
        None,
    )?
    .map(|body| body["sandbox"].clone()))
}

/// Waits while Boat starts the sandbox or saves it for a stop, answering it
/// once it settles.
fn settle(
    root: &Path,
    id: &str,
    wait: Duration,
    busy: &[&str],
    progress: &dyn Fn(&str),
    phase: &str,
) -> Result<Value, String> {
    let deadline = Instant::now() + wait;
    progress(phase);
    loop {
        let sandbox = info(root, id)?.ok_or("The Boat sandbox no longer exists.")?;
        let state = sandbox["state"].as_str().unwrap_or("");
        if !busy.contains(&state) {
            return Ok(sandbox);
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "The Boat sandbox is still {state}. Try again in a few minutes."
            ));
        }
        std::thread::sleep(Duration::from_secs(2));
    }
}

const STARTING: &[&str] = &["init", "provisioning", "provisioned", "cloning"];
/// What a sandbox may still report just after a resume was accepted.
const WAKING: &[&str] = &[
    "init",
    "provisioning",
    "provisioned",
    "cloning",
    "archiving",
    "archived",
];

fn account_limits(root: &Path) -> Value {
    call(root, reqwest::Method::GET, "/limits", None)
        .ok()
        .flatten()
        .unwrap_or(Value::Null)
}

/// Creates the computer's sandbox and remembers it.
fn create(root: &Path, computer: &Computer, progress: &dyn Fn(&str)) -> Result<String, String> {
    let (trial, refused) = plan(&account_limits(root), size_for(computer));
    if let Some(refused) = refused {
        return Err(refused);
    }
    let key = create_key(root, computer)?;
    progress("Creating the sandbox on Boat");
    let created = call_with(
        root,
        reqwest::Method::POST,
        "/sandboxes",
        Some(create_body(computer, trial)),
        &[("Idempotency-Key", key)],
    )?
    .ok_or("Boat could not create the sandbox.")?;
    let id = created["sandbox"]["id"]
        .as_str()
        .ok_or("Boat did not return the sandbox.")?;
    remember(root, computer, Some(id))?;
    Ok(id.to_string())
}

/// Starts a stopped or failed sandbox again, waiting out a stop in progress.
fn resume(
    root: &Path,
    computer: &Computer,
    id: &str,
    sandbox: Value,
    progress: &dyn Fn(&str),
) -> Result<(), String> {
    let sandbox = if sandbox["state"] == "archiving" {
        settle(
            root,
            id,
            STOPPING_WAIT,
            &["archiving"],
            progress,
            "Waiting for Boat to finish stopping the sandbox",
        )?
    } else {
        sandbox
    };
    let (trial, _) = plan(&account_limits(root), size_for(computer));
    progress("Resuming the sandbox on Boat");
    call(
        root,
        reqwest::Method::POST,
        &format!("/sandboxes/{id}/resume"),
        Some(resume_body(computer, sandbox["type"].as_str(), trial)),
    )?
    .ok_or("The Boat sandbox no longer exists.")?;
    Ok(())
}

/// The sandbox the computer runs in, created or resumed, once it is ready.
fn running_sandbox(
    root: &Path,
    computer: &Computer,
    progress: &dyn Fn(&str),
) -> Result<String, String> {
    let existing = match sandbox(root, computer) {
        Some(id) => info(root, &id)?.map(|sandbox| (id, sandbox)),
        None => None,
    };
    let id = match existing {
        Some((id, sandbox)) if gone(&sandbox) => {
            // Boat deleted its disk after the retention; its record goes too.
            let _ = delete_sandbox(root, &id);
            remember(root, computer, None)?;
            create(root, computer, progress)?
        }
        Some((id, sandbox)) => {
            let state = sandbox["state"].as_str().unwrap_or("");
            if !STARTING.contains(&state) && state_for(Some(&sandbox)) != MachineState::Running {
                resume(root, computer, &id, sandbox, progress)?;
            }
            id
        }
        None => {
            if sandbox(root, computer).is_some() {
                remember(root, computer, None)?;
            }
            create(root, computer, progress)?
        }
    };
    let sandbox = settle(
        root,
        &id,
        READY_WAIT,
        WAKING,
        progress,
        "Waiting for the Boat sandbox",
    )?;
    match sandbox["state"].as_str().unwrap_or("") {
        "ready" | "idle" | "running" => Ok(id),
        "cancelled" => {
            remember(root, computer, None)?;
            Err("Boat could not get a machine for the sandbox. Try again in a minute.".into())
        }
        state => Err(format!(
            "The Boat sandbox did not start ({}).",
            sandbox["error"].as_str().unwrap_or(state)
        )),
    }
}

/// Deletes a sandbox; one that is already gone counts as deleted.
fn delete_sandbox(root: &Path, id: &str) -> Result<(), String> {
    call_with(
        root,
        reqwest::Method::DELETE,
        &format!("/sandboxes/{id}"),
        None,
        &[("X-Ascii-Confirm-Delete", id.to_string())],
    )
    .map(|_| ())
}

impl Provider for Boat {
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

    fn check(&self, root: &Path, _: Option<&str>) -> Result<(), String> {
        connected(root)
    }

    fn available(&self, root: &Path, _: &Computer) -> Result<(), String> {
        connected(root)
    }

    fn state(&self, root: &Path, computer: &Computer) -> Result<MachineState, String> {
        let Some(id) = sandbox(root, computer) else {
            return Ok(MachineState::Missing);
        };
        Ok(state_for(info(root, &id)?.as_ref()))
    }

    fn start(
        &self,
        root: &Path,
        computer: &Computer,
        progress: &dyn Fn(&str),
    ) -> Result<(), String> {
        connected(root)?;
        let mut secret = secret(root, computer)?;
        let id = running_sandbox(root, computer, progress)?;
        install(root, &id, &secret, progress)?;
        progress("Opening the computer's address on Boat");
        let agent = host(root, &id, AGENT_PORT, "Jackalope computer agent")?;
        let viewer = host(root, &id, VIEWER_PORT, "Jackalope computer viewer")?;
        if secret.agent.as_ref() != Some(&agent) || secret.viewer.as_ref() != Some(&viewer) {
            secret.agent = Some(agent.clone());
            secret.viewer = Some(viewer);
            save_secret(root, computer, &secret)?;
        }
        progress("Waiting for the computer's agent");
        let deadline = Instant::now() + BOOT_WAIT;
        loop {
            let answer = remote::block(remote::hello_with(
                &agent.url,
                &secret.token,
                &port_headers(&agent),
            ));
            match answer {
                Ok(_) => return Ok(()),
                Err(error) if Instant::now() >= deadline => {
                    return Err(format!(
                        "The Boat sandbox started but the computer's agent did not answer: {error}"
                    ))
                }
                Err(_) => std::thread::sleep(Duration::from_secs(3)),
            }
        }
    }

    /// Boat saves the disk and keeps it for at least 14 days.
    fn stop(&self, root: &Path, computer: &Computer) -> Result<(), String> {
        let Some(id) = sandbox(root, computer) else {
            return Ok(());
        };
        call(
            root,
            reqwest::Method::POST,
            &format!("/sandboxes/{id}/stop"),
            Some(json!({})),
        )
        .map(|_| ())
    }

    fn delete(&self, root: &Path, computer: &Computer) -> Result<(), String> {
        if let Some(id) = sandbox(root, computer) {
            delete_sandbox(root, &id)?;
        }
        remember(root, computer, None)?;
        let _ = account_storage::remove(&secret_path(root, &computer.id));
        Ok(())
    }

    fn transport(&self, root: &Path, computer: &Computer) -> Result<Box<dyn Transport>, String> {
        let not_started = "This Boat computer has not started yet.";
        let secret = saved_secret(root, computer)?.ok_or(not_started)?;
        let agent = secret.agent.as_ref().ok_or(not_started)?;
        Ok(agent_transport(agent, &secret.token))
    }

    /// Opens in the browser: the hosted viewer port is not on this device.
    fn viewer(
        &self,
        root: &Path,
        computer: &Computer,
        interactive: bool,
    ) -> Result<Option<String>, String> {
        let Some(secret) = saved_secret(root, computer)? else {
            return Ok(None);
        };
        secret
            .viewer
            .map(|viewer| viewer_url(&viewer, interactive, &secret.vnc_password))
            .transpose()
    }

    fn devtools(&self, _: &Path, _: &Computer) -> Option<String> {
        None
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

    /// This calendar month's machine time at list price, as Boat meters it:
    /// every sandbox the account's wallet shows, deleted ones included, and
    /// each computer's own sandbox.
    fn usage(&self, root: &Path) -> Result<Option<Usage>, String> {
        if !connection(root).connected {
            return Ok(None);
        }
        let period_start = accounts::month_start();
        let since = format!("{period_start}T00:00:00Z");
        let mut total = 0.0;
        let mut cursor: Option<String> = None;
        for _ in 0..20 {
            let mut path = "/sandboxes?include=cost,deletedCost&limit=200".to_string();
            if let Some(cursor) = &cursor {
                path.push_str("&cursor=");
                path.push_str(&query_value(cursor));
            }
            let page = call(root, reqwest::Method::GET, &path, None)?.unwrap_or(Value::Null);
            total += list_cost(&page);
            cursor = page["pageInfo"]["nextCursor"]
                .as_str()
                .filter(|_| page["pageInfo"]["hasMore"] == true)
                .map(str::to_owned);
            if cursor.is_none() {
                break;
            }
        }
        let sandboxes = {
            let _guard = lock().lock().map_err(|e| e.to_string())?;
            read_sandboxes(root).sandboxes
        };
        let mut computers = BTreeMap::new();
        for (computer, id) in sandboxes {
            let path = format!("/sandboxes/{id}/usage?since={}", query_value(&since));
            if let Some(usage) = call(root, reqwest::Method::GET, &path, None)? {
                computers.insert(computer, usage["dollars"].as_f64().unwrap_or(0.0));
            }
        }
        Ok(Some(Usage {
            total_usd: total,
            period_start,
            computers,
        }))
    }
}

/// `value` encoded for a query string.
fn query_value(value: &str) -> String {
    let mut url = reqwest::Url::parse("https://boat.dev/").expect("a valid address");
    url.query_pairs_mut().append_pair("v", value);
    url.query().unwrap_or("v=")[2..].to_string()
}

/// The month's cost of one page of `GET /sandboxes?include=cost,deletedCost`.
fn list_cost(page: &Value) -> f64 {
    let listed: f64 = page["sandboxes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|sandbox| sandbox["cost"]["dollars"].as_f64())
        .sum();
    listed + page["deletedCost"]["dollars"].as_f64().unwrap_or(0.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn computer() -> Computer {
        Computer {
            id: "c0ffee".into(),
            name: "Web App agents".into(),
            owner_kind: "project".into(),
            owner_id: "p".into(),
            provider: super::super::BOAT.into(),
            machine_id: None,
            decisions: String::new(),
            created_at: String::new(),
            last_used_at: None,
            settings: Default::default(),
        }
    }

    fn root() -> PathBuf {
        let root = std::env::temp_dir().join(format!("jackalope-boat-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        root
    }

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
    fn the_account_comes_from_boats_answer() {
        let body = json!({"ok": true, "type": "user.info", "user": {"login": "octocat"}});
        assert_eq!(login(&body).as_deref(), Some("octocat"));
        assert_eq!(login(&json!({"user": {}})), None);
    }

    fn envelope(status: u16, code: &str, message: &str) -> Value {
        json!({"ok": false, "type": "sandbox.error", "status": status, "code": code,
            "message": message, "error": {"code": code, "message": message, "status": status}})
    }

    #[test]
    fn boats_errors_say_what_to_do() {
        assert_eq!(
            api_error(401, &envelope(401, "unauthorized", "Unauthorized")),
            SIGN_IN_AGAIN
        );
        // As Boat answered a create on an account whose trial had ended.
        assert_eq!(
            api_error(
                402,
                &envelope(
                    402,
                    "billing_required",
                    "Start the $20/month Boat plan to create sandboxes."
                )
            ),
            "Start the $20/month Boat plan to create sandboxes. Check your plan at https://boat.dev/dashboard?tab=billing, then try again."
        );
        assert_eq!(
            api_error(402, &Value::Null),
            "Boat needs an active plan for this. Check your plan at https://boat.dev/dashboard?tab=billing, then try again."
        );
        assert!(api_error(403, &envelope(403, "subscription_required", "x")).contains(BILLING_URL));
        for code in ["insufficient_scope", "api_key_action_forbidden"] {
            assert_eq!(
                api_error(403, &envelope(403, code, "no")),
                MISSING_PERMISSION
            );
        }
        let trial = |status, code| api_error(status, &envelope(status, code, "x"));
        assert!(
            trial(403, "trial_machine_class_not_allowed").starts_with("Boat's trial allows only")
        );
        assert!(trial(429, "limit_reached").contains("Boat's trial allows 2 at once"));
        assert!(trial(429, "trial_compute_limit_reached").contains("25 hours"));
        assert!(trial(429, "rate_limited").contains("Try again in a few minutes"));
        assert!(trial(400, "trial_auto_stop_required").contains("2 hours or less"));
        assert!(trial(503, "no_ready_machine").contains("Try again in a minute"));
        assert_eq!(
            api_error(
                409,
                &envelope(409, "sandbox_stopping", "The sandbox is stopping.")
            ),
            "Boat returned 409: The sandbox is stopping."
        );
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
    fn sizes_are_boats_machine_types_at_list_price() {
        let prices: Vec<(&str, f64)> = SIZES.iter().map(|s| (s.id, s.usd_per_hour)).collect();
        assert_eq!(
            prices,
            [("small", 0.018), ("default", 0.036), ("large", 0.072)]
        );
        let mut computer = computer();
        // Records from before sizes get Boat's default.
        assert_eq!(size_for(&computer).id, "default");
        computer.settings.size = Some("small".into());
        assert_eq!(size_for(&computer).id, "small");
        computer.settings.size = Some("huge".into());
        assert_eq!(size_for(&computer).id, "default");
    }

    #[test]
    fn sandboxes_are_created_private_sized_and_with_a_backstop_auto_stop() {
        let mut computer = computer();
        computer.settings.size = Some("large".into());
        let body = create_body(&computer, false);
        assert_eq!(
            body,
            json!({"type": "large", "ttlSeconds": 28800, "name": "jackalope-web-app-agents",
                "labels": {"jackalope-computer": "c0ffee"}, "noEnv": true})
        );
        // Never turns Boat's auto-stop off, except on the trial, which caps it.
        computer.settings.idle_stop_minutes = 0;
        assert_eq!(create_body(&computer, false)["ttlSeconds"], Value::Null);
        assert_eq!(create_body(&computer, true)["ttlSeconds"], 7200);
        computer.settings.idle_stop_minutes = 60;
        assert_eq!(create_body(&computer, true)["ttlSeconds"], 7200);
        assert_eq!(auto_stop(10, false), Some(BACKSTOP_SECONDS));
    }

    #[test]
    fn resumes_keep_the_auto_stop_current_and_move_to_a_changed_size() {
        let mut computer = computer();
        assert_eq!(
            resume_body(&computer, Some("default"), false),
            json!({"ttlSeconds": 28800})
        );
        computer.settings.size = Some("small".into());
        assert_eq!(
            resume_body(&computer, Some("default"), true),
            json!({"ttlSeconds": 7200, "type": "small"})
        );
        assert!(resume_body(&computer, None, false).get("type").is_none());
    }

    #[test]
    fn the_accounts_limits_decide_the_trial_and_refuse_sizes_it_lacks() {
        // As `GET /limits` answered on a trial account.
        let limits = json!({"accessTier": "trial",
            "trialLine": "2 boxes, 75 new/day, 25h of 25h compute left, auto-stop max 2h, no large or xlarge types",
            "machineTypes": [
                {"available": true, "reason": null, "type": "small"},
                {"available": true, "reason": null, "type": "default"},
                {"available": false, "reason": "not during the free trial; the first payment unlocks it", "type": "large"},
                {"available": false, "reason": "needs the $100/month plan or higher", "type": "xlarge"}]});
        assert_eq!(plan(&limits, &SIZES[1]), (true, None));
        let (trial, refused) = plan(&limits, &SIZES[2]);
        assert!(trial);
        assert_eq!(
            refused.unwrap(),
            "Boat does not offer the 8 vCPU · 16 GB size on your account (not during the free trial; the first payment unlocks it). Choose a smaller size."
        );
        // Unknown limits refuse nothing; Boat's own answer then explains.
        assert_eq!(plan(&Value::Null, &SIZES[2]), (false, None));
        assert_eq!(
            plan(&json!({"accessTier": "paid", "trialLine": null}), &SIZES[2]),
            (false, None)
        );
    }

    #[test]
    fn boats_states_map_to_running_stopped_or_missing() {
        let state = |name: &str| state_for(Some(&json!({"state": name})));
        for running in ["ready", "idle", "running"] {
            assert_eq!(state(running), MachineState::Running, "{running}");
        }
        for stopped in [
            "init",
            "provisioning",
            "provisioned",
            "cloning",
            "archiving",
            "archived",
            "error",
        ] {
            assert_eq!(state(stopped), MachineState::Stopped, "{stopped}");
        }
        assert_eq!(state("cancelled"), MachineState::Missing);
        assert_eq!(state_for(None), MachineState::Missing);
        // A stopped disk past Boat's retention cannot be resumed.
        assert_eq!(
            state_for(Some(
                &json!({"state": "archived", "dataExpiredAt": "2026-12-01T00:00:00Z"})
            )),
            MachineState::Missing
        );
    }

    #[test]
    fn hosted_ports_split_the_token_out_of_the_address() {
        let port =
            hosted("https://frazil-pneuma-rallye-8765.on.boat.dev?_token=abc%2Bdef").unwrap();
        assert_eq!(
            port,
            Hosted {
                url: "https://frazil-pneuma-rallye-8765.on.boat.dev".into(),
                token: "abc+def".into(),
            }
        );
        assert_eq!(
            port_headers(&port),
            vec![("Cookie", "_port_auth=abc+def".to_string())]
        );
        assert!(hosted("https://x-8765.on.boat.dev").is_err());
        assert!(hosted("http://x-8765.on.boat.dev?_token=a").is_err());
        assert!(hosted("not a url").is_err());
    }

    #[test]
    fn the_viewer_keeps_its_password_and_options_in_the_fragment() {
        let port = Hosted {
            url: "https://frazil-pneuma-rallye-16080.on.boat.dev".into(),
            token: "t0k".into(),
        };
        assert_eq!(
            viewer_url(&port, false, "pw").unwrap(),
            "https://frazil-pneuma-rallye-16080.on.boat.dev/vnc_lite.html?_token=t0k#&scale=true&view_only=true&password=pw"
        );
        assert!(viewer_url(&port, true, "pw")
            .unwrap()
            .contains("view_only=false"));
    }

    /// The transport sends Boat's port cookie and the agent's own bearer
    /// token, and no `Origin`, which Boat refuses on a write.
    #[test]
    fn the_transport_reaches_the_agent_through_boats_private_port() {
        use std::io::{BufRead, BufReader, Read, Write};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (stream, _) = listener.accept().unwrap();
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut head = Vec::new();
            let mut length = 0;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                if line == "\r\n" {
                    break;
                }
                let lower = line.to_ascii_lowercase();
                if let Some(value) = lower.strip_prefix("content-length:") {
                    length = value.trim().parse().unwrap();
                }
                head.push(line.trim_end().to_string());
            }
            let mut body = vec![0; length];
            reader.read_exact(&mut body).unwrap();
            let answer = br#"{"ok":true,"result":{"exitCode":0}}"#;
            let mut stream = stream;
            write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                answer.len()
            )
            .unwrap();
            stream.write_all(answer).unwrap();
            (head, body)
        });
        let agent = Hosted {
            url: format!("http://{address}"),
            token: "port-secret".into(),
        };
        let mut transport = agent_transport(&agent, "pairing-secret");
        let result = transport
            .call(
                &json!({"action": "exec", "command": "true"}),
                Duration::from_secs(10),
                &std::sync::atomic::AtomicBool::new(false),
            )
            .unwrap();
        assert_eq!(result, json!({"exitCode": 0}));
        let (head, body) = server.join().unwrap();
        assert!(head[0].starts_with("POST /v1/call "));
        let has = |expected: &str| head.iter().any(|line| line.eq_ignore_ascii_case(expected));
        assert!(has("cookie: _port_auth=port-secret"), "{head:?}");
        assert!(has("authorization: Bearer pairing-secret"));
        assert!(!head
            .iter()
            .any(|line| line.to_ascii_lowercase().starts_with("origin:")));
        let sent: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(sent["action"], "exec");
    }

    #[test]
    fn a_computer_without_a_started_sandbox_has_no_transport_or_viewer() {
        let root = root();
        let computer = computer();
        assert_eq!(
            Boat.transport(&root, &computer).err().unwrap(),
            "This Boat computer has not started yet."
        );
        assert_eq!(Boat.viewer(&root, &computer, false), Ok(None));
        assert_eq!(Boat.state(&root, &computer), Ok(MachineState::Missing));
        // Without a sign-in nothing reaches Boat.
        assert_eq!(
            Boat.available(&root, &computer).unwrap_err(),
            "Connect Boat in Settings → Computers."
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_create_key_survives_a_retry_and_changes_for_the_next_sandbox() {
        let root = root();
        let computer = computer();
        let first = create_key(&root, &computer).unwrap();
        assert!(first.starts_with("jackalope-c0ffee-"));
        assert!(first.len() <= 255);
        assert_eq!(create_key(&root, &computer).unwrap(), first);
        remember(&root, &computer, Some("bx_23456789")).unwrap();
        assert_eq!(sandbox(&root, &computer).as_deref(), Some("bx_23456789"));
        assert!(read_sandboxes(&root).creating.is_empty());
        remember(&root, &computer, None).unwrap();
        assert_ne!(create_key(&root, &computer).unwrap(), first);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn the_setup_runs_the_image_on_loopback_with_secrets_from_the_environment() {
        let script = setup_script();
        assert!(script.contains(
            "-p 127.0.0.1:8765:8765 -p 127.0.0.1:16080:6080 \\\n  -e JACKALOPE_COMPUTER_TOKEN -e JACKALOPE_VNC_PASSWORD \"$image\""
        ));
        assert!(script.contains("--restart unless-stopped"));
        assert!(script.contains("--volume jackalope-computer-home:/home/bot"));
        assert!(script.contains(
            "--format '{{ index .Config.Labels \"dev.jackalope.definition\" }}' jackalope-computer"
        ));
        assert!(script.contains("exit 75"));
        // The published image is tried before a build is asked for.
        assert!(script.find("docker pull").unwrap() < script.find("exit 75").unwrap());
        #[cfg(unix)]
        for text in [script.as_str(), UNPACK, BUILD] {
            let checked = std::process::Command::new("/bin/sh")
                .arg("-n")
                .arg("-c")
                .arg(text)
                .output()
                .unwrap();
            assert!(checked.status.success(), "{text}");
        }
        let directory = super::super::image_directory().unwrap();
        let environment = image_environment(&directory).unwrap();
        assert!(environment["JACKALOPE_LOCAL_IMAGE"].starts_with("jackalope-computer:"));
        assert!(
            environment["JACKALOPE_COMPUTER_IMAGE"].starts_with(super::super::image::REPOSITORY)
        );
    }

    #[test]
    fn failed_commands_report_their_last_output_and_retry_only_when_safe() {
        let result =
            json!({"stdout": "a".repeat(1000), "stderr": "Docker did not start in the sandbox."});
        let tail = output_tail(&result);
        assert_eq!(tail.chars().count(), 400);
        assert!(tail.ends_with("Docker did not start in the sandbox."));
        assert!(retryable(409, &envelope(409, "sandbox_starting", "")));
        assert!(!retryable(409, &envelope(409, "sandbox_not_ready", "")));
        let mut restoring = envelope(502, "sandbox_direct_failed", "sandbox_restoring");
        restoring["error"]["details"] = json!({"retryable": true});
        assert!(retryable(502, &restoring));
        restoring["error"]["details"]["retryable"] = json!(false);
        assert!(!retryable(502, &restoring));
    }

    #[test]
    fn usage_adds_the_listed_and_deleted_sandboxes() {
        let page = json!({"sandboxes": [
                {"id": "bx_a", "cost": {"dollars": 0.5}},
                {"id": "bx_b"},
                {"id": "bx_c", "cost": {"dollars": 0.25}}],
            "deletedCost": {"since": "2026-12-01T00:00:00.000Z", "seconds": 49, "dollars": 0.00049}});
        assert!((list_cost(&page) - 0.75049).abs() < 1e-9);
        assert_eq!(list_cost(&Value::Null), 0.0);
        assert_eq!(
            query_value("2026-12-01T00:00:00Z"),
            "2026-12-01T00%3A00%3A00Z"
        );
        let root = root();
        assert_eq!(Boat.usage(&root), Ok(None));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A round trip on a real Boat account: create, agent hello, one agent
    /// request, stop, resume, hello again, delete. Run with
    /// `JACKALOPE_BOAT_LIVE=1 JACKALOPE_BOAT_TOKEN=<access token or scoped API
    /// key> cargo test boat::tests::live -- --ignored --nocapture`. The token
    /// needs the sign-in's scopes. Every sandbox it creates is deleted.
    #[test]
    #[ignore]
    fn live_round_trip() {
        if std::env::var("JACKALOPE_BOAT_LIVE").as_deref() != Ok("1") {
            return;
        }
        let token = std::env::var("JACKALOPE_BOAT_TOKEN").expect("JACKALOPE_BOAT_TOKEN");
        let root = root();
        save(
            &root,
            &Grant {
                tokens: Tokens {
                    access: token,
                    refresh: String::new(),
                    expires_at: chrono::Utc::now().timestamp() + 24 * 60 * 60,
                    scopes: None,
                },
                account: None,
            },
        )
        .unwrap();
        let mut computer = computer();
        computer.id = uuid::Uuid::new_v4().simple().to_string();
        computer.name = "Live test".into();
        computer.settings.size = Some("small".into());

        struct Cleanup<'a>(&'a Path, &'a Computer);
        impl Drop for Cleanup<'_> {
            fn drop(&mut self) {
                match Boat.delete(self.0, self.1) {
                    Ok(()) => eprintln!("cleanup: deleted"),
                    Err(error) => eprintln!("cleanup FAILED, delete by hand: {error}"),
                }
                let _ = account_storage::remove(&grant_path(self.0));
                let _ = std::fs::remove_dir_all(self.0);
            }
        }
        let _cleanup = Cleanup(&root, &computer);

        let began = Instant::now();
        let progress = |line: &str| eprintln!("[{:>6.1}s] {line}", began.elapsed().as_secs_f64());
        let step = |name: &str| eprintln!("[{:>6.1}s] == {name}", began.elapsed().as_secs_f64());

        step("start (create)");
        Boat.start(&root, &computer, &progress).unwrap();
        assert_eq!(Boat.state(&root, &computer), Ok(MachineState::Running));
        step("agent request");
        let mut transport = Boat.transport(&root, &computer).unwrap();
        let ran = transport
            .call(
                &json!({"action": "exec", "command": "echo jackalope-live", "timeout_ms": 10000}),
                Duration::from_secs(30),
                &std::sync::atomic::AtomicBool::new(false),
            )
            .unwrap();
        eprintln!("exec answered: {}", ran["stdout"]);
        assert!(ran["stdout"]
            .as_str()
            .unwrap_or("")
            .contains("jackalope-live"));
        let viewer = Boat.viewer(&root, &computer, false).unwrap().unwrap();
        assert!(viewer.contains("/vnc_lite.html?_token="));
        step("stop");
        Boat.stop(&root, &computer).unwrap();
        let deadline = Instant::now() + STOPPING_WAIT;
        while Boat.state(&root, &computer) != Ok(MachineState::Stopped)
            || info(&root, &sandbox(&root, &computer).unwrap())
                .unwrap()
                .unwrap()["state"]
                != "archived"
        {
            assert!(Instant::now() < deadline, "the sandbox did not stop");
            std::thread::sleep(Duration::from_secs(3));
        }
        step("stopped; start (resume)");
        Boat.start(&root, &computer, &progress).unwrap();
        step("agent request after resume");
        let mut transport = Boat.transport(&root, &computer).unwrap();
        let ran = transport
            .call(
                &json!({"action": "exec", "command": "echo resumed", "timeout_ms": 10000}),
                Duration::from_secs(30),
                &std::sync::atomic::AtomicBool::new(false),
            )
            .unwrap();
        assert!(ran["stdout"].as_str().unwrap_or("").contains("resumed"));
        step("usage");
        let usage = Boat.usage(&root).unwrap().unwrap();
        eprintln!(
            "month so far: ${:.5}, this computer: {:?}",
            usage.total_usd,
            usage.computers.get(&computer.id)
        );
        step("delete");
        Boat.delete(&root, &computer).unwrap();
        assert_eq!(Boat.state(&root, &computer), Ok(MachineState::Missing));
        step("done");
    }
}
