pub(in crate::commands) mod combined_check;
pub(in crate::commands) mod conflicts;
pub(in crate::commands) mod dependencies;
pub(in crate::commands) mod split;
use super::merge_tree;
use super::repo::{self, Identity, Policy::Snapshot, Seed, Untracked};
use super::tasks::{TaskRun, TaskRuntime};
use chrono::Utc;
pub use dependencies::{prepare_dependencies, validate_dependencies, DependencySnapshot};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex,
    },
};
use tauri::State;

static INTEGRATION_LOCK: Mutex<()> = Mutex::new(());
static NEXT_ID: AtomicU64 = AtomicU64::new(0);

/// Held while launching, integrating, cleaning up or installing an update, so
/// those never interleave. Functions that need it take `&ExecutionGuard`.
///
/// Lock order: coordinator state (taken through `Coordinator::transact`), this
/// guard, then runtime state. The guard is not reentrant.
pub struct ExecutionGuard {
    _held: std::sync::MutexGuard<'static, ()>,
}

/// Why preparing or checking an integration stopped. `code` is `blocked` when a check the
/// person can act on refused (checks to run, a preview to stop, a conversation to pause) and
/// absent when Git, a file or a lock failed; operation reports count the two apart.
#[derive(Debug, Serialize)]
pub struct IntegrationError {
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<&'static str>,
}

impl IntegrationError {
    pub(in crate::commands) fn blocked(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            code: Some("blocked"),
        }
    }
}

impl std::fmt::Display for IntegrationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl From<String> for IntegrationError {
    fn from(message: String) -> Self {
        Self {
            message,
            code: None,
        }
    }
}

impl From<&str> for IntegrationError {
    fn from(message: &str) -> Self {
        message.to_string().into()
    }
}

impl From<IntegrationError> for String {
    fn from(error: IntegrationError) -> Self {
        error.message
    }
}

pub fn execution_guard() -> Result<ExecutionGuard, String> {
    let held = INTEGRATION_LOCK.lock().map_err(|e| e.to_string())?;
    if super::release::installing() {
        return Err("Wait for the app update to finish before changing work.".into());
    }
    Ok(ExecutionGuard { _held: held })
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationSource {
    #[serde(default)]
    pub branch: Option<String>,
    pub run_id: String,
    pub workspace: String,
    pub head: String,
    pub tree: String,
    pub status: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IntegrationPlan {
    pub id: String,
    pub project_path: String,
    pub master_head: String,
    #[serde(default = "legacy_target_branch")]
    pub target_branch: String,
    pub integration_head: Option<String>,
    pub run_ids: Vec<String>,
    pub sources: Vec<IntegrationSource>,
    pub files: Vec<String>,
    pub patch: String,
    pub conflicts: Vec<String>,
    pub status: String,
    pub created_at: String,
    pub applied_at: Option<String>,
    #[serde(default)]
    pub commit_message: String,
    #[serde(default)]
    pub commit_policy: Option<super::project_git::CommitPolicy>,
    #[serde(default)]
    pub cleanup_requested: bool,
    #[serde(default)]
    pub cleanup_results: Vec<CleanupResult>,
    /// The approved split of the change, oldest first; empty for one commit.
    #[serde(default)]
    pub commits: Vec<split::PlannedCommit>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CleanupResult {
    pub workspace: String,
    pub removed: bool,
    pub error: Option<String>,
}

fn legacy_target_branch() -> String {
    "master".into()
}

fn unique_id() -> String {
    format!(
        "{}-{}-{}",
        Utc::now().timestamp_micros(),
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    )
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() < 100 && id.bytes().all(|b| b.is_ascii_digit() || b == b'-')
}

fn canonical(path: &str) -> Result<PathBuf, String> {
    fs::canonicalize(path).map_err(|e| format!("Cannot open {path}: {e}"))
}

fn common_dir(path: &Path) -> Result<PathBuf, String> {
    canonical(&repo::git(
        path,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
        Snapshot,
    )?)
}

/// The attempt's work: its workspace files, with those that preparation left untouched as
/// its base has them.
pub(super) fn snapshot(
    run: &TaskRun,
    directory: &Path,
) -> Result<IntegrationSource, IntegrationError> {
    snapshot_without(run, directory, &run.prepared_files)
}

/// The workspace's files exactly as they are, including what preparation left, for saving
/// and restoring the workspace itself.
pub(super) fn files_snapshot(
    run: &TaskRun,
    directory: &Path,
) -> Result<IntegrationSource, IntegrationError> {
    snapshot_without(run, directory, &[])
}

fn snapshot_without(
    run: &TaskRun,
    directory: &Path,
    prepared: &[super::tasks::PreparedFile],
) -> Result<IntegrationSource, IntegrationError> {
    let workspace = canonical(&run.workspace)?;
    let head = repo::git(&workspace, &["rev-parse", "HEAD"], Snapshot)?;
    let status = repo::git(
        &workspace,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
        Snapshot,
    )?;
    if !repo::git(&workspace, &["ls-files", "--unmerged"], Snapshot)?.is_empty() {
        return Err(IntegrationError::blocked(
            "Resolve the task worktree's existing merge conflicts first.",
        ));
    }
    let tree = repo::with_temp_index(
        &workspace,
        directory,
        Seed::CurrentIndex,
        Snapshot,
        |index| {
            index.git(&["add", "--all", "--", "."])?;
            super::tasks::prepared_files::set_aside(index, &run.base_head, prepared)?;
            index.git(&["write-tree"])
        },
    )?;
    if head != repo::git(&workspace, &["rev-parse", "HEAD"], Snapshot)?
        || status
            != repo::git(
                &workspace,
                &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
                Snapshot,
            )?
    {
        return Err(IntegrationError::blocked(
            "The task worktree changed while preparing review. Try again after it is idle.",
        ));
    }
    Ok(IntegrationSource {
        branch: repo::git(
            &workspace,
            &["symbolic-ref", "--quiet", "--short", "HEAD"],
            Snapshot,
        )
        .ok(),
        run_id: run.id.clone(),
        workspace: run.workspace.clone(),
        head,
        tree,
        status,
    })
}

pub(super) fn workspace_tree(run: &TaskRun, directory: &Path) -> Result<String, String> {
    Ok(snapshot(run, directory)?.tree)
}

/// Commits a task's current files, uncommitted work included, onto its base so another
/// workspace can start from exactly that snapshot. Returns the tree and the commit.
/// Call under the execution guard.
pub(super) fn snapshot_commit(
    run: &TaskRun,
    directory: &Path,
    message: &str,
) -> Result<(String, String), String> {
    let source = snapshot(run, directory)?;
    let project = canonical(&run.project_path)?;
    let parent = if run.base_head.is_empty() {
        &source.head
    } else {
        &run.base_head
    };
    let commit = commit_tree(&project, &source.tree, &[parent], message)?;
    Ok((source.tree, commit))
}

const REVIEW_IDENTITY: Identity = Identity {
    name: "Jackalope review",
    email: "review@jackalope.invalid",
};

// Stable synthetic parents preserve ancestry when a dependent edits predecessor files.
fn commit_tree(path: &Path, tree: &str, parents: &[&str], message: &str) -> Result<String, String> {
    repo::synthetic_commit(path, tree, parents, message, REVIEW_IDENTITY, Snapshot)
}

/// Plans live in their own folder: other features keep files of their own in
/// the integration directory.
fn plan_path(directory: &Path, id: &str) -> PathBuf {
    directory.join("plans").join(format!("{id}.json"))
}

/// Where plans were saved before they had their own folder. Still read, and
/// moved to [`plan_path`] the next time the plan is saved.
fn legacy_plan_path(directory: &Path, id: &str) -> PathBuf {
    directory.join(format!("{id}.json"))
}

fn save(directory: &Path, plan: &IntegrationPlan) -> Result<(), String> {
    let path = plan_path(directory, &plan.id);
    fs::create_dir_all(directory.join("plans")).map_err(|e| e.to_string())?;
    if let Ok(mut cache) = APPLIED.lock() {
        cache.retain(|(saved, _)| saved != directory);
    }
    super::history::write_atomic(
        &path,
        &serde_json::to_vec_pretty(plan).map_err(|e| e.to_string())?,
    )?;
    match fs::remove_file(legacy_plan_path(directory, &plan.id)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(format!(
            "Saved integration {} but could not remove its earlier copy: {error}",
            plan.id
        )),
        _ => Ok(()),
    }
}

fn selected_runs(runs: &[TaskRun], ids: &[String]) -> Result<Vec<TaskRun>, IntegrationError> {
    if ids.is_empty() || ids.len() > 32 {
        return Err(IntegrationError::blocked(
            "Choose between 1 and 32 completed tasks.",
        ));
    }
    let mut selected = Vec::<TaskRun>::new();
    for id in ids {
        let run = runs
            .iter()
            .find(|run| &run.id == id)
            .ok_or_else(|| IntegrationError::blocked("A selected task no longer exists."))?;
        if run.persistence_error.is_some() {
            return Err(IntegrationError::blocked(
                "Save the task's latest history before preparing or applying integration.",
            ));
        }
        if !run.status.is_done() {
            return Err(IntegrationError::blocked(
                "Only completed tasks awaiting review or already reviewed can be integrated.",
            ));
        }
        super::verification::ensure_idle(&run.workspace).map_err(IntegrationError::blocked)?;
        super::verification::ensure_idle(&run.project_path).map_err(IntegrationError::blocked)?;
        let workspace = canonical(&run.workspace)?;
        if workspace == canonical(&run.project_path)? {
            return Err(IntegrationError::blocked(
                "Integration requires an isolated task worktree.",
            ));
        }
        // Its folder is the person's own checkout or worktree, so the changes are already
        // where they work; merging it would also offer to remove that folder.
        if run.continues.is_some() {
            return Err(IntegrationError::blocked(format!(
                "This work continued a conversation from outside Jackalope directly in {}. Commit its changes there.",
                run.workspace
            )));
        }
        if selected
            .iter()
            .any(|other| canonical(&other.workspace).ok().as_ref() == Some(&workspace))
        {
            return Err(IntegrationError::blocked(
                "Choose only the latest attempt from each task worktree.",
            ));
        }
        if runs.iter().any(|other| {
            (other.task_id == run.task_id
                || canonical(&other.workspace).ok().as_ref() == Some(&workspace))
                && (other.status.is_live() || other.started_at > run.started_at)
        }) {
            return Err(IntegrationError::blocked("This task has a newer, active, or interrupted attempt. Review its latest completed attempt first."));
        }
        selected.push(run.clone());
    }
    let project = canonical(&selected[0].project_path)?;
    let common = common_dir(&project)?;
    for run in &selected {
        if canonical(&run.project_path)? != project
            || common_dir(&canonical(&run.workspace)?)? != common
        {
            return Err(IntegrationError::blocked(
                "Select tasks from one project and its registered Git worktrees.",
            ));
        }
    }
    Ok(selected)
}

fn preview(path: &Path, base: &str, target: &str) -> Result<(Vec<String>, String), String> {
    let files = repo::git(
        path,
        &["diff", "--name-only", "-z", base, target, "--"],
        Snapshot,
    )?
    .split('\0')
    .filter(|name| !name.is_empty())
    .map(str::to_string)
    .collect();
    let patch = repo::git(
        path,
        &[
            "diff",
            "--no-ext-diff",
            "--no-textconv",
            "--no-color",
            base,
            target,
            "--",
        ],
        Snapshot,
    )?;
    let mut clipped: String = patch.chars().take(180_000).collect();
    if clipped.len() < patch.len() {
        clipped.push_str("\n\n[Preview truncated. Inspect the integration reference with Git to see the full diff.]");
    }
    Ok((files, clipped))
}

fn require_verification(run: &TaskRun, tree: &str) -> Result<(), IntegrationError> {
    super::previews::ensure_idle(&run.workspace).map_err(IntegrationError::blocked)?;
    super::previews::ensure_idle(&run.project_path).map_err(IntegrationError::blocked)?;
    run.contract
        .require_accepted(tree)
        .map_err(IntegrationError::blocked)?;
    if run
        .verify_command
        .as_ref()
        .is_some_and(|s| !s.trim().is_empty())
        || run.verification.is_some()
    {
        let check = run.verification.as_ref().ok_or_else(|| {
            IntegrationError::blocked("Run project verification before preparing integration.")
        })?;
        if !check.result.success
            || check.tree.as_deref() != Some(tree)
            || run
                .verify_command
                .as_ref()
                .filter(|s| !s.trim().is_empty())
                .is_some_and(|saved| saved != &check.command)
        {
            return Err(IntegrationError::blocked("Project verification failed or the files changed after verification. Run checks again before integration."));
        }
    }
    Ok(())
}

/// Refuses a commit message Git or the project's attribution would mishandle.
fn check_message(message: &str) -> Result<(), String> {
    if message.trim().is_empty() {
        return Err("Every commit needs a message.".into());
    }
    if message.len() > 4000
        || message.contains('\0')
        || message.lines().any(|line| {
            line.trim()
                .to_ascii_lowercase()
                .starts_with("co-authored-by:")
        })
    {
        return Err("Use a commit message under 4,000 bytes without attribution trailers; project settings add those automatically.".into());
    }
    Ok(())
}

#[cfg(test)]
fn prepare(
    directory: &Path,
    runs: &[TaskRun],
    ids: &[String],
) -> Result<IntegrationPlan, IntegrationError> {
    prepare_with_message(directory, runs, ids, None)
}

pub(in crate::commands) fn prepare_with_message(
    directory: &Path,
    runs: &[TaskRun],
    ids: &[String],
    message: Option<&str>,
) -> Result<IntegrationPlan, IntegrationError> {
    fs::create_dir_all(directory).map_err(|e| e.to_string())?;
    let mut selected = selected_runs(runs, ids)?;
    selected.sort_by_key(|run| run.dependency_snapshot.sources.len());
    for run in &selected {
        validate_dependencies(directory, runs, run)?;
        if run
            .dependency_snapshot
            .sources
            .iter()
            .any(|source| !ids.contains(&source.run_id))
        {
            return Err(IntegrationError::blocked(
                "Select every predecessor with this feature for combined review and integration.",
            ));
        }
    }
    let project = canonical(&selected[0].project_path)?;
    let target_branch = selected[0]
        .target_branch
        .clone()
        .unwrap_or_else(legacy_target_branch);
    if selected
        .iter()
        .any(|run| run.target_branch.as_deref().unwrap_or("master") != target_branch)
    {
        return Err(IntegrationError::blocked(
            "Select tasks with the same target branch.",
        ));
    }
    super::tasks::resolve_target_branch(
        project.to_str().ok_or("Invalid project path")?,
        Some(&target_branch),
    )?;
    let master = repo::git(
        &project,
        &["rev-parse", &format!("refs/heads/{target_branch}")],
        Snapshot,
    )?;
    let policy = super::project_git::read(&project)?;
    policy.validate()?;
    let message = message
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| {
            if selected.len() == 1 {
                super::checkpoint::suggested_message(&selected[0])
            } else {
                format!(
                    "Complete {} tasks\n\n{}",
                    selected.len(),
                    selected
                        .iter()
                        .map(|run| format!("- {}", super::checkpoint::suggested_message(run)))
                        .collect::<Vec<_>>()
                        .join("\n")
                )
            }
        });
    check_message(&message).map_err(IntegrationError::blocked)?;
    // Merging finishes the selected tasks. Their terminals that ran a command marked to stop
    // then are stopped here, before the source checks a running terminal would fail.
    super::work_terminal::stop_when_finished(selected.iter().map(|run| run.task_id.as_str()));
    let mut agents: Vec<_> = selected
        .iter()
        .flat_map(super::project_git::contributors)
        .collect();
    agents.sort();
    agents.dedup();
    let message = policy.message(&message, &agents);
    let mut plan = IntegrationPlan {
        id: unique_id(),
        project_path: selected[0].project_path.clone(),
        master_head: master.clone(),
        target_branch,
        integration_head: None,
        run_ids: ids.to_vec(),
        sources: vec![],
        files: vec![],
        patch: String::new(),
        conflicts: vec![],
        status: "ready".into(),
        created_at: Utc::now().to_rfc3339(),
        applied_at: None,
        commit_message: message.clone(),
        commit_policy: Some(policy.clone()),
        cleanup_requested: false,
        cleanup_results: vec![],
        commits: vec![],
    };
    let mut combined = master.clone();
    let mut preview_target = master;
    let resolution = selected
        .iter()
        .filter(|run| run.dependency_snapshot.reconciles)
        .max_by_key(|run| run.dependency_snapshot.sources.len());
    if let Some(resolver) = resolution {
        if resolver.dependency_snapshot.target_head.as_ref() != Some(&plan.master_head)
            || selected.iter().any(|run| {
                run.id != resolver.id
                    && !resolver
                        .dependency_snapshot
                        .sources
                        .iter()
                        .any(|s| s.run_id == run.id)
            })
        {
            return Err(IntegrationError::blocked(
                "The target or selected sources changed. Start a fresh reconciliation.",
            ));
        }
        for run in &selected {
            let source = snapshot(run, directory)?;
            require_verification(run, &source.tree)?;
            if run.id == resolver.id {
                dependencies::verified(run, &source.tree)?;
                let output = repo::output(
                    &project,
                    &[
                        "grep",
                        "-n",
                        "-I",
                        "-E",
                        "^(<<<<<<< |\\|\\|\\|\\|\\|\\|\\| |=======$|>>>>>>> )",
                        &source.tree,
                        "--",
                    ],
                    Snapshot,
                )?;
                if output.status.code() != Some(1) {
                    return Err(IntegrationError::blocked(
                        "Resolve remaining conflict markers before integration.",
                    ));
                }
                preview_target = source.tree.clone();
            }
            plan.sources.push(source);
        }
    }
    for run in selected.iter().filter(|_| resolution.is_none()) {
        let source = snapshot(run, directory)?;
        require_verification(run, &source.tree)?;
        let base = repo::git(
            &project,
            &[
                "rev-parse",
                "--verify",
                &format!("{}^{{commit}}", run.base_head),
            ],
            Snapshot,
        )?;
        let source_commit = commit_tree(
            &project,
            &source.tree,
            &[&base],
            &format!("feat: integrate completed task {}", run.id),
        )?;
        plan.sources.push(source);
        let merged = merge_tree::merge_tree(&project, &[], &combined, &source_commit, Snapshot)?;
        preview_target = merged.tree.clone();
        if !merged.conflicts.is_empty() {
            plan.conflicts = merged.conflicts;
            plan.status = "conflicted".into();
            break;
        }
        combined = commit_tree(
            &project,
            &merged.tree,
            &[&combined, &source_commit],
            &format!("merge: integrate task {}", run.id),
        )?;
    }
    (plan.files, plan.patch) = preview(&project, &plan.master_head, &preview_target)?;
    if plan.status == "ready" {
        let mut cmd = repo::command(
            &project,
            &[
                "commit-tree",
                &preview_target,
                "-p",
                &plan.master_head,
                "-m",
                &message,
            ],
            Snapshot,
        );
        policy.environment(&mut cmd, &agents);
        combined = repo::run(cmd)?;
        repo::git(
            &project,
            &[
                "update-ref",
                &format!("refs/jackalope/integrations/{}", plan.id),
                &combined,
            ],
            Snapshot,
        )?;
        plan.integration_head = Some(combined);
    }
    save(directory, &plan)?;
    Ok(plan)
}

pub(in crate::commands) fn load(directory: &Path, id: &str) -> Result<IntegrationPlan, String> {
    if !valid_id(id) {
        return Err("Invalid integration ID.".into());
    }
    let bytes = match fs::read(plan_path(directory, id)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            fs::read(legacy_plan_path(directory, id))
        }
        read => read,
    }
    .map_err(|e| e.to_string())?;
    serde_json::from_slice(&bytes).map_err(|e| format!("Could not read integration plan: {e}"))
}

pub(in crate::commands) fn recover_applied(
    directory: &Path,
    runs: &[TaskRun],
    id: &str,
) -> Result<Option<IntegrationPlan>, String> {
    let plan = load(directory, id)?;
    if plan.status == "applied" {
        return Ok(Some(plan));
    }
    if plan.status == "applying"
        && plan.integration_head.as_ref().is_some_and(|head| {
            repo::succeeds(
                Path::new(&plan.project_path),
                &[
                    "merge-base",
                    "--is-ancestor",
                    head,
                    &format!("refs/heads/{}", plan.target_branch),
                ],
                Snapshot,
            )
        })
    {
        return apply(directory, runs, id).map(Some);
    }
    Ok(None)
}

pub(in crate::commands) fn apply(
    directory: &Path,
    runs: &[TaskRun],
    id: &str,
) -> Result<IntegrationPlan, String> {
    let mut plan = load(directory, id)?;
    if plan.status == "applied" {
        return Ok(plan);
    }
    if !["ready", "applying"].contains(&plan.status.as_str()) {
        return Err(
            "This integration has conflicts. Resolve the task worktrees and prepare a new review."
                .into(),
        );
    }
    let head = plan
        .integration_head
        .clone()
        .ok_or("Integration commit is missing.")?;
    let project = canonical(&plan.project_path)?;
    let reference = format!("refs/heads/{}", plan.target_branch);
    let current = repo::git(&project, &["rev-parse", &reference], Snapshot)?;
    if plan.status == "applying"
        && repo::output(
            &project,
            &["merge-base", "--is-ancestor", &head, &current],
            Snapshot,
        )?
        .status
        .success()
    {
        plan.status = "applied".into();
        plan.applied_at = Some(Utc::now().to_rfc3339());
        save(directory, &plan)?;
        return Ok(plan);
    }
    if current != plan.master_head {
        return Err(
            "The target branch changed since this review. Prepare a fresh integration.".into(),
        );
    }
    if repo::git(&project, &["symbolic-ref", "--quiet", "HEAD"], Snapshot)? != reference {
        return Err(format!(
            "Switch the project checkout to {} before applying this integration.",
            plan.target_branch
        ));
    }
    if repo::is_dirty(&project, Untracked::All, Snapshot)? {
        return Err("The target checkout has local changes. Review and commit or move them before integration; Jackalope will not stash them.".into());
    }
    if let Some(policy) = &plan.commit_policy {
        if &super::project_git::read(&project)? != policy {
            return Err("Project commit settings changed. Prepare a fresh review.".into());
        }
    }
    if runs.iter().any(|run| {
        run.status.is_live()
            && canonical(&run.workspace)
                .ok()
                .is_some_and(|workspace| project.starts_with(&workspace))
    }) {
        return Err("The target checkout is in use by an active or interrupted task.".into());
    }
    let selected = selected_runs(runs, &plan.run_ids)?;
    for run in &selected {
        validate_dependencies(directory, runs, run)?;
    }
    if canonical(&selected[0].project_path)? != project {
        return Err("The project's location changed. Prepare a fresh integration.".into());
    }
    for run in &selected {
        let before = plan
            .sources
            .iter()
            .find(|source| source.run_id == run.id)
            .ok_or("A task snapshot is missing.")?;
        let now = snapshot(run, directory)?;
        require_verification(run, &now.tree)?;
        if (plan.commit_policy.is_some() && before.branch != now.branch)
            || before.head != now.head
            || before.tree != now.tree
            || before.status != now.status
            || canonical(&before.workspace)? != canonical(&now.workspace)?
        {
            return Err("A task worktree changed since review. Prepare a fresh integration before applying it.".into());
        }
    }
    if repo::git(
        &project,
        &[
            "rev-parse",
            &format!("refs/jackalope/integrations/{}", plan.id),
        ],
        Snapshot,
    )? != head
    {
        return Err("The integration reference changed. Prepare a fresh review.".into());
    }
    plan.status = "applying".into();
    save(directory, &plan)?;
    repo::git(
        &project,
        &[
            "merge",
            "--ff-only",
            "--no-edit",
            "--no-autostash",
            "--no-overwrite-ignore",
            &head,
        ],
        Snapshot,
    )?;
    plan.status = "applied".into();
    plan.applied_at = Some(Utc::now().to_rfc3339());
    save(directory, &plan).map_err(|e| format!("The target branch was updated, but saving the receipt failed: {e}. Reload and apply this same plan to recover the receipt."))?;
    Ok(plan)
}

/// Stops the warm agent processes in a merged plan's source worktrees, which would keep
/// Windows from deleting those folders.
fn release_sources(runtime: &TaskRuntime, plan: &IntegrationPlan) {
    for source in &plan.sources {
        super::worktree_cleanup::release(runtime, &plan.project_path, &source.workspace);
    }
}

fn cleanup_sources(
    directory: &Path,
    runs: &[TaskRun],
    plan: &mut IntegrationPlan,
) -> Result<(), String> {
    for source in plan.sources.clone() {
        if plan
            .cleanup_results
            .iter()
            .any(|result| result.workspace == source.workspace && result.removed)
        {
            continue;
        }
        let result = (|| {
            let project = Path::new(&plan.project_path);
            let head = plan
                .integration_head
                .as_deref()
                .ok_or("Missing integration commit.")?;
            if !repo::output(
                project,
                &[
                    "merge-base",
                    "--is-ancestor",
                    head,
                    &format!("refs/heads/{}", plan.target_branch),
                ],
                Snapshot,
            )?
            .status
            .success()
            {
                return Err("The target branch no longer contains this integration.".into());
            }
            if !Path::new(&source.workspace).exists()
                && !super::git::list_worktrees(&plan.project_path)?
                    .iter()
                    .any(|entry| entry.path == source.workspace)
            {
                if let Some(branch) = &source.branch {
                    if repo::git(
                        project,
                        &["show-ref", "--verify", &format!("refs/heads/{branch}")],
                        Snapshot,
                    )
                    .is_ok()
                    {
                        let target = repo::git(
                            project,
                            &["rev-parse", &format!("refs/heads/{}", plan.target_branch)],
                            Snapshot,
                        )?;
                        super::worktree_cleanup::delete_merged_branch(
                            &plan.project_path,
                            branch,
                            &source.head,
                            &plan.target_branch,
                            &target,
                        )?;
                    }
                }
                return Ok(());
            }
            let run = runs
                .iter()
                .find(|run| run.id == source.run_id)
                .ok_or("Task history is missing.")?;
            let now = snapshot(run, directory)?;
            if now.branch != source.branch
                || now.head != source.head
                || now.tree != source.tree
                || now.status != source.status
            {
                return Err(
                    "The source changed after review. Review it in Project Worktrees.".into(),
                );
            }
            let entries = super::git::list_worktrees(&plan.project_path)?;
            let entry = entries
                .iter()
                .find(|entry| canonical(&entry.path).ok() == canonical(&source.workspace).ok())
                .ok_or("Worktree registration missing. Inspect the remaining folder manually.")?;
            let target = repo::git(
                project,
                &["rev-parse", &format!("refs/heads/{}", plan.target_branch)],
                Snapshot,
            )?;
            super::worktree_cleanup::remove(
                &plan.project_path,
                &entry.path,
                &plan.target_branch,
                &source.head,
                &target,
                runs,
                true,
                Some(source.branch.as_deref().unwrap_or("")),
            )
        })();
        plan.cleanup_results
            .retain(|result| result.workspace != source.workspace);
        plan.cleanup_results.push(CleanupResult {
            workspace: source.workspace,
            removed: result.is_ok(),
            error: result.err(),
        });
        save(directory, plan)?;
    }
    Ok(())
}

/// The saved plan files with their size and modification time, which change
/// whenever a plan is saved. Plan ids are digits and dashes, which keeps other
/// files in the integration directory out.
fn plan_files(
    directory: &Path,
) -> Result<Vec<(String, u64, Option<std::time::SystemTime>)>, String> {
    let mut files = Vec::new();
    for folder in [directory.join("plans"), directory.to_path_buf()] {
        let entries = match fs::read_dir(&folder) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.to_string()),
        };
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                continue;
            }
            let Some(id) = path.file_stem().and_then(|s| s.to_str()) else {
                continue;
            };
            if !valid_id(id) || files.iter().any(|(saved, _, _)| saved == id) {
                continue;
            }
            let metadata = fs::metadata(&path).map_err(|e| e.to_string())?;
            files.push((id.to_string(), metadata.len(), metadata.modified().ok()));
        }
    }
    files.sort();
    Ok(files)
}

pub fn plans(runtime: &TaskRuntime) -> Result<Vec<IntegrationPlan>, String> {
    let directory = runtime.integration_directory();
    let mut plans = plan_files(&directory)?
        .into_iter()
        .map(|(id, _, _)| load(&directory, &id))
        .collect::<Result<Vec<_>, _>>()?;
    plans.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(plans)
}

/// What [`applied_run_ids`] last read from one integration directory: the
/// plan files it saw, the target branch heads the applied plans were checked
/// against, and the attempts they merged.
struct AppliedCheck {
    files: Vec<(String, u64, Option<std::time::SystemTime>)>,
    targets: Vec<(String, String, Option<String>)>,
    sources: Vec<Vec<String>>,
    stale: Vec<PausedIntegration>,
}

/// An applied integration whose merge is no longer on its target branch. Work that depends
/// on it stays paused until the merge is back; `message` is the full native explanation.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PausedIntegration {
    pub plan_id: String,
    pub project_path: String,
    pub target_branch: String,
    pub commit: String,
    pub message: String,
}

static APPLIED: Mutex<Vec<(PathBuf, AppliedCheck)>> = Mutex::new(Vec::new());

fn branch_head(project: &str, branch: &str) -> Option<String> {
    repo::git(
        Path::new(project),
        &[
            "rev-parse",
            "--verify",
            "-q",
            &format!("refs/heads/{branch}"),
        ],
        Snapshot,
    )
    .ok()
}

/// Attempts whose work an applied integration brought onto its target branch,
/// with the earlier attempts of the same tasks. Reading every plan and asking
/// Git about each is slow, so the answer is reused until a plan is saved or a
/// target branch moves. Any stale integration fails the call, which keeps
/// dispatch paused until the merge is restored.
pub fn applied_run_ids(runtime: &TaskRuntime) -> Result<Vec<String>, String> {
    let (sources, stale) = applied_check(runtime)?;
    if let Some(paused) = stale.first() {
        return Err(paused.message.clone());
    }
    Ok(with_earlier_attempts(sources, &runtime.integration_runs()?))
}

/// The same answer for display: the run ids every reachable integration merged, and
/// the integrations that are paused, so one stale merge does not hide every plan.
pub fn applied_view(
    runtime: &TaskRuntime,
) -> Result<(Vec<String>, Vec<PausedIntegration>), String> {
    let (sources, stale) = applied_check(runtime)?;
    Ok((
        with_earlier_attempts(sources, &runtime.integration_runs()?),
        stale,
    ))
}

type AppliedSources = (Vec<Vec<String>>, Vec<PausedIntegration>);

fn applied_check(runtime: &TaskRuntime) -> Result<AppliedSources, String> {
    let directory = runtime.integration_directory();
    let files = plan_files(&directory)?;
    let mut cache = APPLIED.lock().map_err(|e| e.to_string())?;
    let cached = cache.iter().position(|(path, check)| {
        path == &directory
            && check.files == files
            && check
                .targets
                .iter()
                .all(|(project, branch, head)| &branch_head(project, branch) == head)
    });
    if let Some(index) = cached {
        let check = &cache[index].1;
        return Ok((check.sources.clone(), check.stale.clone()));
    }
    let applied: Vec<_> = plans(runtime)?
        .into_iter()
        .filter(|plan| plan.status == "applied")
        .collect();
    let mut targets: Vec<(String, String, Option<String>)> = Vec::new();
    for plan in &applied {
        if !targets.iter().any(|(project, branch, _)| {
            project == &plan.project_path && branch == &plan.target_branch
        }) {
            targets.push((
                plan.project_path.clone(),
                plan.target_branch.clone(),
                branch_head(&plan.project_path, &plan.target_branch),
            ));
        }
    }
    // A failure may be transient (Git could not start, or a lock), so only a
    // completed check is reused. A stale merge is a completed answer: it holds
    // until a plan is saved or the target branch moves, which invalidates it.
    let (sources, stale) = classify_sources(applied)?;
    cache.retain(|(path, _)| path != &directory);
    if cache.len() >= 16 {
        cache.remove(0);
    }
    cache.push((
        directory,
        AppliedCheck {
            files,
            targets,
            sources: sources.clone(),
            stale: stale.clone(),
        },
    ));
    Ok((sources, stale))
}

/// The attempts each applied plan merged, provided its target branch still contains it.
#[cfg(test)]
fn reachable_sources(plans: Vec<IntegrationPlan>) -> Result<Vec<Vec<String>>, String> {
    let (sources, stale) = classify_sources(plans)?;
    match stale.into_iter().next() {
        Some(paused) => Err(paused.message),
        None => Ok(sources),
    }
}

/// Splits applied plans into those whose merge is still on the target branch and
/// those that are paused. Errors only when Git cannot answer.
fn classify_sources(plans: Vec<IntegrationPlan>) -> Result<AppliedSources, String> {
    let mut sources = Vec::new();
    let mut stale = Vec::new();
    for plan in plans {
        // A project that was moved or deleted can neither run dependent work nor answer Git,
        // so its plans are left out instead of failing every other project's dispatch.
        if !Path::new(&plan.project_path).is_dir() {
            continue;
        }
        let head = plan
            .integration_head
            .as_deref()
            .ok_or("An applied integration is missing its Git reference.")?;
        let result = repo::output(
            Path::new(&plan.project_path),
            &[
                "merge-base",
                "--is-ancestor",
                head,
                &format!("refs/heads/{}", plan.target_branch),
            ],
            Snapshot,
        )?;
        if result.status.success() {
            sources.push(plan.run_ids);
            continue;
        }
        let commit = head.get(..12).unwrap_or(head).to_string();
        stale.push(PausedIntegration {
            message: format!(
                "Dispatch paused: the target branch {} in {} no longer contains integration {} (commit {commit}). Merge that commit back into {}, or reset {} to a commit that includes it, before running dependent work.",
                plan.target_branch, plan.project_path, plan.id, plan.target_branch, plan.target_branch
            ),
            plan_id: plan.id,
            project_path: plan.project_path,
            target_branch: plan.target_branch,
            commit,
        });
    }
    Ok((sources, stale))
}

fn with_earlier_attempts(sources: Vec<Vec<String>>, runs: &[TaskRun]) -> Vec<String> {
    let mut ids = Vec::new();
    for run_ids in sources {
        for id in run_ids {
            if let Some(source) = runs.iter().find(|run| run.id == id) {
                ids.extend(
                    runs.iter()
                        .filter(|run| {
                            run.task_id == source.task_id
                                && run.project_id == source.project_id
                                && run.started_at <= source.started_at
                        })
                        .map(|run| run.id.clone()),
                );
            }
            ids.push(id);
        }
    }
    ids.sort();
    ids.dedup();
    ids
}

macro_rules! tauri_commands {
    ($next:ident $finish:ident [$($done:tt)*] $($rest:tt)*) => {
        $next!($finish [$($done)*
            commands::integration::integration_prepare,
            commands::integration::integration_apply,
            commands::integration::integration_plans,
            commands::integration::integration_split_propose,
            commands::integration::integration_split_apply,
        ] $($rest)*)
    };
}
pub(crate) use tauri_commands;

#[tauri::command]
pub async fn integration_prepare(
    sessions: State<'_, super::live_sessions::LiveSessions>,
    coordinator: State<'_, super::coordination::Coordinator>,
    state: State<'_, TaskRuntime>,
    run_ids: Vec<String>,
    commit_message: Option<String>,
) -> Result<IntegrationPlan, IntegrationError> {
    let runtime = state.inner().clone();
    let coordinator = coordinator.inner().clone();
    let sessions = sessions.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _sessions = sessions.integration_guard(&run_ids)?;
        coordinator.guarded_integration(&run_ids, |audits| {
            let plan = prepare_with_message(
                &runtime.integration_directory(),
                &runtime.integration_runs()?,
                &run_ids,
                commit_message.as_deref(),
            )?;
            for source in &plan.sources {
                if audits
                    .iter()
                    .any(|a| a.run_id == source.run_id && a.tree.as_ref() != Some(&source.tree))
                {
                    return Err(IntegrationError::blocked(
                        "Files changed after the scope check. Prepare review again.",
                    ));
                }
            }
            Ok(plan)
        })
    })
    .await
    .map_err(|e| IntegrationError::from(e.to_string()))?
}

#[tauri::command]
pub async fn integration_apply(
    sessions: State<'_, super::live_sessions::LiveSessions>,
    coordinator: State<'_, super::coordination::Coordinator>,
    state: State<'_, TaskRuntime>,
    plan_id: String,
    cleanup: Option<bool>,
) -> Result<IntegrationPlan, String> {
    let runtime = state.inner().clone();
    let coordinator = coordinator.inner().clone();
    let sessions = sessions.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let directory = runtime.integration_directory();
        let ids = load(&directory, &plan_id)?.run_ids;
        let _sessions = sessions.integration_guard(&ids)?;
        {
            let _guard = execution_guard()?;
            let runs = runtime.integration_runs()?;
            if let Some(mut plan) = recover_applied(&directory, &runs, &plan_id)? {
                if cleanup == Some(true) {
                    plan.cleanup_requested = true;
                    save(&directory, &plan)?;
                }
                if plan.cleanup_requested {
                    release_sources(&runtime, &plan);
                    cleanup_sources(&directory, &runs, &mut plan)?;
                }
                return Ok(plan);
            }
        }
        let ids = load(&directory, &plan_id)?.run_ids;
        coordinator
            .guarded_integration(&ids, |audits| {
                let runs = runtime.integration_runs()?;
                let mut plan = load(&directory, &plan_id)?;
                for source in &plan.sources {
                    if audits
                        .iter()
                        .any(|a| a.run_id == source.run_id && a.tree.as_ref() != Some(&source.tree))
                    {
                        return Err(IntegrationError::blocked(
                            "Files changed since the scope review. Prepare review again.",
                        ));
                    }
                }
                if cleanup == Some(true) {
                    plan.cleanup_requested = true;
                    save(&directory, &plan)?;
                }
                let mut plan = apply(&directory, &runs, &plan_id)?;
                if plan.cleanup_requested {
                    release_sources(&runtime, &plan);
                    cleanup_sources(&directory, &runs, &mut plan)?;
                }
                Ok(plan)
            })
            .map_err(String::from)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn integration_plans(
    state: State<'_, TaskRuntime>,
) -> Result<Vec<IntegrationPlan>, String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = execution_guard()?;
        plans(&runtime)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Drafts a split of a ready integration into ordered commits for the person to
/// approve. Nothing changes until `integration_split_apply`.
#[tauri::command]
pub async fn integration_split_propose(
    helper: State<'_, super::helper::Helper>,
    state: State<'_, TaskRuntime>,
    plan_id: String,
) -> Result<split::SplitProposal, split::SplitError> {
    let helper = helper.inner().clone();
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || split::propose(&helper, &runtime, &plan_id))
        .await
        .map_err(|e| split::SplitError::from(e.to_string()))?
}

#[tauri::command]
pub async fn integration_split_apply(
    state: State<'_, TaskRuntime>,
    plan_id: String,
    integration_head: String,
    commits: Vec<split::PlannedCommit>,
) -> Result<IntegrationPlan, split::SplitError> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = execution_guard()?;
        let runs = runtime.integration_runs()?;
        split::apply_split(
            &runtime.integration_directory(),
            &runs,
            &plan_id,
            &integration_head,
            &commits,
        )
    })
    .await
    .map_err(|e| split::SplitError::from(e.to_string()))?
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::tasks::RunStatus;

    pub(super) struct Fixture {
        pub root: PathBuf,
        pub project: PathBuf,
        pub plans: PathBuf,
        pub base: String,
    }

    impl Fixture {
        pub fn new() -> Self {
            let root = std::env::temp_dir().join(format!("jackalope-integration-{}", unique_id()));
            let project = root.join("project");
            let plans = root.join("plans");
            fs::create_dir_all(&project).unwrap();
            repo::git(&project, &["init", "--initial-branch=master"], Snapshot).unwrap();
            repo::git(&project, &["config", "core.autocrlf", "false"], Snapshot).unwrap();
            repo::git(
                &project,
                &["config", "user.name", "Integration Test"],
                Snapshot,
            )
            .unwrap();
            repo::git(
                &project,
                &["config", "user.email", "integration@example.test"],
                Snapshot,
            )
            .unwrap();
            fs::write(project.join("shared.txt"), "original\n").unwrap();
            repo::git(&project, &["add", "."], Snapshot).unwrap();
            repo::git(&project, &["commit", "-m", "test fixture"], Snapshot).unwrap();
            let base = repo::git(&project, &["rev-parse", "HEAD"], Snapshot).unwrap();
            Self {
                root,
                project,
                plans,
                base,
            }
        }

        pub fn run(&self, number: u32, filename: &str, content: &str) -> TaskRun {
            let workspace = self.root.join(format!("task-{number}"));
            repo::git(
                &self.project,
                &[
                    "worktree",
                    "add",
                    "-b",
                    &format!("task-{number}"),
                    workspace.to_str().unwrap(),
                    &self.base,
                ],
                Snapshot,
            )
            .unwrap();
            fs::write(workspace.join(filename), content).unwrap();
            serde_json::from_value(serde_json::json!({
                "id": format!("run-{number:08}"), "taskId": format!("task-{number}"),
                "projectId": "fixture", "projectName": "Fixture", "projectPath": self.project,
                "workspace": workspace, "branch": format!("task-{number}"), "baseHead": self.base,
                "agent": "codex", "account": "test", "model": null, "prompt": "Make one change",
                "status": "review", "startedAt": format!("2026-09-04T00:00:{number:02}Z"),
                "endedAt": "2026-09-04T00:01:00Z", "sessionId": null, "result": "Done", "activity": [],
                "diagnostics": [], "error": null, "persistenceError": null, "exitCode": 0,
                "usage": { "input": 0, "output": 0, "cacheRead": 0, "cacheWrite": 0, "reported": false, "estimatedCostUsd": null }
            })).unwrap()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            if self.root.parent() == Some(std::env::temp_dir().as_path())
                && self
                    .root
                    .file_name()
                    .unwrap()
                    .to_string_lossy()
                    .starts_with("jackalope-integration-")
            {
                let _ = fs::remove_dir_all(&self.root);
            }
        }
    }

    #[test]
    fn a_snapshot_leaves_out_what_workspace_preparation_wrote_until_it_is_edited() {
        use crate::commands::tasks::prepared_files;
        let f = Fixture::new();
        let mut run = f.run(31, "feature.txt", "the change\n");
        let workspace = PathBuf::from(&run.workspace);
        let before = prepared_files::tree(&workspace, &f.plans).unwrap();
        fs::write(
            workspace.join("package-lock.json"),
            "{\"lockfileVersion\": 3}\n",
        )
        .unwrap();
        run.prepared_files =
            prepared_files::capture(&workspace, &f.base, &before, &[], &f.plans).unwrap();
        let listed = |tree: &str| {
            repo::git(
                &f.project,
                &["ls-tree", "-r", "--name-only", tree],
                Snapshot,
            )
            .unwrap()
        };
        assert_eq!(
            listed(&workspace_tree(&run, &f.plans).unwrap()),
            "feature.txt\nshared.txt"
        );
        // Saving the workspace itself, as rewind does, still keeps every file.
        let files = files_snapshot(&run, &f.plans)
            .map_err(String::from)
            .unwrap();
        assert_eq!(
            listed(&files.tree),
            "feature.txt\npackage-lock.json\nshared.txt"
        );
        fs::write(workspace.join("package-lock.json"), "{\"edited\": true}\n").unwrap();
        assert_eq!(
            listed(&workspace_tree(&run, &f.plans).unwrap()),
            "feature.txt\npackage-lock.json\nshared.txt"
        );
    }

    #[test]
    fn successive_combined_checks_preserve_resolutions_and_detect_later_source_edits() {
        let f = Fixture::new();
        fs::create_dir_all(&f.plans).unwrap();
        let verify = |run: &mut TaskRun| {
            let tree = workspace_tree(run, &f.plans).unwrap();
            run.verify_command = Some("fixture check".into());
            run.verification = Some(serde_json::from_value(serde_json::json!({"command":"fixture check","checkedAt":"now","tree":tree,"result":{"success":true,"exitCode":0,"stdout":"","stderr":"","durationMs":1,"timedOut":false,"truncated":false}})).unwrap());
        };
        let mut a = f.run(11, "shared.txt", "first feature\n");
        let mut b = f.run(12, "shared.txt", "second feature\n");
        verify(&mut a);
        verify(&mut b);
        let mut runs = vec![a.clone(), b.clone()];
        let mut ids = vec![a.id.clone(), b.id.clone()];
        let input =
            dependencies::reconciliation_input(&f.plans, &runs, &ids, "first-combination").unwrap();
        let mut combined = f.run(13, "temporary", "");
        fs::remove_file(Path::new(&combined.workspace).join("temporary")).unwrap();
        repo::git(
            Path::new(&combined.workspace),
            &["reset", "--hard", &input.base],
            Snapshot,
        )
        .unwrap();
        combined.base_head = input.base.clone();
        combined.dependency_snapshot = input;
        fs::write(
            Path::new(&combined.workspace).join("shared.txt"),
            "both features\n",
        )
        .unwrap();
        verify(&mut combined);
        ids.push(combined.id.clone());
        runs.push(combined.clone());
        let base =
            prepare_dependencies(&f.plans, &runs, &[combined.id.clone()], "consumer").unwrap();
        assert_eq!(
            repo::git(
                &f.project,
                &["show", &format!("{}:shared.txt", base.base)],
                Snapshot
            )
            .unwrap(),
            "both features"
        );
        let mut c = f.run(14, "independent.txt", "third feature\n");
        verify(&mut c);
        ids.push(c.id.clone());
        runs.push(c);
        let final_input =
            dependencies::reconciliation_input(&f.plans, &runs, &ids, "final-combination").unwrap();
        assert_eq!(
            repo::git(
                &f.project,
                &["show", &format!("{}:shared.txt", final_input.base)],
                Snapshot
            )
            .unwrap(),
            "both features"
        );
        let mut final_run = f.run(15, "temporary", "");
        fs::remove_file(Path::new(&final_run.workspace).join("temporary")).unwrap();
        repo::git(
            Path::new(&final_run.workspace),
            &["reset", "--hard", &final_input.base],
            Snapshot,
        )
        .unwrap();
        final_run.base_head = final_input.base.clone();
        final_run.dependency_snapshot = final_input;
        verify(&mut final_run);
        ids.push(final_run.id.clone());
        runs.push(final_run);
        let plan = prepare(&f.plans, &runs, &ids).unwrap();
        assert_eq!(
            repo::git(&f.project, &["rev-parse", "HEAD"], Snapshot).unwrap(),
            f.base
        );
        fs::write(
            Path::new(&a.workspace).join("shared.txt"),
            "unexpected edit\n",
        )
        .unwrap();
        assert!(apply(&f.plans, &runs, &plan.id).is_err());
        fs::write(
            Path::new(&a.workspace).join("shared.txt"),
            "first feature\n",
        )
        .unwrap();
        assert_eq!(apply(&f.plans, &runs, &plan.id).unwrap().status, "applied");
        assert_eq!(
            fs::read_to_string(f.project.join("shared.txt")).unwrap(),
            "both features\n"
        );
        assert_eq!(
            fs::read_to_string(f.project.join("independent.txt")).unwrap(),
            "third feature\n"
        );
        assert!(Path::new(&combined.workspace).exists());
    }

    #[test]
    fn reconciliation_preserves_sources_and_requires_fresh_verified_resolution() {
        let f = Fixture::new();
        fs::create_dir_all(&f.plans).unwrap();
        let verify = |run: &mut TaskRun| {
            let tree = workspace_tree(run, &f.plans).unwrap();
            run.verify_command = Some("fixture check".into());
            run.verification = Some(serde_json::from_value(serde_json::json!({"command":"fixture check","checkedAt":"now","tree":tree,"result":{"success":true,"exitCode":0,"stdout":"","stderr":"","durationMs":1,"timedOut":false,"truncated":false}})).unwrap());
        };
        let mut a = f.run(1, "shared.txt", "feature a\n");
        let mut b = f.run(2, "shared.txt", "feature b\n");
        verify(&mut a);
        verify(&mut b);
        let originals = vec![a.clone(), b.clone()];
        let ids = vec![a.id.clone(), b.id.clone()];
        let input =
            dependencies::reconciliation_input(&f.plans, &originals, &ids, "reconciliation-test")
                .unwrap();
        assert!(input.reconciles);
        assert_eq!(
            repo::git(&f.project, &["rev-parse", "HEAD"], Snapshot).unwrap(),
            f.base
        );
        assert_eq!(
            fs::read_to_string(Path::new(&a.workspace).join("shared.txt")).unwrap(),
            "feature a\n"
        );
        let mut resolver = f.run(3, "temporary", "");
        fs::remove_file(Path::new(&resolver.workspace).join("temporary")).unwrap();
        repo::git(
            Path::new(&resolver.workspace),
            &["reset", "--hard", &input.base],
            Snapshot,
        )
        .unwrap();
        resolver.base_head = input.base.clone();
        resolver.dependency_snapshot = input;
        verify(&mut resolver);
        let mut combined = vec![a.clone(), b.clone(), resolver.clone()];
        let mut selected = ids.clone();
        selected.push(resolver.id.clone());
        assert!(prepare(&f.plans, &combined, &selected)
            .unwrap_err()
            .message
            .contains("conflict markers"));
        fs::write(
            Path::new(&resolver.workspace).join("shared.txt"),
            "feature a and feature b\n",
        )
        .unwrap();
        verify(&mut resolver);
        combined[2] = resolver.clone();
        let plan = prepare(&f.plans, &combined, &selected).unwrap();
        assert_eq!(plan.sources.len(), 3);
        fs::write(
            Path::new(&b.workspace).join("shared.txt"),
            "changed source\n",
        )
        .unwrap();
        assert!(apply(&f.plans, &combined, &plan.id).is_err());
        fs::write(Path::new(&b.workspace).join("shared.txt"), "feature b\n").unwrap();
        assert_eq!(
            apply(&f.plans, &combined, &plan.id).unwrap().status,
            "applied"
        );
        assert_eq!(
            fs::read_to_string(f.project.join("shared.txt")).unwrap(),
            "feature a and feature b\n"
        );
        assert_eq!(
            fs::read_to_string(Path::new(&b.workspace).join("shared.txt")).unwrap(),
            "feature b\n"
        );
    }

    #[test]
    fn feature_snapshots_preserve_target_and_reject_changed_predecessors() {
        let fixture = Fixture::new();
        let mut parent = fixture.run(1, "parent.txt", "verified parent\n");
        fs::create_dir_all(&fixture.plans).unwrap();
        let tree = workspace_tree(&parent, &fixture.plans).unwrap();
        parent.verify_command = Some("fixture check".into());
        parent.verification = Some(serde_json::from_value(serde_json::json!({"command":"fixture check","checkedAt":"now","tree":tree,"result":{"success":true,"exitCode":0,"stdout":"","stderr":"","durationMs":1,"timedOut":false,"truncated":false}})).unwrap());
        let dependency = prepare_dependencies(
            &fixture.plans,
            &[parent.clone()],
            &[parent.id.clone()],
            "fixture",
        )
        .unwrap();
        assert_eq!(
            repo::git(&fixture.project, &["rev-parse", "HEAD"], Snapshot).unwrap(),
            fixture.base
        );
        assert_eq!(
            repo::git(
                &fixture.project,
                &["show", &format!("{}:parent.txt", dependency.base)],
                Snapshot
            )
            .unwrap(),
            "verified parent"
        );
        let mut child = fixture.run(2, "child.txt", "child\n");
        repo::git(
            Path::new(&child.workspace),
            &["reset", "--hard", &dependency.base],
            Snapshot,
        )
        .unwrap();
        fs::write(
            Path::new(&child.workspace).join("parent.txt"),
            "reviewed parent\n",
        )
        .unwrap();
        child.base_head = dependency.base.clone();
        child.dependency_snapshot = dependency;
        assert!(
            validate_dependencies(&fixture.plans, &[parent.clone(), child.clone()], &child).is_ok()
        );
        assert!(prepare(
            &fixture.plans,
            &[parent.clone(), child.clone()],
            &[child.id.clone()]
        )
        .unwrap_err()
        .message
        .contains("every predecessor"));
        let runs = [parent.clone(), child.clone()];
        let plan = prepare(
            &fixture.plans,
            &runs,
            &[child.id.clone(), parent.id.clone()],
        )
        .unwrap();
        assert_eq!(
            apply(&fixture.plans, &runs, &plan.id).unwrap().status,
            "applied"
        );
        assert_eq!(
            fs::read_to_string(fixture.project.join("parent.txt")).unwrap(),
            "reviewed parent\n"
        );
        assert_eq!(
            fs::read_to_string(fixture.project.join("child.txt")).unwrap(),
            "child\n"
        );
        fs::write(Path::new(&parent.workspace).join("parent.txt"), "changed\n").unwrap();
        assert!(
            validate_dependencies(&fixture.plans, &[parent, child.clone()], &child)
                .unwrap_err()
                .contains("predecessor changed")
        );
    }

    #[test]
    fn checkpoints_and_single_commit_merge_enforce_all_attribution_modes() {
        use crate::{cli_protocol::Attribution, commands::project_git::CommitPolicy};
        for attribution in [Attribution::User, Attribution::CoAuthor, Attribution::Agent] {
            let f = Fixture::new();
            let mut run = f.run(1, "feature.txt", "done\n");
            run.branch = "jackalope/task-1".into();
            repo::git(
                Path::new(&run.workspace),
                &["branch", "-m", &run.branch],
                Snapshot,
            )
            .unwrap();
            run.result = "Implemented feature.\n\nCommit message: Add the requested feature".into();
            let policy = CommitPolicy {
                attribution: attribution.clone(),
                name: "Review User".into(),
                email: "user@example.test".into(),
                cleanup_after_merge: true,
                auto_checkpoint: true,
            };
            repo::git(
                &f.project,
                &[
                    "config",
                    "--local",
                    "jackalope.commitPolicy",
                    &serde_json::to_string(&policy).unwrap(),
                ],
                Snapshot,
            )
            .unwrap();
            let checkpoint = crate::commands::checkpoint::create(&run, &f.plans)
                .unwrap()
                .unwrap();
            assert!(checkpoint.message.starts_with("Add the requested feature"));
            assert!(repo::git(
                Path::new(&run.workspace),
                &["status", "--porcelain"],
                Snapshot
            )
            .unwrap()
            .is_empty());
            assert!(crate::commands::checkpoint::create(&run, &f.plans)
                .unwrap()
                .is_none());
            assert_eq!(
                repo::git(&f.project, &["rev-parse", "HEAD"], Snapshot).unwrap(),
                f.base
            );
            let plan = prepare(&f.plans, &[run.clone()], &[run.id.clone()]).unwrap();
            assert!(plan.commit_message.starts_with("Add the requested feature"));
            let mut applied = apply(&f.plans, &[run.clone()], &plan.id).unwrap();
            assert_eq!(
                repo::git(
                    &f.project,
                    &["rev-list", "--count", &format!("{}..HEAD", f.base)],
                    Snapshot
                )
                .unwrap(),
                "1"
            );
            let author =
                repo::git(&f.project, &["log", "-1", "--format=%an <%ae>"], Snapshot).unwrap();
            assert_eq!(
                author,
                if attribution == Attribution::Agent {
                    "Codex <codex@agents.jackalope.invalid>"
                } else {
                    "Review User <user@example.test>"
                }
            );
            assert_eq!(
                plan.commit_message.contains("Co-authored-by: Codex"),
                attribution == Attribution::CoAuthor
            );
            cleanup_sources(&f.plans, &[run.clone()], &mut applied).unwrap();
            assert!(
                applied.cleanup_results[0].removed,
                "{:?}",
                applied.cleanup_results
            );
            assert!(!Path::new(&run.workspace).exists());
            assert!(repo::git(
                &f.project,
                &[
                    "show-ref",
                    "--verify",
                    &format!("refs/heads/{}", run.branch)
                ],
                Snapshot
            )
            .is_err());
            cleanup_sources(&f.plans, &[run], &mut applied).unwrap();
            assert_eq!(applied.cleanup_results.len(), 1);
        }
    }

    #[test]
    fn legacy_review_without_commit_policy_or_branch_snapshot_can_still_apply() {
        let f = Fixture::new();
        let run = f.run(1, "new.txt", "done\n");
        let mut plan = prepare(&f.plans, &[run.clone()], &[run.id.clone()]).unwrap();
        plan.commit_policy = None;
        for source in &mut plan.sources {
            source.branch = None;
        }
        save(&f.plans, &plan).unwrap();
        assert_eq!(apply(&f.plans, &[run], &plan.id).unwrap().status, "applied");
    }

    #[test]
    fn checkpoints_preserve_divergent_staging_and_existing_index_locks() {
        let f = Fixture::new();
        let mut run = f.run(1, "new.txt", "working\n");
        run.branch = "jackalope/task-1".into();
        let path = Path::new(&run.workspace);
        repo::git(path, &["branch", "-m", &run.branch], Snapshot).unwrap();
        repo::git(path, &["add", "new.txt"], Snapshot).unwrap();
        fs::write(path.join("new.txt"), "later edit\n").unwrap();
        assert!(crate::commands::checkpoint::create(&run, &f.plans)
            .unwrap_err()
            .contains("Staged content"));
        assert_eq!(
            repo::git(path, &["show", ":new.txt"], Snapshot).unwrap(),
            "working"
        );
        repo::git(path, &["add", "new.txt"], Snapshot).unwrap();
        let index = repo::git(
            path,
            &["rev-parse", "--path-format=absolute", "--git-path", "index"],
            Snapshot,
        )
        .unwrap();
        let lock = format!("{index}.lock");
        fs::write(&lock, "owned elsewhere").unwrap();
        assert!(crate::commands::checkpoint::create(&run, &f.plans).is_err());
        assert_eq!(fs::read_to_string(&lock).unwrap(), "owned elsewhere");
        assert_eq!(
            repo::git(path, &["rev-parse", "HEAD"], Snapshot).unwrap(),
            f.base
        );
    }

    #[test]
    fn changed_policy_invalidates_review_and_cleanup_failure_keeps_merge() {
        let f = Fixture::new();
        let run = f.run(1, "new.txt", "done\n");
        let plan = prepare(&f.plans, &[run.clone()], &[run.id.clone()]).unwrap();
        repo::git(
            &f.project,
            &["config", "user.name", "Changed name"],
            Snapshot,
        )
        .unwrap();
        assert!(apply(&f.plans, &[run.clone()], &plan.id)
            .unwrap_err()
            .contains("settings changed"));
        let plan = prepare_with_message(
            &f.plans,
            &[run.clone()],
            &[run.id.clone()],
            Some("Add the feature"),
        )
        .unwrap();
        let mut applied = apply(&f.plans, &[run.clone()], &plan.id).unwrap();
        fs::write(
            Path::new(&run.workspace).join("new.txt"),
            "unreviewed work\n",
        )
        .unwrap();
        cleanup_sources(&f.plans, &[run.clone()], &mut applied).unwrap();
        assert!(!applied.cleanup_results[0].removed);
        assert!(applied.cleanup_results[0]
            .error
            .as_deref()
            .unwrap()
            .contains("changed after review"));
        assert_eq!(
            repo::git(&f.project, &["log", "-1", "--format=%s"], Snapshot).unwrap(),
            "Add the feature"
        );
        assert!(Path::new(&run.workspace).exists());
        assert_eq!(load(&f.plans, &plan.id).unwrap().status, "applied");
    }

    #[test]
    fn main_and_custom_targets_remain_bound_when_the_checkout_changes() {
        for branch in ["main", "feature/release"] {
            let fixture = Fixture::new();
            repo::git(&fixture.project, &["branch", "-m", branch], Snapshot).unwrap();
            let mut run = fixture.run(1, "first.txt", "first\n");
            run.target_branch = Some(branch.into());
            let runs = vec![run.clone()];
            let plan = prepare(&fixture.plans, &runs, &[run.id]).unwrap();
            assert_eq!(plan.target_branch, branch);
            repo::git(&fixture.project, &["checkout", "-b", "unrelated"], Snapshot).unwrap();
            assert!(apply(&fixture.plans, &runs, &plan.id)
                .unwrap_err()
                .contains("Switch the project checkout"));
            repo::git(&fixture.project, &["checkout", branch], Snapshot).unwrap();
            apply(&fixture.plans, &runs, &plan.id).unwrap();
            assert_eq!(
                fs::read_to_string(fixture.project.join("first.txt")).unwrap(),
                "first\n"
            );
            assert!(
                reachable_sources(vec![load(&fixture.plans, &plan.id).unwrap()])
                    .map(|sources| with_earlier_attempts(sources, &runs))
                    .unwrap()
                    .contains(&runs[0].id)
            );
        }
    }

    #[test]
    fn acceptance_blocks_integration_and_is_invalidated_by_edits() {
        use super::super::outcomes::{OutcomeReceipt, Requirement};
        let fixture = Fixture::new();
        let mut run = fixture.run(1, "feature.txt", "works\n");
        run.contract.requirements.push(Requirement {
            id: "outcome".into(),
            title: "Feature works".into(),
            checkpoint: false,
            receipt: None,
        });
        assert!(prepare(&fixture.plans, &[run.clone()], &[run.id.clone()])
            .unwrap_err()
            .message
            .contains("current evidence"));
        let tree = workspace_tree(&run, &fixture.plans).unwrap();
        run.contract.requirements[0].receipt = Some(OutcomeReceipt {
            accepted: true,
            evidence: "manual".into(),
            note: "Exercised the feature".into(),
            tree,
            recorded_at: Utc::now().to_rfc3339(),
        });
        let plan = prepare(&fixture.plans, &[run.clone()], &[run.id.clone()]).unwrap();
        fs::write(Path::new(&run.workspace).join("feature.txt"), "changed\n").unwrap();
        assert!(apply(&fixture.plans, &[run.clone()], &plan.id).is_err());
        assert!(prepare(&fixture.plans, &[run.clone()], &[run.id.clone()])
            .unwrap_err()
            .message
            .contains("current evidence"));
        assert!(!fixture.project.join("feature.txt").exists());
    }

    #[test]
    fn failed_missing_or_stale_verification_cannot_be_integrated() {
        let fixture = Fixture::new();
        let mut run = fixture.run(1, "first.txt", "first\n");
        run.verify_command = Some("test".into());
        let refused = prepare(&fixture.plans, &[run.clone()], &[run.id.clone()]).unwrap_err();
        assert!(refused.message.contains("Run project verification"));
        // Operation reports count a check the person can act on apart from a failure.
        assert_eq!(refused.code, Some("blocked"));
        let tree = workspace_tree(&run, &fixture.plans).unwrap();
        run.verification = Some(super::super::verification::Verification {
            command: "test".into(),
            checked_at: Utc::now().to_rfc3339(),
            tree: Some(tree),
            result: super::super::process_control::CommandResult {
                exit_code: Some(1),
                success: false,
                timed_out: false,
                stalled: false,
                stdout: String::new(),
                stderr: String::new(),
                truncated: false,
                duration_ms: 1,
            },
        });
        assert!(prepare(&fixture.plans, &[run.clone()], &[run.id.clone()]).is_err());
        run.verification.as_mut().unwrap().result.success = true;
        assert!(prepare(&fixture.plans, &[run.clone()], &[run.id.clone()]).is_ok());
        fs::write(
            Path::new(&run.workspace).join("first.txt"),
            "changed after checks",
        )
        .unwrap();
        assert!(prepare(&fixture.plans, &[run.clone()], &[run.id.clone()])
            .unwrap_err()
            .message
            .contains("files changed"));
    }

    #[test]
    fn independent_tasks_prepare_without_source_changes_then_apply_together() {
        let fixture = Fixture::new();
        let a = fixture.run(1, "first.txt", "first\n");
        let b = fixture.run(2, "second.txt", "second\n");
        repo::git(Path::new(&a.workspace), &["add", "first.txt"], Snapshot).unwrap();
        let before = repo::git(Path::new(&a.workspace), &["diff", "--cached"], Snapshot).unwrap();
        let runs = vec![a, b];
        let ids: Vec<_> = runs.iter().map(|run| run.id.clone()).collect();
        let plan = prepare(&fixture.plans, &runs, &ids).unwrap();
        assert_eq!(plan.status, "ready");
        assert_eq!(plan.files, vec!["first.txt", "second.txt"]);
        assert_eq!(
            repo::git(&fixture.project, &["rev-parse", "HEAD"], Snapshot).unwrap(),
            fixture.base
        );
        assert!(!fixture.project.join("first.txt").exists());
        assert_eq!(
            before,
            repo::git(
                Path::new(&runs[0].workspace),
                &["diff", "--cached"],
                Snapshot
            )
            .unwrap()
        );
        let applied = apply(&fixture.plans, &runs, &plan.id).unwrap();
        assert_eq!(applied.status, "applied");
        assert_eq!(
            fs::read_to_string(fixture.project.join("first.txt")).unwrap(),
            "first\n"
        );
        assert_eq!(
            fs::read_to_string(fixture.project.join("second.txt")).unwrap(),
            "second\n"
        );
        assert!(
            repo::git(&fixture.project, &["status", "--porcelain"], Snapshot)
                .unwrap()
                .is_empty()
        );
        assert_eq!(
            repo::git(
                &fixture.project,
                &["log", "-1", "--format=%an <%ae>"],
                Snapshot
            )
            .unwrap(),
            "Integration Test <integration@example.test>"
        );
        assert!(!repo::git(
            &fixture.project,
            &["log", "--format=%B", &format!("{}..HEAD", fixture.base)],
            Snapshot
        )
        .unwrap()
        .contains("Co-authored-by"));
        assert_eq!(
            apply(&fixture.plans, &runs, &plan.id).unwrap().status,
            "applied"
        );
    }

    #[test]
    fn conflicting_tasks_preserve_master_and_report_file() {
        let fixture = Fixture::new();
        let runs = vec![
            fixture.run(1, "shared.txt", "one\n"),
            fixture.run(2, "shared.txt", "two\n"),
        ];
        let ids: Vec<_> = runs.iter().map(|run| run.id.clone()).collect();
        let plan = prepare(&fixture.plans, &runs, &ids).unwrap();
        assert_eq!(plan.status, "conflicted");
        assert!(plan.conflicts.contains(&"shared.txt".to_string()));
        assert!(apply(&fixture.plans, &runs, &plan.id)
            .unwrap_err()
            .contains("conflicts"));
        assert_eq!(
            repo::git(&fixture.project, &["rev-parse", "HEAD"], Snapshot).unwrap(),
            fixture.base
        );
        assert_eq!(
            fs::read_to_string(fixture.project.join("shared.txt")).unwrap(),
            "original\n"
        );
    }

    #[test]
    fn concurrent_xcode_project_additions_integrate_without_conflict() {
        let mut fixture = Fixture::new();
        fs::write(
            fixture.project.join("project.pbxproj"),
            include_str!("pbxproj/fixtures/base.pbxproj"),
        )
        .unwrap();
        repo::git(&fixture.project, &["add", "."], Snapshot).unwrap();
        repo::git(&fixture.project, &["commit", "-m", "project"], Snapshot).unwrap();
        fixture.base = repo::git(&fixture.project, &["rev-parse", "HEAD"], Snapshot).unwrap();
        let runs = vec![
            fixture.run(
                1,
                "project.pbxproj",
                include_str!("pbxproj/fixtures/core.pbxproj"),
            ),
            fixture.run(
                2,
                "project.pbxproj",
                include_str!("pbxproj/fixtures/network.pbxproj"),
            ),
        ];
        let ids: Vec<_> = runs.iter().map(|run| run.id.clone()).collect();
        let plan = prepare(&fixture.plans, &runs, &ids).unwrap();
        assert_eq!(plan.status, "ready", "{:?}", plan.conflicts);
        assert_eq!(
            apply(&fixture.plans, &runs, &plan.id).unwrap().status,
            "applied"
        );
        assert_eq!(
            fs::read_to_string(fixture.project.join("project.pbxproj")).unwrap(),
            include_str!("pbxproj/fixtures/core_and_network.pbxproj")
        );
    }

    #[test]
    fn source_content_change_requires_new_review() {
        let fixture = Fixture::new();
        let runs = vec![fixture.run(1, "shared.txt", "reviewed\n")];
        let plan = prepare(&fixture.plans, &runs, &[runs[0].id.clone()]).unwrap();
        fs::write(
            Path::new(&runs[0].workspace).join("shared.txt"),
            "not reviewed\n",
        )
        .unwrap();
        assert!(apply(&fixture.plans, &runs, &plan.id)
            .unwrap_err()
            .contains("worktree changed"));
        assert_eq!(
            repo::git(&fixture.project, &["rev-parse", "HEAD"], Snapshot).unwrap(),
            fixture.base
        );
    }

    #[test]
    fn dirty_master_and_changed_master_are_never_overwritten() {
        let fixture = Fixture::new();
        let runs = vec![fixture.run(1, "new.txt", "task\n")];
        let plan = prepare(&fixture.plans, &runs, &[runs[0].id.clone()]).unwrap();
        fs::write(fixture.project.join("untracked.txt"), "user work").unwrap();
        assert!(apply(&fixture.plans, &runs, &plan.id)
            .unwrap_err()
            .contains("local changes"));
        assert_eq!(
            fs::read_to_string(fixture.project.join("untracked.txt")).unwrap(),
            "user work"
        );
        repo::git(&fixture.project, &["add", "."], Snapshot).unwrap();
        repo::git(&fixture.project, &["commit", "-m", "user change"], Snapshot).unwrap();
        assert!(apply(&fixture.plans, &runs, &plan.id)
            .unwrap_err()
            .contains("target branch changed"));
        assert!(!fixture.project.join("new.txt").exists());
    }

    #[test]
    fn receipt_recovers_when_master_advanced_before_journal_write() {
        let fixture = Fixture::new();
        let runs = vec![fixture.run(1, "new.txt", "task\n")];
        let mut plan = prepare(&fixture.plans, &runs, &[runs[0].id.clone()]).unwrap();
        plan.status = "applying".into();
        save(&fixture.plans, &plan).unwrap();
        repo::git(
            &fixture.project,
            &[
                "merge",
                "--ff-only",
                plan.integration_head.as_ref().unwrap(),
            ],
            Snapshot,
        )
        .unwrap();
        let recovered = apply(&fixture.plans, &[], &plan.id).unwrap();
        assert_eq!(recovered.status, "applied");
        assert!(recovered.applied_at.is_some());
    }

    #[test]
    fn active_and_older_attempts_are_not_eligible() {
        let fixture = Fixture::new();
        let original = fixture.run(1, "new.txt", "task\n");
        let mut continuation = original.clone();
        continuation.id = "run-continue".into();
        continuation.started_at = "2026-09-04T01:00:00Z".into();
        continuation.status = RunStatus::Running;
        continuation.workspace.clear();
        let ids = vec![original.id.clone()];
        assert!(prepare(&fixture.plans, &[original, continuation], &ids)
            .unwrap_err()
            .message
            .contains("newer, active, or interrupted"));
    }

    #[test]
    fn unsaved_task_history_blocks_preparation_and_application() {
        let fixture = Fixture::new();
        let mut run = fixture.run(1, "new.txt", "task\n");
        let ids = vec![run.id.clone()];
        let plan = prepare(&fixture.plans, &[run.clone()], &ids).unwrap();
        let before = repo::git(&fixture.project, &["rev-parse", "HEAD"], Snapshot).unwrap();
        run.persistence_error = Some("Storage unavailable".into());
        assert!(prepare(&fixture.plans, &[run.clone()], &ids)
            .unwrap_err()
            .message
            .contains("latest history"));
        assert!(apply(&fixture.plans, &[run], &plan.id)
            .unwrap_err()
            .contains("latest history"));
        assert_eq!(
            repo::git(&fixture.project, &["rev-parse", "HEAD"], Snapshot).unwrap(),
            before
        );
    }

    #[test]
    fn ignored_local_files_are_not_overwritten_and_force_added_files_are_reviewed() {
        let fixture = Fixture::new();
        fs::write(fixture.project.join(".git/info/exclude"), "private.txt\n").unwrap();
        let run = fixture.run(1, "private.txt", "task version\n");
        repo::git(
            Path::new(&run.workspace),
            &["add", "--force", "private.txt"],
            Snapshot,
        )
        .unwrap();
        let ids = vec![run.id.clone()];
        let runs = vec![run];
        let plan = prepare(&fixture.plans, &runs, &ids).unwrap();
        assert!(plan.files.contains(&"private.txt".to_string()));
        fs::write(
            fixture.project.join("private.txt"),
            "private local version\n",
        )
        .unwrap();
        assert!(apply(&fixture.plans, &runs, &plan.id).is_err());
        assert_eq!(
            fs::read_to_string(fixture.project.join("private.txt")).unwrap(),
            "private local version\n"
        );
        assert_eq!(
            repo::git(&fixture.project, &["rev-parse", "HEAD"], Snapshot).unwrap(),
            fixture.base
        );
    }

    #[test]
    fn resetting_master_does_not_release_dependencies_from_old_receipts() {
        let fixture = Fixture::new();
        let runs = vec![fixture.run(1, "new.txt", "task\n")];
        let plan = prepare(&fixture.plans, &runs, &[runs[0].id.clone()]).unwrap();
        let applied = apply(&fixture.plans, &runs, &plan.id).unwrap();
        assert_eq!(
            reachable_sources(vec![applied.clone()])
                .map(|sources| with_earlier_attempts(sources, &runs))
                .unwrap(),
            vec![runs[0].id.clone()]
        );
        repo::git(
            &fixture.project,
            &["reset", "--hard", &fixture.base],
            Snapshot,
        )
        .unwrap();
        assert!(reachable_sources(vec![applied])
            .map(|sources| with_earlier_attempts(sources, &runs))
            .unwrap_err()
            .contains("no longer contains integration"));
    }

    #[test]
    fn a_stale_integration_is_reported_alongside_reachable_ones_but_still_blocks_dependents() {
        let fixture = Fixture::new();
        let runs = vec![fixture.run(1, "first.txt", "first\n")];
        let plan = prepare(&fixture.plans, &runs, &[runs[0].id.clone()]).unwrap();
        let stale = apply(&fixture.plans, &runs, &plan.id).unwrap();
        repo::git(
            &fixture.project,
            &["reset", "--hard", &fixture.base],
            Snapshot,
        )
        .unwrap();
        let more = vec![fixture.run(2, "second.txt", "second\n")];
        let plan = prepare(&fixture.plans, &more, &[more[0].id.clone()]).unwrap();
        let reachable = apply(&fixture.plans, &more, &plan.id).unwrap();

        let (sources, paused) = classify_sources(vec![stale.clone(), reachable.clone()]).unwrap();
        assert_eq!(sources, vec![reachable.run_ids.clone()]);
        assert_eq!(paused.len(), 1);
        assert_eq!(paused[0].plan_id, stale.id);
        assert!(paused[0].message.contains("no longer contains integration"));
        // Dispatch keeps treating any stale merge as a reason to wait.
        assert!(reachable_sources(vec![stale, reachable])
            .unwrap_err()
            .contains("no longer contains integration"));
    }

    #[test]
    fn a_plan_for_a_deleted_project_does_not_fail_other_projects() {
        let fixture = Fixture::new();
        let runs = vec![fixture.run(1, "kept.txt", "kept\n")];
        let plan = prepare(&fixture.plans, &runs, &[runs[0].id.clone()]).unwrap();
        let reachable = apply(&fixture.plans, &runs, &plan.id).unwrap();
        let mut gone = reachable.clone();
        gone.id = "gone-plan".into();
        gone.project_path = fixture
            .project
            .with_file_name("deleted-project")
            .to_string_lossy()
            .into_owned();
        gone.run_ids = vec!["gone-run".into()];
        let (sources, paused) = classify_sources(vec![gone, reachable.clone()]).unwrap();
        assert_eq!(sources, vec![reachable.run_ids]);
        assert!(paused.is_empty());
    }
}

#[cfg(test)]
pub(in crate::commands) fn evaluation_integrate(
    runtime: &TaskRuntime,
    ids: &[String],
) -> Result<(), String> {
    let _guard = execution_guard()?;
    let directory = runtime.integration_directory();
    let runs = runtime.integration_runs()?;
    let plan = prepare_with_message(&directory, &runs, ids, Some("Complete evaluation step"))?;
    apply(&directory, &runs, &plan.id)?;
    Ok(())
}
