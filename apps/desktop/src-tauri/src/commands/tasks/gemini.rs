use super::*;

#[cfg(test)]
mod tests;

const MALFORMED: &str =
    "Gemini CLI returned malformed streaming output. Update gemini and inspect diagnostics.";
const UNTYPED: &str = "Gemini CLI returned an event without a protocol discriminator.";
const INVALID_SESSION: &str = "Gemini CLI returned an invalid session ID.";
const REPEATED_INIT: &str = "Gemini CLI returned an unexpected stream initialization.";
const REPORTED_ERROR: &str = "Gemini CLI reported an error";
const AUTHENTICATION: &str = "Gemini CLI could not authenticate. Sign in to the selected account in Agents, then retry the task.";
const EMPTY_SUCCESS: &str = "Gemini CLI reported success without a response.";
const INCOMPLETE: &str =
    "Gemini CLI ended without a final result. Inspect activity before continuing.";
const CHANGED_SESSION: &str = "Gemini CLI did not resume the saved session. The original conversation is preserved; inspect diagnostics before continuing.";
const HEADLESS_TOOLS: &str = "Gemini CLI did not offer this tool. A plan session approves file edits only, and a Gemini CLI policy on this device can remove tools.";
const PERMISSION: &str = "Gemini CLI could not obtain a required permission. Jackalope approves every tool outside plan sessions, so a plan session, an untrusted folder or a Gemini CLI policy on this device blocked the operation. Review activity and diagnostics, then continue the task.";
const YOLO_DISABLED: &str = "Gemini CLI on this device has YOLO mode turned off, so it cannot start a task that runs every tool without asking. Plan sessions still start. Allow YOLO mode in Gemini CLI's settings, or ask the administrator who manages them, then retry.";

const SYSTEM_SETTINGS: &str = "GEMINI_CLI_SYSTEM_SETTINGS_PATH";
const SYSTEM_SETTINGS_UNREADABLE: &str = "Gemini CLI's system settings file could not be read as JSON, so Jackalope's tools cannot be added for this task. Fix or remove that file, then retry.";

/// Where Gemini CLI reads its system settings unless the variable names a file.
fn default_system_settings() -> &'static str {
    if cfg!(windows) {
        r"C:\ProgramData\gemini-cli\settings.json"
    } else if cfg!(target_os = "macos") {
        "/Library/Application Support/GeminiCli/settings.json"
    } else {
        "/etc/gemini-cli/settings.json"
    }
}

/// The system settings for one attempt: the device's own (`existing`) with
/// Jackalope's bridge added as a trusted MCP server. Gemini CLI merges
/// `mcpServers` across its settings files, so the person's servers stay, and
/// a plan session runs only tools that need no confirmation, which `trust`
/// grants. The CLI fills the token in from the process environment when it
/// loads the file; the file never holds it.
fn bridge_settings(existing: Option<&str>, endpoint: &str) -> Result<Value, String> {
    let mut settings = match existing.map(str::trim).filter(|text| !text.is_empty()) {
        Some(text) => serde_json::from_str::<Value>(text)
            .ok()
            .filter(Value::is_object)
            .ok_or(SYSTEM_SETTINGS_UNREADABLE)?,
        None => serde_json::json!({}),
    };
    if settings.get("mcpServers").is_none() {
        settings["mcpServers"] = serde_json::json!({});
    }
    let servers = settings["mcpServers"]
        .as_object_mut()
        .ok_or(SYSTEM_SETTINGS_UNREADABLE)?;
    servers.insert(
        "jackalope".into(),
        serde_json::json!({
            "httpUrl": format!("{endpoint}/mcp"),
            "headers": {"Authorization": "Bearer ${JACKALOPE_BRIDGE_TOKEN}"},
            "timeout": crate::commands::verification::BRIDGE_TIMEOUT_SECS * 1000,
            "trust": true,
        }),
    );
    Ok(settings)
}

/// Gives this attempt's Gemini CLI the Jackalope bridge as MCP tools through a
/// settings file of its own at `file`, removed when the returned guard drops.
/// The person's own Gemini settings files are not changed.
pub(super) fn deliver_bridge(
    cmd: &mut Command,
    file: std::path::PathBuf,
    endpoint: &str,
) -> Result<super::agent_process::PrivateFile, String> {
    let base = crate::commands::mcp::command_env(cmd, SYSTEM_SETTINGS)
        .filter(|path| !path.is_empty())
        .unwrap_or_else(|| default_system_settings().into());
    let existing = match std::fs::read_to_string(&base) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
        Err(_) => return Err(SYSTEM_SETTINGS_UNREADABLE.into()),
    };
    let settings = bridge_settings(existing.as_deref(), endpoint)?;
    // An attempt that ended without cleanup can leave its file behind.
    let _ = std::fs::remove_file(&file);
    let created = super::agent_process::PrivateFile::create(file.clone(), &settings.to_string())
        .map_err(|e| format!("Gemini CLI's settings for this task could not be written: {e}"))?;
    cmd.env(SYSTEM_SETTINGS, &file);
    Ok(created)
}

/// Nothing can answer a headless approval prompt, so outside plan sessions every
/// tool is approved. The CLI's own plan mode is no restriction here: headless, it
/// approves its own exit and continues in YOLO mode, so a plan session keeps
/// file edits as the only approved tools.
pub(super) fn configure(cmd: &mut Command, session: Option<&str>, read_only: bool) {
    cmd.env("NO_BROWSER", "true");
    cmd.args([
        "--output-format",
        "stream-json",
        "--approval-mode",
        if read_only { "auto_edit" } else { "yolo" },
    ]);
    if let Some(session) = session {
        cmd.args(["--resume", session]);
    }
}

#[derive(Default)]
pub(super) struct Stream {
    initialized: bool,
    completed: bool,
    resumed: bool,
    session: Option<String>,
    // Consecutive assistant deltas extend one activity entry until another event.
    text_open: bool,
}

impl Stream {
    pub(super) fn new(session: Option<String>) -> Self {
        Self {
            resumed: session.is_some(),
            session,
            ..Self::default()
        }
    }

    fn session(&mut self, run: &mut TaskRun, value: &Value) -> bool {
        let Some(id) = value.as_str().filter(|id| {
            !id.is_empty()
                && id.len() <= 200
                && id.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-')
        }) else {
            run.error.get_or_insert(INVALID_SESSION.into());
            return false;
        };
        if self.session.as_deref().is_some_and(|saved| saved != id) {
            run.error.get_or_insert(CHANGED_SESSION.into());
            return false;
        }
        self.session = Some(id.into());
        run.session_id = Some(id.into());
        true
    }

    pub(super) fn consume(&mut self, run: &mut TaskRun, line: &str) {
        if line.trim().is_empty() {
            return;
        }
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            run.error.get_or_insert(MALFORMED.into());
            return;
        };
        let Some(kind) = event["type"].as_str() else {
            run.error.get_or_insert(UNTYPED.into());
            return;
        };
        run.efficiency.observe(&event, "gemini", &run.workspace);
        let startup_error = !self.initialized
            && (kind == "error" || (kind == "result" && event["status"] == "error"));
        if kind != "init" && ((!self.initialized && !startup_error) || self.completed) {
            let kind: String = kind.chars().take(40).collect();
            let message = format!("Gemini CLI sent {kind} outside an active stream.");
            run.error.get_or_insert(message);
            return;
        }
        if kind != "message" {
            self.text_open = false;
        }
        match kind {
            "init" => {
                if self.initialized || self.completed {
                    run.error.get_or_insert(REPEATED_INIT.into());
                    return;
                }
                self.initialized = self.session(run, &event["session_id"]);
                if let Some(model) = event["model"].as_str().filter(|model| !model.is_empty()) {
                    super::served_model::observe(run, model);
                }
            }
            "message" => self.message(run, &event),
            "tool_use" => {
                // A tool can end the turn without another assistant message.
                run.result.clear();
                let tool = event["tool_name"].as_str().unwrap_or("tool");
                let label = super::tool_activity::label(tool, &event["parameters"], &run.workspace);
                activity(run, &label);
            }
            "tool_result" => {
                let status = event["status"].as_str().unwrap_or("unknown");
                activity(run, &format!("Tool result: {status}"));
                let error = &event["error"];
                let message = error["message"].as_str().unwrap_or("");
                activity(run, message);
                let described = format!("{} {message}", error["type"].as_str().unwrap_or(""));
                if status == "error" && permission_denied(&described) {
                    mark_permission_denied(run);
                } else if described.contains("not found in registry") {
                    activity(run, HEADLESS_TOOLS);
                }
            }
            "error" => {
                let message = event["message"].as_str().unwrap_or(REPORTED_ERROR);
                activity(run, message);
                if event["severity"] != "warning" {
                    if let Some(failure) = quota_failure(message) {
                        super::usage_limit::record(run, failure);
                    }
                    let message: String = message.chars().take(6000).collect();
                    run.error.get_or_insert(message);
                }
            }
            "result" => self.result(run, &event),
            _ => {}
        }
    }

    fn message(&mut self, run: &mut TaskRun, event: &Value) {
        if event["role"] != "assistant" {
            return;
        }
        let Some(text) = event["content"].as_str().filter(|text| !text.is_empty()) else {
            return;
        };
        let room = 120_000usize.saturating_sub(run.result.chars().count());
        run.result.extend(text.chars().take(room));
        match run.activity.last_mut().filter(|_| self.text_open) {
            Some(last) => {
                let room = 6000usize.saturating_sub(last.chars().count());
                last.extend(text.chars().take(room));
            }
            None => activity(run, text),
        }
        self.text_open = true;
    }

    fn result(&mut self, run: &mut TaskRun, event: &Value) {
        self.completed = true;
        let status = event["status"].as_str().unwrap_or("invalid");
        if status != "success" {
            let message = event["error"]["message"]
                .as_str()
                .unwrap_or("The task did not complete successfully");
            let described = format!(
                "{} {message}",
                event["error"]["type"].as_str().unwrap_or("")
            );
            if let Some(failure) = quota_failure(&described) {
                super::usage_limit::record(run, failure);
            }
            if permission_denied(&described) {
                mark_permission_denied(run);
            }
            let status: String = status.chars().take(40).collect();
            let message: String = message.chars().take(6000).collect();
            let message = format!("Gemini CLI {status}: {message}");
            run.error.get_or_insert(message);
        } else if run.result.trim().is_empty() {
            run.error.get_or_insert(EMPTY_SUCCESS.into());
        }
        // Resumed sessions can restore earlier turns into the CLI's counters, so
        // their totals are not attributable to this attempt and stay unknown.
        if !self.resumed {
            if let Some(usage) = reported_usage(&event["stats"]) {
                run.usage = usage;
            }
        }
    }

    pub(super) fn finish(&self, run: &mut TaskRun) {
        if !self.completed {
            run.error.get_or_insert(INCOMPLETE.into());
        }
    }
}

fn reported_usage(stats: &Value) -> Option<Usage> {
    let input = stats["input_tokens"].as_u64()?;
    let output = stats["output_tokens"].as_u64()?;
    // A stream that never reached the model reports empty counters, not real usage.
    if input == 0 && output == 0 {
        return None;
    }
    Some(Usage {
        input,
        output,
        cache_read: num(stats, "cached").min(input),
        reported: true,
        ..Usage::default()
    })
}

pub(super) fn quota_failure(message: &str) -> Option<super::routing::QuotaFailure> {
    let lower = message.to_ascii_lowercase();
    // The CLI retries transient rate limits itself; only terminal failures hand off.
    if lower.contains("retrying") {
        return None;
    }
    let code = ["resource_exhausted", "terminalquotaerror"];
    let wording = ["exhausted your capacity", "daily quota"];
    // As in `routing::quota_failure`, only an error code outranks a safety block.
    if code.iter().any(|pattern| lower.contains(pattern))
        || (wording.iter().any(|pattern| lower.contains(pattern))
            && !super::failure::refusal(&lower))
    {
        return Some(super::routing::QuotaFailure {
            model_only: false,
            message: message.chars().take(2000).collect(),
            resets_at: super::usage_limit::reset_at(message),
        });
    }
    super::routing::quota_failure(&serde_json::json!({"type":"error","message":message}))
}

pub(super) fn permission_denied(message: &str) -> bool {
    let lower = message.to_ascii_lowercase();
    super::antigravity::permission_denied(message)
        || lower.contains("execution_denied")
        || lower.contains("untrusted folder")
}

pub(super) fn mark_permission_denied(run: &mut TaskRun) {
    run.error.get_or_insert(PERMISSION.into());
}

// Only classify stderr after an unsuccessful exit; the CLI can recover from retries.
pub(super) fn diagnostic(run: &mut TaskRun, line: &str) {
    let lower = line.to_ascii_lowercase();
    if lower.contains("error authenticating") || lower.contains("fatalauthenticationerror") {
        if run
            .error
            .as_deref()
            .is_none_or(|error| matches!(error, MALFORMED | UNTYPED | INCOMPLETE))
        {
            run.error = Some(AUTHENTICATION.into());
        }
        return;
    }
    // The CLI refuses `--approval-mode yolo` at launch when its settings or an
    // administrator turn YOLO mode off.
    if lower.contains("yolo mode is disabled") {
        if run
            .error
            .as_deref()
            .is_none_or(|error| matches!(error, MALFORMED | UNTYPED | INCOMPLETE))
        {
            run.error = Some(YOLO_DISABLED.into());
        }
        return;
    }
    if permission_denied(line) {
        mark_permission_denied(run);
    }
    if let Some(failure) = quota_failure(line) {
        let message = format!("Gemini CLI quota: {}", failure.message);
        run.error.get_or_insert(message);
        super::usage_limit::record(run, failure);
    }
}
