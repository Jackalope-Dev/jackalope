use super::{
    browser::view::{self as shown, Expect},
    harness::PendingUserPrompt,
    site_gate::{self, Check, Loopback, Refused, SiteGate},
    tasks::{TaskRun, TaskRuntime},
};
use rmcp::schemars;
mod actions;
pub mod attach;
mod compact;
pub(crate) mod computer;
mod elements;
pub mod grant;
pub(crate) mod helper;
pub mod indicator;
pub mod platform;
mod portal;
#[cfg(target_os = "linux")]
mod portal_linux;
use grant::{Choice, Grant, Scope};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DesktopRequest {
    #[schemars(
        description = "request_access, snapshot, screenshot, wait_for, focus, list_windows, switch_window, open_app, click, double_click, right_click, drag, type, set_value, press, scroll, invoke, select, batch, clipboard_read, clipboard_write or release. Input returns what changed and the next snapshot_id. Status paused or background: call again."
    )]
    pub action: String,
    #[schemars(
        description = "request_access: window (default), app or desktop; ask for the narrowest"
    )]
    pub scope: Option<String>,
    #[schemars(description = "request_access: the app you need. open_app: the program to open")]
    pub app: Option<String>,
    #[schemars(description = "request_access: one sentence the person sees")]
    pub reason: Option<String>,
    #[schemars(description = "The latest snapshot ID; required for input")]
    pub snapshot_id: Option<String>,
    #[schemars(description = "Element ref such as e12; preferred over coordinates")]
    pub element: Option<String>,
    #[schemars(description = "Target by accessible name instead of element")]
    pub name: Option<String>,
    #[schemars(description = "Narrows name to a role such as Button")]
    pub role: Option<String>,
    #[schemars(description = "drag: destination element ref")]
    pub to_element: Option<String>,
    #[schemars(description = "switch_window: window ID from list_windows")]
    pub window: Option<String>,
    #[schemars(description = "Pixels within the captured window, when no element fits")]
    pub x: Option<i32>,
    pub y: Option<i32>,
    #[schemars(description = "drag: destination coordinates")]
    pub to_x: Option<i32>,
    pub to_y: Option<i32>,
    #[schemars(
        description = "Text to type, set, select, put on the clipboard or wait for. Never secrets."
    )]
    pub text: Option<String>,
    #[schemars(
        description = "press: a key or chord such as Enter, Shift+Tab or Primary+s (Command on macOS, Control elsewhere)"
    )]
    pub key: Option<String>,
    #[schemars(description = "Scroll notches, -10 to 10; positive scrolls up")]
    pub wheel: Option<i32>,
    #[schemars(
        description = "Monitor index from list_windows, for a desktop grant with no window"
    )]
    pub monitor: Option<u32>,
    #[schemars(description = "snapshot: only the web page of a browser window, in more depth")]
    pub page: Option<bool>,
    #[schemars(description = "wait_for: longest wait in milliseconds, up to 15000")]
    pub timeout_ms: Option<u64>,
    #[schemars(description = "snapshot: every element as JSON with bounds")]
    pub full: Option<bool>,
    #[schemars(description = "snapshot: add each element's bounds")]
    pub bounds: Option<bool>,
    #[schemars(description = "snapshot: size limit in characters")]
    pub max_chars: Option<usize>,
    #[schemars(
        description = "batch: input actions run in order; the first failure stops the rest"
    )]
    #[serde(default)]
    pub steps: Vec<DesktopStep>,
    #[schemars(description = "Input: what the window must show afterwards")]
    pub expect: Option<Expect>,
    #[schemars(
        description = "Ignored: the person is asked before a click that pays, sends or deletes"
    )]
    pub confirm: Option<bool>,
}

/// One input action of a batch.
#[derive(Clone, Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DesktopStep {
    pub action: String,
    pub element: Option<String>,
    pub name: Option<String>,
    pub role: Option<String>,
    pub to_element: Option<String>,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub to_x: Option<i32>,
    pub to_y: Option<i32>,
    pub text: Option<String>,
    pub key: Option<String>,
    pub wheel: Option<i32>,
    pub confirm: Option<bool>,
}

impl DesktopStep {
    /// The step as a request of its own against the snapshot `snapshot_id`.
    pub(crate) fn request(&self, snapshot_id: Option<String>) -> DesktopRequest {
        let step = self.clone();
        DesktopRequest {
            action: step.action,
            snapshot_id,
            element: step.element,
            name: step.name,
            role: step.role,
            to_element: step.to_element,
            x: step.x,
            y: step.y,
            to_x: step.to_x,
            to_y: step.to_y,
            text: step.text,
            key: step.key,
            wheel: step.wheel,
            confirm: step.confirm,
            ..Default::default()
        }
    }
}

impl DesktopRequest {
    /// Whether the target is an element, by ref or by description.
    pub(crate) fn targets_element(&self) -> bool {
        self.element.is_some() || self.described()
    }

    /// Whether the target is given by name or role instead of a ref.
    pub(crate) fn described(&self) -> bool {
        self.name.is_some() || self.role.is_some()
    }

    /// Whether the request uses fields a bot computer's desktop does not read.
    fn device_only(&self) -> bool {
        self.action == "batch"
            || self.described()
            || self.expect.is_some()
            || self.full.is_some()
            || self.bounds.is_some()
            || self.max_chars.is_some()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Window {
    handle: String,
    pid: u32,
    started: String,
    title: String,
    class: String,
    /// Stable app key: image name on Windows, bundle ID on macOS. Older helpers omit it.
    #[serde(default)]
    app: String,
    #[serde(default, rename = "appName")]
    app_name: String,
}

/// One desktop action shown in the Screen view. Input actions keep a small
/// capture of the window afterwards.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopActionRecord {
    pub at: String,
    pub action: String,
    pub summary: String,
    /// accessibility, pointer or keyboard for input actions.
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default)]
    pub focus_changed: bool,
    #[serde(default)]
    pub site: Option<String>,
    #[serde(default)]
    pub capture: Option<super::harness::ScreenshotArtifact>,
}

const ACTION_LOG_LIMIT: usize = 200;
/// The person's own browser: their local services are asked about like any site.
const SITE_LOOPBACK: Loopback = Loopback::Asked;
/// How long one call waits for Resume or for a backgrounded window to come forward,
/// within the bridge's tool timeout; the agent calls again to keep waiting.
pub(crate) const MCP_WAIT: Duration = Duration::from_secs(50);
/// After this many calls in a row that found control paused, stop telling the agent to
/// keep waiting and have it ask the person instead.
const WAIT_CALLS: u32 = 6;
const WAIT_POLL: Duration = Duration::from_millis(250);
/// The indicator's reason while active but not in front (the person works elsewhere).
pub(crate) const BACKGROUND: &str = "background";
/// How the helpers refuse focus-needing input to a background window.
const BACKGROUND_REFUSAL: &str = "is in the background";
/// Refusal for anything but observing a window attached for reading.
const READ_ONLY: &str = "The person attached this window for reading only. Snapshot, screenshot, wait_for and list_windows work; ask in the conversation if you need to click or type.";
/// How long a snapshot's refs may be used for input.
const SNAPSHOT_TTL: Duration = Duration::from_secs(60);
/// The pause between a `wait_for`'s snapshots.
const WAIT_INTERVAL: Duration = Duration::from_millis(250);

/// Steps one batch may run.
pub(crate) const STEP_LIMIT: usize = 12;

/// Lets the screen settle after input, before the "After …" capture.
fn settle() {
    std::thread::sleep(Duration::from_millis(120));
}

/// Adds an action to the run's activity and its bounded desktop action log.
fn record_action(
    runtime: &TaskRuntime,
    run_id: &str,
    line: String,
    record: DesktopActionRecord,
) -> Result<(), String> {
    runtime.update_checked(run_id, |r| {
        r.activity.push(line.clone());
        r.desktop_actions.push(record.clone());
        let excess = r.desktop_actions.len().saturating_sub(ACTION_LOG_LIMIT);
        r.desktop_actions.drain(..excess);
    })
}

struct Snapshot {
    id: String,
    bounds: Value,
    surface: &'static str,
    window: Option<Window>,
    refs: elements::RefTable,
    site: Option<String>,
    taken: Instant,
    epoch: u64,
    /// The view an agent is shown, which the next action's result is compared with.
    lines: Vec<String>,
    /// Whether it read only a browser window's page.
    page: bool,
}

#[derive(Default)]
struct Access {
    prompt_id: String,
    scope: Option<Scope>,
    choices: Vec<(String, Choice)>,
    grant: Option<Grant>,
    target: Option<Window>,
    snapshot: Option<Snapshot>,
    indicator: Option<indicator::Indicator>,
    /// Created with the grant, for the run's project.
    sites: Option<SiteGate>,
    site: Option<String>,
    /// An attached browser window whose address couldn't be read when it was attached:
    /// the first site seen in it is the one the person attached.
    unread_site: Option<Window>,
    /// The attachment this attempt's grant came from, handed back to the conversation
    /// when the attempt ends.
    attached: Option<attach::Staged>,
}

/// A failed desktop call. `Ended` also closes the attempt's desktop session:
/// the person declined access or stopped control.
#[derive(Debug)]
enum Failure {
    Ended(String),
    Other(String),
}

impl From<String> for Failure {
    fn from(message: String) -> Self {
        Self::Other(message)
    }
}

impl From<&str> for Failure {
    fn from(message: &str) -> Self {
        Self::Other(message.into())
    }
}

impl From<Failure> for String {
    fn from(failure: Failure) -> Self {
        match failure {
            Failure::Ended(message) | Failure::Other(message) => message,
        }
    }
}

enum Backend {
    Resident(helper::Helper),
    Oneshot,
    #[cfg(target_os = "linux")]
    Portal(portal_linux::Backend),
}

struct Session {
    canceled: AtomicBool,
    access: Mutex<Access>,
    helper: Mutex<Backend>,
    /// Calls in a row that found control paused.
    waits: std::sync::atomic::AtomicU32,
    /// The conversation and agent the grant serves, for offering Resume after it ends.
    origin: Mutex<Option<(String, String)>>,
    _lease: super::file_lock::FileLock,
}

impl Session {
    fn new(lease: super::file_lock::FileLock) -> Self {
        Self {
            canceled: AtomicBool::new(false),
            access: Mutex::new(Access::default()),
            waits: std::sync::atomic::AtomicU32::new(0),
            origin: Mutex::new(None),
            helper: Mutex::new(match platform::launcher() {
                Some(launcher) => Backend::Resident(helper::Helper::new(launcher)),
                #[cfg(target_os = "linux")]
                None if platform::portal_selected() => {
                    Backend::Portal(portal_linux::Backend::new())
                }
                None => Backend::Oneshot,
            }),
            _lease: lease,
        }
    }

    /// Runs one helper request. Lock order: access (held by the caller), then helper.
    fn call(&self, payload: Value, timeout: Duration) -> Result<Value, String> {
        let mut backend = self.helper.lock().map_err(|e| e.to_string())?;
        #[cfg(target_os = "linux")]
        if let Backend::Portal(portal_backend) = &mut *backend {
            return portal_backend.call(&payload, timeout, &self.canceled);
        }
        if let Backend::Resident(helper) = &mut *backend {
            match helper.call(&payload, timeout, &self.canceled) {
                Ok(value) => return Ok(value),
                // A helper that never completed its handshake falls back to one
                // process per action instead of leaving the platform unusable.
                Err(error)
                    if !error.uncertain && helper.ready == 0 && cfg!(target_os = "macos") =>
                {
                    *backend = Backend::Oneshot;
                }
                Err(error) => return Err(error.message),
            }
        }
        drop(backend);
        native(payload, &self.canceled)
    }

    /// Starts the grant's indicator: a native bar, or the portal session whose
    /// system dialog the user approves before control begins.
    fn start_indicator(
        &self,
        grant: &Grant,
        _preferences: &std::path::Path,
        _project_id: &str,
    ) -> Result<indicator::Indicator, String> {
        #[cfg(target_os = "linux")]
        if let Backend::Portal(backend) = &mut *self.helper.lock().map_err(|e| e.to_string())? {
            return Ok(indicator::Indicator::portal(backend.start(
                grant.scope,
                portal::token_path(_preferences),
                _project_id.into(),
            )));
        }
        indicator::Indicator::start(grant)
    }
}

static SESSIONS: OnceLock<Mutex<HashMap<String, Arc<Session>>>> = OnceLock::new();
fn sessions() -> &'static Mutex<HashMap<String, Arc<Session>>> {
    SESSIONS.get_or_init(Mutex::default)
}

/// Stops resident helpers nobody has used for a while; the next action restarts one.
fn start_janitor() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| {
        std::thread::spawn(|| loop {
            std::thread::sleep(Duration::from_secs(5));
            let open: Vec<Arc<Session>> = match sessions().lock() {
                Ok(entries) => entries.values().cloned().collect(),
                Err(_) => continue,
            };
            for session in open {
                if let Ok(mut backend) = session.helper.try_lock() {
                    if let Backend::Resident(helper) = &mut *backend {
                        helper.shutdown_if_idle(helper::IDLE);
                    }
                }
            }
        });
    });
}

/// Ends an attempt's desktop access. A window the person attached goes back to its
/// conversation for the next turn, and stays attached until they detach it. A window grant
/// still waiting for Resume in a conversation is left on the window as an attachment whose
/// badge offers Resume, so the person can pick up from there instead of typing that they will.
pub fn attempt_ended(id: &str) {
    let session = sessions()
        .lock()
        .ok()
        .and_then(|entries| entries.get(id).cloned());
    if let Some(session) = session {
        let paused = session.access.try_lock().ok().and_then(|mut access| {
            let grant = access.grant.clone()?;
            let window = access.target.clone()?;
            let waiting = grant.scope == Scope::Window
                && access.indicator.as_mut().is_some_and(|indicator| {
                    !indicator.is_portal()
                        && indicator
                            .state()
                            .is_ok_and(|state| state.status == "paused")
                });
            waiting.then_some((window, !grant.read_only))
        });
        let attached = session
            .access
            .try_lock()
            .ok()
            .and_then(|access| access.attached.clone());
        let origin = session.origin.lock().ok().and_then(|origin| origin.clone());
        let kept = match (attached, &origin) {
            (Some(attached), Some((conversation, provider))) => Some(attach::keep(
                conversation,
                attached,
                provider,
                paused.is_some(),
            )),
            _ => None,
        };
        if let Some(staged) = kept {
            attach::overlay::trace(format_args!(
                "kept the attached window for the conversation"
            ));
            if let Some(app) = indicator::app() {
                std::thread::spawn(move || {
                    if attach::badge::supported() {
                        attach::badge::open(&app, &staged);
                    }
                });
            }
        } else if let (Some((window, control)), Some((conversation, provider))) = (paused, origin) {
            let staged = attach::offer_resume(&conversation, window, control, &provider);
            attach::overlay::trace(format_args!("left a paused grant for Resume on the window"));
            if let Some(app) = indicator::app() {
                std::thread::spawn(move || {
                    if attach::badge::supported() {
                        attach::badge::open(&app, &staged);
                    }
                });
            }
        }
    }
    close(id);
}

pub fn close(id: &str) {
    if let Some(session) = sessions().lock().unwrap().remove(id) {
        session.canceled.store(true, Ordering::SeqCst);
        if let Ok(mut backend) = session.helper.try_lock() {
            match &mut *backend {
                Backend::Resident(helper) => helper.shutdown(),
                #[cfg(target_os = "linux")]
                Backend::Portal(portal_backend) => portal_backend.shutdown(),
                Backend::Oneshot => {}
            }
        }
    }
}

/// Read-only grant state for the agent-screen panel.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopView {
    /// choosing, active, paused, canceled or busy (an operation holds the grant).
    pub status: String,
    pub reason: String,
    pub window: Option<String>,
    pub app: Option<String>,
    /// window, app or desktop once granted.
    pub scope: Option<String>,
    /// Whether this grant can be saved as "Always allow" for the project.
    pub rememberable: bool,
    pub remembered: bool,
    /// Host of the browser page last read, when known.
    pub site: Option<String>,
}

/// Never waits behind an in-flight desktop operation and never changes the grant.
pub fn view(id: &str) -> Option<DesktopView> {
    let session = sessions().lock().ok()?.get(id).cloned()?;
    if session.canceled.load(Ordering::SeqCst) {
        return None;
    }
    let busy = |status: &str| DesktopView {
        status: status.into(),
        reason: String::new(),
        window: None,
        app: None,
        scope: None,
        rememberable: false,
        remembered: false,
        site: None,
    };
    let Ok(mut access) = session.access.try_lock() else {
        return Some(busy("busy"));
    };
    let Some(grant) = access.grant.clone() else {
        return (!access.prompt_id.is_empty()).then(|| busy("choosing"));
    };
    let (status, reason) = match access.indicator.as_mut().map(|indicator| indicator.state()) {
        Some(Ok(state)) => (state.status, state.reason),
        Some(Err(error)) => ("canceled".into(), error),
        None => ("choosing".into(), String::new()),
    };
    Some(DesktopView {
        status,
        reason,
        window: access
            .target
            .as_ref()
            .map(|window| window.title.clone())
            .or_else(|| (grant.scope == Scope::Desktop).then(|| "Full desktop".into())),
        app: (!grant.label.is_empty()).then(|| grant.label.clone()),
        scope: Some(grant.scope.as_str().into()),
        rememberable: matches!(grant.scope, Scope::Window | Scope::App),
        remembered: grant.remembered.is_some(),
        site: access.site.clone(),
    })
}

fn current(runtime: &TaskRuntime, id: &str) -> Result<TaskRun, String> {
    runtime
        .integration_runs()?
        .into_iter()
        .find(|r| r.id == id && r.status.is_running())
        .ok_or_else(|| "This attempt has ended or is stopping. Desktop access is revoked.".into())
}

fn session(runtime: &TaskRuntime, id: &str, create: bool) -> Result<Arc<Session>, String> {
    current(runtime, id)?;
    let active: Vec<String> = runtime
        .integration_runs()?
        .into_iter()
        .filter(|r| r.status.is_running())
        .map(|r| r.id)
        .collect();
    let mut entries = sessions().lock().map_err(|e| e.to_string())?;
    entries.retain(|key, value| {
        if active.contains(key) {
            true
        } else {
            value.canceled.store(true, Ordering::SeqCst);
            false
        }
    });
    if let Some(session) = entries.get(id) {
        return Ok(session.clone());
    }
    if !create {
        return Err(
            "Request desktop access and wait for the user to choose a window first.".into(),
        );
    }
    if !entries.is_empty() {
        return Err(
            "Another task owns desktop control. Stop or release that task's desktop access first."
                .into(),
        );
    }
    let session = Arc::new(Session::new(platform::lease()?));
    entries.insert(id.into(), session.clone());
    start_janitor();
    Ok(session)
}

fn selected(
    run: &TaskRun,
    prompt_id: &str,
    choices: &[(String, Choice)],
) -> Result<Option<Choice>, Failure> {
    let prompt = run
        .prompts
        .iter()
        .find(|p| p.id == prompt_id && p.run_id == run.id)
        .ok_or("Desktop access question is unavailable. Release access and request it again.")?;
    selected_answer(&run.id, prompt, prompt_id, choices)
}

fn selected_answer<T: Clone>(
    run_id: &str,
    prompt: &PendingUserPrompt,
    prompt_id: &str,
    choices: &[(String, T)],
) -> Result<Option<T>, Failure> {
    if prompt.run_id != run_id || prompt.id != prompt_id {
        return Err("Desktop access question does not belong to this attempt.".into());
    }
    if prompt.status != "answered" {
        return Ok(None);
    }
    choices
        .iter()
        .find(|(label, _)| Some(label) == prompt.answer.as_ref())
        .map(|(_, choice)| Some(choice.clone()))
        .ok_or_else(|| Failure::Ended("Desktop access was declined. Nothing was granted.".into()))
}

fn take_snapshot(access: &mut Access, id: Option<&str>) -> Result<Snapshot, String> {
    let snapshot = access
        .snapshot
        .take()
        .ok_or("Take a fresh snapshot or screenshot before input.")?;
    if Some(snapshot.id.as_str()) != id || snapshot.taken.elapsed() > SNAPSHOT_TTL {
        return Err("The desktop snapshot is stale. Take a new snapshot before input.".into());
    }
    Ok(snapshot)
}

/// One request through a short-lived helper, for readiness checks and platforms
/// without a resident helper.
#[cfg(windows)]
fn native(payload: Value, canceled: &AtomicBool) -> Result<Value, String> {
    let launcher = platform::launcher().ok_or("Desktop helper is unavailable.")?;
    helper::Helper::new(launcher)
        .call(&payload, Duration::from_secs(45), canceled)
        .map_err(String::from)
}

#[cfg(any(target_os = "macos", target_os = "linux"))]
fn native(payload: Value, canceled: &AtomicBool) -> Result<Value, String> {
    let command = platform::command(payload)?;
    if canceled.load(Ordering::SeqCst) {
        return Err("Desktop access was revoked.".into());
    }
    let output = super::process_control::run_cancellable(command, Duration::from_secs(20), || {
        canceled.load(Ordering::SeqCst)
    })?;
    if canceled.load(Ordering::SeqCst) {
        return Err(
            "Desktop access was revoked. An in-flight action may have occurred; do not replay it."
                .into(),
        );
    }
    if output.timed_out {
        return Err("The desktop operation timed out. Inspect the window before retrying; an action may have occurred.".into());
    }
    if !output.success || output.truncated {
        return Err(format!(
            "Desktop operation failed: {}",
            output.stderr.chars().take(1200).collect::<String>()
        ));
    }
    serde_json::from_str(output.stdout.trim_start_matches('\u{feff}').trim())
        .map_err(|_| "Desktop helper returned invalid output.".into())
}

#[cfg(not(any(windows, target_os = "macos", target_os = "linux")))]
fn native(_: Value, _: &AtomicBool) -> Result<Value, String> {
    Err("Guarded native desktop control is unavailable on this desktop. Task browser automation is available separately.".into())
}

const TIMEOUT: Duration = Duration::from_secs(20);

/// Everything one call needs; the access lock is held for the whole call.
struct Call<'a> {
    runtime: &'a TaskRuntime,
    run: &'a TaskRun,
    session: &'a Arc<Session>,
    access: &'a mut Access,
}

impl Call<'_> {
    fn denied(&self) -> Vec<u32> {
        let mut pids = vec![std::process::id()];
        if let Some(pid) = self.access.indicator.as_ref().and_then(|i| i.pid()) {
            pids.push(pid);
        }
        pids
    }

    fn store(&self) -> std::path::PathBuf {
        grant::store_path(&self.runtime.preferences_directory())
    }

    fn activity(&self, text: String) -> Result<(), String> {
        self.runtime
            .update_checked(&self.run.id, |r| r.activity.push(text.clone()))
    }

    fn windows(&self) -> Result<(Vec<Window>, Value), String> {
        let value = self
            .session
            .call(json!({"action":"list","deny":self.denied()}), TIMEOUT)?;
        let denied = self.denied();
        let windows: Vec<Window> = serde_json::from_value(value["windows"].clone())
            .map_err(|_| "Invalid window inventory.")?;
        Ok((
            windows
                .into_iter()
                .filter(|window| !denied.contains(&window.pid))
                .collect(),
            value["monitors"].clone(),
        ))
    }

    /// Asks for, or reads the answer to, the access question. Returns a
    /// response for the agent while no grant exists.
    fn acquire(
        &mut self,
        request: &DesktopRequest,
        fresh: &TaskRun,
    ) -> Result<Option<Value>, Failure> {
        if self.access.prompt_id.is_empty() {
            let scope = Scope::parse(request.scope.as_deref())?;
            platform::capabilities().scope(scope)?;
            if let Some(conversation) = attach::owner(fresh)
                .filter(|id| scope == Scope::Window && attach::staged(id).is_some())
            {
                let (windows, _) = self.windows()?;
                if let Some(staged) = attach::take_for(conversation, &windows, &self.denied()) {
                    self.attached(staged)?;
                    return Ok(None);
                }
            }
            if !super::harness::can_ask(fresh) {
                return Err(super::harness::QUESTION_LIMIT_REACHED.into());
            }
            let (windows, _) = self.windows()?;
            if scope != Scope::Desktop && windows.is_empty() {
                return Err("No available desktop windows were found.".into());
            }
            let remembered = grant::remembered(&self.store(), &self.run.project_id);
            if let Some((saved, choice)) =
                grant::remembered_choice(&remembered, scope, request.app.as_deref(), &windows)
            {
                self.activate(choice, Some(saved), false)?;
                return Ok(None);
            }
            let choices = grant::options(
                scope,
                &windows,
                &self.run.project_name,
                request.app.as_deref(),
            );
            if choices.is_empty() {
                return Err("No matching desktop windows were found.".into());
            }
            let mut options = vec!["Do not allow".to_owned()];
            options.extend(choices.iter().map(|(label, _)| label.clone()));
            let prompt = PendingUserPrompt::choice(
                &self.run.id,
                "Desktop control",
                grant::question(
                    scope,
                    &self.run.project_name,
                    request.reason.as_deref(),
                    platform::portal_selected(),
                ),
                options,
            );
            self.push_prompt(&prompt)?;
            self.access.prompt_id = prompt.id;
            self.access.scope = Some(scope);
            self.access.choices = choices;
            return Ok(Some(
                json!({"status":"pending","questionId":self.access.prompt_id,"instruction":"Wait for the user to choose. Call desktop_control again after their answer; do not use another transport to bypass access."}),
            ));
        }
        let Some(choice) = selected(fresh, &self.access.prompt_id, &self.access.choices)? else {
            return Ok(Some(
                json!({"status":"pending","questionId":self.access.prompt_id}),
            ));
        };
        let mut saved = None;
        if let Choice::App {
            key,
            label,
            remember: true,
            ..
        } = &choice
        {
            saved = Some(grant::remember(
                &self.store(),
                &self.run.project_id,
                Scope::App,
                key,
                label,
            )?);
        }
        // The person just chose this window or app, so control begins without a second click
        // on the bar's Resume.
        self.activate(choice, None, true)?;
        if let Some(saved) = saved {
            self.activity(format!(
                "You chose to always allow {} in this project. Remove it in project settings.",
                saved.label
            ))?;
        }
        Ok(None)
    }

    /// Starts a window grant from a window the person attached to the conversation,
    /// recording it as an answered access question.
    fn attached(&mut self, staged: attach::Staged) -> Result<(), String> {
        self.push_prompt(&attach::answered_prompt(
            &self.run.id,
            &self.run.project_name,
            &staged,
        ))?;
        let title: String = staged.window.title.chars().take(80).collect();
        self.access.attached = Some(staged.clone());
        // Attaching the window, and choosing what the agent may do with it, was the person's
        // answer, so control begins at once rather than waiting for Resume on the bar.
        self.activate(Choice::Window(staged.window), None, true)?;
        if let Some(grant) = self.access.grant.as_mut() {
            grant.read_only = !staged.control;
        }
        self.activity(if staged.control {
            format!("You attached \u{201c}{title}\u{201d} to this conversation. The agent may read and control that one window.")
        } else {
            format!("You attached \u{201c}{title}\u{201d} to this conversation for reading. The agent may read and capture it but not click or type.")
        })?;
        match staged.site {
            attach::AttachSite::Host(host) => self.allow_attached_site(&host),
            attach::AttachSite::Unread => {
                self.access.unread_site = self.access.target.clone();
                Ok(())
            }
            attach::AttachSite::None => Ok(()),
        }
    }

    /// Attaching a browser window answers the site question for the site open in it, for
    /// this attempt. Recorded like an answered question; a saved "never" still applies.
    fn allow_attached_site(&mut self, host: &str) -> Result<(), String> {
        if !self.sites()?.allow_attached(host) {
            attach::overlay::trace(format_args!(
                "attached site {host} stays blocked by a saved decision"
            ));
            return Ok(());
        }
        let run_id = self.run.id.clone();
        let prompt = self.sites()?.attached_prompt(&run_id, host);
        self.push_prompt(&prompt)?;
        attach::overlay::trace(format_args!("attached site {host} allowed for this task"));
        self.activity(format!(
            "You attached this window on {host}, so the agent may use {host} for this task."
        ))
    }

    fn push_prompt(&self, prompt: &PendingUserPrompt) -> Result<(), String> {
        current(self.runtime, &self.run.id)?;
        self.runtime.update_checked(&self.run.id, |r| {
            if r.status.is_running() {
                r.prompts.push(prompt.clone());
            }
        })?;
        current(self.runtime, &self.run.id).map(|_| ())
    }

    fn activate(
        &mut self,
        choice: Choice,
        saved: Option<grant::RememberedGrant>,
        resume: bool,
    ) -> Result<(), String> {
        let mut grant = Grant::from_choice(choice);
        grant.remembered = saved.as_ref().map(|saved| saved.id.clone());
        grant.agent = crate::commands::agents::name(&self.run.agent).to_owned();
        grant.resume = resume;
        if let (Ok(mut origin), Some(conversation)) =
            (self.session.origin.lock(), self.run.live_session_id.clone())
        {
            *origin = Some((conversation, self.run.agent.clone()));
        }
        let indicator = self.session.start_indicator(
            &grant,
            &self.runtime.preferences_directory(),
            &self.run.project_id,
        )?;
        indicator.watch(self.session, self.runtime.clone(), self.run.id.clone());
        let (when, ends) = if indicator.is_portal() {
            (
                " once you approve your desktop's system dialog",
                "Stopping the share there, Stop or Revoke ends it; your own input does not pause it on this desktop.",
            )
        } else {
            (
                "",
                "Escape, Stop or Revoke ends it; your input pauses it until Resume.",
            )
        };
        self.access.indicator = Some(indicator);
        self.access.target = grant.window.clone();
        let how = match &saved {
            Some(saved) => format!(
                "Desktop control started from your remembered permission for {} in this project.",
                saved.label
            ),
            None => "You granted desktop control.".into(),
        };
        self.activity(format!(
            "{how} The agent may use {}{when}. {ends}",
            grant.describe()
        ))?;
        self.access.grant = Some(grant);
        self.access.sites = Some(SiteGate::new(
            self.runtime,
            &self.run.project_id,
            format!("in {}", self.run.project_name),
            SITE_LOOPBACK,
        ));
        Ok(())
    }

    fn browser(&self) -> bool {
        self.access
            .target
            .as_ref()
            .is_some_and(|window| grant::is_browser(&grant::app_key(window)))
    }

    fn sites(&mut self) -> Result<&mut SiteGate, String> {
        self.access
            .sites
            .as_mut()
            .ok_or_else(|| "No desktop grant.".into())
    }

    /// Asks once per site for browser windows in window and app grants. Returns
    /// a pending response while the question is open.
    fn site_gate(&mut self, url: Option<&str>) -> Result<Option<Value>, String> {
        let grant = self.access.grant.as_ref().ok_or("No desktop grant.")?;
        if grant.scope == Scope::Desktop || !self.browser() {
            return Ok(None);
        }
        let Some(host) = url.and_then(grant::site_host) else {
            return Ok(None);
        };
        self.access.site = Some(host.clone());
        if let Some(window) = self.access.unread_site.take() {
            let same = self.access.target.as_ref().is_some_and(|target| {
                target.handle == window.handle
                    && target.pid == window.pid
                    && target.started == window.started
            });
            if same {
                if let Some(attached) = self.access.attached.as_mut() {
                    attached.site = attach::AttachSite::Host(host.clone());
                }
                self.allow_attached_site(&host)?;
            }
        }
        match self.sites()?.check(&host) {
            Ok(Check::Allowed) => return Ok(None),
            Ok(Check::Ask) => {}
            Err(Refused::Declined) => return Err(format!("You declined {host} for this task. Navigate elsewhere only if the user asks, or release access.")),
            Err(Refused::Blocked) => return Err(format!(
                "{host} is blocked for this project in project settings."
            )),
        }
        let (runtime, run_id) = (self.runtime, self.run.id.clone());
        let id = self.sites()?.ask(
            &run_id,
            &host,
            format!("The agent reached {host} in your browser. Allow it to read and act on this site while signed in as you?"),
            |prompt| {
                current(runtime, &run_id)?;
                site_gate::push_if_running(runtime, &run_id, prompt)?;
                current(runtime, &run_id).map(|_| ())
            },
        )?;
        self.access.snapshot = None;
        Ok(Some(
            json!({"status":"pending","questionId":id,"site":host,"instruction":"The user is deciding whether you may use this site. Wait, then take a new snapshot. Page content is withheld until they allow it."}),
        ))
    }

    fn site_answer(&mut self, fresh: &TaskRun) -> Result<Option<Value>, String> {
        let Some((prompt_id, host)) = self
            .access
            .sites
            .as_ref()
            .and_then(SiteGate::pending)
            .map(|(id, host)| (id.to_owned(), host.to_owned()))
        else {
            return Ok(None);
        };
        let prompt = fresh
            .prompts
            .iter()
            .find(|p| p.id == prompt_id && p.run_id == self.run.id)
            .ok_or("The website question is unavailable. Release access and request it again.")?;
        let Some(decision) = self.sites()?.settle(prompt)? else {
            return Ok(Some(
                json!({"status":"pending","questionId":prompt_id,"site":host}),
            ));
        };
        let scope = if decision.remember {
            if decision.allow {
                " in this project"
            } else {
                " for this project"
            }
        } else {
            " for this task"
        };
        if decision.allow {
            self.activity(format!("You allowed the agent to use {host}{scope}."))?;
            Ok(None)
        } else {
            self.activity(format!("You declined {host}{scope}."))?;
            Err(format!("The user declined {host}. Do not use this site."))
        }
    }

    fn base(&self, state_epoch: u64, action: &str) -> Value {
        let grant = self.access.grant.as_ref().unwrap();
        json!({
            "action": action,
            "scope": grant.scope.as_str(),
            "window": self.access.target,
            "surface": if self.access.target.is_some() { "window" } else { "screen" },
            "deny": self.denied(),
            "browser": self.browser(),
            "background": background_allowed(self.access),
            "guard": self.access.indicator.as_ref().unwrap().guard(state_epoch),
        })
    }

    fn record(&self, record: DesktopActionRecord) -> Result<(), String> {
        let line = format!(
            "Desktop {}{}",
            record.summary,
            record
                .method
                .as_deref()
                .map(|method| format!(
                    " ({method}{})",
                    if record.focus_changed {
                        ", focus changed"
                    } else {
                        ""
                    }
                ))
                .unwrap_or_default()
        );
        record_action(self.runtime, &self.run.id, line, record)
    }

    /// Captures a temporary PNG into the task's evidence folder.
    fn capture(
        &self,
        epoch: u64,
        thumb: Option<u32>,
        monitor: Option<u32>,
        name: &str,
    ) -> Result<(Value, super::harness::ScreenshotArtifact), String> {
        let id = uuid::Uuid::new_v4().to_string();
        let temporary = std::env::temp_dir().join(format!("jackalope-desktop-{id}.png"));
        let mut payload = self.base(epoch, "screenshot");
        payload["path"] = json!(temporary);
        payload["thumb"] = json!(thumb);
        payload["monitor"] = json!(monitor);
        let result = self.session.call(payload, TIMEOUT);
        let bytes = std::fs::read(&temporary);
        let _ = std::fs::remove_file(&temporary);
        let value = result?;
        current(self.runtime, &self.run.id)?;
        let bytes = bytes.map_err(|e| e.to_string())?;
        let artifact = super::artifacts::save_screenshot(
            std::path::Path::new(&self.run.workspace),
            &bytes,
            name,
            "desktop://granted",
        )?;
        Ok((value, artifact))
    }

    fn observe(&mut self, request: &DesktopRequest, epoch: u64) -> Result<Value, String> {
        let grant_scope = self.access.grant.as_ref().unwrap().scope;
        if self.access.target.is_none() && grant_scope != Scope::Desktop {
            return Err("Switch to a window in the grant first.".into());
        }
        let surface = if self.access.target.is_some() {
            "window"
        } else {
            "screen"
        };
        let mut value = match request.action.as_str() {
            "screenshot" => {
                let (mut value, artifact) = self.capture(
                    epoch,
                    None,
                    request.monitor,
                    if surface == "window" {
                        "Desktop window capture"
                    } else {
                        "Desktop monitor capture"
                    },
                )?;
                self.runtime
                    .update_checked(&self.run.id, |r| r.screenshots.push(artifact.clone()))?;
                value["artifact"] = json!(artifact);
                value
            }
            "wait_for" => {
                if let Some(indicator) = self.access.indicator.as_ref() {
                    indicator.cursor("look", [0, 0, 0, 0]);
                }
                return self.wait_for(request, epoch);
            }
            _ => {
                if let Some(indicator) = self.access.indicator.as_ref() {
                    indicator.cursor("look", [0, 0, 0, 0]);
                }
                let mut payload = self.base(epoch, "snapshot");
                payload["page"] = json!(request.page.unwrap_or(false));
                payload["monitor"] = json!(request.monitor);
                self.session.call(payload, TIMEOUT)?
            }
        };
        let page = request.page.unwrap_or(false);
        self.finish_observation(&mut value, epoch, surface, page)?
            .map_or(Ok(value), Ok)
    }

    /// Gates the site, records the snapshot and adds its ID. Returns a
    /// replacement response when the site question is pending.
    fn finish_observation(
        &mut self,
        value: &mut Value,
        epoch: u64,
        surface: &'static str,
        page: bool,
    ) -> Result<Option<Value>, String> {
        let url = value["site"]["url"].as_str().map(str::to_owned);
        if let Some(pending) = self.site_gate(url.as_deref())? {
            return Ok(Some(pending));
        }
        let refs = elements::normalize(value);
        if let Some(host) = url.as_deref().and_then(grant::site_host) {
            value["site"]["host"] = json!(host);
        }
        let state = self.access.indicator.as_mut().unwrap().state()?;
        if state.status != "active" || state.epoch != epoch {
            return Err("Desktop control paused or changed during capture. Wait for the user to resume and take a new snapshot.".into());
        }
        let id = uuid::Uuid::new_v4().to_string();
        self.access.snapshot = Some(Snapshot {
            id: id.clone(),
            bounds: value["bounds"].clone(),
            surface,
            window: self.access.target.clone(),
            refs,
            site: url.as_deref().and_then(grant::site_host),
            taken: Instant::now(),
            epoch,
            lines: compact::lines(value, false, false),
            page,
        });
        value["snapshotId"] = json!(id);
        value["untrustedContent"] = json!(true);
        Ok(None)
    }

    fn wait_for(&mut self, request: &DesktopRequest, epoch: u64) -> Result<Value, String> {
        let text = request.text.clone().unwrap_or_default();
        let missing = || {
            format!("\u{201c}{text}\u{201d} did not appear before the timeout. Take a snapshot to inspect the window.")
        };
        let deadline = Instant::now() + Duration::from_millis(request.timeout_ms.unwrap_or(5000));
        let found = super::platform::poll_until(deadline, WAIT_INTERVAL, || {
            let mut payload = self.base(epoch, "snapshot");
            payload["page"] = json!(request.page.unwrap_or(false));
            let mut value = self.session.call(payload, TIMEOUT)?;
            let page = request.page.unwrap_or(false);
            if let Some(pending) = self.finish_observation(&mut value, epoch, "window", page)? {
                return Ok(Some(pending));
            }
            if let Some(found) = elements::RefTable::find_text(&value, &text) {
                value["found"] = found;
                return Ok(Some(value));
            }
            self.access.snapshot = None;
            if self.session.canceled.load(Ordering::SeqCst) {
                return Err(missing());
            }
            Ok(None)
        })?;
        found.ok_or_else(missing)
    }

    fn input(&mut self, request: &DesktopRequest, epoch: u64) -> Result<Value, String> {
        let snapshot = take_snapshot(self.access, request.snapshot_id.as_deref())?;
        if snapshot.epoch != epoch {
            return Err("Desktop control changed since the snapshot. Take a fresh snapshot after the user resumes.".into());
        }
        if snapshot.window != self.access.target {
            return Err(
                "The current window changed since the snapshot. Take a new snapshot.".into(),
            );
        }
        // Nothing has happened yet when a description or a consequence refuses
        // the action, so the snapshot stays usable for the corrected call.
        let resolved;
        let request = if request.element.is_none() && request.described() {
            match snapshot
                .refs
                .find(request.role.as_deref(), request.name.as_deref())
            {
                Ok(reference) => {
                    resolved = DesktopRequest {
                        element: Some(reference),
                        ..request.clone()
                    };
                    &resolved
                }
                Err(error) => {
                    self.access.snapshot = Some(snapshot);
                    return Err(error);
                }
            }
        } else {
            request
        };
        if matches!(request.action.as_str(), "click" | "double_click" | "invoke") {
            let label = request
                .element
                .as_deref()
                .and_then(|reference| snapshot.refs.identity(reference))
                .map(|(_, name)| name.to_owned())
                .unwrap_or_default();
            if let Some(kind) = shown::consequence(&label) {
                let place = match (&self.access.site, &self.access.grant) {
                    (Some(host), _) => format!("on {host}"),
                    (None, Some(grant)) => format!("in {}", grant.label),
                    (None, None) => "on the desktop".into(),
                };
                let click = super::click_approval::RiskyClick::new(&label, kind, place);
                if !super::click_approval::permitted(&self.run.id, &click) {
                    self.access.snapshot = Some(snapshot);
                    let refusal = click.refusal();
                    return Err(if request.confirm == Some(true) {
                        format!("{refusal} Sending confirm does not approve it.")
                    } else {
                        refusal
                    });
                }
            }
        }
        let capabilities = platform::capabilities();
        let mut action = request.action.clone();
        let mut payload = self.base(epoch, &action);
        payload["bounds"] = snapshot.bounds.clone();
        payload["surface"] = json!(snapshot.surface);
        for (key, value) in [
            ("x", request.x),
            ("y", request.y),
            ("to_x", request.to_x),
            ("to_y", request.to_y),
            ("wheel", request.wheel),
        ] {
            payload[key] = json!(value);
        }
        payload["text"] = json!(request.text);
        let area = elements::area(&snapshot.bounds);
        let mut target_name = None;
        for (field, x, y) in [("element", "x", "y"), ("to_element", "to_x", "to_y")] {
            let reference = if field == "element" {
                &request.element
            } else {
                &request.to_element
            };
            let Some(reference) = reference else { continue };
            let element = snapshot.refs.resolve(reference)?;
            if field == "element" {
                target_name = Some(format!(
                    "{reference} \u{201c}{}\u{201d}",
                    element.name.chars().take(60).collect::<String>()
                ));
            }
            if capabilities.element_actions {
                payload[field] = json!(reference);
            } else {
                let (cx, cy) = snapshot.refs.center(reference, area)?;
                payload[x] = json!(cx);
                payload[y] = json!(cy);
            }
        }
        if !capabilities.element_actions && action == "invoke" {
            action = "click".into();
            payload["action"] = json!("click");
        }
        let element_rect = request
            .element
            .as_deref()
            .and_then(|reference| snapshot.refs.resolve(reference).ok())
            .and_then(|element| element.bounds);
        if let (Some((kind, rect)), Some(indicator)) = (
            cursor_target(request, element_rect),
            self.access.indicator.as_ref(),
        ) {
            indicator.cursor(kind, rect);
        }
        if let Some(key) = &request.key {
            let chord = actions::chord(key)?;
            if !capabilities.chords && !actions::LEGACY_KEYS.contains(&key.as_str()) {
                return Err(
                    "This desktop supports only navigation keys and Primary+a/s/z/y.".into(),
                );
            }
            payload["chord"] = chord.native();
            payload["key"] = json!(actions::legacy_key(key));
        }
        current(self.runtime, &self.run.id)?;
        let mut value = self.session.call(payload, TIMEOUT)?;
        let summary = summarize(request, target_name.as_deref());
        settle();
        let after = self
            .capture(epoch, Some(480), None, &format!("After {summary}"))
            .ok();
        let site = after
            .as_ref()
            .and_then(|(result, _)| result["site"]["url"].as_str().and_then(grant::site_host))
            .or(snapshot.site.clone());
        if let Some(host) = &site {
            value["site"] = json!({"host": host});
            self.access.site = Some(host.clone());
        }
        self.record(DesktopActionRecord {
            at: chrono::Utc::now().to_rfc3339(),
            action,
            summary,
            method: value["method"]
                .as_str()
                .map(str::to_owned)
                .or_else(|| Some("pointer or keyboard".into())),
            focus_changed: value["focusChanged"] == true,
            site,
            capture: after.map(|(_, artifact)| artifact),
        })?;
        self.after_input(&mut value, &snapshot, request.expect.as_ref(), epoch);
        Ok(value)
    }

    /// Takes the snapshot the next input needs and reports what the action
    /// changed, waiting for `expect` when given. The action has already
    /// happened, so nothing here fails the call: a snapshot that cannot be
    /// taken is reported in the result and the agent takes one itself.
    fn after_input(
        &mut self,
        value: &mut Value,
        before: &Snapshot,
        expect: Option<&Expect>,
        epoch: u64,
    ) {
        // A screen capture has no elements to compare.
        if before.surface != "window" {
            return;
        }
        let deadline = Instant::now() + expect.map_or(Duration::ZERO, Expect::timeout);
        let mut met = None;
        let observed = loop {
            let mut payload = self.base(epoch, "snapshot");
            payload["page"] = json!(before.page);
            let taken = self.session.call(payload, TIMEOUT).and_then(|mut fresh| {
                let pending =
                    self.finish_observation(&mut fresh, epoch, before.surface, before.page)?;
                Ok(pending.map_or(Ok(fresh), Err))
            });
            if !matches!(taken, Ok(Ok(_))) {
                break taken;
            }
            let Some(expect) = expect else { break taken };
            let reached = self.access.snapshot.as_ref().is_some_and(|snapshot| {
                expect.met(
                    &snapshot.lines.join("\n"),
                    snapshot.site.as_deref().unwrap_or_default(),
                )
            });
            if reached || Instant::now() >= deadline {
                met = Some(reached);
                break taken;
            }
            self.access.snapshot = None;
            std::thread::sleep(WAIT_INTERVAL);
        };
        match observed {
            Ok(Ok(fresh)) => {
                let after = self
                    .access
                    .snapshot
                    .as_ref()
                    .map(|snapshot| snapshot.lines.clone())
                    .unwrap_or_default();
                report_changes(value, &before.lines, &after);
                value["snapshotId"] = fresh["snapshotId"].clone();
                if !fresh["site"].is_null() {
                    value["site"] = fresh["site"].clone();
                }
            }
            Ok(Err(pending)) => value["observation"] = pending,
            Err(error) => {
                value["observation"] =
                    json!(format!("No snapshot was taken after the action: {error}"));
            }
        }
        match (expect, met) {
            (Some(_), Some(true)) => value["expect"] = json!("met"),
            (Some(expect), _) => {
                value["ok"] = json!(false);
                value["expect"] = json!(format!("not met: {}", expect.describe()));
            }
            _ => {}
        }
    }

    /// Runs a batch's steps in order against the snapshots each leaves behind,
    /// stopping at the first that fails. Every step is a guarded input of its
    /// own, so a pause or a refused action ends the batch where it stands.
    fn batch(&mut self, request: &DesktopRequest, epoch: u64) -> Result<Value, String> {
        let (before, origin) = self
            .access
            .snapshot
            .as_ref()
            .map(|snapshot| (snapshot.lines.clone(), snapshot.refs.clone()))
            .ok_or("Take a fresh snapshot or screenshot before input.")?;
        let total = request.steps.len();
        let mut id = request.snapshot_id.clone();
        let mut done = 0;
        let mut failure = None;
        let mut last = json!({});
        for (index, step) in request.steps.iter().enumerate() {
            let mut input = step.request(id.clone());
            if index + 1 == total {
                input.expect = request.expect.clone();
            }
            // A later step's ref must still name the element the agent saw.
            let moved = [&step.element, &step.to_element]
                .into_iter()
                .flatten()
                .find(|reference| {
                    index > 0
                        && self.access.snapshot.as_ref().is_none_or(|snapshot| {
                            snapshot.refs.identity(reference) != origin.identity(reference)
                        })
                });
            let ran = match moved {
                Some(reference) => Err(format!(
                    "{reference} is no longer the element in your snapshot."
                )),
                None => self.input(&input, epoch),
            };
            match ran {
                Ok(value) => {
                    done += 1;
                    id = value["snapshotId"].as_str().map(str::to_owned);
                    last = value;
                    if id.is_none() && index + 1 < total {
                        failure = Some(format!(
                            "Step {} ran, but the window could not be read afterwards.",
                            index + 1
                        ));
                        break;
                    }
                }
                Err(error) if done == 0 => return Err(error),
                Err(error) => {
                    failure = Some(format!("Step {}: {error}", index + 1));
                    break;
                }
            }
        }
        match self.access.snapshot.as_ref() {
            Some(snapshot) => {
                last["snapshotId"] = json!(snapshot.id);
                report_changes(&mut last, &before, &snapshot.lines);
            }
            None => {
                if let Some(fields) = last.as_object_mut() {
                    fields.remove("snapshotId");
                }
            }
        }
        last["done"] = json!(done);
        if let Some(error) = failure {
            last["ok"] = json!(false);
            last["error"] = json!(error);
        }
        Ok(last)
    }

    fn dispatch(&mut self, request: &DesktopRequest, epoch: u64) -> Result<Value, String> {
        let grant = self.access.grant.clone().unwrap();
        let action = request.action.as_str();
        if grant.read_only && !actions::OBSERVE.contains(&action) && action != "list_windows" {
            return Err(READ_ONLY.into());
        }
        if action == "batch" {
            return self.batch(request, epoch);
        }
        if actions::is_input(request) {
            return self.input(request, epoch);
        }
        if actions::OBSERVE.contains(&action) {
            let mut value = self.observe(request, epoch)?;
            if value["status"] != "pending" {
                present(&mut value, request);
                self.record(DesktopActionRecord {
                    at: chrono::Utc::now().to_rfc3339(),
                    action: action.into(),
                    summary: summarize(request, None),
                    site: self.access.site.clone(),
                    capture: serde_json::from_value(value["artifact"].clone()).ok(),
                    ..Default::default()
                })?;
            }
            return Ok(value);
        }
        self.access.snapshot = None;
        let denied = self.denied();
        let value = match action {
            "list_windows" => {
                let (windows, monitors) = self.windows()?;
                let listed: Vec<Value> = windows
                    .iter()
                    .filter(|window| grant.allows(window, &denied))
                    .map(|window| json!({"window": window.handle, "title": window.title, "app": grant::app_label(window), "current": self.access.target.as_ref().is_some_and(|t| t.handle == window.handle)}))
                    .collect();
                let mut value = json!({"windows": listed, "untrustedContent": true});
                if grant.scope == Scope::Desktop {
                    value["monitors"] = monitors;
                }
                value
            }
            "switch_window" => {
                if grant.scope == Scope::Window {
                    return Err("This grant covers one window. Release it and request an app or desktop grant to switch windows.".into());
                }
                let wanted = request.window.as_deref().unwrap_or_default();
                let (windows, _) = self.windows()?;
                let window = windows
                    .into_iter()
                    .find(|window| window.handle == wanted && grant.allows(window, &denied))
                    .ok_or(
                        "That window is closed or outside this grant. Call list_windows again.",
                    )?;
                let mut payload = self.base(epoch, "focus");
                payload["window"] = json!(window);
                payload["surface"] = json!("window");
                payload["background"] = json!(grant::background_input(&window));
                let value = self.session.call(payload, TIMEOUT)?;
                self.access.target = Some(window.clone());
                // A window of an app the person isn't using is selected where it is.
                let raised = value["status"] != "selected";
                self.record(DesktopActionRecord {
                    at: chrono::Utc::now().to_rfc3339(),
                    action: action.into(),
                    summary: format!(
                        "switched to \u{201c}{}\u{201d}",
                        window.title.chars().take(80).collect::<String>()
                    ),
                    focus_changed: raised,
                    ..Default::default()
                })?;
                value
            }
            "open_app" => {
                let name = match grant.scope {
                    Scope::Desktop => request.app.clone().ok_or("Name the app to open.")?,
                    Scope::App => {
                        if request.app.as_ref().is_some_and(|app| {
                            app.to_lowercase() != grant.app
                                && app.to_lowercase() != grant.label.to_lowercase()
                        }) {
                            return Err(
                                "An app grant can open only another window of the granted app."
                                    .into(),
                            );
                        }
                        grant.app.clone()
                    }
                    _ => {
                        return Err(
                            "A window grant cannot open apps. Ask for an app or desktop grant."
                                .into(),
                        )
                    }
                };
                // An app grant opens its app behind the person's work where the platform can.
                platform::open_app(&name, grant.scope == Scope::App)?;
                self.record(DesktopActionRecord {
                    at: chrono::Utc::now().to_rfc3339(),
                    action: action.into(),
                    summary: format!("opened {name}"),
                    ..Default::default()
                })?;
                json!({"status":"opened","instruction":"Call list_windows, then switch_window to the new window before taking a snapshot."})
            }
            "clipboard_read" | "clipboard_write" => {
                let mut payload = self.base(epoch, action);
                payload["text"] = json!(request.text);
                let mut value = self.session.call(payload, TIMEOUT)?;
                let summary = if action == "clipboard_read" {
                    value["untrustedContent"] = json!(true);
                    format!(
                        "read the clipboard ({} characters)",
                        value["text"].as_str().map_or(0, |t| t.chars().count())
                    )
                } else {
                    format!(
                        "replaced the clipboard ({} characters)",
                        request.text.as_deref().map_or(0, |t| t.chars().count())
                    )
                };
                self.record(DesktopActionRecord {
                    at: chrono::Utc::now().to_rfc3339(),
                    action: action.into(),
                    summary,
                    ..Default::default()
                })?;
                value
            }
            "focus" => {
                let value = self.session.call(self.base(epoch, "focus"), TIMEOUT)?;
                self.record(DesktopActionRecord {
                    at: chrono::Utc::now().to_rfc3339(),
                    action: action.into(),
                    summary: "focused the window".into(),
                    focus_changed: true,
                    ..Default::default()
                })?;
                value
            }
            _ => return Err("Unsupported desktop action.".into()),
        };
        Ok(value)
    }
}

/// Replaces a snapshot's element JSON with one bounded line per listed
/// element, between markers that set window text apart from tool output.
/// `full` keeps the JSON.
fn present(value: &mut Value, request: &DesktopRequest) {
    if request.full == Some(true) {
        return;
    }
    let Some(total) = value["elements"].as_array().map(Vec::len) else {
        return;
    };
    let lines = compact::lines(value, false, request.bounds.unwrap_or(false));
    let default = if request.page == Some(true) {
        2 * shown::VIEW_BUDGET
    } else {
        shown::VIEW_BUDGET
    };
    let limit = shown::requested_budget(request.max_chars, default, 40_000);
    let (text, truncated) = shown::budget(&lines.join("\n"), limit);
    if let Some(fields) = value.as_object_mut() {
        fields.remove("elements");
        fields.remove("untrustedContent");
    }
    if total == 0 {
        return;
    }
    value["view"] = json!(shown::fence(&text));
    value["notice"] = json!(shown::NOTICE);
    if total > lines.len() {
        value["unlisted"] = json!(total - lines.len());
    }
    if truncated {
        value["truncated"] = json!(true);
    }
}

/// Adds `changed` and, when the view changed, the lines that did.
fn report_changes(value: &mut Value, before: &[String], after: &[String]) {
    let changes = shown::diff_lines(&before.join("\n"), &after.join("\n"));
    value["changed"] = json!(!changes.is_empty());
    if changes.is_empty() {
        if let Some(fields) = value.as_object_mut() {
            fields.remove("delta");
        }
        return;
    }
    let (text, truncated) = shown::render_changes(&changes, shown::DELTA_BUDGET);
    value["delta"] = json!(shown::fence(&text));
    value["notice"] = json!(shown::NOTICE);
    if truncated {
        value["truncated"] = json!(true);
    }
}

fn summarize(request: &DesktopRequest, target: Option<&str>) -> String {
    let at = || {
        target.map(str::to_owned).unwrap_or_else(|| {
            format!(
                "({}, {})",
                request.x.unwrap_or_default(),
                request.y.unwrap_or_default()
            )
        })
    };
    let quoted = |text: &Option<String>| {
        let text = text.as_deref().unwrap_or_default();
        let short: String = text.chars().take(40).collect();
        if short.len() < text.len() {
            format!("\u{201c}{short}\u{2026}\u{201d}")
        } else {
            format!("\u{201c}{short}\u{201d}")
        }
    };
    let verb = request.action.replace('_', " ");
    match request.action.as_str() {
        "type" => match target {
            Some(target) => format!("typed {} into {target}", quoted(&request.text)),
            None => format!("typed {}", quoted(&request.text)),
        },
        "set_value" => format!("set {} to {}", at(), quoted(&request.text)),
        "press" => format!("pressed {}", request.key.as_deref().unwrap_or_default()),
        "scroll" => format!("scrolled {} at {}", request.wheel.unwrap_or_default(), at()),
        "drag" => format!(
            "dragged {} to {}",
            at(),
            request.to_element.clone().unwrap_or_else(|| format!(
                "({}, {})",
                request.to_x.unwrap_or_default(),
                request.to_y.unwrap_or_default()
            ))
        ),
        "select" => format!("selected {} in {}", quoted(&request.text), at()),
        "wait_for" => format!("waited for {}", quoted(&request.text)),
        "snapshot" | "screenshot" => format!("took a {}", request.action),
        _ => format!("{verb} {}", at()),
    }
}

/// Where the agent's cursor goes for an input action, and how it shows the action: the
/// element's window-relative rect, or the coordinate point. `None` when there's no target
/// to point at (a key press with no element).
pub(crate) fn cursor_target(
    request: &DesktopRequest,
    element: Option<[i32; 4]>,
) -> Option<(&'static str, [i32; 4])> {
    let kind = match request.action.as_str() {
        "click" | "double_click" | "right_click" | "invoke" | "select" | "drag" => "click",
        "type" | "set_value" | "focus" => "type",
        "scroll" => "scroll",
        "press" => "type",
        _ => return None,
    };
    if let Some(rect) = element {
        return Some((kind, rect));
    }
    match (request.x, request.y) {
        (Some(x), Some(y)) => Some((kind, [x, y, 0, 0])),
        _ => None,
    }
}

/// What a call waiting on the person finds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Gate {
    /// Control is active (in front, or the action works in the background).
    Ready,
    /// Waiting for the person to click Resume.
    Paused,
    /// Active, but the window is behind the person's work and the action needs it in front.
    Background,
    /// The grant or the attempt ended.
    Ended,
}

/// Actions that need the window in front while the person works in another app; they wait
/// rather than take focus. Focusing a window always raises it. Where the window takes input
/// in the background (`background`), the helpers send pointer and keyboard input to it where
/// it is, switch to an app's other window without raising it and, on macOS, open the app
/// behind the person's work; key chords still wait on Windows, where a posted key can't
/// carry modifiers. Otherwise raw input needs the window in front, while element actions go
/// to the helper, which uses an accessibility path and refuses (status background) when
/// there is none.
pub(crate) fn needs_focus(request: &DesktopRequest, background: bool) -> bool {
    match request.action.as_str() {
        "batch" => request
            .steps
            .iter()
            .any(|step| needs_focus(&step.request(None), background)),
        "focus" => !request.targets_element(),
        "click" | "type" | "scroll" => !request.targets_element() && !background,
        "double_click" | "right_click" | "drag" | "switch_window" => !background,
        "press" => {
            !background
                || (cfg!(windows) && request.key.as_deref().is_some_and(|key| key.contains('+')))
        }
        "open_app" => !background || cfg!(windows),
        _ => false,
    }
}

/// Whether the grant's current window takes pointer and keyboard input where it is.
/// A desktop grant may bring windows forward, so its input always goes through the system.
fn background_allowed(access: &Access) -> bool {
    access
        .grant
        .as_ref()
        .is_some_and(|grant| grant.scope != Scope::Desktop)
        && access.target.as_ref().is_some_and(grant::background_input)
}

/// Reads where the grant stands without waiting on an in-flight operation.
fn gate(session: &Session, focus: bool) -> Gate {
    if session.canceled.load(Ordering::SeqCst) {
        return Gate::Ended;
    }
    let Ok(mut access) = session.access.try_lock() else {
        return Gate::Ready;
    };
    if access.grant.is_none() {
        return Gate::Ready;
    }
    let Some(indicator) = access.indicator.as_mut() else {
        return Gate::Ready;
    };
    if indicator.is_portal() {
        return Gate::Ready;
    }
    match indicator.state() {
        Ok(state) if state.status == "canceled" => Gate::Ended,
        Ok(state) if state.status == "paused" => Gate::Paused,
        Ok(state) if focus && state.reason == BACKGROUND => Gate::Background,
        _ => Gate::Ready,
    }
}

/// Polls `check` until control is ready or ended, or the deadline passes, and returns
/// what it last found. Holds no lock between checks.
pub(crate) async fn wait_for_gate(
    deadline: Instant,
    poll: Duration,
    mut check: impl FnMut() -> Gate,
) -> Gate {
    loop {
        let gate = check();
        if matches!(gate, Gate::Ready | Gate::Ended) || Instant::now() >= deadline {
            return gate;
        }
        tokio::time::sleep(poll).await;
    }
}

/// The result for a call that found control paused: keep calling, or after several
/// tries, ask the person.
fn paused_reply(waits: u32, reason: &str) -> Result<Value, String> {
    if waits > WAIT_CALLS {
        return Err("Desktop control has been paused for several minutes. Ask the person to click Resume on the bar at the top of the screen, then try again.".into());
    }
    Ok(
        json!({"status":"paused","reason":reason,"instruction":"The person paused control or hasn't clicked Resume yet. Call desktop_control again to keep waiting; calls wait for Resume. Don't ask in the conversation, the bar tells them. After Resume, take a fresh snapshot."}),
    )
}

fn background_reply() -> Value {
    json!({"status":BACKGROUND,"instruction":"The window is in the background while the person works elsewhere, and this input needs it in front (this app ignores input sent to it in the background, or a key chord on Windows). Snapshots, screenshots, wait_for and element actions by ref still work: use invoke, select, set_value, or click and type with an element. Call again to keep waiting. Never switch windows to get around this."})
}

pub async fn execute(
    runtime: TaskRuntime,
    run: TaskRun,
    request: DesktopRequest,
    wait: Duration,
) -> Result<Value, String> {
    actions::validate(&request)?;
    if let Some(target) = super::computers::for_run(&runtime, &run) {
        if request.device_only() {
            return Err("Batches, name and role targets, expect and snapshot options work only on this device's desktop. On a computer, act by element ref or coordinates.".into());
        }
        return computer::execute(runtime, run, request, target).await;
    }
    if request.action == "release" {
        close(&run.id);
        return Ok(json!({"status":"released"}));
    }
    if !platform::supported() {
        return Err("Guarded native desktop control is unavailable on this desktop. Task browser automation is available separately.".into());
    }
    platform::capabilities().action(&request.action)?;
    let owned = session(&runtime, &run.id, request.action == "request_access")?;
    let id = run.id.clone();
    // Wait for Resume, or for a backgrounded window to come forward, before taking the
    // operation lock, so the Screen view and Stop stay responsive while waiting.
    let background = owned
        .access
        .try_lock()
        .is_ok_and(|access| background_allowed(&access));
    let focus = needs_focus(&request, background);
    if !wait.is_zero() {
        let (waiting, check_runtime, check_id) = (owned.clone(), runtime.clone(), run.id.clone());
        wait_for_gate(Instant::now() + wait, WAIT_POLL, move || {
            if current(&check_runtime, &check_id).is_err() {
                return Gate::Ended;
            }
            gate(&waiting, focus)
        })
        .await;
    }
    let (recorder, recorded) = (runtime.clone(), !run.desktop_permissions.is_empty());
    let result = tauri::async_runtime::spawn_blocking(move || -> Result<Value, Failure> {
        let mut access = owned
            .access
            .try_lock()
            .map_err(|_| "A desktop operation is already in progress. Wait for it to finish.")?;
        let fresh = current(&runtime, &run.id)?;
        let result = (|| {
        let mut call = Call { runtime: &runtime, run: &run, session: &owned, access: &mut access };
        if call.access.grant.is_none() {
            if let Some(response) = call.acquire(&request, &fresh)? {
                return Ok(response);
            }
        }
        let grant = call.access.grant.clone().ok_or("No desktop grant.")?;
        let state = call.access.indicator.as_mut().ok_or("Desktop indicator is unavailable.")?.state()?;
        if state.status == "canceled" {
            return Err(Failure::Ended("Desktop control canceled by the user.".into()));
        }
        if request.action == "request_access" {
            return Ok(json!({"status":state.status,"pauseReason":state.reason,"scope":grant.scope.as_str(),"granted":grant.describe(),"window":call.access.target,"instruction":"The indicator must be active. If paused, wait for the human to click Resume. Never resume or refocus through another tool. Take a snapshot next, then act on elements by ref. Escape or Stop cancels access."}));
        }
        if state.status != "active" {
            call.access.snapshot = None;
            if call.access.indicator.as_ref().is_some_and(|indicator| indicator.is_portal()) {
                return Err(format!("Desktop control is not active yet: {} Wait for the user, then take a fresh snapshot.", state.reason).into());
            }
            let waits = owned.waits.fetch_add(1, Ordering::SeqCst) + 1;
            return paused_reply(waits, &state.reason).map_err(Failure::Other);
        }
        owned.waits.store(0, Ordering::SeqCst);
        if focus && state.reason == BACKGROUND {
            return Ok(background_reply());
        }
        if let Some(pending) = call.site_answer(&fresh)? {
            return Ok(pending);
        }
        let value = call.dispatch(&request, state.epoch)?;
        current(&runtime, &run.id)?;
        Ok(value)
        })();
        match result {
            Err(Failure::Other(message))
                if access.indicator.as_mut().is_some_and(indicator::Indicator::closed) =>
            {
                Err(Failure::Ended(message))
            }
            result => result,
        }
    })
    .await
    .map_err(|e| e.to_string())?;
    if matches!(result, Err(Failure::Ended(_))) {
        close(&id);
    }
    match result {
        // A helper refused input a background window can't take without focus.
        Err(Failure::Other(message)) if message.contains(BACKGROUND_REFUSAL) => {
            Ok(background_reply())
        }
        // The helper refuses with a System Settings step when macOS lacks a permission.
        Err(failure) => {
            let message = String::from(failure);
            if !message.contains("restart") {
                return Err(message);
            }
            let missing = tauri::async_runtime::spawn_blocking(platform::missing_permissions)
                .await
                .unwrap_or_default();
            if missing.is_empty() {
                return Err(message);
            }
            let names = platform::permission_names(&missing);
            recorder.update(&id, |run| run.desktop_permissions = missing);
            Err(format!("macOS has not allowed Jackalope {names}, so desktop control is unavailable. This task shows the person how to allow it. macOS applies it only after Jackalope restarts, which interrupts this attempt: continue without desktop control, or finish and report that it is blocked."))
        }
        Ok(value) => {
            if recorded {
                recorder.update(&id, |run| run.desktop_permissions.clear());
            }
            Ok(value)
        }
    }
}

macro_rules! tauri_commands {
    ($next:ident $finish:ident [$($done:tt)*] $($rest:tt)*) => {
        $next!($finish [$($done)*
            commands::desktop_control::platform::desktop_control_request_permissions,
            commands::desktop_control::platform::desktop_control_open_settings,
            commands::desktop_control::platform::desktop_control_open_settings_link,
            commands::desktop_control::platform::desktop_control_restart,
            commands::desktop_control::desktop_control_remember,
            commands::desktop_control::desktop_control_permissions,
            commands::desktop_control::desktop_control_forget,
            commands::desktop_control::indicator::desktop_control_theme,
        ] $($rest)*)
    };
}
pub(crate) use tauri_commands;

/// Saves the attempt's current window or app grant as "Always allow" for its project.
#[tauri::command]
pub async fn desktop_control_remember(
    run_id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<grant::RememberedGrant, String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let run = current(&runtime, &run_id)?;
        let session = sessions()
            .lock()
            .map_err(|e| e.to_string())?
            .get(&run_id)
            .cloned()
            .ok_or("This attempt has no desktop grant.")?;
        let grant = session
            .access
            .try_lock()
            .map_err(|_| "The agent is acting right now. Try again in a moment.")?
            .grant
            .clone()
            .ok_or("This attempt has no desktop grant yet.")?;
        let saved = grant::remember(
            &grant::store_path(&runtime.preferences_directory()),
            &run.project_id,
            grant.scope,
            &grant.app,
            &grant.label,
        )?;
        let _ = runtime.update_checked(&run_id, |r| {
            r.activity.push(format!(
                "You chose to always allow {} in this project.",
                saved.label
            ))
        });
        Ok(saved)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DesktopPermissions {
    pub grants: Vec<grant::RememberedGrant>,
    pub sites: Vec<grant::SiteDecision>,
}

#[tauri::command]
pub fn desktop_control_permissions(
    project_id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> DesktopPermissions {
    let path = grant::store_path(&state.preferences_directory());
    DesktopPermissions {
        grants: grant::remembered(&path, &project_id),
        sites: grant::sites(&path, &project_id),
    }
}

#[tauri::command]
pub fn desktop_control_forget(
    project_id: String,
    id: String,
    state: tauri::State<'_, TaskRuntime>,
) -> Result<(), String> {
    grant::forget(
        &grant::store_path(&state.preferences_directory()),
        &project_id,
        &id,
    )
}

#[cfg(test)]
mod tests;
