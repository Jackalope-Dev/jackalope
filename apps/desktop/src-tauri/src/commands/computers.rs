//! Bot computers: a persistent machine an agent controls instead of the
//! person's own desktop.
//!
//! A computer belongs to a bot (`owner_kind` `bot`), after the person
//! approves an agent's `computer_request`, to one task (`task`), or to a
//! project whose task agents run on it (`project`, see [`runs`]). Providers
//! implement [`Provider`]: `local-docker` runs a Linux sandbox from the image in
//! `resources/computer`, `remote-machine` reaches the same in-sandbox agent on a
//! machine the person runs, over HTTPS with a pairing secret, `agent37` and
//! `boat` create machines on the person's own Agent37 or Boat account,
//! `github-codespaces` and `fly-sprites` are registered with their account
//! connections (see [`accounts`]) but cannot create computers yet, and
//! `jackalope-hosted` is reserved and unavailable. Every provider speaks the
//! desktop helper's JSON-lines protocol through a [`Transport`], so desktop
//! control, screenshots, input, accessibility snapshots, bounded commands and
//! browser URLs share one path.
//!
//! The index lives in `task-runs-v1/computers/computers.json`; per-computer and
//! per-machine secrets go through `account_storage` and never enter the index,
//! journals or the renderer except as a viewer URL fragment.

pub(crate) mod accounts;
pub(crate) mod agent37;
pub(crate) mod artifacts;
pub(crate) mod boat;
mod browser;
pub(crate) mod codespaces;
pub(crate) mod credentials;
pub(crate) mod docker;
pub(crate) mod image;
#[allow(
    dead_code,
    reason = "providers without Docker install through it once they create computers"
)]
pub(crate) mod linux;
pub(crate) mod mac;
pub(crate) mod platform;
pub(crate) mod policy;
pub(crate) mod pool;
pub(crate) mod protocol;
pub(crate) mod provider_proxy;
pub(crate) mod relay;
pub(crate) mod remote;
pub(crate) mod runner;
pub(crate) mod runs;
pub(crate) mod sprites;
pub(crate) mod sync;
#[cfg(test)]
mod tests;
pub(crate) mod usage;

pub use usage::{launch as launch_idle_stop, shutdown, ComputerPreferences};

use super::{
    account_storage,
    harness::PendingUserPrompt,
    tasks::{TaskRun, TaskRuntime},
};
use rmcp::schemars;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{atomic::AtomicBool, Arc, Mutex, OnceLock},
    time::{Duration, Instant},
};

pub(crate) const LOCAL_DOCKER: &str = "local-docker";
pub(crate) const REMOTE_MACHINE: &str = "remote-machine";
pub(crate) const AGENT37: &str = "agent37";
pub(crate) const BOAT: &str = "boat";
pub(crate) const CODESPACES: &str = "github-codespaces";
pub(crate) const SPRITES: &str = "fly-sprites";
/// Jackalope-hosted computers are planned. Saved records may name them; no
/// provider serves them yet.
pub(crate) const HOSTED: &str = "jackalope-hosted";
const BOT: &str = "bot";
const TASK: &str = "task";
pub(crate) const PROJECT: &str = "project";

/// The Docker build context bundled with the app.
pub(crate) fn image_directory() -> Result<PathBuf, String> {
    super::resources::bundled("resources/computer/Dockerfile")
        .and_then(|dockerfile| dockerfile.parent().map(Path::to_path_buf))
        .ok_or_else(|| "The bot computer image definition is missing. Reinstall Jackalope.".into())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComputerSettings {
    #[serde(default = "default_cpus")]
    pub cpus: f32,
    #[serde(default = "default_memory")]
    pub memory_mb: u32,
    /// Outbound network access. Off removes the viewer and browser ports too.
    #[serde(default = "enabled")]
    pub network: bool,
    /// Host folder mounted read-only at /workspace/project, for task computers.
    #[serde(default)]
    pub project_mount: Option<String>,
    /// Minutes without use before a local sandbox stops; 0 never stops it.
    /// Applies at once and is not part of the container's configuration.
    #[serde(default = "default_idle")]
    pub idle_stop_minutes: u32,
    /// The provider's size id (see [`Size`]). Records without one use the
    /// provider's default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<String>,
    /// The `owner/name` repository the computer is made from, for providers
    /// that make computers from one ([`Provider::prepare`]).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
}

fn default_cpus() -> f32 {
    2.0
}
fn default_memory() -> u32 {
    4096
}
fn enabled() -> bool {
    true
}
fn default_idle() -> u32 {
    usage::DEFAULT_IDLE_MINUTES
}

impl Default for ComputerSettings {
    fn default() -> Self {
        Self {
            cpus: default_cpus(),
            memory_mb: default_memory(),
            network: true,
            project_mount: None,
            idle_stop_minutes: default_idle(),
            size: None,
            repository: None,
        }
    }
}

impl ComputerSettings {
    pub fn validate(&self) -> Result<(), String> {
        if !(0.5..=16.0).contains(&self.cpus) {
            return Err("Choose between 0.5 and 16 CPUs.".into());
        }
        if !(1024..=65536).contains(&self.memory_mb) {
            return Err("Choose between 1 GB and 64 GB of memory.".into());
        }
        if !usage::IDLE_CHOICES.contains(&self.idle_stop_minutes) {
            return Err("Choose 5, 10, 30 or 60 minutes, or never, for the idle stop.".into());
        }
        if let Some(path) = &self.project_mount {
            let path = Path::new(path);
            if !path.is_absolute() || !path.is_dir() {
                return Err("The project folder to share must be an existing folder.".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Computer {
    pub id: String,
    pub name: String,
    /// `bot` or `task`.
    pub owner_kind: String,
    pub owner_id: String,
    /// A provider id such as `local-docker`, `remote-machine` or `agent37`.
    /// Unknown values written by a newer app are kept and reported unavailable.
    pub provider: String,
    /// The paired remote machine, for `remote-machine`.
    #[serde(default)]
    pub machine_id: Option<String>,
    /// Key for saved website decisions: `bot:<id>` or a project ID.
    #[serde(default)]
    pub decisions: String,
    pub created_at: String,
    #[serde(default)]
    pub last_used_at: Option<String>,
    #[serde(default)]
    pub settings: ComputerSettings,
}

#[derive(Default, Serialize, Deserialize)]
struct Index {
    #[serde(default)]
    computers: Vec<Computer>,
}

fn index_lock() -> &'static Mutex<()> {
    static LOCK: OnceLock<Mutex<()>> = OnceLock::new();
    LOCK.get_or_init(Default::default)
}

fn read(root: &Path) -> Result<Index, String> {
    let path = root.join("computers.json");
    if !path.exists() {
        return Ok(Index::default());
    }
    let bytes = super::history::read_bounded(&path, 4_000_000)?;
    serde_json::from_slice(&bytes)
        .map_err(|_| "Saved computers could not be read. The file was left unchanged.".into())
}

fn write(root: &Path, index: &Index) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec_pretty(index).map_err(|e| e.to_string())?;
    super::history::write_atomic(&root.join("computers.json"), &bytes)
}

pub(crate) fn list(root: &Path) -> Result<Vec<Computer>, String> {
    let _guard = index_lock().lock().map_err(|e| e.to_string())?;
    Ok(read(root)?.computers)
}

pub(crate) fn find(root: &Path, kind: &str, owner: &str) -> Option<Computer> {
    list(root)
        .ok()?
        .into_iter()
        .find(|computer| computer.owner_kind == kind && computer.owner_id == owner)
}

fn get(root: &Path, id: &str) -> Result<Computer, String> {
    list(root)?
        .into_iter()
        .find(|computer| computer.id == id)
        .ok_or_else(|| "That computer no longer exists.".into())
}

/// Creates or updates the owner's computer record. Changing the provider of a
/// computer that already has a machine requires deleting it first.
pub(crate) fn configure(
    root: &Path,
    kind: &str,
    owner: &str,
    name: &str,
    provider: &str,
    machine_id: Option<String>,
    settings: ComputerSettings,
    decisions: &str,
) -> Result<Computer, String> {
    if ![BOT, TASK, PROJECT].contains(&kind) || owner.trim().is_empty() || owner.len() > 200 {
        return Err("Choose a bot, task or project computer.".into());
    }
    settings.validate()?;
    let chosen = match self::provider(provider) {
        Ok(chosen) => chosen,
        Err(error) if provider == HOSTED => return Err(error),
        Err(_) => return Err("Choose where this computer runs.".into()),
    };
    chosen.check(root, machine_id.as_deref())?;
    if let Some(size) = settings.size.as_deref() {
        if !chosen.capabilities().resources.iter().any(|s| s.id == size) {
            return Err(format!("{} has no size named {size}.", chosen.label()));
        }
    }
    let _guard = index_lock().lock().map_err(|e| e.to_string())?;
    let mut index = read(root)?;
    if let Some(machine) = machine_id.as_deref().filter(|_| provider == REMOTE_MACHINE) {
        if let Some(other) = index.computers.iter().find(|c| {
            c.machine_id.as_deref() == Some(machine)
                && !(c.owner_kind == kind && c.owner_id == owner)
        }) {
            return Err(format!(
                "That machine is already {}'s computer.",
                other.name
            ));
        }
    }
    let name: String = name.trim().chars().take(80).collect();
    let name = if name.is_empty() {
        "Computer".to_string()
    } else {
        name
    };
    if let Some(existing) = index
        .computers
        .iter_mut()
        .find(|c| c.owner_kind == kind && c.owner_id == owner)
    {
        if existing.provider != provider
            || existing.machine_id != machine_id
            || existing.settings.repository != settings.repository
        {
            return Err("Delete this computer before choosing another kind of machine.".into());
        }
        existing.name = name;
        existing.settings = settings;
        let updated = existing.clone();
        write(root, &index)?;
        return Ok(updated);
    }
    let computer = Computer {
        id: uuid::Uuid::new_v4().simple().to_string(),
        name,
        owner_kind: kind.into(),
        owner_id: owner.into(),
        provider: provider.into(),
        machine_id: machine_id.filter(|_| provider == REMOTE_MACHINE),
        decisions: decisions.into(),
        created_at: chrono::Utc::now().to_rfc3339(),
        last_used_at: None,
        settings,
    };
    index.computers.push(computer.clone());
    write(root, &index)?;
    Ok(computer)
}

fn touch(root: &Path, id: &str) {
    if let Ok(_guard) = index_lock().lock() {
        if let Ok(mut index) = read(root) {
            if let Some(computer) = index.computers.iter_mut().find(|c| c.id == id) {
                computer.last_used_at = Some(chrono::Utc::now().to_rfc3339());
                let _ = write(root, &index);
            }
        }
    }
}

fn hosted_unavailable() -> String {
    "Jackalope-hosted computers are not available yet. Use a local sandbox or your own cloud machine."
        .into()
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ComputerSecret {
    #[serde(default)]
    pub vnc_password: String,
}

fn secret_path(root: &Path, id: &str) -> PathBuf {
    root.join("secrets").join(format!("{id}.bin"))
}

/// The computer's viewer password, created on first use. VNC authentication
/// uses only eight characters; the viewer port is bound to loopback.
pub(crate) fn secret(root: &Path, id: &str) -> Result<ComputerSecret, String> {
    let path = secret_path(root, id);
    if let Some(bytes) = account_storage::read(&path)? {
        if let Ok(secret) = serde_json::from_slice::<ComputerSecret>(&bytes) {
            if !secret.vnc_password.is_empty() {
                return Ok(secret);
            }
        }
    }
    let secret = ComputerSecret {
        vnc_password: vnc_password(),
    };
    std::fs::create_dir_all(root.join("secrets")).map_err(|e| e.to_string())?;
    account_storage::write_json(&path, &secret)?;
    Ok(secret)
}

/// A new viewer password. VNC's password authentication uses only 8 characters.
pub(crate) fn vnc_password() -> String {
    uuid::Uuid::new_v4().simple().to_string()[..8].to_string()
}

/// What a provider reports about a computer's machine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum MachineState {
    Missing,
    Stopped,
    Running,
}

/// A failed request to a computer's agent.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct AgentError {
    /// The agent's reason (`errorCodes` in the computer protocol). `None` for a
    /// failure on this side, or from an agent in an image published before codes.
    pub code: Option<String>,
    pub message: String,
}

/// The agent does not know the action.
pub(crate) const UNSUPPORTED: &str = "unsupported";
/// Retrying the same request cannot succeed.
pub(crate) const PERMANENT: &str = "permanent";

impl AgentError {
    pub fn is(&self, code: &str) -> bool {
        self.code.as_deref() == Some(code)
    }
}

impl From<String> for AgentError {
    fn from(message: String) -> Self {
        Self {
            code: None,
            message,
        }
    }
}

impl From<&str> for AgentError {
    fn from(message: &str) -> Self {
        message.to_owned().into()
    }
}

impl From<AgentError> for String {
    fn from(error: AgentError) -> Self {
        error.message
    }
}

impl std::fmt::Display for AgentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

/// One JSON-lines conversation with a computer's in-sandbox agent.
pub(crate) trait Transport: Send {
    fn call(
        &mut self,
        payload: &Value,
        timeout: Duration,
        canceled: &AtomicBool,
    ) -> Result<Value, AgentError>;
    fn shutdown(&mut self) {}
}

/// One machine shape a provider offers, with its list price while running.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Size {
    pub id: &'static str,
    pub label: &'static str,
    pub cpus: u32,
    pub memory_gb: u32,
    pub usd_per_hour: f64,
}

/// What a provider's computers support, so shared code and the interface
/// never branch on a provider's name.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Capabilities {
    /// A running computer can be stopped on request and started again.
    pub stop: bool,
    /// Jackalope stops it after its idle time; otherwise the provider's own
    /// scheduling applies.
    pub idle_stop: bool,
    /// A running computer can be watched and taken over.
    pub viewer: bool,
    /// The sizes a computer can be created with; empty when there is no choice.
    pub resources: &'static [Size],
}

/// A place bot computers run. Lifecycle methods block and are bounded; actions
/// on a running computer go through [`Provider::transport`]. New providers
/// implement this and register in [`provider`]; one with an account to connect
/// also implements [`accounts::Account`].
pub(crate) trait Provider: Send + Sync {
    /// The provider's name as people see it.
    fn label(&self) -> &'static str;
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    /// Whether a computer can be given to this provider now, before its record
    /// is saved: its account is connected, or its paired machine exists.
    fn check(&self, _root: &Path, _machine_id: Option<&str>) -> Result<(), String> {
        Ok(())
    }
    /// Completes and checks what the provider needs from the owner before the
    /// record is saved, such as the repository a computer is made from.
    /// `project` is the owner's folder for a project computer.
    fn prepare(
        &self,
        _root: &Path,
        _settings: &mut ComputerSettings,
        _project: Option<&Path>,
    ) -> Result<(), String> {
        Ok(())
    }
    /// Ends anything this device keeps open for the computer, such as a local
    /// port forward its transport or viewer goes through. Called when its
    /// connection is released (before a stop, an idle stop or a delete) and as
    /// Jackalope quits; the next use opens it again.
    fn close(&self, _root: &Path, _computer: &Computer) {}
    /// The system the computer runs; the Linux image unless the provider knows otherwise.
    fn platform(&self, _root: &Path, _computer: &Computer) -> platform::HostPlatform {
        platform::HostPlatform::default()
    }
    /// Whether the provider can be used on this device now, with a reason when not.
    fn available(&self, root: &Path, computer: &Computer) -> Result<(), String>;
    fn state(&self, root: &Path, computer: &Computer) -> Result<MachineState, String>;
    /// Creates the machine and its persistent home volume when missing, then starts it.
    fn start(
        &self,
        root: &Path,
        computer: &Computer,
        progress: &dyn Fn(&str),
    ) -> Result<(), String>;
    fn stop(&self, root: &Path, computer: &Computer) -> Result<(), String>;
    /// Removes the machine and everything it stored.
    fn delete(&self, root: &Path, computer: &Computer) -> Result<(), String>;
    fn transport(&self, root: &Path, computer: &Computer) -> Result<Box<dyn Transport>, String>;
    /// noVNC address for watching (`interactive` false) or taking over. The app
    /// embeds only loopback addresses; others open in the browser.
    fn viewer(
        &self,
        root: &Path,
        computer: &Computer,
        interactive: bool,
    ) -> Result<Option<String>, String>;
    /// Chromium DevTools endpoint reachable from this device, when the browser
    /// tools can drive the computer's browser directly.
    fn devtools(&self, root: &Path, computer: &Computer) -> Option<String>;
}

pub(crate) fn provider(name: &str) -> Result<&'static dyn Provider, String> {
    static DOCKER: docker::LocalDocker = docker::LocalDocker;
    static REMOTE: remote::RemoteMachine = remote::RemoteMachine;
    match name {
        LOCAL_DOCKER => Ok(&DOCKER),
        REMOTE_MACHINE => Ok(&REMOTE),
        AGENT37 => Ok(&agent37::Agent37),
        BOAT => Ok(&boat::Boat),
        CODESPACES => Ok(&codespaces::Codespaces),
        SPRITES => Ok(&sprites::Sprites),
        HOSTED => Err(hosted_unavailable()),
        _ => Err("This computer was made by a newer Jackalope. Update to use it.".into()),
    }
}

/// The provider's name as people see it, for records of any age.
pub(crate) fn provider_label(name: &str) -> &'static str {
    match provider(name) {
        Ok(provider) => provider.label(),
        Err(_) if name == HOSTED => "Jackalope-hosted",
        Err(_) => "Unknown machine",
    }
}

/// What a computer is doing right now, for computers starting or stopping in
/// the background. Errors stay until the next lifecycle action.
#[derive(Clone, Default)]
struct Activity {
    phase: Option<String>,
    error: Option<String>,
}

fn activity() -> &'static Mutex<HashMap<String, Activity>> {
    static ACTIVITY: OnceLock<Mutex<HashMap<String, Activity>>> = OnceLock::new();
    ACTIVITY.get_or_init(Default::default)
}

fn set_phase(id: &str, phase: Option<String>, error: Option<String>) {
    if let Ok(mut map) = activity().lock() {
        if phase.is_none() && error.is_none() {
            map.remove(id);
        } else {
            map.insert(id.into(), Activity { phase, error });
        }
    }
}

fn current_activity(id: &str) -> Activity {
    activity()
        .lock()
        .ok()
        .and_then(|map| map.get(id).cloned())
        .unwrap_or_default()
}

type Connection = Arc<Mutex<Box<dyn Transport>>>;

fn connections() -> &'static Mutex<HashMap<String, Connection>> {
    static CONNECTIONS: OnceLock<Mutex<HashMap<String, Connection>>> = OnceLock::new();
    CONNECTIONS.get_or_init(Default::default)
}

fn disconnect(id: &str) {
    let connection = connections().lock().ok().and_then(|mut map| map.remove(id));
    if let Some(connection) = connection {
        if let Ok(mut transport) = connection.try_lock() {
            transport.shutdown();
        }
    }
}

/// Starts a computer on a background thread. Returns at once; the status
/// reports the phase and any failure.
pub(crate) fn start_background(root: PathBuf, computer: Computer) -> Result<(), String> {
    let provider = provider(&computer.provider)?;
    provider.available(&root, &computer)?;
    {
        let mut map = activity().lock().map_err(|e| e.to_string())?;
        if map.get(&computer.id).is_some_and(|a| a.phase.is_some()) {
            return Ok(());
        }
        map.insert(
            computer.id.clone(),
            Activity {
                phase: Some("Starting".into()),
                error: None,
            },
        );
    }
    std::thread::spawn(move || {
        let id = computer.id.clone();
        let progress = |line: &str| {
            let line: String = line.trim().chars().take(160).collect();
            if !line.is_empty() {
                set_phase(&id, Some(line), None);
            }
        };
        match provider.start(&root, &computer, &progress) {
            Ok(()) => {
                usage::note(&root, &computer.id);
                set_phase(&computer.id, None, None);
            }
            Err(error) => set_phase(&computer.id, None, Some(error)),
        }
    });
    Ok(())
}

/// Runs one agent request on a running computer, reusing its connection.
pub(crate) fn call(
    root: &Path,
    computer: &Computer,
    payload: Value,
    timeout: Duration,
    canceled: &AtomicBool,
) -> Result<Value, String> {
    usage::note(root, &computer.id);
    let connection = {
        let mut map = connections().lock().map_err(|e| e.to_string())?;
        match map.get(&computer.id) {
            Some(existing) => existing.clone(),
            None => {
                let transport = provider(&computer.provider)?.transport(root, computer)?;
                let connection: Connection = Arc::new(Mutex::new(transport));
                map.insert(computer.id.clone(), connection.clone());
                connection
            }
        }
    };
    let mut transport = connection.lock().map_err(|e| e.to_string())?;
    transport
        .call(&payload, timeout, canceled)
        .map_err(String::from)
}

/// How long agent work waits for a stopped computer to start before it is
/// told to call again (a first image build takes longer).
const START_WAIT: Duration = Duration::from_secs(90);

/// The computer ready for agent work. A stopped computer starts and the call
/// waits for it within [`START_WAIT`]; past that the agent is told to retry.
pub(crate) fn ready(root: &Path, computer: &Computer) -> Result<(), String> {
    ready_within(root, computer, START_WAIT)
}

pub(crate) fn ready_within(root: &Path, computer: &Computer, wait: Duration) -> Result<(), String> {
    usage::note(root, &computer.id);
    let provider = provider(&computer.provider)?;
    let deadline = Instant::now() + wait;
    let mut started = false;
    loop {
        let busy = current_activity(&computer.id);
        if busy.phase.is_some() || usage::is_stopping(&computer.id) {
            if Instant::now() >= deadline {
                let phase = busy.phase.unwrap_or_else(|| "Stopping".into());
                return Err(format!(
                    "{} is starting ({phase}). Call again in about a minute.",
                    computer.name
                ));
            }
            std::thread::sleep(Duration::from_millis(500));
            continue;
        }
        provider.available(root, computer)?;
        if provider.state(root, computer)? == MachineState::Running {
            usage::note(root, &computer.id);
            return Ok(());
        }
        if let Some(error) = busy.error {
            set_phase(&computer.id, None, None);
            return Err(format!("{} could not start: {error}", computer.name));
        }
        if started {
            return Err(format!(
                "{} did not start. Call again in about a minute.",
                computer.name
            ));
        }
        start_background(root.to_path_buf(), computer.clone())?;
        started = true;
    }
}

/// A run's computer: the one its agent runs on, its bot's, or the one the
/// person approved for its task. An agent on a computer acts on that same
/// machine, so its desktop and browser are where its files and servers are.
pub(crate) fn for_run(runtime: &TaskRuntime, run: &TaskRun) -> Option<Computer> {
    let root = runtime.computers_root();
    if let Some(remote) = run.remote.as_ref() {
        if let Some(computer) = list(&root)
            .unwrap_or_default()
            .into_iter()
            .find(|computer| computer.id == remote.computer_id)
        {
            return Some(computer);
        }
    }
    if let Some(hub) = super::bot_hub::installed() {
        if let Ok((bot, _)) = hub.caller(run) {
            return find(&root, BOT, &bot.id);
        }
    }
    find(&root, TASK, &run.task_id)
}

pub(crate) fn for_run_id(runtime: &TaskRuntime, run_id: &str) -> Option<Computer> {
    for_run(runtime, &runtime.run_snapshot(run_id)?)
}

/// The guard a task browser uses to drive the attempt's computer's own
/// browser, for runs that have one.
pub(super) fn browser_guard(
    runtime: &TaskRuntime,
    run_id: &str,
) -> Result<Option<std::sync::Arc<dyn super::browser::ProfileGuard>>, String> {
    browser::guard(runtime, run_id)
}

#[derive(Clone, Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ComputerRequestInput {
    #[schemars(
        description = "One sentence the person sees explaining why the task needs its own computer."
    )]
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ComputerExecInput {
    #[schemars(
        description = "Shell command run with bash -lc inside the computer, as its unprivileged user. Never include secrets."
    )]
    pub command: String,
    #[schemars(description = "Maximum run time in milliseconds, 1000 to 600000 (default 30000).")]
    #[serde(default)]
    pub timeout_ms: Option<u64>,
    #[schemars(
        description = "Working directory inside the computer (default the home folder). A shared project is at /workspace/project, read-only."
    )]
    #[serde(default)]
    pub cwd: Option<String>,
}

const ALLOW: &str = "Allow a sandbox computer";
const ALLOW_PROJECT: &str = "Allow, and share this project read-only";
const DECLINE: &str = "Do not allow";
const INSTRUCTION: &str = "desktop_control now acts on this computer without access questions: take a snapshot or screenshot, then act by ref or coordinates. Browser tools drive its Chromium when its network is on, and each site asks the person before first use. computer_exec runs bounded shell commands inside it. It is not the person's machine; never type the person's secrets into it.";

fn pending_requests() -> &'static Mutex<HashMap<String, String>> {
    static PENDING: OnceLock<Mutex<HashMap<String, String>>> = OnceLock::new();
    PENDING.get_or_init(Default::default)
}

fn describe(root: &Path, computer: &Computer) -> Value {
    let state = provider(&computer.provider)
        .and_then(|p| p.state(root, computer))
        .map(state_name)
        .unwrap_or("unavailable");
    json!({"computer": computer.name, "provider": computer.provider, "state": state,
        "network": computer.settings.network, "instruction": INSTRUCTION})
}

/// `computer_request`: reports the run's computer, starting it when stopped,
/// or asks the person to give this task one.
pub async fn request_for_run(
    runtime: TaskRuntime,
    run: TaskRun,
    input: ComputerRequestInput,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || request_blocking(&runtime, &run, input))
        .await
        .map_err(|e| e.to_string())?
}

fn request_blocking(
    runtime: &TaskRuntime,
    run: &TaskRun,
    input: ComputerRequestInput,
) -> Result<Value, String> {
    let root = runtime.computers_root();
    if let Some(computer) = for_run(runtime, run) {
        let mut value = describe(&root, &computer);
        if let Err(message) = ready(&root, &computer) {
            value["status"] = json!("starting");
            value["message"] = json!(message);
        } else {
            value["status"] = json!("ready");
        }
        return Ok(value);
    }
    if super::bot_hub::installed().is_some_and(|hub| hub.is_bot_run(run)) {
        return Err("This bot has no computer. The person can add one in the bot's settings under Computer.".into());
    }
    let pending = pending_requests()
        .lock()
        .map_err(|e| e.to_string())?
        .get(&run.id)
        .cloned();
    let Some(prompt_id) = pending else {
        if !super::harness::can_ask(&run) {
            return Err(super::harness::QUESTION_LIMIT_REACHED.into());
        }
        let reason = input
            .reason
            .filter(|reason| !reason.trim().is_empty())
            .map(|reason| {
                format!(
                    " The agent says: \u{201c}{}\u{201d}",
                    reason.trim().chars().take(300).collect::<String>()
                )
            })
            .unwrap_or_default();
        let prompt = PendingUserPrompt::choice(
            &run.id,
            "Sandbox computer",
            format!("The agent asks for its own sandbox computer: a separate Linux desktop with a browser, running in Docker on this device. It cannot see your desktop or files unless you share this project read-only.{reason}"),
            vec![DECLINE.into(), ALLOW.into(), ALLOW_PROJECT.into()],
        );
        if !super::site_gate::push_if_running(runtime, &run.id, &prompt)? {
            return Err("This attempt has ended.".into());
        }
        pending_requests()
            .lock()
            .map_err(|e| e.to_string())?
            .insert(run.id.clone(), prompt.id.clone());
        return Ok(json!({"status":"pending","questionId":prompt.id,
            "instruction":"Wait for the person to answer, then call computer_request again."}));
    };
    let fresh = runtime
        .run_snapshot(&run.id)
        .ok_or("This attempt has ended.")?;
    let prompt = fresh
        .prompts
        .iter()
        .find(|p| p.id == prompt_id)
        .ok_or("The computer question is no longer available.")?;
    if prompt.status == "pending" {
        return Ok(json!({"status":"pending","questionId":prompt_id}));
    }
    pending_requests()
        .lock()
        .map_err(|e| e.to_string())?
        .remove(&run.id);
    let answer = prompt.answer.clone().unwrap_or_default();
    if answer != ALLOW && answer != ALLOW_PROJECT {
        return Err(
            "The person declined a sandbox computer for this task. Continue without one.".into(),
        );
    }
    let settings = ComputerSettings {
        project_mount: (answer == ALLOW_PROJECT).then(|| run.workspace.clone()),
        ..Default::default()
    };
    let name: String = format!("Task computer: {}", run.prompt.trim())
        .chars()
        .take(80)
        .collect();
    let computer = configure(
        &root,
        TASK,
        &run.task_id,
        &name,
        LOCAL_DOCKER,
        None,
        settings,
        &run.project_id,
    )?;
    runtime.update(&run.id, |r| {
        r.activity.push(format!(
            "You gave this task a sandbox computer{}.",
            if answer == ALLOW_PROJECT {
                " with the project shared read-only"
            } else {
                ""
            }
        ))
    });
    let mut value = describe(&root, &computer);
    match ready(&root, &computer) {
        Ok(()) => value["status"] = json!("ready"),
        Err(message) => {
            value["status"] = json!("starting");
            value["message"] = json!(message);
        }
    }
    Ok(value)
}

/// `computer_exec`: one bounded shell command inside the run's computer.
pub async fn exec_for_run(
    runtime: TaskRuntime,
    run: TaskRun,
    input: ComputerExecInput,
) -> Result<Value, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = runtime.computers_root();
        let computer = for_run(&runtime, &run).ok_or(
            "This task has no computer. Call computer_request first, or use a bot with a computer.",
        )?;
        ready(&root, &computer)?;
        let timeout = input.timeout_ms.unwrap_or(30_000).clamp(1000, 600_000);
        let value = call(
            &root,
            &computer,
            json!({"action":"exec","command":input.command,"timeout_ms":timeout,"cwd":input.cwd}),
            Duration::from_millis(timeout) + Duration::from_secs(15),
            &AtomicBool::new(false),
        )?;
        let summary: String = input.command.chars().take(80).collect();
        runtime.update(&run.id, |r| {
            r.activity.push(format!(
                "Ran in {}: {summary} (exit {})",
                computer.name, value["exitCode"]
            ))
        });
        let mut value = value;
        value["untrustedContent"] = json!(true);
        Ok(value)
    })
    .await
    .map_err(|e| e.to_string())?
}

pub fn release_run(run_id: &str) {
    if let Ok(mut pending) = pending_requests().lock() {
        pending.remove(run_id);
    }
    super::desktop_control::computer::close(run_id);
}

fn state_name(state: MachineState) -> &'static str {
    match state {
        MachineState::Missing => "not-created",
        MachineState::Stopped => "stopped",
        MachineState::Running => "running",
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ComputerStatus {
    #[serde(flatten)]
    pub computer: Computer,
    pub provider_label: String,
    /// A running computer can be stopped from here.
    pub can_stop: bool,
    /// Jackalope stops it after its idle time, which can be changed.
    pub idle_stop: bool,
    /// not-created, stopped, running, starting or unavailable.
    pub state: String,
    pub phase: Option<String>,
    pub error: Option<String>,
    /// Whether a viewer can be opened now.
    pub viewer: bool,
    /// Stopped, and starting it would give a viewer.
    pub startable: bool,
    /// An active run or an open viewer holds it, so it is not stopped.
    pub in_use: bool,
    /// Stopped by the idle stop; it starts again when next used.
    pub stopped_idle: bool,
    /// Idle time and when it stops, or why it stopped, after the state.
    pub usage: Option<String>,
}

/// A local sandbox without network access publishes no viewer or browser port.
fn screen_reachable(computer: &Computer) -> bool {
    computer.provider != LOCAL_DOCKER || computer.settings.network
}

pub(crate) fn status(root: &Path, computer: Computer) -> ComputerStatus {
    let busy = current_activity(&computer.id);
    let provider = provider(&computer.provider);
    let capabilities = provider
        .as_ref()
        .map(|p| p.capabilities())
        .unwrap_or_default();
    let (state, mut error) = match provider.and_then(|p| {
        p.available(root, &computer)
            .and_then(|_| p.state(root, &computer))
    }) {
        Ok(state) => (state_name(state).to_string(), None),
        Err(error) => ("unavailable".to_string(), Some(error)),
    };
    let state = if busy.phase.is_some() {
        "starting".to_string()
    } else {
        state
    };
    if busy.error.is_some() {
        error = busy.error;
    }
    let usage = usage::view(&computer, &state);
    ComputerStatus {
        in_use: usage.in_use,
        stopped_idle: usage.stopped_idle,
        usage: usage.line,
        viewer: state == "running" && capabilities.viewer && screen_reachable(&computer),
        startable: state == "stopped" && capabilities.viewer && screen_reachable(&computer),
        provider_label: provider_label(&computer.provider).into(),
        can_stop: capabilities.stop,
        idle_stop: capabilities.idle_stop,
        computer,
        state,
        phase: busy.phase,
        error,
    }
}

pub(crate) fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> impl std::future::Future<Output = Result<T, String>> {
    async move {
        tauri::async_runtime::spawn_blocking(work)
            .await
            .map_err(|e| e.to_string())?
    }
}

macro_rules! tauri_commands {
    ($next:ident $finish:ident [$($done:tt)*] $($rest:tt)*) => {
        $next!($finish [$($done)*
            commands::computers::computer_docker_status,
            commands::computers::computer_list,
            commands::computers::computer_status,
            commands::computers::computer_configure,
            commands::computers::computer_prepare,
            commands::computers::computer_start,
            commands::computers::computer_stop,
            commands::computers::computer_delete,
            commands::computers::computer_viewer,
            commands::computers::computer_viewer_lease,
            commands::computers::computer_idle_timeout,
            commands::computers::computer_preferences,
            commands::computers::computer_set_preferences,
            commands::computers::computer_machines,
            commands::computers::computer_machine_add,
            commands::computers::computer_machine_test,
            commands::computers::computer_machine_remove,
            commands::computers::computer_mac_setup,
            commands::computers::computer_agent_credentials,
            commands::computers::computer_set_agent_credential,
            commands::computers::computer_agent37,
            commands::computers::computer_set_agent37_key,
            commands::computers::computer_agent37_usage,
            commands::computers::accounts::computer_providers,
            commands::computers::accounts::computer_provider_check,
            commands::computers::accounts::computer_provider_usage,
            commands::computers::accounts::computer_provider_repositories,
            commands::computers::accounts::computer_provider_token,
            commands::computers::accounts::computer_provider_oauth_begin,
            commands::computers::accounts::computer_provider_oauth_complete,
            commands::computers::accounts::computer_provider_oauth_cancel,
            commands::computers::accounts::computer_provider_disconnect,
        ] $($rest)*)
    };
}
pub(crate) use tauri_commands;

#[tauri::command]
pub async fn computer_docker_status() -> Result<docker::DockerStatus, String> {
    blocking(|| Ok(docker::detect())).await
}

#[tauri::command]
pub async fn computer_list(
    state: tauri::State<'_, TaskRuntime>,
) -> Result<Vec<ComputerStatus>, String> {
    let runtime = state.inner().clone();
    let root = state.computers_root();
    blocking(move || {
        usage::refresh_run_leases(&runtime);
        Ok(list(&root)?
            .into_iter()
            .map(|computer| status(&root, computer))
            .collect())
    })
    .await
}

#[tauri::command]
pub async fn computer_status(
    owner_kind: String,
    owner_id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<Option<ComputerStatus>, String> {
    let runtime = state.inner().clone();
    let root = state.computers_root();
    blocking(move || {
        usage::refresh_run_leases(&runtime);
        Ok(find(&root, &owner_kind, &owner_id).map(|computer| status(&root, computer)))
    })
    .await
}

#[tauri::command]
pub async fn computer_configure(
    owner_kind: String,
    owner_id: String,
    owner_name: String,
    provider: String,
    machine_id: Option<String>,
    settings: ComputerSettings,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<ComputerStatus, String> {
    if owner_kind != BOT && owner_kind != PROJECT {
        return Err(
            "Only bots and projects get a computer from settings; tasks ask for one.".into(),
        );
    }
    let runtime = state.inner().clone();
    let root = state.computers_root();
    blocking(move || {
        let settings = prepare(&runtime, &owner_kind, &owner_id, &provider, settings)?;
        let (name, decisions) = if owner_kind == PROJECT {
            (format!("{} agents", owner_name.trim()), owner_id.clone())
        } else {
            (
                format!("{} computer", owner_name.trim()),
                format!("bot:{owner_id}"),
            )
        };
        let computer = configure(
            &root,
            &owner_kind,
            &owner_id,
            &name,
            &provider,
            machine_id,
            settings,
            &decisions,
        )?;
        Ok(status(&root, computer))
    })
    .await
}

/// The owner's settings as [`Provider::prepare`] completes them, for a
/// provider that knows it.
fn prepare(
    runtime: &TaskRuntime,
    owner_kind: &str,
    owner_id: &str,
    provider: &str,
    mut settings: ComputerSettings,
) -> Result<ComputerSettings, String> {
    let Ok(chosen) = self::provider(provider) else {
        return Ok(settings);
    };
    let folder = (owner_kind == PROJECT)
        .then(|| super::project_registry::record(runtime, owner_id))
        .flatten()
        .map(|project| PathBuf::from(project.path));
    chosen.prepare(&runtime.computers_root(), &mut settings, folder.as_deref())?;
    Ok(settings)
}

/// What [`computer_configure`] would save for these settings, such as the
/// repository a project's computer is made from, or why it would refuse.
#[tauri::command]
pub async fn computer_prepare(
    owner_kind: String,
    owner_id: String,
    provider: String,
    settings: ComputerSettings,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<ComputerSettings, String> {
    let runtime = state.inner().clone();
    blocking(move || prepare(&runtime, &owner_kind, &owner_id, &provider, settings)).await
}

#[tauri::command]
pub async fn computer_start(
    id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<ComputerStatus, String> {
    let root = state.computers_root();
    blocking(move || {
        let computer = get(&root, &id)?;
        set_phase(&id, None, None);
        start_background(root.clone(), computer.clone())?;
        Ok(status(&root, computer))
    })
    .await
}

#[tauri::command]
pub async fn computer_stop(
    id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<ComputerStatus, String> {
    let root = state.computers_root();
    blocking(move || {
        let computer = get(&root, &id)?;
        stop(&root, &computer)?;
        Ok(status(&root, computer))
    })
    .await
}

pub(crate) fn stop(root: &Path, computer: &Computer) -> Result<(), String> {
    usage::release_connections(root, computer);
    set_phase(&computer.id, None, None);
    provider(&computer.provider)?.stop(root, computer)
}

/// Deletes the machine, its home volume and saved secret, then the record.
#[tauri::command]
pub async fn computer_delete(
    id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<(), String> {
    let root = state.computers_root();
    blocking(move || delete(&root, &id)).await
}

pub(crate) fn delete(root: &Path, id: &str) -> Result<(), String> {
    let computer = get(root, id)?;
    if current_activity(id).phase.is_some() {
        return Err("Wait for the computer to finish starting, then delete it.".into());
    }
    usage::release_connections(root, &computer);
    if let Ok(provider) = provider(&computer.provider) {
        provider.delete(root, &computer)?;
    }
    let _ = account_storage::remove(&secret_path(root, id));
    set_phase(id, None, None);
    let _guard = index_lock().lock().map_err(|e| e.to_string())?;
    let mut index = read(root)?;
    index.computers.retain(|c| c.id != id);
    write(root, &index)
}

/// A viewer address, starting a stopped computer first. `lease` names the
/// open viewer; it renews the lease with [`computer_viewer_lease`] while open.
#[tauri::command]
pub async fn computer_viewer(
    id: String,
    interactive: bool,
    lease: Option<String>,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<Option<String>, String> {
    let root = state.computers_root();
    blocking(move || {
        let computer = get(&root, &id)?;
        if computer.provider == LOCAL_DOCKER && !computer.settings.network {
            return Ok(None);
        }
        if let Some(lease) = &lease {
            usage::hold_viewer(&root, &id, lease);
        }
        ready(&root, &computer)?;
        provider(&computer.provider)?.viewer(&root, &computer, interactive)
    })
    .await
}

/// Renews (`open`) or releases an open viewer's hold on a computer.
#[tauri::command]
pub async fn computer_viewer_lease(
    id: String,
    lease: String,
    open: bool,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<(), String> {
    if open {
        usage::hold_viewer(&state.computers_root(), &id, &lease);
    } else {
        usage::release_viewer(&id, &lease);
    }
    Ok(())
}

/// Sets how long a computer may sit unused before it stops.
#[tauri::command]
pub async fn computer_idle_timeout(
    id: String,
    minutes: u32,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<ComputerStatus, String> {
    let root = state.computers_root();
    blocking(move || {
        let computer = set_idle_timeout(&root, &id, minutes)?;
        Ok(status(&root, computer))
    })
    .await
}

pub(crate) fn set_idle_timeout(root: &Path, id: &str, minutes: u32) -> Result<Computer, String> {
    ComputerSettings {
        idle_stop_minutes: minutes,
        ..Default::default()
    }
    .validate()?;
    let _guard = index_lock().lock().map_err(|e| e.to_string())?;
    let mut index = read(root)?;
    let computer = index
        .computers
        .iter_mut()
        .find(|c| c.id == id)
        .ok_or("That computer no longer exists.")?;
    computer.settings.idle_stop_minutes = minutes;
    let updated = computer.clone();
    write(root, &index)?;
    Ok(updated)
}

#[tauri::command]
pub async fn computer_preferences(
    state: tauri::State<'_, TaskRuntime>,
) -> Result<ComputerPreferences, String> {
    let root = state.computers_root();
    blocking(move || Ok(usage::preferences(&root))).await
}

#[tauri::command]
pub async fn computer_set_preferences(
    preferences: ComputerPreferences,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<ComputerPreferences, String> {
    let root = state.computers_root();
    blocking(move || {
        usage::save_preferences(&root, &preferences)?;
        Ok(preferences)
    })
    .await
}

/// A run's computer as the Screen view shows it.
pub(crate) fn view_for_run(runtime: &TaskRuntime, run_id: &str) -> Option<ComputerStatus> {
    let computer = for_run_id(runtime, run_id)?;
    usage::refresh_run_leases(runtime);
    Some(status(&runtime.computers_root(), computer))
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MachinesView {
    pub machines: Vec<remote::Machine>,
    /// Whether Jackalope-hosted computers can be chosen yet.
    pub hosted_available: bool,
    /// The published computer image for this version, for a cloud machine's
    /// start command; empty when the bundled definition cannot be read.
    pub image: String,
}

#[tauri::command]
pub async fn computer_machines(
    state: tauri::State<'_, TaskRuntime>,
) -> Result<MachinesView, String> {
    let root = state.computers_root();
    blocking(move || {
        Ok(MachinesView {
            machines: remote::machines(&root)?,
            hosted_available: false,
            image: image_directory()
                .and_then(|directory| image::published(&directory))
                .unwrap_or_default(),
        })
    })
    .await
}

/// Pairs a machine after checking that it answers with the secret.
#[tauri::command]
pub async fn computer_machine_add(
    name: String,
    url: String,
    secret: String,
    viewer_url: Option<String>,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<remote::Machine, String> {
    let root = state.computers_root();
    remote::add(&root, &name, &url, &secret, viewer_url).await
}

#[tauri::command]
pub async fn computer_machine_test(
    id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<remote::MachineHealth, String> {
    let root = state.computers_root();
    let (machine, token) = blocking({
        let root = root.clone();
        move || {
            let machine = remote::machine(&root, &id)?;
            let token = remote::token(&root, &id)?;
            Ok((machine, token))
        }
    })
    .await?;
    let health = remote::health(&machine.url, &token).await;
    if let Some(platform) = health.platform.clone() {
        blocking(move || remote::learn(&root, &machine.id, &platform)).await?;
    }
    Ok(health)
}

/// Writes the setup script for a Mac with this version's agent and returns
/// its path, for the person to copy to the Mac.
#[tauri::command]
pub async fn computer_mac_setup(state: tauri::State<'_, TaskRuntime>) -> Result<String, String> {
    let root = state.computers_root();
    blocking(move || {
        let path = mac::write(&root, &image_directory()?)?;
        Ok(path.to_string_lossy().into_owned())
    })
    .await
}

#[tauri::command]
pub async fn computer_machine_remove(
    id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<(), String> {
    let root = state.computers_root();
    blocking(move || remote::remove(&root, &id)).await
}

/// Which agent sign-ins for computers are saved; values never leave native storage.
#[tauri::command]
pub async fn computer_agent_credentials(
    state: tauri::State<'_, TaskRuntime>,
) -> Result<Vec<credentials::CredentialStatus>, String> {
    let root = state.computers_root();
    blocking(move || credentials::status(&root)).await
}

/// Saves an agent sign-in for computers, or removes it when `value` is empty.
#[tauri::command]
pub async fn computer_set_agent_credential(
    id: String,
    value: Option<String>,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<Vec<credentials::CredentialStatus>, String> {
    let root = state.computers_root();
    blocking(move || {
        let value = value.filter(|value| !value.trim().is_empty());
        credentials::set(&root, &id, value.as_deref())?;
        credentials::status(&root)
    })
    .await
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Agent37View {
    pub connected: bool,
}

#[tauri::command]
pub async fn computer_agent37(state: tauri::State<'_, TaskRuntime>) -> Result<Agent37View, String> {
    let root = state.computers_root();
    blocking(move || {
        Ok(Agent37View {
            connected: agent37::has_key(&root),
        })
    })
    .await
}

/// Saves the Agent37 API key after checking it, or removes it when `key` is empty.
#[tauri::command]
pub async fn computer_set_agent37_key(
    key: Option<String>,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<Agent37View, String> {
    let root = state.computers_root();
    blocking(move || {
        let key = key.filter(|key| !key.trim().is_empty());
        agent37::set_key(&root, key.as_deref())?;
        Ok(Agent37View {
            connected: agent37::has_key(&root),
        })
    })
    .await
}

#[tauri::command]
pub async fn computer_agent37_usage(
    state: tauri::State<'_, TaskRuntime>,
) -> Result<agent37::Agent37Usage, String> {
    let root = state.computers_root();
    blocking(move || agent37::usage(&root)).await
}
