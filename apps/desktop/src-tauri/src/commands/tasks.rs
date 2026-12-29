mod agent_process;
pub(super) mod antigravity;
mod claude_session;
mod codex_session;
mod delegation;
mod efficiency;
pub(crate) mod effort;
pub(in crate::commands) mod events;
pub(super) mod failure;
mod gemini;
pub(super) mod helper_process;
mod journal;
#[cfg(test)]
mod journal_tests;
pub(super) mod kimi;
mod models;
mod opencode;
#[cfg(test)]
mod performance;
pub(super) mod preparation;
pub(in crate::commands) mod prepared_files;
mod project_setup;
mod prompt;
mod resume;
pub(crate) mod rewind;
mod routing;
pub(in crate::commands) mod runner;
mod runners;
mod runtime;
#[cfg(test)]
mod secret_canary_tests;
pub(super) mod served_model;
pub(crate) mod side_chat;
pub(crate) mod snapshots;
pub(super) mod speed;
mod storage;
#[cfg(test)]
mod tests;
pub(super) mod timing;
pub(in crate::commands) mod tool_activity;
pub(in crate::commands) mod usage_limit;
mod warm_opencode;
mod warm_session;
pub(in crate::commands) mod workspace_processes;

pub(in crate::commands) use claude_session::bridge_token;
#[allow(unused_imports)]
pub(in crate::commands) use codex_session::CodexThread;
pub(super) use events::consume_adapter_event;
use events::*;
pub use models::*;
#[cfg(test)]
pub(super) use opencode::OpenCodeConfig;
pub use preparation::{PreparationRecord, StepProgress};
pub use prepared_files::PreparedFile;
pub use project_setup::*;
use runners::discover_runner;
pub(super) use runners::{executable, locate};
pub use snapshots::{task_changes, TaskHighlight};

use super::agents::{Bridge, Prompt, Protocol};
use super::history::{quarantine, HistoryRecovery, HistoryRecoveryEntry};
use chrono::Utc;
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    io::{BufReader, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::Duration,
};
use tauri::{AppHandle, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
struct Inner {
    runs: HashMap<String, TaskRun>,
    recovery: Vec<HistoryRecoveryEntry>,
    processes: HashMap<String, Arc<agent_process::AgentProcess>>,
    canceled: std::collections::HashSet<String>,
}

#[derive(Clone)]
pub struct TaskRuntime {
    pub(super) knowledge: super::knowledge::KnowledgeStore,
    pub(in crate::commands) mcp_broker: super::mcp_broker::Broker,
    inner: Arc<Mutex<Inner>>,
    directory: PathBuf,
    // Drop joins the writer before releasing the profile lock below.
    writer: journal::Writer,
    warm_helpers: Arc<warm_opencode::Pool>,
    claude_sessions: Arc<claude_session::Pool>,
    codex_sessions: Arc<codex_session::Sessions>,
    _owner: Arc<super::file_lock::FileLock>,
}

/// A run's progress as background learning sees it.
pub struct RunActivity {
    pub id: String,
    pub project_id: String,
    /// Tool calls the agent reported so far, across every tool.
    pub tool_calls: u64,
    /// The agent stopped and nothing more will be added to this attempt.
    pub finished: bool,
}

impl TaskRuntime {
    pub(super) fn invalidate_account_helpers(&self, directory: &Path) {
        self.warm_helpers.invalidate_account(directory);
        self.claude_sessions.invalidate_account(directory);
        self.codex_sessions.invalidate_account(directory);
    }

    /// Stops the warm agent processes Jackalope keeps between turns in `workspace` or inside
    /// it and waits for them to exit, so the folder can be removed: Windows refuses to delete
    /// a process's working directory. A conversation that had one resumes from disk on its
    /// next message, as it does once a warm process has idled out.
    pub(in crate::commands) fn release_workspace(&self, workspace: &Path) {
        drop(self.claude_sessions.take_workspace(workspace));
        self.codex_sessions.release_workspace(workspace);
        self.warm_helpers.release_directory(workspace);
    }

    /// The agent sessions loaded attempts ran or continued, without cloning run records.
    pub(in crate::commands) fn recorded_sessions(&self) -> std::collections::HashSet<String> {
        let Ok(inner) = self.inner.lock() else {
            return Default::default();
        };
        inner
            .runs
            .values()
            .flat_map(|run| {
                [
                    run.session_id.clone(),
                    run.continues.as_ref().map(|c| c.session_id.clone()),
                ]
            })
            .flatten()
            .collect()
    }

    /// Every loaded run's tool-call total and whether it finished, without
    /// cloning run records.
    pub(in crate::commands) fn learning_activity(&self) -> Vec<RunActivity> {
        let Ok(inner) = self.inner.lock() else {
            return vec![];
        };
        inner
            .runs
            .values()
            .filter(|run| !run.details_omitted)
            .map(|run| RunActivity {
                id: run.id.clone(),
                project_id: run.project_id.clone(),
                tool_calls: run.efficiency.tool_calls.values().sum(),
                finished: !run.finishing && !run.status.is_active(),
            })
            .collect()
    }
}

fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    let mut cmd = Command::new(program);
    super::process_control::isolated(&mut cmd);
    cmd
}

pub(super) fn git(path: &str, args: &[&str]) -> Result<String, String> {
    super::repo::git(Path::new(path), args, super::repo::Policy::Inherited)
}

pub(super) fn resolve_target_branch(path: &str, requested: Option<&str>) -> Result<String, String> {
    let branch = match requested {
        Some(branch) => branch.to_string(),
        None => git(path, &["symbolic-ref", "--quiet", "--short", "HEAD"]).map_err(|_| {
            "Choose a local target branch; this repository has a detached HEAD.".to_string()
        })?,
    };
    let reference = format!("refs/heads/{branch}");
    git(path, &["check-ref-format", &reference])
        .map_err(|_| "Choose a valid local branch.".to_string())?;
    git(
        path,
        &["rev-parse", "--verify", &format!("{reference}^{{commit}}")],
    )
    .map_err(|_| format!("The local branch {branch} does not exist or has no commits."))?;
    Ok(branch)
}

/// Git reported that `path` is not a repository, or Git itself is not installed.
/// A missing directory is Git's own `fatal:` message and stays an error.
fn outside_repository(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    lower.contains("not a git repository")
        || lower.contains("program not found")
        || (!lower.contains("fatal:")
            && (lower.contains("cannot find the file specified")
                || lower.contains("no such file or directory")))
}

fn located_directory(path: &str) -> Result<String, String> {
    let candidate = Path::new(path);
    let directory = if candidate.is_file() {
        candidate
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .ok_or_else(|| format!("{path} is not a directory."))?
    } else {
        candidate
    };
    let canonical =
        dunce::canonicalize(directory).map_err(|_| format!("{path} is not a directory."))?;
    if !canonical.is_dir() {
        return Err(format!("{path} is not a directory."));
    }
    Ok(canonical.to_string_lossy().into_owned())
}

/// The canonical directory when `path` is not inside a Git repository.
/// `Ok(None)` when it is, so a repository keeps its worktree.
pub(super) fn plain_folder(path: &str) -> Result<Option<String>, String> {
    match git(path, &["rev-parse", "--show-toplevel"]) {
        Ok(_) => Ok(None),
        Err(error) if outside_repository(&error) => Ok(Some(located_directory(path)?)),
        Err(error) => Err(error),
    }
}

/// The project directory for a terminal: the repository root, or the folder itself
/// when it is not a repository. This does not create a repository.
pub(super) fn project_directory(path: &str) -> Result<String, String> {
    match git(path, &["rev-parse", "--show-toplevel"]) {
        Ok(root) => Ok(root),
        Err(error) if outside_repository(&error) => located_directory(path),
        Err(error) => Err(error),
    }
}

fn valid_id(id: &str) -> bool {
    (8..=80).contains(&id.len()) && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

/// Runs an agent CLI's sign-in check for `binding`, for at most 10 seconds.
pub(super) fn probe_auth(
    path: PathBuf,
    args: Vec<&str>,
    binding: Option<&crate::commands::agent_profiles::AccountBinding>,
) -> Result<super::process_control::CommandResult, String> {
    let mut cmd = command(path);
    cmd.args(args);
    if let Some(binding) = binding {
        crate::commands::agent_sign_in::ensure_idle(binding)?;
        crate::commands::agent_profiles::apply_binding(&mut cmd, binding)?;
    }
    let result = super::process_control::run(cmd, Duration::from_secs(10))?;
    if result.timed_out {
        return Err(
            "Sign-in check timed out. Open the agent CLI to check its configuration, then refresh."
                .into(),
        );
    }
    Ok(result)
}

macro_rules! tauri_commands {
    ($next:ident $finish:ident [$($done:tt)*] $($rest:tt)*) => {
        $next!($finish [$($done)*
            commands::tasks::task_runners,
            commands::tasks::task_read_context,
            commands::tasks::task_pick_project,
            commands::tasks::task_validate_project,
            commands::tasks::task_project_directory,
            commands::tasks::task_create_project,
            commands::tasks::task_runs,
            commands::tasks::snapshots::task_changes,
            commands::tasks::task_history_recovery,
            commands::tasks::task_retry,
            commands::tasks::task_resume_at_reset,
            commands::tasks::task_retry_save,
            commands::tasks::task_export_recovery,
            commands::tasks::task_archived_runs,
            commands::tasks::task_set_archived,
            commands::tasks::task_restore_archived,
            commands::tasks::task_import_recovery,
            commands::tasks::task_screenshot,
            commands::tasks::task_start,
            commands::tasks::task_stop,
            commands::tasks::task_release_interrupted,
            commands::tasks::task_workspace_processes,
            commands::tasks::task_mark_reviewed,
            commands::tasks::task_review,
            commands::tasks::task_respond_prompt,
            commands::tasks::effort::task_effort_levels,
            commands::tasks::side_chat::task_side_question,
            commands::tasks::side_chat::task_side_question_cancel,
            commands::tasks::rewind::task_rewind_preview,
            commands::tasks::rewind::task_rewind,
            commands::tasks::rewind::task_rewind_undo,
        ] $($rest)*)
    };
}
pub(crate) use tauri_commands;

#[tauri::command]
pub async fn task_runners(runtime: State<'_, TaskRuntime>) -> Result<Vec<Runner>, String> {
    let policy = runtime.policy()?;
    let profiles_root = runtime.profiles_root();
    let mut ids: Vec<String> = crate::commands::agents::builtin_ids()
        .map(String::from)
        .collect();
    ids.extend(policy.custom_agents.iter().map(|a| a.id.clone()));
    // Each agent's discovery/sign-in probe can take up to probe_auth's own
    // 10-second timeout. Running them in one sequential closure (the
    // previous shape) meant a single slow or hanging CLI added its own
    // full timeout to the total wait for every OTHER agent's status too -
    // worst case ~10s per configured agent instead of ~10s overall.
    // Spawning one blocking task per agent and awaiting them together
    // bounds the whole call by the slowest single probe, not their sum.
    let handles: Vec<_> = ids
        .into_iter()
        .map(|id| {
            let policy = policy.clone();
            let profiles_root = profiles_root.clone();
            tauri::async_runtime::spawn_blocking(move || {
                discover_runner(&policy, &id, &profiles_root)
            })
        })
        .collect();
    let mut runners = Vec::with_capacity(handles.len());
    for handle in handles {
        runners.push(handle.await.map_err(|e| e.to_string())?);
    }
    Ok(runners)
}

#[tauri::command]
pub async fn task_pick_project(app: AppHandle) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .blocking_pick_folder()
            .map(|p| {
                p.into_path()
                    .map(|p| p.to_string_lossy().into_owned())
                    .map_err(|e| e.to_string())
            })
            .transpose()
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn task_read_context(
    project_path: String,
    relative_path: String,
) -> Result<Option<String>, String> {
    let allowed = [
        "package.json",
        "Cargo.toml",
        "Package.swift",
        "project.yml",
        "Project.swift",
        "Podfile",
        "AGENTS.md",
        "TODO.md",
        "TASKS.md",
        "ROADMAP.md",
        "docs/TASKS.md",
        "docs/ROADMAP.md",
        "STATUS.md",
        "docs/TODO.md",
        "docs/STATUS.md",
        "apps/desktop/package.json",
        "apps/desktop/src-tauri/Cargo.toml",
    ];
    if !allowed.contains(&relative_path.as_str()) {
        return Err(format!("{relative_path} is not a supported context file."));
    }
    let root = std::fs::canonicalize(project_path).map_err(|e| e.to_string())?;
    let path = match std::fs::canonicalize(root.join(relative_path)) {
        Ok(path) => path,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    if !path.starts_with(&root) {
        return Err("Context file resolves outside the project.".into());
    }
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() > 262144 {
        return Err("Context file exceeds 256 KiB.".into());
    }
    let mut bytes = Vec::new();
    file.take(262145)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() > 262144 {
        return Err("Context file exceeds 256 KiB.".into());
    }
    // Instructions saved in a legacy encoding still parse; only odd characters are replaced.
    Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
}

#[derive(Debug, Serialize)]
pub struct ProjectInfo {
    pub path: String,
    pub name: String,
    pub branch: String,
    /// False for a plain folder, where tasks run in place without worktrees.
    pub repository: bool,
}

#[tauri::command]
pub async fn task_validate_project(path: String) -> Result<ProjectInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let (root, branch, repository) = match plain_folder(&path)? {
            Some(folder) => (folder, String::new(), false),
            None => {
                let root = git(&path, &["rev-parse", "--show-toplevel"])?;
                let branch = git(&root, &["branch", "--show-current"])?;
                (root, branch, true)
            }
        };
        Ok(ProjectInfo {
            name: Path::new(&root)
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            path: root,
            branch,
            repository,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn task_history_recovery(state: State<'_, TaskRuntime>) -> HistoryRecovery {
    HistoryRecovery {
        directory: state.directory.to_string_lossy().into_owned(),
        entries: state.inner.lock().unwrap().recovery.clone(),
    }
}

#[tauri::command]
pub fn task_retry_save(id: String, state: State<'_, TaskRuntime>) -> Result<(), String> {
    state.update_checked(&id, |_| {})
}

#[tauri::command]
pub async fn task_export_recovery(
    app: AppHandle,
    id: String,
    state: State<'_, TaskRuntime>,
) -> Result<Option<String>, String> {
    if !valid_id(&id) {
        return Err("Invalid task identifier".into());
    }
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(file) = app
            .dialog()
            .file()
            .set_title("Save a task recovery copy")
            .set_file_name(format!("task-{id}-recovery.json"))
            .add_filter("Task recovery", &["json"])
            .blocking_save_file()
        else {
            return Ok(None);
        };
        let path = file.into_path().map_err(|e| e.to_string())?;
        runtime.export_recovery(&id, &path)?;
        Ok(Some(path.to_string_lossy().into_owned()))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn task_screenshot(
    run_id: String,
    screenshot_id: String,
    state: State<'_, TaskRuntime>,
) -> Result<Vec<u8>, String> {
    let (workspace, path) = {
        let inner = state.inner.lock().unwrap();
        let run = inner.runs.get(&run_id).ok_or("Task attempt not found")?;
        let screenshot = run
            .screenshots
            .iter()
            .chain(
                run.desktop_actions
                    .iter()
                    .filter_map(|action| action.capture.as_ref()),
            )
            .chain(
                run.review_captures
                    .as_ref()
                    .and_then(|captures| captures.artifact(&screenshot_id)),
            )
            .find(|item| item.id == screenshot_id)
            .ok_or("Screenshot not found in this task attempt")?;
        (
            PathBuf::from(&run.workspace),
            PathBuf::from(&screenshot.file_path),
        )
    };
    tauri::async_runtime::spawn_blocking(move || {
        super::artifacts::read_screenshot(&workspace, &path)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn task_set_archived(
    id: String,
    archived: bool,
    state: State<'_, TaskRuntime>,
) -> Result<(), String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || runtime.set_archived(&id, archived))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn task_archived_runs(state: State<'_, TaskRuntime>) -> Result<Vec<ArchivedRun>, String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || runtime.archived_runs())
        .await
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn task_restore_archived(
    id: String,
    state: State<'_, TaskRuntime>,
) -> Result<(), String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || runtime.restore_archived(&id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn task_import_recovery(
    app: AppHandle,
    state: State<'_, TaskRuntime>,
) -> Result<Option<String>, String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let Some(file) = app
            .dialog()
            .file()
            .set_title("Restore a task recovery copy")
            .add_filter("Task recovery", &["json"])
            .blocking_pick_file()
        else {
            return Ok(None);
        };
        let path = file.into_path().map_err(|e| e.to_string())?;
        let bytes = crate::commands::history::read_bounded(&path, 8_000_000)?;
        runtime.import_recovery(&bytes).map(Some)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn task_runs(state: State<'_, TaskRuntime>, detail_id: Option<String>) -> Vec<TaskRun> {
    state.snapshot(detail_id.as_deref())
}

#[tauri::command]
pub async fn task_start(
    mut request: RunRequest,
    coordinator: State<'_, super::coordination::Coordinator>,
) -> Result<String, String> {
    request.delivery = super::delivery_request::requested(&request.prompt);
    let coordinator = coordinator.inner().clone();
    tauri::async_runtime::spawn_blocking(move || coordinator.start_manual(request))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn task_respond_prompt(
    run_id: String,
    prompt_id: String,
    answer: String,
    runtime: State<'_, TaskRuntime>,
) -> Result<bool, String> {
    runtime.respond_prompt(&run_id, &prompt_id, &answer)
}

/// Start a fresh attempt at a task whose last attempt did not finish, reusing that
/// attempt's prepared workspace when it is safe to. `focus` leads the progress context
/// when the retry picks up preserved work.
///
/// `switch_to` moves an attempt a usage limit stopped to another agent or account: the
/// retry continues its workspace with the same progress context as a quota handoff, and
/// project policy still decides whether that agent and account may run.
#[tauri::command]
pub async fn task_retry(
    id: String,
    focus: Option<String>,
    switch_to: Option<AgentSwitch>,
    coordinator: State<'_, super::coordination::Coordinator>,
    state: State<'_, TaskRuntime>,
) -> Result<String, String> {
    let runtime = state.inner().clone();
    let coordinator = coordinator.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut request = runtime.retry_request(&id)?;
        request.handoff_focus = focus.filter(|focus| !focus.trim().is_empty());
        if let Some(switch) = switch_to {
            let old = runtime.run_snapshot(&id).ok_or("Attempt not found")?;
            switch.apply(&old, &mut request)?;
            runtime.ensure_switch_allowed(&request)?;
        }
        coordinator.start_manual(request)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Another agent or account for work a usage limit stopped.
#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AgentSwitch {
    pub agent: String,
    #[serde(default)]
    pub profile_id: Option<String>,
}

impl AgentSwitch {
    /// Points `request`, which continues `old`, at this agent and account.
    pub(super) fn apply(&self, old: &TaskRun, request: &mut RunRequest) -> Result<(), String> {
        if old.quota_failure.is_none() {
            return Err("Switching is available after a usage limit stops the work.".into());
        }
        let old_profile = old
            .account_binding
            .as_ref()
            .and_then(|binding| binding.profile_id.clone());
        if self.agent == old.agent && self.profile_id == old_profile {
            return Err(
                "Choose a different agent or account than the one that hit the limit.".into(),
            );
        }
        if self.agent != old.agent {
            request.model = None;
        }
        request.agent = self.agent.clone();
        request.agent_profile_id = self.profile_id.clone();
        request.account_binding = None;
        Ok(())
    }
}

/// Retries attempt `id` once the usage limit that stopped it resets, or with `schedule`
/// false cancels that. The schedule is kept with the attempt, so it survives a restart.
#[tauri::command]
pub async fn task_resume_at_reset(
    id: String,
    schedule: bool,
    state: State<'_, TaskRuntime>,
) -> Result<(), String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || runtime.schedule_limit_resume(&id, schedule))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn task_stop(id: String, state: State<'_, TaskRuntime>) -> Result<(), String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || runtime.stop(&id))
        .await
        .map_err(|e| e.to_string())?
}

/// Processes still running in an attempt's workspace; `None` when this system cannot tell.
#[tauri::command]
pub async fn task_workspace_processes(
    id: String,
    state: State<'_, TaskRuntime>,
) -> Result<Option<Vec<workspace_processes::WorkspaceProcess>>, String> {
    let workspace = {
        let inner = state.inner.lock().map_err(|e| e.to_string())?;
        let run = inner.runs.get(&id).ok_or("Attempt not found")?;
        PathBuf::from(if run.workspace.is_empty() {
            &run.project_path
        } else {
            &run.workspace
        })
    };
    tauri::async_runtime::spawn_blocking(move || {
        workspace_processes::workspace_processes(&workspace)
    })
    .await
    .map_err(|e| e.to_string())
}

/// Clears an interrupted attempt after the person confirmed nothing from it is running.
#[tauri::command]
pub async fn task_release_interrupted(
    id: String,
    state: State<'_, TaskRuntime>,
) -> Result<TaskRun, String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = super::integration::execution_guard()?;
        runtime.release_interrupted(&id)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn task_mark_reviewed(id: String, state: State<'_, TaskRuntime>) -> Result<(), String> {
    let state = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = super::integration::execution_guard()?;
        let runs = state.integration_runs()?;
        let current = runs
            .iter()
            .find(|r| r.id == id)
            .ok_or("Attempt not found")?;
        if !current.contract.requirements.is_empty() {
            if runs
                .iter()
                .any(|r| r.workspace == current.workspace && r.status.is_live())
            {
                return Err("Resolve active workspace ownership before completing review.".into());
            }
            let directory = state.integration_directory();
            let tree = super::integration::workspace_tree(current, &directory)?;
            current.contract.require_accepted(&tree)?;
        }
        let mut inner = state.inner.lock().unwrap();
        let run = inner.runs.get_mut(&id).ok_or("Attempt not found")?;
        if run.status != RunStatus::Review {
            return Err("Only a finished result can be marked reviewed.".into());
        }
        let mut updated = run.clone();
        updated.status = RunStatus::Reviewed;
        state.save(&updated)?;
        updated.persistence_error = None;
        *run = updated.clone();
        drop(inner);
        crate::commands::knowledge::learning::enforce::accept(&state, &updated, &runs);
        state
            .refresh_knowledge(&current.project_id, &current.project_path, true)
            .map_err(|e| format!("Review saved, but project lessons could not refresh: {e}"))
    })
    .await
    .map_err(|error| error.to_string())?
}

#[derive(Serialize)]
pub struct Review {
    pub files: Vec<String>,
    pub diff: String,
    pub note: String,
}

#[tauri::command]
pub async fn task_review(id: String, state: State<'_, TaskRuntime>) -> Result<Review, String> {
    let run = state
        .inner
        .lock()
        .unwrap()
        .runs
        .get(&id)
        .cloned()
        .ok_or("Attempt not found")?;
    tauri::async_runtime::spawn_blocking(move || review_run(&run))
        .await
        .map_err(|e| e.to_string())?
}

pub(super) fn review_run(run: &TaskRun) -> Result<Review, String> {
    if run.workspace.is_empty() {
        return Err("Workspace is not available yet.".into());
    }
    if run.base_head.is_empty() {
        return Ok(Review {
            files: Vec::new(),
            diff: String::new(),
            note: "This folder is not a Git repository. Jackalope edited it in place and cannot show a patch or merge it. Run jackalope --init when you want a separate worktree.".into(),
        });
    }
    let changed = git(
        &run.workspace,
        &["diff", "--name-only", "-z", &run.base_head, "--"],
    )?;
    let untracked = git(
        &run.workspace,
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )?;
    // What workspace preparation left untouched is not this attempt's change.
    let prepared = prepared_files::untouched(Path::new(&run.workspace), &run.prepared_files);
    let mut files: Vec<String> = changed
        .split('\0')
        .chain(untracked.split('\0'))
        .filter(|p| !p.is_empty() && !prepared.contains(*p))
        .map(String::from)
        .collect();
    files.sort();
    files.dedup();
    let mut diff = prepared_files::without_sections(
        &git(
            &run.workspace,
            &[
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                &run.base_head,
                "--",
            ],
        )?,
        &prepared,
    );
    let root = std::fs::canonicalize(&run.workspace).map_err(|e| e.to_string())?;
    for name in untracked
        .split('\0')
        .filter(|p| !p.is_empty() && !prepared.contains(*p))
    {
        if diff.len() >= 120_000 {
            break;
        }
        let path = root.join(name);
        diff.push_str(&format!("\n\nNew file: {name}\n"));
        if !std::fs::canonicalize(&path).is_ok_and(|p| p.starts_with(&root)) {
            diff.push_str("Preview unavailable: file resolves outside the workspace.\n");
            continue;
        }
        let mut data = Vec::new();
        match std::fs::File::open(path).and_then(|f| f.take(120_000).read_to_end(&mut data)) {
            Ok(_) => match String::from_utf8(data) {
                Ok(text) if !text.contains('\0') => diff.push_str(&text),
                _ => diff.push_str("Binary file; preview unavailable."),
            },
            Err(error) => diff.push_str(&format!("Preview unavailable: {error}")),
        }
    }
    Ok(Review { files, diff: diff.chars().take(120_000).collect(), note: "Current workspace compared with the task's starting commit, including new files. Existing working changes may be included when isolation is off. Preview is limited to 120,000 characters; binary files are listed only.".into() })
}

#[cfg(test)]
mod folder_workspace {
    use super::*;

    #[test]
    fn a_plain_folder_is_not_turned_into_a_repository() {
        let folder = std::env::temp_dir().join(format!("jl-folder-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("src").join("main.txt"), "hello").unwrap();
        let path = folder.to_string_lossy().into_owned();
        let found = plain_folder(&path).unwrap().expect("folder");
        assert!(!std::path::Path::new(&found).join(".git").exists());
        assert_eq!(project_directory(&path).unwrap(), found);

        let repo = std::env::temp_dir().join(format!("jl-repo-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&repo).unwrap();
        git(&repo.to_string_lossy(), &["init"]).unwrap();
        assert!(plain_folder(&repo.to_string_lossy()).unwrap().is_none());

        let _ = std::fs::remove_dir_all(&folder);
        let _ = std::fs::remove_dir_all(&repo);
    }
}

#[cfg(test)]
mod review_of_prepared_workspaces {
    use super::*;

    #[test]
    fn review_leaves_out_what_workspace_preparation_wrote_until_it_is_edited() {
        let repo = std::env::temp_dir().join(format!("jl-review-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&repo).unwrap();
        let path = repo.to_string_lossy().into_owned();
        git(&path, &["init", "-q"]).unwrap();
        std::fs::write(repo.join("package.json"), "{}\n").unwrap();
        std::fs::write(repo.join("src.txt"), "one\n").unwrap();
        git(&path, &["add", "."]).unwrap();
        git(
            &path,
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-qm",
                "base",
            ],
        )
        .unwrap();
        let base = git(&path, &["rev-parse", "HEAD"]).unwrap();
        let scratch = repo.join(".git").join("jackalope-test");
        let before = prepared_files::tree(&repo, &scratch).unwrap();
        std::fs::write(repo.join("package-lock.json"), "{\"lockfileVersion\": 3}\n").unwrap();
        let prepared = prepared_files::capture(&repo, &base, &before, &[], &scratch).unwrap();

        std::fs::write(repo.join("src.txt"), "one\ntwo\n").unwrap();
        std::fs::write(repo.join("notes.txt"), "from the agent\n").unwrap();
        let run = TaskRun {
            workspace: path.clone(),
            base_head: base,
            prepared_files: prepared,
            ..Default::default()
        };
        let review = review_run(&run).unwrap();
        assert_eq!(review.files, ["notes.txt", "src.txt"]);
        assert!(review.diff.contains("New file: notes.txt"));
        assert!(
            !review.diff.contains("package-lock.json"),
            "{}",
            review.diff
        );

        std::fs::write(repo.join("package-lock.json"), "{\"edited\": true}\n").unwrap();
        let review = review_run(&run).unwrap();
        assert_eq!(review.files, ["notes.txt", "package-lock.json", "src.txt"]);
        assert!(review.diff.contains("New file: package-lock.json"));
        let _ = std::fs::remove_dir_all(&repo);
    }
}
