use super::*;
use crate::commands::process_control::CommandResult;

/// Dependency manifests worth fingerprinting. A workspace whose manifests are byte-identical
/// to the ones a successful setup command already saw does not need that command run again,
/// which is what makes a retry (or a resumed worktree) start in seconds instead of minutes.
const MANIFESTS: [&str; 13] = [
    "pnpm-lock.yaml",
    "package-lock.json",
    "yarn.lock",
    "bun.lockb",
    "npm-shrinkwrap.json",
    "Cargo.lock",
    "poetry.lock",
    "uv.lock",
    "requirements.txt",
    "go.sum",
    "Podfile.lock",
    "Package.resolved",
    "Cartfile.resolved",
];

/// Installed or resolved folders a completed setup leaves behind, relative to the workspace.
/// A marker stays valid only while every one it recorded still exists.
const ARTIFACTS: [&str; 7] = [
    "node_modules",
    ".venv",
    "venv",
    "Pods",
    "Carthage/Build",
    ".build",
    ".jackalope/DerivedData/SourcePackages",
];

/// Folders the manifest walk never enters: version control, Jackalope's own state, and
/// installed or built trees whose nested manifests belong to dependencies.
const SKIPPED: [&str; 14] = [
    ".git",
    ".worktrees",
    ".jackalope",
    "node_modules",
    "target",
    ".venv",
    "venv",
    "dist",
    "build",
    "Pods",
    "DerivedData",
    ".build",
    "SourcePackages",
    "Carthage",
];

const MARKER: &str = ".jackalope/prepared.json";
/// Top-level pattern that hides the marker directory from the working tree.
const EXCLUDE: &str = "/.jackalope/";

/// Keep the marker out of `git status`. A non-isolated task prepares the user's own
/// checkout, so an untracked file there is something an agent could notice or commit.
/// info/exclude is per-clone and never committed, unlike a tracked .gitignore.
pub(in crate::commands) fn exclude_marker(workspace: &Path) {
    let Ok(path) = git(
        &workspace.to_string_lossy(),
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "info/exclude",
        ],
    ) else {
        return;
    };
    if std::fs::read_to_string(&path)
        .unwrap_or_default()
        .lines()
        .any(|line| line.trim() == EXCLUDE)
    {
        return;
    }
    if let Ok(mut file) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
    {
        let _ = writeln!(file, "\n{EXCLUDE}");
    }
}

/// Marks a worktree whose dependency cloning and setup commands have not run yet. It lives in
/// the worktree's own Git directory, so it is never a change and goes when the worktree does.
const SETUP_DEFERRED: &str = "jackalope-setup-deferred";

fn deferrals() -> &'static Mutex<std::collections::HashSet<String>> {
    static DEFERRALS: std::sync::OnceLock<Mutex<std::collections::HashSet<String>>> =
        std::sync::OnceLock::new();
    DEFERRALS.get_or_init(Default::default)
}

/// Asks that the attempt about to start leaves a new worktree's dependency cloning and setup
/// commands for a later turn, because its messages ask for no file changes.
pub(in crate::commands) fn defer_setup(run_id: &str) {
    deferrals().lock().unwrap().insert(run_id.to_string());
}

/// Whether [`defer_setup`] was asked for this attempt. Asking holds for one start.
pub(super) fn take_deferral(run_id: &str) -> bool {
    deferrals().lock().unwrap().remove(run_id)
}

fn setup_deferred_path(workspace: &Path) -> Option<PathBuf> {
    git(
        &workspace.to_string_lossy(),
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            SETUP_DEFERRED,
        ],
    )
    .ok()
    .filter(|path| !path.is_empty())
    .map(PathBuf::from)
}

/// Records that the worktree's setup waits for a turn that asks for changes. Returns whether
/// the record was written; without it setup must run now.
pub(super) fn mark_setup_deferred(workspace: &Path) -> bool {
    setup_deferred_path(workspace).is_some_and(|path| std::fs::write(path, "").is_ok())
}

pub(super) fn setup_deferred(workspace: &Path) -> bool {
    setup_deferred_path(workspace).is_some_and(|path| path.is_file())
}

pub(super) fn clear_setup_deferred(workspace: &Path) {
    if let Some(path) = setup_deferred_path(workspace) {
        let _ = std::fs::remove_file(path);
    }
}

/// The step a run is on right now, shown while it is happening rather than only in hindsight.
/// Summaries keep this, so the task list can report live progress without the full activity log.
#[derive(Clone, Debug, Default, Serialize, serde::Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct StepProgress {
    /// Stable key for styling and tests: `workspace`, `dependencies`, `routing`, `agent`.
    pub step: String,
    /// Operator-facing name of the step, for example "Installing dependencies".
    pub label: String,
    /// The newest concrete signal from the step, usually the command's latest output line.
    pub detail: String,
    pub started_at: String,
    /// 1 for the first try; higher while an automatic retry is running.
    pub attempt: u32,
}

impl StepProgress {
    pub fn new(step: &str, label: &str, attempt: u32) -> Self {
        Self {
            step: step.into(),
            label: label.into(),
            detail: String::new(),
            started_at: Utc::now().to_rfc3339(),
            attempt,
        }
    }
}

/// What the setup command actually did, kept so a failure can say why instead of only that it failed.
#[derive(Clone, Debug, Default, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparationRecord {
    pub command: String,
    /// True when the manifests already matched a completed run and the command was not needed.
    pub skipped: bool,
    /// Why it was skipped, or the interruption that ended the last attempt.
    pub reason: Option<String>,
    pub attempts: u32,
    pub duration_ms: u64,
    pub exit_code: Option<i32>,
    pub success: bool,
    /// Last few KiB of combined output, enough to diagnose without carrying the whole log.
    pub output_tail: String,
    pub finished_at: String,
}

impl PreparationRecord {
    pub fn skipped(command: &str, reason: String) -> Self {
        Self {
            command: command.into(),
            skipped: true,
            reason: Some(reason),
            attempts: 0,
            success: true,
            finished_at: Utc::now().to_rfc3339(),
            ..Default::default()
        }
    }

    pub fn from_result(command: &str, attempts: u32, result: &CommandResult) -> Self {
        Self {
            command: command.into(),
            skipped: false,
            reason: result.interruption(),
            attempts,
            duration_ms: result.duration_ms,
            exit_code: result.exit_code,
            success: result.success,
            output_tail: tail(&format!("{}\n{}", result.stdout, result.stderr), 4000),
            finished_at: Utc::now().to_rfc3339(),
        }
    }
}

/// Keep the end of a long log; the tail holds the error, the head holds boilerplate.
pub fn tail(text: &str, limit: usize) -> String {
    let trimmed = text.trim();
    let count = trimmed.chars().count();
    if count <= limit {
        return trimmed.to_owned();
    }
    trimmed.chars().skip(count - limit).collect()
}

/// A stable digest of the workspace's dependency manifests plus the command that consumes them.
/// Missing manifests are recorded as absent so adding one later changes the fingerprint.
pub fn fingerprint(workspace: &Path, command: &str) -> String {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    "preparation-v3".hash(&mut hasher);
    std::env::consts::OS.hash(&mut hasher);
    std::env::consts::ARCH.hash(&mut hasher);
    command.hash(&mut hasher);
    let Some(inputs) = dependency_inputs(workspace) else {
        return uuid::Uuid::new_v4().to_string();
    };
    let mut bytes = 0;
    for input in inputs {
        input.hash(&mut hasher);
        let Ok(metadata) = std::fs::metadata(workspace.join(&input)) else {
            return uuid::Uuid::new_v4().to_string();
        };
        bytes += metadata.len();
        if bytes > 8 * 1024 * 1024 {
            return uuid::Uuid::new_v4().to_string();
        }
        let Ok(content) = std::fs::read(workspace.join(input)) else {
            return uuid::Uuid::new_v4().to_string();
        };
        content.hash(&mut hasher);
    }
    for name in [
        "PATH",
        "NODE_ENV",
        "npm_config_production",
        "RUSTUP_TOOLCHAIN",
        "VIRTUAL_ENV",
        "UV_PROJECT_ENVIRONMENT",
        "DEVELOPER_DIR",
    ] {
        name.hash(&mut hasher);
        std::env::var_os(name).hash(&mut hasher);
    }
    format!("{:016x}", hasher.finish())
}

pub(in crate::commands) fn dependency_inputs(workspace: &Path) -> Option<Vec<String>> {
    let mut paths = Vec::new();
    let walk = ignore::WalkBuilder::new(workspace)
        .hidden(false)
        .follow_links(false)
        .filter_entry(|entry| {
            !entry.file_type().is_some_and(|kind| kind.is_dir())
                || !SKIPPED.contains(&entry.file_name().to_str().unwrap_or_default())
        })
        .build();
    for (count, entry) in walk.enumerate() {
        if count >= 20_000 {
            return None;
        }
        let entry = entry.ok()?;
        if !entry.file_type().is_some_and(|kind| kind.is_file()) {
            continue;
        }
        let name = entry.file_name().to_str()?;
        let relative = entry
            .path()
            .strip_prefix(workspace)
            .ok()?
            .to_str()?
            .replace('\\', "/");
        if MANIFESTS.contains(&name)
            || [
                "package.json",
                "Cargo.toml",
                "pyproject.toml",
                "go.mod",
                "pnpm-workspace.yaml",
                ".npmrc",
                ".yarnrc.yml",
                ".node-version",
                ".nvmrc",
                ".python-version",
                "rust-toolchain.toml",
                "rust-toolchain",
                "Podfile",
                "Package.swift",
                "project.yml",
                ".xcode-version",
            ]
            .contains(&name)
            || relative.starts_with("scripts/")
            || relative.starts_with(".cargo/")
        {
            paths.push(relative);
        }
    }
    paths.sort();
    Some(paths)
}

/// Read the marker a previous successful run left, if it still matches this fingerprint.
pub fn already_prepared(workspace: &Path, fingerprint: &str) -> Option<String> {
    let text = std::fs::read_to_string(workspace.join(MARKER)).ok()?;
    let saved: Value = serde_json::from_str(&text).ok()?;
    let artifacts = saved["artifacts"].as_array()?;
    if artifacts.iter().any(|artifact| {
        artifact
            .as_str()
            .is_none_or(|name| !ARTIFACTS.contains(&name) || !workspace.join(name).is_dir())
    }) {
        return None;
    }
    (saved["fingerprint"].as_str()? == fingerprint).then(|| {
        saved["completedAt"]
            .as_str()
            .unwrap_or("an earlier attempt")
            .to_owned()
    })
}

/// Record that this workspace is prepared for these manifests. A failure to write is not fatal:
/// the only cost is that the next attempt repeats work it could have skipped.
pub fn record_prepared(workspace: &Path, fingerprint: &str, command: &str) {
    exclude_marker(workspace);
    let path = workspace.join(MARKER);
    let Some(parent) = path.parent() else { return };
    if std::fs::create_dir_all(parent).is_err() {
        return;
    }
    let _ = std::fs::write(
        path,
        serde_json::json!({
            "fingerprint": fingerprint,
            "command": command,
            "completedAt": Utc::now().to_rfc3339(),
            "artifacts": (ARTIFACTS.into_iter().filter(|name| workspace.join(name).is_dir()).collect::<Vec<_>>()),
        })
        .to_string(),
    );
}

/// A setup command that was cut off, rather than one that ran and reported a real problem,
/// is worth one more try: the usual causes (a busy disk, a contended lock) pass on their own.
pub fn worth_retrying(result: &CommandResult) -> bool {
    result.timed_out || result.stalled
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch() -> PathBuf {
        let path = std::env::temp_dir().join(format!("jackalope-prepare-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn the_fingerprint_tracks_manifests_and_the_command_that_consumes_them() {
        let workspace = scratch();
        let empty = fingerprint(&workspace, "pnpm install");
        std::fs::write(workspace.join("pnpm-lock.yaml"), "packages: {}").unwrap();
        let locked = fingerprint(&workspace, "pnpm install");
        assert_ne!(empty, locked, "adding a lockfile must change the digest");
        assert_eq!(locked, fingerprint(&workspace, "pnpm install"));
        assert_ne!(
            locked,
            fingerprint(&workspace, "pnpm install --frozen-lockfile"),
            "a different setup command must not reuse another command's marker"
        );
        std::fs::write(workspace.join("pnpm-lock.yaml"), "packages: {a: 1}").unwrap();
        assert_ne!(
            locked,
            fingerprint(&workspace, "pnpm install"),
            "editing a lockfile must change the digest"
        );
        std::fs::remove_dir_all(workspace).unwrap();
    }

    #[test]
    fn preparation_invalidates_nested_manifests_scripts_and_removed_dependencies() {
        let workspace = scratch();
        std::fs::create_dir_all(workspace.join("packages/one")).unwrap();
        std::fs::create_dir_all(workspace.join("scripts")).unwrap();
        std::fs::write(workspace.join("packages/one/package.json"), "{}").unwrap();
        let first = fingerprint(&workspace, "pnpm install");
        std::fs::write(
            workspace.join("packages/one/package.json"),
            "{\"version\":\"2\"}",
        )
        .unwrap();
        let second = fingerprint(&workspace, "pnpm install");
        assert_ne!(first, second);
        std::fs::write(workspace.join("scripts/setup.mjs"), "prepare()").unwrap();
        let third = fingerprint(&workspace, "pnpm install");
        assert_ne!(second, third);
        std::fs::create_dir(workspace.join("node_modules")).unwrap();
        record_prepared(&workspace, &third, "pnpm install");
        assert!(already_prepared(&workspace, &third).is_some());
        std::fs::remove_dir(workspace.join("node_modules")).unwrap();
        assert!(already_prepared(&workspace, &third).is_none());
        std::fs::remove_dir_all(workspace).unwrap();
    }

    #[test]
    fn apple_manifests_count_and_their_installed_trees_are_not_walked() {
        let workspace = scratch();
        let swiftpm = "App.xcodeproj/project.xcworkspace/xcshareddata/swiftpm";
        for folder in [
            swiftpm,
            "Pods/Local Podspecs",
            "Kit/.build/checkouts/dep",
            "DerivedData/x",
            "Carthage/Checkouts/b",
        ] {
            std::fs::create_dir_all(workspace.join(folder)).unwrap();
        }
        for file in [
            "Podfile",
            "Podfile.lock",
            "project.yml",
            "Cartfile.resolved",
            ".xcode-version",
            "Kit/Package.swift",
            "Kit/Package.resolved",
            "App.xcodeproj/project.pbxproj",
            "Pods/Manifest.lock",
            "Kit/.build/checkouts/dep/Package.swift",
            "DerivedData/x/Package.resolved",
            "Carthage/Checkouts/b/Cartfile.resolved",
        ] {
            std::fs::write(workspace.join(file), "1").unwrap();
        }
        std::fs::write(workspace.join(swiftpm).join("Package.resolved"), "{}").unwrap();
        assert_eq!(
            dependency_inputs(&workspace).unwrap(),
            [
                ".xcode-version",
                "App.xcodeproj/project.xcworkspace/xcshareddata/swiftpm/Package.resolved",
                "Cartfile.resolved",
                "Kit/Package.resolved",
                "Kit/Package.swift",
                "Podfile",
                "Podfile.lock",
                "project.yml",
            ]
        );
        let before = fingerprint(&workspace, "pod install");
        std::fs::write(
            workspace.join(swiftpm).join("Package.resolved"),
            "{\"pins\":[]}",
        )
        .unwrap();
        assert_ne!(before, fingerprint(&workspace, "pod install"));
        std::fs::create_dir(workspace.join("Pods/SwiftyJSON")).unwrap();
        let digest = fingerprint(&workspace, "pod install");
        record_prepared(&workspace, &digest, "pod install");
        assert!(already_prepared(&workspace, &digest).is_some());
        std::fs::remove_dir_all(workspace.join("Pods")).unwrap();
        assert!(
            already_prepared(&workspace, &digest).is_none(),
            "removed Pods must run the setup command again"
        );
        std::fs::remove_dir_all(workspace).unwrap();
    }

    #[test]
    fn a_marker_is_reused_only_while_the_manifests_still_match() {
        let workspace = scratch();
        std::fs::write(workspace.join("pnpm-lock.yaml"), "packages: {}").unwrap();
        let path = workspace.to_string_lossy().into_owned();
        git(&path, &["init", "--initial-branch=main"]).unwrap();
        let command = "pnpm install --frozen-lockfile";
        let digest = fingerprint(&workspace, command);
        assert!(already_prepared(&workspace, &digest).is_none());
        record_prepared(&workspace, &digest, command);
        assert!(already_prepared(&workspace, &digest).is_some());
        std::fs::write(workspace.join("pnpm-lock.yaml"), "packages: {b: 2}").unwrap();
        let changed = fingerprint(&workspace, command);
        assert!(
            already_prepared(&workspace, &changed).is_none(),
            "a changed lockfile must force the setup command to run again"
        );
        // The marker must never appear as a change the agent could notice or commit.
        assert_eq!(
            git(&path, &["status", "--porcelain", "--untracked-files=all"]).unwrap(),
            "?? pnpm-lock.yaml",
            "only the fixture lockfile is untracked; the marker is excluded"
        );
        record_prepared(&workspace, &changed, command);
        assert_eq!(
            git(&path, &["status", "--porcelain", "--untracked-files=all"]).unwrap(),
            "?? pnpm-lock.yaml",
            "recording the marker twice must not add a second exclude entry or a change"
        );
        std::fs::remove_dir_all(workspace).unwrap();
    }

    #[test]
    fn only_interrupted_setup_commands_are_retried_and_the_tail_is_kept() {
        let failed = CommandResult {
            exit_code: Some(1),
            success: false,
            timed_out: false,
            stalled: false,
            stdout: String::new(),
            stderr: "ERR_PNPM_OUTDATED_LOCKFILE".into(),
            truncated: false,
            duration_ms: 400,
        };
        assert!(
            !worth_retrying(&failed),
            "a command that reported a real problem must not be repeated"
        );
        let stalled = CommandResult {
            stalled: true,
            ..failed.clone()
        };
        assert!(worth_retrying(&stalled));
        assert!(worth_retrying(&CommandResult {
            timed_out: true,
            ..failed.clone()
        }));

        let record = PreparationRecord::from_result("pnpm install", 2, &stalled);
        assert_eq!(record.attempts, 2);
        assert!(!record.success);
        assert!(record.reason.unwrap().contains("no output"));
        assert!(record.output_tail.contains("ERR_PNPM_OUTDATED_LOCKFILE"));
        assert_eq!(tail("abcdef", 3), "def");
        assert_eq!(tail("  abc  ", 99), "abc");
    }
}
