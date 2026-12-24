//! The browser tools as agents call them: compact page views, actions whose
//! results say what changed, ordered batches and expectations. Every engine
//! command still runs through the parent's guarded session, so site approval
//! and the sign-in pause apply to each step.

use super::{
    navigate, validate_url,
    view::{self, Expect},
    with_session, with_target, Engine,
};
use crate::commands::click_approval::{self, RiskyClick};
use crate::commands::harness::{BrowserSnapshotRequest, ScreenshotArtifact};
use rmcp::schemars;
use serde::Deserialize;
use serde_json::{json, Value};
use std::{
    path::Path,
    time::{Duration, Instant},
};

/// Steps one call may run.
const STEP_LIMIT: usize = 20;
const WAIT_MS: u64 = 15_000;
/// Requests listed by a network inspection.
const REQUEST_LINES: usize = 60;

#[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
pub struct NavigateInput {
    pub url: String,
    #[serde(default)]
    pub expect: Option<Expect>,
}

#[derive(Clone, Debug, Deserialize, schemars::JsonSchema)]
pub struct SnapshotInput {
    #[serde(default)]
    pub url: Option<String>,
    #[schemars(description = "accessibility (default) or html")]
    #[serde(default = "accessibility")]
    pub mode: String,
    #[schemars(description = "CSS selector or @e reference to scope to")]
    #[serde(default)]
    pub selector: Option<String>,
    #[schemars(description = "Include page text, not only controls")]
    #[serde(default)]
    pub full: bool,
    #[schemars(description = "false is the same as full")]
    #[serde(default)]
    pub interactive: Option<bool>,
    #[schemars(description = "Levels of the tree to include")]
    #[serde(default)]
    pub depth: Option<u32>,
    #[schemars(description = "Size limit in characters")]
    #[serde(default, alias = "maxChars")]
    pub max_chars: Option<usize>,
}

fn accessibility() -> String {
    "accessibility".into()
}

#[derive(Clone, Debug, Default, Deserialize, schemars::JsonSchema)]
pub struct ScreenshotInput {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
    #[schemars(description = "CSS selector or @e reference to capture alone")]
    #[serde(default)]
    pub selector: Option<String>,
    #[schemars(description = "false captures only the visible part")]
    #[serde(default, alias = "fullPage")]
    pub full_page: Option<bool>,
    #[schemars(description = "Number each control and list the numbers with their @e references")]
    #[serde(default)]
    pub annotate: bool,
}

#[derive(Clone, Debug, Default, Deserialize, schemars::JsonSchema)]
pub struct Step {
    #[schemars(
        description = "click, dblclick, type, fill, select, scroll, hover, focus, check, uncheck, press, upload, wait, wait_url, wait_load, back, forward or reload"
    )]
    pub action: String,
    #[schemars(description = "CSS selector or @e reference")]
    #[serde(default)]
    pub selector: String,
    #[schemars(
        description = "Text, option value, key chord, text or URL pattern to wait for, or a workspace file to upload. Never secrets."
    )]
    #[serde(default)]
    pub text: Option<String>,
    #[schemars(description = "Target by role and name instead of a selector")]
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, schemars::JsonSchema)]
pub struct InteractInput {
    #[schemars(description = "One action; see steps for the fields. Omit when sending steps.")]
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub selector: String,
    #[serde(default)]
    pub text: Option<String>,
    #[serde(default)]
    pub role: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[schemars(description = "Actions run in order; the first failure stops the rest")]
    #[serde(default)]
    pub steps: Vec<Step>,
    #[schemars(description = "What the page must show afterwards")]
    #[serde(default)]
    pub expect: Option<Expect>,
}

impl InteractInput {
    /// The steps to run, in order.
    pub(super) fn steps(&self) -> Result<Vec<Step>, String> {
        let single = self.action.as_ref().map(|action| Step {
            action: action.clone(),
            selector: self.selector.clone(),
            text: self.text.clone(),
            role: self.role.clone(),
            name: self.name.clone(),
        });
        let steps: Vec<Step> = match (single, self.steps.is_empty()) {
            (Some(step), true) => vec![step],
            (None, false) => self.steps.clone(),
            (Some(_), false) => return Err("Send either action or steps, not both.".into()),
            (None, true) => return Err("Provide an action or steps.".into()),
        };
        if steps.len() > STEP_LIMIT {
            return Err(format!("A call runs at most {STEP_LIMIT} steps."));
        }
        for (index, step) in steps.iter().enumerate() {
            plan(step).map_err(|error| numbered(steps.len(), index, error))?;
        }
        if let Some(expect) = &self.expect {
            expect.validate()?;
        }
        Ok(steps)
    }

    /// One line for the attempt's activity.
    pub fn summary(&self) -> String {
        match &self.action {
            Some(action) => format!("{action} on {}", described(self)),
            None => format!("{} steps", self.steps.len()),
        }
    }
}

fn described(input: &InteractInput) -> String {
    if !input.selector.is_empty() {
        return input.selector.clone();
    }
    match (&input.role, &input.name) {
        (Some(role), Some(name)) => format!("{role} {name}"),
        (Some(only), None) | (None, Some(only)) => only.clone(),
        (None, None) => "the page".into(),
    }
}

fn numbered(total: usize, index: usize, error: String) -> String {
    if total > 1 {
        format!("Step {}: {error}", index + 1)
    } else {
        error
    }
}

/// The engine command for a step, without its target: a step's selector or
/// description is resolved when it runs.
pub(super) fn plan(step: &Step) -> Result<Value, String> {
    let long = |value: &Option<String>, limit: usize| {
        value.as_ref().is_some_and(|value| value.len() > limit)
    };
    if step.selector.len() > 2000
        || long(&step.text, 24_000)
        || long(&step.role, 100)
        || long(&step.name, 500)
    {
        return Err("Browser selector or text is too long.".into());
    }
    let text = || {
        step.text
            .as_deref()
            .ok_or("Provide text, an option value or a key chord.")
    };
    let targeted = !step.selector.is_empty() || step.role.is_some() || step.name.is_some();
    let command = match step.action.as_str() {
        "back" | "forward" | "reload" => return Ok(json!({"action": step.action})),
        "wait_url" => {
            return Ok(json!({"action":"waitforurl", "url":text()?, "timeout":WAIT_MS}));
        }
        "wait_load" => {
            let state = step.text.as_deref().unwrap_or("networkidle");
            if !["load", "domcontentloaded", "networkidle"].contains(&state) {
                return Err("Wait for load, domcontentloaded or networkidle.".into());
            }
            return Ok(json!({"action":"waitforloadstate", "state":state, "timeout":WAIT_MS}));
        }
        "wait" => {
            let mut command = json!({"action":"wait", "timeout":WAIT_MS});
            if let Some(text) = &step.text {
                command["text"] = json!(text);
            } else if !targeted {
                return Err("Wait for a selector or for text.".into());
            }
            return Ok(command);
        }
        "press" => return Ok(json!({"action":"press", "key":text()?})),
        "scroll" => json!({"action":"scrollintoview"}),
        "click" | "dblclick" | "hover" | "focus" | "check" | "uncheck" => {
            json!({"action": step.action})
        }
        "type" => json!({"action":"type", "text":text()?}),
        "fill" => json!({"action":"fill", "value":text()?}),
        "select" => json!({"action":"select", "values":[text()?]}),
        "upload" => {
            text()?;
            json!({"action":"upload"})
        }
        _ => return Err("Use click, dblclick, type, fill, select, scroll, hover, focus, check, uncheck, press, upload, wait, wait_url, wait_load, back, forward or reload.".into()),
    };
    if !targeted {
        return Err(
            "Provide a CSS selector, an @e reference from a snapshot, or a role and name.".into(),
        );
    }
    Ok(command)
}

/// Engine actions that can report what they changed.
fn observable(action: &str) -> bool {
    !matches!(action, "focus")
}

/// A file inside the task workspace, as a path the browser can open.
pub(super) fn workspace_file(workspace: &Path, file: &str) -> Result<String, String> {
    let root = dunce::canonicalize(workspace).map_err(|e| e.to_string())?;
    let path = dunce::canonicalize(root.join(file))
        .map_err(|_| "The file to upload was not found in the task workspace.")?;
    if !path.starts_with(&root) || !path.is_file() {
        return Err("Upload only files inside the task workspace.".into());
    }
    if credential_like(&path.strip_prefix(&root).unwrap_or(&path).to_string_lossy()) {
        return Err("This file looks like it holds credentials, so it is not uploaded.".into());
    }
    Ok(path.to_string_lossy().into_owned())
}

/// Files that usually hold secrets, by name. A site the person allowed is still not a place to
/// send keys an agent found in the workspace.
fn credential_like(relative: &str) -> bool {
    let lower = relative.replace('\\', "/").to_ascii_lowercase();
    let name = lower.rsplit('/').next().unwrap_or(&lower);
    lower
        .split('/')
        .any(|part| matches!(part, ".git" | ".ssh" | ".aws" | ".gnupg"))
        || name == ".env"
        || name.starts_with(".env.")
        || name.ends_with(".env")
        || matches!(
            name,
            ".npmrc" | ".netrc" | ".pypirc" | "id_rsa" | "id_ed25519" | "credentials.json"
        )
        || [".pem", ".key", ".p12", ".pfx", ".keystore", ".jks"]
            .iter()
            .any(|extension| name.ends_with(extension))
}

fn references(engine: &Engine) -> Result<Value, String> {
    Ok(engine.call(json!({"action":"snapshot", "interactive":true}))?["refs"].clone())
}

fn resolve(refs: &Value, role: Option<&str>, name: Option<&str>) -> Result<String, String> {
    let elements = refs
        .as_object()
        .into_iter()
        .flatten()
        .map(|(key, element)| {
            (
                key.as_str(),
                element["role"].as_str().unwrap_or_default(),
                element["name"].as_str().unwrap_or_default(),
            )
        });
    view::find_described(elements, role, name).map(|reference| format!("@{reference}"))
}

/// The open page's host when it is outside this machine, where a payment, send or
/// delete reaches other people.
fn external(engine: &Engine) -> Option<String> {
    engine
        .call(json!({"action":"url"}))
        .ok()
        .and_then(|result| {
            crate::commands::desktop_control::grant::site_host(result["url"].as_str()?)
        })
        .filter(|host| !crate::commands::site_gate::loopback(host))
}

/// The tree and address the agent is treated as having seen, taken now when
/// it has not looked at this browser yet.
fn baseline(engine: &Engine) -> Result<(), String> {
    if engine.seen.lock().map_err(|e| e.to_string())?.is_some() {
        return Ok(());
    }
    let (url, tree) = read(engine)?;
    remember(engine, &url, &tree)
}

fn remember(engine: &Engine, url: &str, tree: &str) -> Result<(), String> {
    *engine.seen.lock().map_err(|e| e.to_string())? = Some((url.to_owned(), tree.to_owned()));
    Ok(())
}

/// The page's address and its accessibility tree with text.
fn read(engine: &Engine) -> Result<(String, String), String> {
    let result = engine.call(json!({"action":"snapshot", "compact":true}))?;
    let tree = result["snapshot"]
        .as_str()
        .ok_or("Browser snapshot was missing")?;
    Ok((
        result["origin"].as_str().unwrap_or_default().to_owned(),
        tree.to_owned(),
    ))
}

/// Runs one step. `last` asks the engine to wait for the page to settle and
/// report failed requests and page errors. A click on a control that pays, sends or
/// deletes on an outside site runs only once the person allowed it for `run_id`.
fn perform(
    engine: &Engine,
    run_id: &str,
    step: &Step,
    workspace: &Path,
    last: bool,
) -> Result<Value, String> {
    baseline(engine)?;
    let mut command = plan(step)?;
    let action = command["action"].as_str().unwrap_or_default().to_owned();
    let takes_target = !matches!(
        action.as_str(),
        "back" | "forward" | "reload" | "waitforurl" | "waitforloadstate"
    );
    let mut refs = None;
    let mut target = (!step.selector.is_empty()).then(|| step.selector.clone());
    if takes_target && target.is_none() && (step.role.is_some() || step.name.is_some()) {
        let found = references(engine)?;
        target = Some(resolve(&found, step.role.as_deref(), step.name.as_deref())?);
        refs = Some(found);
    }
    if matches!(action.as_str(), "click" | "dblclick") {
        if let Some(target) = &target {
            let label = match target.strip_prefix('@') {
                Some(reference) => {
                    let refs = match refs.take() {
                        Some(refs) => refs,
                        None => references(engine)?,
                    };
                    refs[reference]["name"].as_str().map(str::to_owned)
                }
                None => engine
                    .call(json!({"action":"gettext", "selector":target}))
                    .ok()
                    .and_then(|result| result["text"].as_str().map(str::to_owned)),
            }
            .unwrap_or_default();
            if let Some(kind) = view::consequence(&label) {
                if let Some(host) = external(engine) {
                    let click = RiskyClick::new(&label, kind, format!("on {host}"));
                    if !click_approval::permitted(run_id, &click) {
                        return Err(click.refusal());
                    }
                }
            }
        }
    }
    if action == "upload" {
        command["files"] = json!([workspace_file(
            workspace,
            step.text.as_deref().unwrap_or_default()
        )?]);
    }
    if let Some(target) = &target {
        if action == "press" {
            engine.call(json!({"action":"focus", "selector":target}))?;
        } else if takes_target {
            command["selector"] = json!(target);
        }
    }
    if last && observable(&action) {
        command["observe"] = json!(true);
    }
    engine.call(command)
}

/// Compares the page with what the agent last saw, waits for `expect`, and
/// records the new page as seen.
fn outcome(engine: &Engine, expect: Option<&Expect>) -> Result<Value, String> {
    let before = engine.seen.lock().map_err(|e| e.to_string())?.clone();
    let (mut url, mut tree) = read(engine)?;
    let mut met = None;
    if let Some(expect) = expect {
        let deadline = Instant::now() + expect.timeout();
        loop {
            if expect.met(&tree, &url) {
                met = Some(true);
                break;
            }
            if Instant::now() >= deadline {
                met = Some(false);
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
            (url, tree) = read(engine)?;
        }
    }
    let mut result = view::after_action(
        before
            .as_ref()
            .map(|(url, tree)| (url.as_str(), tree.as_str())),
        &url,
        &tree,
        view::DELTA_BUDGET,
    );
    remember(engine, &url, &tree)?;
    result["url"] = json!(url);
    match (expect, met) {
        (Some(_), Some(true)) => result["expect"] = json!("met"),
        (Some(expect), Some(false)) => {
            result["ok"] = json!(false);
            result["expect"] = json!(format!("not met: {}", expect.describe()));
        }
        _ => {}
    }
    if result.get("delta").is_some() || result.get("page").is_some() {
        result["notice"] = json!(view::NOTICE);
    }
    Ok(result)
}

pub async fn navigate_to(run_id: &str, request: NavigateInput) -> Result<Value, String> {
    validate_url(&request.url)?;
    if let Some(expect) = &request.expect {
        expect.validate()?;
    }
    with_target(run_id, Some(request.url.clone()), move |engine| {
        let opened = navigate(engine, &request.url)?;
        // Client-rendered pages paint after the document parses; a slow load is not an error.
        let _ = engine.call(json!({"action":"waitforloadstate", "state":"load", "timeout":5_000}));
        // A new address is always shown whole.
        *engine.seen.lock().map_err(|e| e.to_string())? = None;
        let mut result = outcome(engine, request.expect.as_ref())?;
        result["title"] = opened["title"].clone();
        if let Some(object) = result.as_object_mut() {
            object.remove("changed");
        }
        Ok(result)
    })
    .await
}

pub async fn snapshot(run_id: &str, request: SnapshotInput) -> Result<Value, String> {
    if request.mode == "html" {
        let legacy = BrowserSnapshotRequest {
            url: request.url,
            mode: request.mode,
            selector: request.selector,
            interactive: false,
        };
        return super::browser_snapshot(run_id, legacy).await;
    }
    if request.mode != "accessibility" {
        return Err("Choose accessibility or html snapshot mode.".into());
    }
    if let Some(url) = &request.url {
        validate_url(url)?;
    }
    if request
        .selector
        .as_ref()
        .is_some_and(|s| s.is_empty() || s.len() > 2000)
    {
        return Err("Use a CSS selector of 1–2,000 characters.".into());
    }
    if request
        .depth
        .is_some_and(|depth| !(1..=50).contains(&depth))
    {
        return Err("Choose a depth from 1 to 50.".into());
    }
    with_target(run_id, request.url.clone(), move |engine| {
        if let Some(url) = &request.url {
            navigate(engine, url)?;
        }
        let whole = request.selector.is_none() && request.depth.is_none();
        let mut command = json!({"action":"snapshot", "compact":true});
        if let Some(selector) = &request.selector {
            command["selector"] = json!(selector);
        }
        if let Some(depth) = request.depth {
            command["maxDepth"] = json!(depth);
        }
        let result = engine.call(command)?;
        let tree = result["snapshot"]
            .as_str()
            .ok_or("Browser snapshot was missing")?;
        let url = result["origin"].as_str().unwrap_or_default();
        if whole {
            remember(engine, url, tree)?;
        }
        let full = request.full || request.interactive == Some(false);
        let ceiling = crate::commands::computers::protocol::protocol()
            .browser
            .text_limit;
        let limit = view::requested_budget(
            request.max_chars,
            if full { ceiling } else { view::VIEW_BUDGET },
            ceiling,
        );
        let shown = if full {
            tree.to_owned()
        } else {
            view::interactive_view(tree)
        };
        let (text, truncated) = view::budget(&shown, limit);
        let mut output = json!({"url":url, "snapshot":view::fence(&text), "notice":view::NOTICE});
        if truncated {
            output["truncated"] = json!(true);
            output["hint"] = json!("Scope with selector or depth, or raise max_chars.");
        } else if !full && text.is_empty() {
            output["hint"] = json!("No controls found. Set full to read the page text.");
        }
        Ok(output)
    })
    .await
}

pub async fn interact(
    run_id: &str,
    workspace: &Path,
    request: InteractInput,
) -> Result<Value, String> {
    let steps = request.steps()?;
    let total = steps.len();
    let mut done = 0;
    let mut failure = None;
    let mut observation = Value::Null;
    let mut dialog = false;
    for (index, step) in steps.into_iter().enumerate() {
        let workspace = workspace.to_path_buf();
        let last = index + 1 == total;
        let run = run_id.to_owned();
        let ran = with_session(run_id, move |engine| {
            // A refused step is not a failed session: the page is still checked afterwards.
            Ok(perform(engine, &run, &step, &workspace, last))
        })
        .await?;
        match ran {
            Ok(result) => {
                done += 1;
                dialog |= result["dialogOpened"] == true;
                observation = result["observation"].clone();
            }
            Err(error) if total == 1 => return Err(error),
            Err(error) => {
                failure = Some(numbered(total, index, error));
                break;
            }
        }
    }
    let expect = request.expect.filter(|_| failure.is_none());
    let mut result = with_session(run_id, move |engine| outcome(engine, expect.as_ref())).await?;
    if total > 1 {
        result["done"] = json!(done);
    }
    if let Some(error) = failure {
        result["ok"] = json!(false);
        result["error"] = json!(error);
    } else if result.get("ok").is_none() {
        result["ok"] = json!(true);
    }
    let problems = view::problems(&observation);
    if !problems.is_empty() {
        result["problems"] = json!(view::fence(&problems.join("\n")));
        result["notice"] = json!(view::NOTICE);
    }
    if dialog {
        result["dialog"] = json!("A page dialog opened and was answered automatically.");
    }
    Ok(result)
}

/// Requests the page made, failures first, as bounded lines.
pub async fn network(run_id: &str, filter: Option<String>) -> Result<Value, String> {
    if filter
        .as_ref()
        .is_some_and(|f| f.is_empty() || f.len() > 500)
    {
        return Err("Use a URL filter of 1 to 500 characters.".into());
    }
    with_session(run_id, move |engine| {
        let mut command = json!({"action":"requests"});
        if let Some(filter) = filter {
            command["filter"] = json!(filter);
        }
        let result = engine.call(command)?;
        let requests: Vec<&Value> = result["requests"]
            .as_array()
            .into_iter()
            .flatten()
            .collect();
        let failed = requests.iter().filter(|r| view::request_failed(r)).count();
        // Failures first, then the most recent of the rest.
        let lines: Vec<String> = requests
            .iter()
            .filter(|r| view::request_failed(r))
            .chain(requests.iter().rev().filter(|r| !view::request_failed(r)))
            .take(REQUEST_LINES)
            .map(|request| view::request_line(request))
            .collect();
        Ok(json!({
            "content": view::fence(&lines.join("\n")),
            "requests": requests.len(),
            "failed": failed,
            "truncated": requests.len() > lines.len(),
            "notice": view::NOTICE,
        }))
    })
    .await
}

pub async fn screenshot(
    run_id: &str,
    workspace: &Path,
    request: ScreenshotInput,
) -> Result<(ScreenshotArtifact, Option<String>), String> {
    if request
        .selector
        .as_ref()
        .is_some_and(|s| s.is_empty() || s.len() > 2000)
    {
        return Err("Use a CSS selector of 1–2,000 characters.".into());
    }
    let capture = super::Capture {
        selector: request.selector,
        full_page: request.full_page,
        annotate: request.annotate,
    };
    let (artifact, annotations) =
        super::capture(run_id, workspace, request.name, request.url, capture).await?;
    let marks = Some(view::legend(&annotations))
        .filter(|legend| !legend.is_empty())
        .map(|legend| view::fence(&legend));
    Ok((artifact, marks))
}
