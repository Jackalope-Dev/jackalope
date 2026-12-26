use super::repo::{self, Identity, Policy::Inspection, Seed};
use super::{
    git::{list_worktrees, WorktreeEntry},
    tasks::{TaskRun, TaskRuntime},
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::State;

pub mod retention;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CleanupStatus {
    pub target_branch: Option<String>,
    pub target_head: Option<String>,
    pub merged: Option<bool>,
    pub blocked_reason: Option<String>,
    /// The worktree cannot be cleaned plainly, but its only blockers are
    /// recoverable content (uncommitted changes, untracked files, or commits not
    /// yet merged). Archive-and-remove is offered for these.
    #[serde(default)]
    pub recoverable: bool,
    #[serde(default)]
    pub missing: bool,
    /// Ignored paths (build output, dependencies, tool caches) cleanup deletes
    /// along with the worktree. Anything holding secrets or local data blocks
    /// instead, through `blocked_reason`.
    #[serde(default)]
    pub discarded_paths: Vec<String>,
    #[serde(default)]
    pub content_merged: bool,
}

/// A folder sitting in `.worktrees/` that Git no longer registers as a worktree:
/// the leftovers of a removed or interrupted one. Git never reports these, so
/// nothing else in the app can see them.
#[derive(Clone, Debug, Serialize)]
pub struct OrphanFolder {
    pub name: String,
    pub path: String,
    /// Top-level entries inside, so an empty leftover reads as empty.
    pub entries: usize,
    /// Set when the folder must be reviewed by hand instead of deleted.
    pub blocked_reason: Option<String>,
}

/// Cap on the untracked content an archive will copy before bailing out.
const ARCHIVE_MAX_BYTES: u64 = 512 * 1024 * 1024;
const ARCHIVE_MAX_FILES: usize = 20_000;

/// Cap on the untracked content the cleanup check hashes. Every object it writes
/// lands in the shared object store until gc expires it, so an unignored build
/// folder would add gigabytes on each refresh. Past the cap the worktree stays
/// recoverable and archiving still applies its own limits.
const CONTENT_CHECK_MAX_BYTES: u64 = 64 * 1024 * 1024;
const CONTENT_CHECK_MAX_FILES: usize = 5_000;
/// Largest ignored file compared with the project checkout's copy.
const COPY_CHECK_MAX_BYTES: u64 = 16 * 1024 * 1024;

/// How long a worktree's folder may stay in use after the processes Jackalope ran there
/// were stopped, before removal is refused.
const RELEASE_WAIT: std::time::Duration = std::time::Duration::from_secs(3);

/// Whether a process holds `folder` so that it cannot be deleted, as Windows does for every
/// process's working directory. Asks for the access deletion needs without changing anything.
/// Other systems delete a folder in use, so nothing is held there.
#[cfg(windows)]
fn held(folder: &Path) -> bool {
    use std::os::windows::fs::OpenOptionsExt;
    const DELETE: u32 = 0x0001_0000;
    const SHARE_ALL: u32 = 0x7;
    const FILE_FLAG_BACKUP_SEMANTICS: u32 = 0x0200_0000;
    const ERROR_SHARING_VIOLATION: i32 = 32;
    std::fs::OpenOptions::new()
        .access_mode(DELETE)
        .share_mode(SHARE_ALL)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(folder)
        .is_err_and(|error| error.raw_os_error() == Some(ERROR_SHARING_VIOLATION))
}

#[cfg(not(windows))]
fn held(_folder: &Path) -> bool {
    false
}

/// Waits for the processes stopped in `worktree_path` to let go of it. Git drops a worktree's
/// registration even when it cannot delete the folder, which leaves a leftover folder nothing
/// lists as a worktree, so a folder still in use is refused before Git is asked.
fn ensure_released(worktree_path: &str) -> Result<(), String> {
    let folder = Path::new(worktree_path);
    let deadline = std::time::Instant::now() + RELEASE_WAIT;
    while held(folder) {
        if std::time::Instant::now() >= deadline {
            return Err(format!("Could not finish removing {worktree_path}: a process is still using this folder. Close processes using this folder and refresh."));
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Ok(())
}

/// Stops the warm agent processes Jackalope keeps in a linked worktree that is about to be
/// removed. The folder the project is open in is left alone: it is never removed, and its
/// `.worktrees` folder holds the other tasks' worktrees.
pub(super) fn release(runtime: &TaskRuntime, repo_path: &str, worktree_path: &str) {
    let (Ok(repo), Ok(worktree)) = (canonical(repo_path), canonical(worktree_path)) else {
        return;
    };
    if !repo.starts_with(&worktree) {
        runtime.release_workspace(&worktree);
    }
}

/// The resolved path, without the `\\?\` verbatim prefix `std::fs::canonicalize` adds on
/// Windows wherever the plain form means the same thing. Git cannot use a verbatim path as a
/// working directory or argument (`//?/C:/…`), and every path compared here resolves through
/// this one function, so comparisons stay like for like.
fn canonical(path: &str) -> Result<PathBuf, String> {
    dunce::canonicalize(path).map_err(|e| format!("Cannot inspect {path}: {e}"))
}

/// `relative` in Git's form, with `/` between components on every platform, as `git ls-files`
/// reports the ignored paths it is compared with and shown beside.
fn git_relative(relative: &Path) -> String {
    relative
        .components()
        .map(|part| part.as_os_str().to_string_lossy())
        .collect::<Vec<_>>()
        .join("/")
}

/// The project checkout, Git's first worktree, whose ignored files a worktree may hold unchanged
/// copies of. A bare repository has no checkout to compare with.
fn checkout(entries: &[WorktreeEntry]) -> Option<PathBuf> {
    entries
        .first()
        .filter(|main| !main.is_bare)
        .and_then(|main| canonical(&main.path).ok())
}

// Resolve the existing ancestor so deleted task folders still protect related
// worktrees without blocking every unrelated worktree in the repository.
fn task_workspace(path: &Path) -> Result<PathBuf, String> {
    match dunce::canonicalize(path) {
        Ok(path) => Ok(path),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            let parent = path.parent().ok_or("Cannot resolve the task workspace.")?;
            let name = path
                .file_name()
                .ok_or("Cannot resolve the task workspace.")?;
            Ok(task_workspace(parent)?.join(name))
        }
        Err(_) => {
            Err("Cannot verify a task workspace. Check its folder access before cleanup.".into())
        }
    }
}

fn target(repo: &Path, requested: Option<&str>) -> Result<(String, String), String> {
    let candidates = match requested {
        Some("main") => vec!["main"],
        Some("master") => vec!["master"],
        Some(_) => return Err("Choose main or master for cleanup.".into()),
        None => vec!["main", "master"],
    };
    for branch in candidates {
        if let Ok(head) = repo::git_exact(
            repo,
            &[
                "rev-parse",
                "--verify",
                &format!("refs/heads/{branch}^{{commit}}"),
            ],
            Inspection,
        ) {
            return Ok((branch.into(), head.trim().into()));
        }
    }
    Err("No committed local target branch found. Choose an existing main or master branch.".into())
}

/// Immovable reasons a worktree must be kept. `Err` here means neither plain
/// cleanup nor archive-and-remove is offered.
fn hard_block(
    repo: &Path,
    entries: &[WorktreeEntry],
    index: usize,
    runs: &[TaskRun],
) -> Result<(), String> {
    let wt = &entries[index];
    if index == 0 || wt.is_bare {
        return Err("Primary repository — kept.".into());
    }
    if wt.is_locked {
        return Err("Locked worktree — unlock it before cleanup.".into());
    }
    if ["main", "master"].contains(&wt.branch.as_str()) {
        return Err("Main branch checkout — kept.".into());
    }
    if !Path::new(&wt.path)
        .try_exists()
        .map_err(|e| e.to_string())?
    {
        return Err(
            "Folder is missing. Remove its stale registration with Remove missing entries.".into(),
        );
    }
    let path = canonical(&wt.path)?;
    super::previews::ensure_idle(&wt.path)?;
    super::verification::ensure_idle(&wt.path)?;
    super::simulators::ensure_idle(&wt.path)?;
    if repo.starts_with(&path) {
        return Err("Current project folder — kept.".into());
    }
    for other in entries.iter().filter(|other| other.path != wt.path) {
        if canonical(&other.path).is_ok_and(|other| other.starts_with(&path)) {
            return Err("Contains another worktree — kept.".into());
        }
    }
    for run in runs.iter().filter(|run| run.status.is_live()) {
        let workspace = task_workspace(Path::new(&run.workspace))?;
        if workspace.starts_with(&path) || path.starts_with(&workspace) {
            return Err("In use by an active or interrupted task.".into());
        }
    }
    let root = repo::git_exact(&path, &["rev-parse", "--show-toplevel"], Inspection)?;
    if canonical(root.trim())? != path {
        return Err("Worktree folder no longer matches its Git registration.".into());
    }
    let common = |dir: &Path| -> Result<PathBuf, String> {
        canonical(
            repo::git_exact(
                dir,
                &["rev-parse", "--path-format=absolute", "--git-common-dir"],
                Inspection,
            )?
            .trim(),
        )
    };
    if common(repo)? != common(&path)? {
        return Err("Worktree belongs to a different repository.".into());
    }
    let files = repo::git_exact(&path, &["ls-files", "-v", "-z"], Inspection)?;
    if files
        .split('\0')
        .filter(|s| !s.is_empty())
        .any(|s| !s.starts_with("H "))
    {
        return Err("Index has hidden or unresolved changes; review it before cleanup.".into());
    }
    let index = repo::git_exact(&path, &["ls-files", "--stage", "-z"], Inspection)?;
    if index.split('\0').any(|s| s.starts_with("160000 ")) {
        return Err("Contains submodules; review and remove this worktree manually.".into());
    }
    Ok(())
}

struct LocalContent {
    changes: bool,
    /// Ignored paths cleanup will delete, exactly as Git reported them.
    discarded_paths: Vec<String>,
    preserved_path: Option<String>,
}

fn is_link(metadata: &std::fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if metadata.file_attributes() & 0x400 != 0 {
            return true;
        }
    }
    metadata.file_type().is_symlink()
}

/// Resolve one path Git reported as ignored into a location inside `root`.
/// `None` means the entry is not a plain relative path and must never be touched.
fn ignored_location(root: &Path, name: &str) -> Option<PathBuf> {
    let relative = Path::new(name.trim_end_matches('/'));
    if relative.as_os_str().is_empty()
        || relative
            .components()
            .any(|part| !matches!(part, std::path::Component::Normal(_)))
    {
        return None;
    }
    Some(root.join(relative))
}

/// Dependency and build trees a package manager or compiler restores from a
/// manifest. The scan below does not descend into them: third-party fixtures
/// there trip every name check, and walking them is slow. A name missing here
/// only costs an unnecessary block and a slower scan, never a lost file, so this
/// list stays limited to trees a lockfile or build command rebuilds in full.
fn regenerable_tree(name: &str) -> bool {
    matches!(
        name,
        // JavaScript
        "node_modules" | ".pnpm-store" | ".yarn" | "bower_components" | ".turbo"
        // Rust, Maven, Go, PHP, Ruby
        | "target" | "vendor" | ".bundle" | ".gradle" | ".m2"
        // Python
        | ".venv" | "venv" | "site-packages" | "__pycache__" | ".tox"
        | ".mypy_cache" | ".pytest_cache" | ".ruff_cache"
        // Elixir, Dart, Swift, Haskell
        | "_build" | "deps" | ".dart_tool" | "Pods" | "DerivedData" | ".build" | "SourcePackages"
        | ".stack-work" | "dist-newstyle"
    )
}

/// Names that carry secrets or local data rather than regenerable output. Ignored
/// content matching these is never deleted; the worktree is kept until it moves
/// out. This is the only guard between an ignored file and removal, so a name
/// missing here costs a file that cannot be recovered: prefer a false block.
fn sensitive_name(filename: &str) -> bool {
    let filename = filename.to_ascii_lowercase();
    // Checked-in templates such as .env.example carry placeholders, not secrets.
    if [".example", ".sample", ".template", ".dist"]
        .iter()
        .any(|suffix| filename.ends_with(suffix))
    {
        return false;
    }
    matches!(
        filename.as_str(),
        // A nested repository holds history nothing here can restore.
        ".git"
        // Environment and package-manager credentials
        | ".env" | ".envrc" | ".npmrc" | ".netrc" | ".pypirc" | ".dev.vars"
        | ".s3cfg" | ".boto" | ".pgpass" | ".my.cnf" | ".dockercfg" | ".htpasswd"
        | "credentials" | "credentials.toml" | "credentials.json" | "secrets.json"
        // Private keys by convention rather than extension
        | "id_rsa" | "id_dsa" | "id_ecdsa" | "id_ed25519"
    ) || filename.starts_with(".env.")
        || filename.starts_with(".dev.vars.")
        || filename.starts_with("secrets.")
        || [
            // Keys, certificates and keystores
            ".key",
            ".pem",
            ".p8",
            ".p12",
            ".pfx",
            ".ppk",
            ".jks",
            ".keystore",
            ".asc",
            ".gpg",
            // Infrastructure state, which embeds provider credentials
            ".tfstate",
            ".tfvars",
            // Local databases
            ".db",
            ".db3",
            ".sqlite",
            ".sqlite3",
            ".sqlitedb",
            ".mdb",
            ".accdb",
            ".duckdb",
            ".realm",
            ".rdb",
            // Anything trailing .env, such as local.env or prod.env
            ".env",
        ]
        .iter()
        .any(|suffix| filename.ends_with(suffix))
}

/// Folders of dependencies and build output automatic cleanup may delete without anyone seeing
/// them. Wider than [`regenerable_tree`], which also decides what the secret scan skips, so a
/// `.env` inside `dist/` still keeps a worktree through that scan.
fn unattended_output(name: &str) -> bool {
    regenerable_tree(name)
        || matches!(
            name,
            "dist"
                | "build"
                | ".next"
                | ".nuxt"
                | ".svelte-kit"
                | ".output"
                | ".angular"
                | ".cache"
                | ".parcel-cache"
                | ".vite"
                | "coverage"
                | ".nyc_output"
                | "storybook-static"
        )
}

/// Files tools and the operating system recreate on their own.
fn unattended_file(name: &str) -> bool {
    matches!(name, ".DS_Store" | "Thumbs.db" | ".eslintcache")
        || name.ends_with(".tsbuildinfo")
        || name.ends_with(".pyc")
}

/// Jackalope's record of a completed setup command, rewritten on the next preparation. The rest
/// of `.jackalope/` holds artifacts and attachments the Library lists, so it is kept.
const PREPARATION_MARKER: &str = ".jackalope/prepared.json";

/// Entries a [`local_files`] scan looks at before it keeps the worktree as too large to check.
const UNATTENDED_SCAN: usize = 200_000;
/// Paths named in the reason a worktree was kept.
const LOCAL_FILES_SHOWN: usize = 3;

/// Ignored paths in `discarded` (as Git listed them) that automatic cleanup must not delete,
/// because a person may have made them: anything other than dependency or build output, files
/// tools recreate, unchanged copies of checkout files, and Jackalope's preparation marker. A
/// folder is named as `out/…`. Links are never followed and count as local files.
pub(super) fn local_files(
    root: &Path,
    discarded: &[String],
    original: Option<&Path>,
    budget: &mut usize,
) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for name in discarded {
        if found.len() > LOCAL_FILES_SHOWN {
            break;
        }
        let Some(start) = ignored_location(root, name) else {
            found.push(name.clone());
            continue;
        };
        let relative = name.trim_end_matches('/');
        if relative.split('/').any(unattended_output) {
            continue;
        }
        let label = |is_dir: bool| {
            if is_dir {
                format!("{relative}/…")
            } else {
                relative.to_string()
            }
        };
        let disposable = |path: &Path| {
            let file = path
                .file_name()
                .map(|file| file.to_string_lossy().into_owned())
                .unwrap_or_default();
            unattended_file(&file)
                || path
                    .strip_prefix(root)
                    .is_ok_and(|inside| git_relative(inside) == PREPARATION_MARKER)
                || unchanged_copy(original, root, path)
        };
        let metadata = match std::fs::symlink_metadata(&start) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.to_string()),
        };
        if is_link(&metadata) {
            found.push(label(false));
            continue;
        }
        if !metadata.is_dir() {
            if !disposable(&start) {
                found.push(label(false));
            }
            continue;
        }
        let mut directories = vec![start.clone()];
        'walk: while let Some(directory) = directories.pop() {
            for entry in std::fs::read_dir(&directory).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                *budget = budget.saturating_sub(1);
                if *budget == 0 {
                    return Err(
                        "Kept: its ignored files are too many to check without someone looking."
                            .into(),
                    );
                }
                let metadata =
                    std::fs::symlink_metadata(entry.path()).map_err(|e| e.to_string())?;
                let file = entry.file_name().to_string_lossy().into_owned();
                if metadata.is_dir() && !is_link(&metadata) {
                    if !unattended_output(&file) {
                        directories.push(entry.path());
                    }
                } else if is_link(&metadata) || !disposable(&entry.path()) {
                    found.push(label(true));
                    break 'walk;
                }
            }
        }
    }
    Ok(found)
}

/// Why automatic cleanup kept a worktree holding [`local_files`].
pub(super) fn local_files_reason(found: &[String]) -> String {
    let mut shown: Vec<&str> = found
        .iter()
        .take(LOCAL_FILES_SHOWN)
        .map(String::as_str)
        .collect();
    if found.len() > LOCAL_FILES_SHOWN {
        shown.push("…");
    }
    format!(
        "Kept: has local files ({}). Move what you need, then remove it with Clean up in Project worktrees.",
        shown.join(", ")
    )
}

/// Whether `path`, a regular file inside the worktree `root`, is byte for byte the file at the
/// same place in the project checkout `original`, as the copies `.worktreeinclude` and setup
/// files make are until someone edits them. Removing such a copy loses nothing.
fn unchanged_copy(original: Option<&Path>, root: &Path, path: &Path) -> bool {
    let Some(original) = original else {
        return false;
    };
    let Ok(relative) = path.strip_prefix(root) else {
        return false;
    };
    let Ok(source) = super::workspace_setup::no_links(original, relative) else {
        return false;
    };
    let (Ok(copy), Ok(source_metadata)) = (
        std::fs::symlink_metadata(path),
        std::fs::symlink_metadata(&source),
    ) else {
        return false;
    };
    if !copy.is_file()
        || !source_metadata.is_file()
        || copy.len() != source_metadata.len()
        || copy.len() > COPY_CHECK_MAX_BYTES
    {
        return false;
    }
    matches!(
        (
            super::history::read_bounded(path, COPY_CHECK_MAX_BYTES),
            super::history::read_bounded(&source, COPY_CHECK_MAX_BYTES),
        ),
        (Ok(copy), Ok(source)) if copy == source
    )
}

/// Walk one ignored path for content that must be preserved, returning the first
/// offending path relative to the worktree root. Links are never followed: they are
/// removed as links, so nothing outside the worktree is inspected or deleted. With the
/// project checkout as `original`, an unchanged copy of one of its files is not preserved.
fn preserved_content(
    root: &Path,
    start: &Path,
    budget: &mut usize,
    original: Option<&Path>,
) -> Result<Option<String>, String> {
    let relative = |path: &Path| -> Result<String, String> {
        Ok(git_relative(
            path.strip_prefix(root).map_err(|e| e.to_string())?,
        ))
    };
    let metadata = match std::fs::symlink_metadata(start) {
        Ok(metadata) => metadata,
        // Git listed it a moment ago; if it is already gone there is nothing to keep.
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.to_string()),
    };
    if is_link(&metadata) {
        return Ok(None);
    }
    let name = start
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    if regenerable_tree(&name) {
        return Ok(None);
    }
    if !metadata.is_dir() {
        return if sensitive_name(&name) && !unchanged_copy(original, root, start) {
            Ok(Some(relative(start)?))
        } else {
            Ok(None)
        };
    }
    let mut directories = vec![start.to_path_buf()];
    while let Some(directory) = directories.pop() {
        for entry in std::fs::read_dir(directory).map_err(|e| e.to_string())? {
            let entry = entry.map_err(|e| e.to_string())?;
            *budget = budget.saturating_sub(1);
            if *budget == 0 {
                return Err(
                    "Ignored content is too large to inspect safely; review it manually.".into(),
                );
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if regenerable_tree(&name) {
                continue;
            }
            // Dependency links are removed as links; never follow them outside the worktree.
            let metadata = std::fs::symlink_metadata(entry.path()).map_err(|e| e.to_string())?;
            if sensitive_name(&name)
                && (metadata.is_dir() || !unchanged_copy(original, root, &entry.path()))
            {
                return Ok(Some(relative(&entry.path())?));
            }
            if metadata.is_dir() && !is_link(&metadata) {
                directories.push(entry.path());
            }
        }
    }
    Ok(None)
}

fn local_content(path: &Path, original: Option<&Path>) -> Result<LocalContent, String> {
    let status = repo::git_exact(
        path,
        &[
            "status",
            "--porcelain=v1",
            "-z",
            "--untracked-files=normal",
            "--ignore-submodules=none",
        ],
        Inspection,
    )?;
    let ignored = repo::git_exact(
        path,
        &[
            "ls-files",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--directory",
            "--no-empty-directory",
            "-z",
        ],
        Inspection,
    )?;
    let mut content = LocalContent {
        changes: !status.is_empty(),
        discarded_paths: Vec::new(),
        preserved_path: None,
    };
    let mut budget = 200_000usize;
    for name in ignored.split('\0').filter(|name| !name.is_empty()) {
        if content.discarded_paths.iter().any(|seen| seen == name) {
            continue;
        }
        let Some(location) = ignored_location(path, name) else {
            content.preserved_path = Some(name.to_owned());
            break;
        };
        match preserved_content(path, &location, &mut budget, original)? {
            Some(preserved) => {
                content.preserved_path = Some(preserved);
                break;
            }
            None => content.discarded_paths.push(name.to_owned()),
        }
    }
    Ok(content)
}

const CLEANUP_IDENTITY: Identity = Identity {
    name: "Jackalope",
    email: "cleanup@jackalope.invalid",
};

fn untracked_within_check_limits(path: &Path) -> Result<bool, String> {
    let names = repo::untracked_paths(path, Inspection)?;
    if names.len() > CONTENT_CHECK_MAX_FILES {
        return Ok(false);
    }
    let mut bytes = 0u64;
    for name in names {
        match std::fs::symlink_metadata(path.join(&name)) {
            Ok(metadata) => bytes = bytes.saturating_add(metadata.len()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.to_string()),
        }
        if bytes > CONTENT_CHECK_MAX_BYTES {
            return Ok(false);
        }
    }
    Ok(true)
}

/// The newest attempt that prepared the worktree at `path`. What its preparation left there
/// untouched is not content to keep: setup writes it again in the next worktree.
fn prepared_in<'a>(path: &str, runs: &'a [TaskRun]) -> Option<&'a TaskRun> {
    let path = canonical(path).ok()?;
    runs.iter()
        .filter(|run| {
            !run.prepared_files.is_empty()
                && !run.workspace.is_empty()
                && canonical(&run.workspace).is_ok_and(|workspace| workspace == path)
        })
        .max_by(|a, b| a.started_at.cmp(&b.started_at))
}

// Require a no-op three-way merge for both the index and working copy. Comparing
// whole trees would reject older worktrees; checking only HEAD would lose edits.
// Files that `prepared`'s setup left untouched count as its base has them.
fn content_in_target(
    path: &Path,
    head: &str,
    target: &str,
    prepared: Option<&TaskRun>,
) -> Result<bool, String> {
    let set_aside = |scratch: &repo::Index| match prepared {
        Some(run) => {
            super::tasks::prepared_files::set_aside(scratch, &run.base_head, &run.prepared_files)
        }
        None => Ok(()),
    };
    if !untracked_within_check_limits(path)? {
        return Ok(false);
    }
    let index = repo::git_exact(
        path,
        &["rev-parse", "--path-format=absolute", "--git-path", "index"],
        Inspection,
    )?;
    let before = std::fs::read(index.trim()).map_err(|e| e.to_string())?;
    repo::with_temp_index(
        path,
        &std::env::temp_dir(),
        Seed::CurrentIndex,
        Inspection,
        |scratch| {
            set_aside(scratch)?;
            let staged = scratch.git(&["write-tree"])?;
            scratch.git(&["add", "--all", "--", "."])?;
            set_aside(scratch)?;
            let working = scratch.git(&["write-tree"])?;
            let target_tree = repo::git_exact(
                path,
                &["rev-parse", &format!("{target}^{{tree}}")],
                Inspection,
            )?;
            for tree in [&staged, &working] {
                let commit = repo::synthetic_commit(
                    path,
                    tree,
                    &[head],
                    "Cleanup content check",
                    CLEANUP_IDENTITY,
                    Inspection,
                )
                .map_err(|_| "Cannot inspect local content safely.".to_string())?;
                let merged = super::merge_tree::merge_tree(path, &[], target, &commit, Inspection)?;
                if !merged.conflicts.is_empty() || merged.tree != target_tree.trim() {
                    return Ok(false);
                }
            }
            if repo::git_exact(path, &["rev-parse", "HEAD"], Inspection)?.trim() != head
                || std::fs::read(index.trim()).map_err(|e| e.to_string())? != before
            {
                return Err(
                    "The worktree changed during inspection. Refresh before cleanup.".into(),
                );
            }
            scratch.git(&["add", "--all", "--", "."])?;
            set_aside(scratch)?;
            if scratch.git(&["write-tree"])? != working {
                return Err("Local files changed during inspection.".into());
            }
            Ok(true)
        },
    )
}

pub(super) fn inspect(
    repo_path: &str,
    requested: Option<&str>,
    runs: &[TaskRun],
) -> Result<Vec<WorktreeEntry>, String> {
    inspect_entries(repo_path, requested, runs, None)
}

fn inspect_entries(
    repo_path: &str,
    requested: Option<&str>,
    runs: &[TaskRun],
    only: Option<&str>,
) -> Result<Vec<WorktreeEntry>, String> {
    let repo = canonical(repo_path)?;
    let mut entries = list_worktrees(repo_path)?;
    let target = target(&repo, requested);
    let original = checkout(&entries);
    for index in 0..entries.len() {
        if only.is_some_and(|path| entries[index].path != path) {
            continue;
        }
        let mut status = CleanupStatus {
            target_branch: None,
            target_head: None,
            merged: None,
            blocked_reason: None,
            recoverable: false,
            discarded_paths: Vec::new(),
            content_merged: false,
            missing: Path::new(&entries[index].path)
                .try_exists()
                .is_ok_and(|exists| !exists),
        };
        match &target {
            Ok((branch, head)) => {
                status.target_branch = Some(branch.clone());
                status.target_head = Some(head.clone());
                match repo::output(
                    &repo,
                    &["merge-base", "--is-ancestor", &entries[index].head, head],
                    Inspection,
                ) {
                    Ok(result) if result.status.success() => status.merged = Some(true),
                    Ok(result) if result.status.code() == Some(1) => {
                        status.merged = Some(false);
                        status.blocked_reason = Some(format!("Commits are not merged into {branch}; squash/rebase merges need manual review."));
                    }
                    _ => status.blocked_reason = Some("Could not verify commit ancestry.".into()),
                }
            }
            Err(error) => status.blocked_reason = Some(error.clone()),
        }
        match hard_block(&repo, &entries, index, runs) {
            Err(reason) => status.blocked_reason = Some(reason),
            Ok(()) => match canonical(&entries[index].path)
                .and_then(|path| local_content(&path, original.as_deref()))
            {
                Ok(content) => {
                    status.discarded_paths = content.discarded_paths;
                    if let Some(name) = content.preserved_path {
                        status.blocked_reason = Some(format!(
                            "Ignored content holds secrets or local data: {name}. Move it out before cleanup or archiving; ignored files are not archived."
                        ));
                    } else if content.changes {
                        status.blocked_reason = Some(
                            "Uncommitted changes or untracked files — archive & remove, or preserve them before cleanup.".into(),
                        );
                        status.recoverable = true;
                    } else if status.merged == Some(false) {
                        status.recoverable = true;
                    }
                }
                Err(reason) => status.blocked_reason = Some(reason),
            },
        }
        if status.recoverable {
            if let Some(head) = status.target_head.as_deref() {
                match content_in_target(
                    Path::new(&entries[index].path),
                    &entries[index].head,
                    head,
                    prepared_in(&entries[index].path, runs),
                ) {
                    Ok(true) => {
                        status.content_merged = true;
                        status.blocked_reason = None;
                        status.recoverable = false;
                    }
                    Ok(false) => {}
                    Err(reason) => {
                        status.blocked_reason = Some(reason);
                        status.recoverable = false;
                    }
                }
            }
        }
        entries[index].cleanup = Some(status);
    }
    Ok(entries)
}

#[allow(clippy::too_many_arguments)]
pub(super) fn remove(
    repo_path: &str,
    worktree_path: &str,
    target_branch: &str,
    expected_head: &str,
    expected_target_head: &str,
    runs: &[TaskRun],
    delete_branch: bool,
    expected_branch: Option<&str>,
) -> Result<(), String> {
    remove_with(
        repo_path,
        worktree_path,
        target_branch,
        expected_head,
        expected_target_head,
        runs,
        delete_branch,
        expected_branch,
        false,
    )
}

/// [`remove`], and with `unattended` also refusing a worktree that holds [`local_files`]: no one
/// reviews the ignored paths an automatic removal deletes.
#[allow(clippy::too_many_arguments)]
pub(super) fn remove_with(
    repo_path: &str,
    worktree_path: &str,
    target_branch: &str,
    expected_head: &str,
    expected_target_head: &str,
    runs: &[TaskRun],
    delete_branch: bool,
    expected_branch: Option<&str>,
    unattended: bool,
) -> Result<(), String> {
    let entries = inspect_entries(repo_path, Some(target_branch), runs, Some(worktree_path))?;
    let wt = entries
        .iter()
        .find(|wt| wt.path == worktree_path)
        .ok_or("Worktree is no longer registered. Refresh the list.")?;
    let status = wt.cleanup.as_ref().ok_or("Refresh the worktree status.")?;
    if expected_branch.is_some_and(|branch| branch != wt.branch)
        || wt.head != expected_head
        || status.target_head.as_deref() != Some(expected_target_head)
    {
        return Err(
            "The worktree or target branch changed. Refresh and review its status again.".into(),
        );
    }
    if let Some(reason) = &status.blocked_reason {
        return Err(reason.clone());
    }
    if status.merged != Some(true) && !status.content_merged {
        return Err("All commits must be merged before cleanup.".into());
    }
    if repo::git_exact(Path::new(worktree_path), &["rev-parse", "HEAD"], Inspection)?.trim()
        != expected_head
        || target(Path::new(repo_path), Some(target_branch))?.1 != expected_target_head
    {
        return Err(
            "The worktree or target branch changed. Refresh and review its status again.".into(),
        );
    }
    let root = canonical(worktree_path)?;
    let original = checkout(&entries);
    let mut budget = 200_000usize;
    if unattended {
        let mut scan = UNATTENDED_SCAN;
        let found = local_files(
            &root,
            &status.discarded_paths,
            original.as_deref(),
            &mut scan,
        )?;
        if !found.is_empty() {
            return Err(local_files_reason(&found));
        }
    }
    for discarded in &status.discarded_paths {
        let path = ignored_location(&root, discarded)
            .filter(|path| path.starts_with(&root) && path != &root)
            .ok_or("Ignored path changed. Refresh before cleanup.")?;
        if unattended {
            let mut scan = UNATTENDED_SCAN;
            let found = local_files(
                &root,
                std::slice::from_ref(discarded),
                original.as_deref(),
                &mut scan,
            )?;
            if !found.is_empty() {
                return Err(local_files_reason(&found));
            }
        }
        // An unchanged copy of a checkout file may have been edited since the inspection, which
        // can take seconds, so the content is checked again right before it goes.
        if let Some(found) = preserved_content(&root, &path, &mut budget, original.as_deref())? {
            return Err(format!(
                "Ignored content now holds secrets or local data: {found}. Refresh before cleanup."
            ));
        }
        let metadata = match std::fs::symlink_metadata(&path) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.to_string()),
        };
        // A link is unlinked, never followed, so its target keeps its content.
        let removed = if is_link(&metadata) {
            std::fs::remove_file(&path).or_else(|_| std::fs::remove_dir(&path))
        } else if metadata.is_dir() {
            std::fs::remove_dir_all(&path)
        } else {
            std::fs::remove_file(&path)
        };
        removed.map_err(|e| format!("Cannot remove ignored path {}: {e}. Close terminals, development servers or file viewers using this folder, then retry. Other worktrees can still be cleaned.", path.display()))?;
    }
    // Recheck after potentially slow dependency removal, before permitting dirty removal.
    let checked = inspect_entries(repo_path, Some(target_branch), runs, Some(worktree_path))?;
    let now = checked
        .iter()
        .find(|entry| entry.path == worktree_path)
        .ok_or("Worktree registration changed.")?;
    if now.head != expected_head
        || now.branch != wt.branch
        || now.cleanup.as_ref().is_none_or(|s| {
            s.blocked_reason.is_some() || s.target_head.as_deref() != Some(expected_target_head)
        })
    {
        return Err("Worktree changed during cleanup. Refresh before retrying.".into());
    }
    let args = if status.content_merged {
        vec!["worktree", "remove", "--force", "--", worktree_path]
    } else {
        vec!["worktree", "remove", "--", worktree_path]
    };
    ensure_released(worktree_path)?;
    let tasks = super::tasks::rewind::tasks_using(&root, runs);
    let simulator = super::simulators::workspace_identity(worktree_path);
    repo::git_exact(Path::new(repo_path), &args, Inspection).map_err(|e| format!("Could not finish removing {worktree_path}: {e}. Close processes using this folder and refresh. If Git already removed its registration, inspect the remaining folder manually; no unverified files will be deleted."))?;
    super::tasks::rewind::forget_refs(Path::new(repo_path), &tasks, runs, None);
    super::simulators::release(simulator);
    if delete_branch && !wt.branch.is_empty() {
        delete_merged_branch(
            repo_path,
            &wt.branch,
            expected_head,
            target_branch,
            expected_target_head,
        )?;
    }
    Ok(())
}

pub(super) fn delete_merged_branch(
    repo: &str,
    branch: &str,
    head: &str,
    target_branch: &str,
    target_head: &str,
) -> Result<(), String> {
    if ["main", "master", target_branch].contains(&branch)
        || list_worktrees(repo)?
            .iter()
            .any(|entry| entry.branch == branch)
    {
        return Err(
            "Worktree removed; branch kept because it is protected or checked out elsewhere."
                .into(),
        );
    }
    use std::io::Write;
    let mut child = repo::command(Path::new(repo), &["update-ref", "--stdin"], Inspection)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let input = format!("start\nverify refs/heads/{target_branch} {target_head}\ndelete refs/heads/{branch} {head}\nprepare\ncommit\n");
    child
        .stdin
        .take()
        .ok_or("Cannot open Git input.")?
        .write_all(input.as_bytes())
        .map_err(|e| e.to_string())?;
    let output = child.wait_with_output().map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("Worktree removed; branch kept because its reference or the target changed. Refresh before removing the branch.".into());
    }
    let _ = repo::git_exact(
        Path::new(repo),
        &[
            "config",
            "--local",
            "--remove-section",
            &format!("branch.{branch}"),
        ],
        Inspection,
    );
    Ok(())
}

fn sanitize_component(value: &str) -> String {
    let cleaned: String = value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches(['-', '.']);
    if trimmed.is_empty() {
        "worktree".into()
    } else {
        trimmed.chars().take(60).collect()
    }
}

fn abandon(dir: &Path, why: &str) -> String {
    let _ = std::fs::remove_dir_all(dir);
    format!("Archive stopped: {why}. Move this worktree's files out manually, then use Clean up.")
}

/// Save a soft-blocked worktree's recoverable content (commit history as a git
/// bundle, uncommitted tracked changes as a patch, untracked non-ignored files as
/// copies, plus a manifest) under `<repo>/.worktrees/.archive/`, then force-remove
/// the worktree and delete its `jackalope/` branch. Returns the archive path.
fn archive(
    repo_path: &str,
    worktree_path: &str,
    target_branch: &str,
    expected_head: &str,
    expected_target_head: &str,
    runs: &[TaskRun],
) -> Result<String, String> {
    let entries = inspect_entries(repo_path, Some(target_branch), runs, Some(worktree_path))?;
    let wt = entries
        .iter()
        .find(|wt| wt.path == worktree_path)
        .ok_or("Worktree is no longer registered. Refresh the list.")?;
    let status = wt.cleanup.as_ref().ok_or("Refresh the worktree status.")?;
    if wt.head != expected_head || status.target_head.as_deref() != Some(expected_target_head) {
        return Err(
            "The worktree or target branch changed. Refresh and review its status again.".into(),
        );
    }
    if !status.recoverable {
        return Err(status.blocked_reason.clone().unwrap_or_else(|| {
            "Nothing to archive here — use Clean up for a merged, clean worktree.".into()
        }));
    }
    // Confirm the raw paths still resolve to what Git registered, then keep using
    // the raw forms for the bundle output: on Windows `canonical` still yields a `\\?\`
    // verbatim path, which Git rejects, when the plain form would be too long.
    let repo = Path::new(repo_path);
    let path = Path::new(worktree_path);
    if canonical(worktree_path)?
        != canonical(repo::git_exact(path, &["rev-parse", "--show-toplevel"], Inspection)?.trim())?
    {
        return Err("The worktree folder moved. Refresh the list.".into());
    }
    if repo::git_exact(path, &["rev-parse", "HEAD"], Inspection)?.trim() != expected_head {
        return Err("The worktree changed. Refresh and review its status again.".into());
    }
    ensure_released(worktree_path)?;
    let branch = wt.branch.clone();

    let label = sanitize_component(if branch.is_empty() {
        &expected_head[..expected_head.len().min(12)]
    } else {
        &branch
    });
    let stamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
    let archive_parent = repo.join(".worktrees").join(".archive");
    let archive_root = archive_parent.join(format!("{label}-{stamp}"));
    if archive_root.exists() {
        return Err("An archive with this name already exists; retry in a moment.".into());
    }
    std::fs::create_dir_all(&archive_root).map_err(|e| e.to_string())?;
    // Keep the archive folder out of the parent repository's status.
    if let Ok(exclude) = repo::git_exact(
        repo,
        &[
            "rev-parse",
            "--path-format=absolute",
            "--git-path",
            "info/exclude",
        ],
        Inspection,
    ) {
        if let Ok(existing) = std::fs::read_to_string(exclude.trim()) {
            if !existing.contains("/.worktrees/.archive/") {
                if let Ok(mut file) = std::fs::OpenOptions::new()
                    .append(true)
                    .open(exclude.trim())
                {
                    let _ = std::io::Write::write_all(&mut file, b"\n/.worktrees/.archive/\n");
                }
            }
        }
    }

    // Commit history: a thin bundle relative to the target when known, otherwise
    // the full history reachable from HEAD.
    let bundle = archive_root.join("branch.bundle");
    let bundle_str = bundle.to_str().ok_or("Invalid archive path")?;
    let thin = (!expected_target_head.is_empty())
        && repo::command(
            path,
            &[
                "bundle",
                "create",
                bundle_str,
                &format!("^{expected_target_head}"),
                "HEAD",
            ],
            Inspection,
        )
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false);
    if !thin {
        if let Err(error) =
            repo::git_exact(path, &["bundle", "create", bundle_str, "HEAD"], Inspection)
        {
            return Err(abandon(
                &archive_root,
                &format!("could not bundle commits: {error}"),
            ));
        }
    }
    let bundle_bytes = std::fs::metadata(&bundle).map(|m| m.len()).unwrap_or(0);
    if bundle_bytes == 0 {
        return Err(abandon(&archive_root, "the commit bundle was not written"));
    }
    if bundle_bytes > ARCHIVE_MAX_BYTES {
        return Err(abandon(
            &archive_root,
            "the commit history is larger than 512 MB",
        ));
    }
    repo::git_exact(path, &["bundle", "verify", bundle_str], Inspection).map_err(|error| {
        abandon(
            &archive_root,
            &format!("bundle verification failed: {error}"),
        )
    })?;

    // Uncommitted tracked changes.
    let diff = repo::output(path, &["diff", "--binary", "HEAD"], Inspection)?;
    if !diff.status.success() {
        return Err(abandon(
            &archive_root,
            "could not capture uncommitted changes",
        ));
    }
    std::fs::write(archive_root.join("uncommitted.patch"), &diff.stdout)
        .map_err(|e| e.to_string())?;

    // Untracked, non-ignored files.
    let mut copied: Vec<String> = Vec::new();
    let mut bytes = bundle_bytes;
    for name in
        repo::untracked_paths(path, Inspection).map_err(|error| abandon(&archive_root, &error))?
    {
        if copied.len() >= ARCHIVE_MAX_FILES {
            return Err(abandon(&archive_root, "there are too many untracked files"));
        }
        let src = path.join(&name);
        let meta = match std::fs::symlink_metadata(&src) {
            Ok(meta) => meta,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => {
                return Err(abandon(
                    &archive_root,
                    &format!("could not read {}: {error}", name.display()),
                ));
            }
        };
        if !meta.is_file() {
            continue;
        }
        bytes = bytes.saturating_add(meta.len());
        if bytes > ARCHIVE_MAX_BYTES {
            return Err(abandon(
                &archive_root,
                "the untracked content is larger than 512 MB",
            ));
        }
        let dest = archive_root.join("untracked").join(&name);
        if let Some(parent) = dest.parent() {
            std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        std::fs::copy(&src, &dest).map_err(|e| e.to_string())?;
        copied.push(name.to_string_lossy().into_owned());
    }

    let manifest = serde_json::json!({
        "format": "jackalope-worktree-archive", "version": 1,
        "archivedAt": chrono::Utc::now().to_rfc3339(),
        "repository": repo.to_string_lossy(),
        "worktreePath": path.to_string_lossy(),
        "branch": branch,
        "head": expected_head,
        "targetBranch": target_branch,
        "targetHead": expected_target_head,
        "bundle": "branch.bundle",
        "bundleIsThin": thin,
        "uncommittedPatch": "uncommitted.patch",
        "untrackedFiles": copied,
        "ignoredFilesArchived": false,
    });
    std::fs::write(
        archive_root.join("manifest.json"),
        serde_json::to_vec_pretty(&manifest).map_err(|e| e.to_string())?,
    )
    .map_err(|e| e.to_string())?;

    let original = checkout(&entries);
    if let Some(name) = local_content(path, original.as_deref())?.preserved_path {
        return Err(abandon(
            &archive_root,
            &format!("local ignored content appeared: {name}"),
        ));
    }
    // Nothing else can be recovered from disk now — take the worktree down.
    let tasks = super::tasks::rewind::tasks_using(path, runs);
    let simulator = super::simulators::workspace_identity(worktree_path);
    repo::git_exact(
        repo,
        &["worktree", "remove", "--force", "--", worktree_path],
        Inspection,
    )?;
    super::tasks::rewind::forget_refs(repo, &tasks, runs, Some(&archive_root));
    super::simulators::release(simulator);
    if branch.starts_with("jackalope/") {
        let _ = repo::git_exact(repo, &["branch", "-D", &branch], Inspection);
    }
    Ok(archive_root.to_string_lossy().into_owned())
}

/// The `.worktrees/` folders Git does not register. `.archive` and other
/// dot-folders are Jackalope's own storage and are never listed.
fn orphans(repo_path: &str, runs: &[TaskRun]) -> Result<Vec<OrphanFolder>, String> {
    let repo = canonical(repo_path)?;
    let parent = repo.join(".worktrees");
    if !parent.is_dir() {
        return Ok(Vec::new());
    }
    let parent = canonical(&parent.to_string_lossy())?;
    if !parent.starts_with(&repo) {
        return Err("The .worktrees directory resolves outside this project.".into());
    }
    let registered: Vec<PathBuf> = list_worktrees(repo_path)?
        .iter()
        .filter_map(|entry| canonical(&entry.path).ok())
        .collect();
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&parent).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let metadata = std::fs::symlink_metadata(entry.path()).map_err(|e| e.to_string())?;
        if !metadata.is_dir() || is_link(&metadata) {
            continue;
        }
        let Ok(path) = canonical(&entry.path().to_string_lossy()) else {
            continue;
        };
        if path.parent() != Some(parent.as_path())
            || registered.iter().any(|other| other.starts_with(&path))
            || repo.starts_with(&path)
        {
            continue;
        }
        let mut blocked = if path.join(".git").exists() {
            Some("Still a Git checkout, so it is kept. Inspect and remove it with Git.".to_string())
        } else {
            super::previews::ensure_idle(&entry.path().to_string_lossy())
                .and_then(|()| super::verification::ensure_idle(&entry.path().to_string_lossy()))
                .err()
        };
        for run in runs.iter().filter(|run| run.status.is_live()) {
            let workspace = task_workspace(Path::new(&run.workspace))?;
            if workspace.starts_with(&path) || path.starts_with(&workspace) {
                blocked = Some("In use by an active or interrupted task.".to_string());
            }
        }
        if blocked.is_none() {
            let mut budget = 200_000usize;
            blocked = preserved_content(&parent, &path, &mut budget, None)?
                .map(|found| format!("Holds secrets or local data: {found}. Move it out first."));
        }
        found.push(OrphanFolder {
            name,
            entries: std::fs::read_dir(&path)
                .map_err(|e| e.to_string())?
                .filter(|entry| entry.is_ok())
                .count(),
            path: entry.path().to_string_lossy().into_owned(),
            blocked_reason: blocked,
        });
    }
    found.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(found)
}

/// Delete one leftover `.worktrees/` folder after re-checking it is still a
/// leftover. Nothing Git registers, and nothing holding secrets, is touched.
fn remove_orphan(repo_path: &str, folder_path: &str, runs: &[TaskRun]) -> Result<(), String> {
    let target = canonical(folder_path)?;
    let folder = orphans(repo_path, runs)?
        .into_iter()
        .find(|orphan| canonical(&orphan.path).is_ok_and(|path| path == target))
        .ok_or("This folder is no longer a leftover worktree folder. Refresh the list.")?;
    if let Some(reason) = folder.blocked_reason {
        return Err(reason);
    }
    super::simulators::ensure_idle(folder_path)?;
    let simulator = super::simulators::workspace_identity(folder_path);
    std::fs::remove_dir_all(&target).map_err(|e| format!("Cannot remove {}: {e}. Close terminals, development servers or file viewers using this folder, then retry.", target.display()))?;
    super::simulators::release(simulator);
    Ok(())
}

/// Drop Git's registration for worktrees whose folder is already gone.
fn prune(repo_path: &str) -> Result<usize, String> {
    let before = list_worktrees(repo_path)?.len();
    repo::git_exact(
        &canonical(repo_path)?,
        &["worktree", "prune", "--expire=now"],
        Inspection,
    )?;
    Ok(before.saturating_sub(list_worktrees(repo_path)?.len()))
}

macro_rules! tauri_commands {
    ($next:ident $finish:ident [$($done:tt)*] $($rest:tt)*) => {
        $next!($finish [$($done)*
            commands::worktree_cleanup::git_cleanup_worktree,
            commands::worktree_cleanup::git_archive_worktree,
            commands::worktree_cleanup::git_prune_worktrees,
            commands::worktree_cleanup::git_list_worktree_orphans,
            commands::worktree_cleanup::git_remove_worktree_orphan,
            commands::worktree_cleanup::retention::worktree_retention_run,
            commands::worktree_cleanup::retention::worktree_retention_log,
        ] $($rest)*)
    };
}
pub(crate) use tauri_commands;

#[tauri::command]
pub async fn git_prune_worktrees(repo_path: String) -> Result<usize, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = super::integration::execution_guard()?;
        prune(&repo_path)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn git_list_worktree_orphans(
    repo_path: String,
    state: State<'_, TaskRuntime>,
) -> Result<Vec<OrphanFolder>, String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let runs = runtime.integration_runs()?;
        orphans(&repo_path, &runs)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn git_remove_worktree_orphan(
    repo_path: String,
    folder_path: String,
    state: State<'_, TaskRuntime>,
) -> Result<(), String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = super::integration::execution_guard()?;
        let runs = runtime.integration_runs()?;
        remove_orphan(&repo_path, &folder_path, &runs)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn git_archive_worktree(
    repo_path: String,
    worktree_path: String,
    target_branch: String,
    expected_head: String,
    expected_target_head: String,
    state: State<'_, TaskRuntime>,
) -> Result<String, String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = super::integration::execution_guard()?;
        let runs = runtime.integration_runs()?;
        if runs.iter().any(|run| run.persistence_error.is_some()) {
            return Err("Save pending task history before archiving worktrees.".into());
        }
        release(&runtime, &repo_path, &worktree_path);
        archive(
            &repo_path,
            &worktree_path,
            &target_branch,
            &expected_head,
            &expected_target_head,
            &runs,
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn git_cleanup_worktree(
    repo_path: String,
    worktree_path: String,
    target_branch: String,
    expected_head: String,
    expected_target_head: String,
    delete_branch: Option<bool>,
    expected_branch: Option<String>,
    state: State<'_, TaskRuntime>,
) -> Result<(), String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = super::integration::execution_guard()?;
        let runs = runtime.integration_runs()?;
        if runs.iter().any(|run| run.persistence_error.is_some()) {
            return Err("Save pending task history before cleaning up worktrees.".into());
        }
        release(&runtime, &repo_path, &worktree_path);
        remove(
            &repo_path,
            &worktree_path,
            &target_branch,
            &expected_head,
            &expected_target_head,
            &runs,
            delete_branch.unwrap_or(false),
            expected_branch.as_deref(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    struct Fixture {
        root: PathBuf,
        repo: PathBuf,
        worktree: PathBuf,
    }
    impl Fixture {
        fn new(branch: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("jackalope-cleanup-{}", uuid::Uuid::new_v4()));
            let repo = root.join("project");
            let worktree = root.join("finished work");
            fs::create_dir_all(&repo).unwrap();
            repo::git_exact(&repo, &["init", "--initial-branch", branch], Inspection).unwrap();
            repo::git_exact(&repo, &["config", "user.name", "Cleanup Test"], Inspection).unwrap();
            repo::git_exact(
                &repo,
                &["config", "user.email", "cleanup@example.test"],
                Inspection,
            )
            .unwrap();
            fs::write(repo.join("file.txt"), "initial\n").unwrap();
            fs::write(repo.join(".gitignore"), ".env\nignored/\n").unwrap();
            repo::git_exact(&repo, &["add", "."], Inspection).unwrap();
            repo::git_exact(&repo, &["commit", "-m", "fixture"], Inspection).unwrap();
            repo::git_exact(
                &repo,
                &[
                    "worktree",
                    "add",
                    "-b",
                    "feature",
                    worktree.to_str().unwrap(),
                ],
                Inspection,
            )
            .unwrap();
            Self {
                root,
                repo,
                worktree,
            }
        }
        fn entries(&self, runs: &[TaskRun]) -> Vec<WorktreeEntry> {
            inspect(self.repo.to_str().unwrap(), None, runs).unwrap()
        }
        fn entry(&self) -> WorktreeEntry {
            self.entries(&[]).remove(1)
        }
        fn remove(&self, entry: &WorktreeEntry, runs: &[TaskRun]) -> Result<(), String> {
            let status = entry.cleanup.as_ref().unwrap();
            remove(
                self.repo.to_str().unwrap(),
                &entry.path,
                status.target_branch.as_deref().unwrap_or("main"),
                &entry.head,
                status.target_head.as_deref().unwrap_or(""),
                runs,
                false,
                Some(&entry.branch),
            )
        }
        fn commit(&self, path: &Path, text: &str) {
            fs::write(path.join("file.txt"), text).unwrap();
            repo::git_exact(path, &["add", "."], Inspection).unwrap();
            repo::git_exact(path, &["commit", "-m", "change"], Inspection).unwrap();
        }
        fn run(&self, status: &str) -> TaskRun {
            serde_json::from_value(serde_json::json!({
                "id":"run-fixture", "taskId":"task-fixture", "projectId":"fixture", "projectName":"Fixture", "projectPath":self.repo,
                "workspace":self.worktree, "branch":"feature", "baseHead":"", "agent":"codex", "account":"test", "model":null,
                "prompt":"test", "status":status, "startedAt":"2026-09-06T00:00:00Z", "endedAt":null, "sessionId":null,
                "result":"", "activity":[], "error":null, "persistenceError":null, "exitCode":null,
                "usage":{"input":0,"output":0,"cacheRead":0,"cacheWrite":0,"reported":false,"estimatedCostUsd":null}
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
                    .starts_with("jackalope-cleanup-")
            {
                let _ = fs::remove_dir_all(&self.root);
            }
        }
    }

    #[test]
    fn untouched_setup_output_does_not_keep_a_merged_worktree() {
        use crate::commands::tasks::prepared_files;
        let f = Fixture::new("main");
        let base = repo::git(&f.repo, &["rev-parse", "HEAD"], Inspection).unwrap();
        let scratch = f.root.join("scratch");
        let lockfile = f.worktree.join("package-lock.json");
        let installed = "{\"lockfileVersion\": 3}\n";
        let before = prepared_files::tree(&f.worktree, &scratch).unwrap();
        fs::write(&lockfile, installed).unwrap();
        let mut run = f.run("review");
        run.base_head = base.clone();
        run.prepared_files =
            prepared_files::capture(&f.worktree, &base, &before, &[], &scratch).unwrap();
        assert_eq!(run.prepared_files.len(), 1);
        fs::write(f.worktree.join("file.txt"), "merged\n").unwrap();
        repo::git_exact(&f.worktree, &["add", "file.txt"], Inspection).unwrap();
        repo::git_exact(&f.worktree, &["commit", "-m", "change"], Inspection).unwrap();
        repo::git_exact(&f.repo, &["merge", "--ff-only", "feature"], Inspection).unwrap();

        // Without the attempt's record the lockfile is content main does not have.
        assert!(f
            .entry()
            .cleanup
            .unwrap()
            .blocked_reason
            .unwrap()
            .contains("untracked files"));
        let runs = [run];
        let status = f.entries(&runs).remove(1).cleanup.unwrap();
        assert_eq!(status.blocked_reason, None);
        assert!(status.content_merged);

        // Once edited it is someone's work again and keeps the worktree.
        fs::write(&lockfile, "{\"edited\": true}\n").unwrap();
        assert!(f
            .entries(&runs)
            .remove(1)
            .cleanup
            .unwrap()
            .blocked_reason
            .is_some());
        fs::write(&lockfile, installed).unwrap();
        f.remove(&f.entries(&runs).remove(1), &runs).unwrap();
        assert!(!f.worktree.exists());
    }

    #[cfg(windows)]
    #[test]
    fn a_worktree_a_process_still_runs_in_stays_registered_until_it_exits() {
        let f = Fixture::new("main");
        f.commit(&f.worktree, "merged\n");
        repo::git_exact(&f.repo, &["merge", "--ff-only", "feature"], Inspection).unwrap();
        let entry = f.entries(&[]).remove(1);
        assert!(!held(&f.worktree));
        let mut child = std::process::Command::new("ping")
            .args(["-n", "60", "127.0.0.1"])
            .current_dir(&f.worktree)
            .stdout(std::process::Stdio::null())
            .spawn()
            .unwrap();
        // The child opens its working directory a moment after it is created.
        let started = std::time::Instant::now();
        while !held(&f.worktree) && started.elapsed() < std::time::Duration::from_secs(5) {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(held(&f.worktree));
        let error = f.remove(&entry, &[]).unwrap_err();
        assert!(error.contains("still using this folder"), "{error}");
        assert!(f.worktree.join("file.txt").exists());
        assert_eq!(f.entries(&[]).len(), 2, "the worktree is still registered");
        child.kill().unwrap();
        child.wait().unwrap();
        f.remove(&entry, &[]).unwrap();
        assert!(!f.worktree.exists());
    }

    #[test]
    fn merged_main_and_master_cleanup_keeps_branch_and_primary() {
        for branch in ["main", "master"] {
            let f = Fixture::new(branch);
            f.commit(&f.worktree, "merged\n");
            repo::git_exact(&f.repo, &["merge", "--ff-only", "feature"], Inspection).unwrap();
            let entries = f.entries(&[]);
            assert!(entries[0]
                .cleanup
                .as_ref()
                .unwrap()
                .blocked_reason
                .as_ref()
                .unwrap()
                .contains("Primary"));
            assert!(f.remove(&entries[0], &[]).is_err());
            let wt = &entries[1];
            assert_eq!(wt.cleanup.as_ref().unwrap().merged, Some(true));
            assert_eq!(wt.cleanup.as_ref().unwrap().blocked_reason, None);
            f.remove(wt, &[]).unwrap();
            assert!(!f.worktree.exists());
            assert!(f.repo.exists());
            repo::git_exact(
                &f.repo,
                &["show-ref", "--verify", "refs/heads/feature"],
                Inspection,
            )
            .unwrap();
            assert_eq!(f.entries(&[]).len(), 1);
        }
    }

    #[test]
    fn copied_uncommitted_work_is_ready_but_new_staged_content_is_kept() {
        let f = Fixture::new("main");
        fs::write(f.worktree.join("file.txt"), "integrated\n").unwrap();
        fs::write(f.worktree.join("new.txt"), "new file\n").unwrap();
        fs::write(f.repo.join("new.txt"), "new file\n").unwrap();
        f.commit(&f.repo, "integrated\n");
        let entry = f.entry();
        assert!(entry.cleanup.as_ref().unwrap().content_merged);
        assert!(entry.cleanup.as_ref().unwrap().blocked_reason.is_none());
        fs::write(f.worktree.join("file.txt"), "staged unique\n").unwrap();
        repo::git_exact(&f.worktree, &["add", "file.txt"], Inspection).unwrap();
        fs::write(f.worktree.join("file.txt"), "integrated\n").unwrap();
        assert!(!f.entry().cleanup.as_ref().unwrap().content_merged);
        assert!(f.remove(&entry, &[]).is_err());
        assert_eq!(
            repo::git_exact(&f.worktree, &["show", ":file.txt"], Inspection)
                .unwrap()
                .trim(),
            "staged unique"
        );
    }

    #[test]
    fn branch_switch_at_the_same_commit_invalidates_cleanup() {
        let f = Fixture::new("main");
        let entry = f.entry();
        repo::git_exact(
            &f.worktree,
            &["checkout", "-b", "different-work"],
            Inspection,
        )
        .unwrap();
        assert!(f.remove(&entry, &[]).unwrap_err().contains("changed"));
        assert!(f.worktree.exists());
    }

    #[test]
    fn cleanup_can_remove_the_matching_local_branch() {
        let f = Fixture::new("master");
        let entry = f.entry();
        remove(
            f.repo.to_str().unwrap(),
            &entry.path,
            "master",
            &entry.head,
            entry
                .cleanup
                .as_ref()
                .unwrap()
                .target_head
                .as_deref()
                .unwrap(),
            &[],
            true,
            Some(&entry.branch),
        )
        .unwrap();
        assert!(repo::git_exact(
            &f.repo,
            &["show-ref", "--verify", "refs/heads/feature"],
            Inspection
        )
        .is_err());
        assert!(repo::git_exact(
            &f.repo,
            &["show-ref", "--verify", "refs/heads/master"],
            Inspection
        )
        .is_ok());
    }

    #[test]
    fn unmerged_commits_are_kept_and_exact_squash_content_is_detected() {
        let f = Fixture::new("main");
        f.commit(&f.worktree, "unmerged\n");
        assert_eq!(f.entry().cleanup.as_ref().unwrap().merged, Some(false));
        assert!(f.remove(&f.entry(), &[]).is_err());
        f.commit(&f.repo, "unmerged\n");
        repo::git_exact(
            &f.repo,
            &["commit", "--amend", "-m", "squash merge"],
            Inspection,
        )
        .unwrap();
        assert!(f.entry().cleanup.as_ref().unwrap().content_merged);
        f.remove(&f.entry(), &[]).unwrap();
        assert!(!f.worktree.exists());
    }

    #[test]
    fn merged_ignored_output_is_removed_without_force_and_branches_are_kept() {
        let f = Fixture::new("main");
        fs::write(
            f.worktree.join(".gitignore"),
            "node_modules/\ndist/\ntarget/\n",
        )
        .unwrap();
        fs::write(f.worktree.join("package.json"), "{}").unwrap();
        fs::write(f.worktree.join("Cargo.toml"), "[workspace]\n").unwrap();
        f.commit(&f.worktree, "configured project\n");
        repo::git_exact(&f.repo, &["merge", "--ff-only", "feature"], Inspection).unwrap();
        for folder in ["node_modules", "dist", "target"] {
            fs::create_dir_all(f.worktree.join(folder)).unwrap();
            fs::write(f.worktree.join(folder).join("generated.js"), "generated").unwrap();
        }
        let entry = f.entry();
        let status = entry.cleanup.as_ref().unwrap();
        assert!(status.blocked_reason.is_none());
        assert_eq!(status.discarded_paths.len(), 3);
        assert!(!status.recoverable);
        f.remove(&entry, &[]).unwrap();
        assert!(!f.worktree.exists());
        repo::git_exact(
            &f.repo,
            &["show-ref", "--verify", "refs/heads/feature"],
            Inspection,
        )
        .unwrap();
    }

    #[test]
    fn ignored_secrets_and_local_data_cannot_be_cleaned_or_archived() {
        for name in [
            ".env",
            "dist/.env.local",
            "dist/state.sqlite",
            "ignored/keys/id.pem",
            "ignored/keys/id_ed25519",
            "ignored/infra/terraform.tfstate",
            "ignored/infra/prod.tfvars",
            "dist/prod.env",
            "dist/analytics.duckdb",
            "dist/secrets.json",
        ] {
            let f = Fixture::new("main");
            fs::write(f.worktree.join(".gitignore"), ".env\nignored/\ndist/\n").unwrap();
            fs::write(f.worktree.join("package.json"), "{}").unwrap();
            f.commit(&f.worktree, "configured project\n");
            repo::git_exact(&f.repo, &["merge", "--ff-only", "feature"], Inspection).unwrap();
            let before = f.entry();
            let file = f.worktree.join(name);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(&file, "local data").unwrap();
            let entry = f.entry();
            let status = entry.cleanup.as_ref().unwrap();
            assert!(!status.recoverable, "{name}");
            assert!(
                status
                    .blocked_reason
                    .as_ref()
                    .unwrap()
                    .contains("secrets or local data"),
                "{name}"
            );
            assert!(f.remove(&before, &[]).is_err(), "{name}");
            assert!(
                archive(
                    f.repo.to_str().unwrap(),
                    &entry.path,
                    "main",
                    &entry.head,
                    status.target_head.as_deref().unwrap(),
                    &[],
                )
                .is_err(),
                "{name}"
            );
            assert_eq!(fs::read_to_string(file).unwrap(), "local data");
        }
    }

    #[test]
    fn unattended_removal_keeps_local_files_the_clean_up_button_would_list() {
        let f = Fixture::new("main");
        f.commit(&f.worktree, "merged\n");
        repo::git_exact(&f.repo, &["merge", "--ff-only", "feature"], Inspection).unwrap();
        fs::create_dir_all(f.worktree.join("ignored/target/debug")).unwrap();
        fs::write(f.worktree.join("ignored/target/debug/app"), "binary").unwrap();
        let entry = f.entry();
        let status = entry.cleanup.as_ref().unwrap();
        let unattended = |entry: &WorktreeEntry| {
            let status = entry.cleanup.as_ref().unwrap();
            remove_with(
                f.repo.to_str().unwrap(),
                &entry.path,
                "main",
                &entry.head,
                status.target_head.as_deref().unwrap(),
                &[],
                false,
                Some(&entry.branch),
                true,
            )
        };
        let mut budget = UNATTENDED_SCAN;
        let root = canonical(&entry.path).unwrap();
        assert!(
            local_files(&root, &status.discarded_paths, None, &mut budget)
                .unwrap()
                .is_empty()
        );
        fs::write(f.worktree.join("ignored/notes.txt"), "my notes").unwrap();
        let entry = f.entry();
        assert_eq!(
            unattended(&entry).unwrap_err(),
            local_files_reason(&["ignored/…".into()])
        );
        assert_eq!(
            fs::read_to_string(f.worktree.join("ignored/notes.txt")).unwrap(),
            "my notes"
        );
        assert!(f.worktree.join("ignored/target/debug/app").exists());
        assert_eq!(
            local_files_reason(&["a".into(), "b/…".into(), "c".into(), "d".into()]),
            "Kept: has local files (a, b/…, c, …). Move what you need, then remove it with Clean up in Project worktrees."
        );
        f.remove(&entry, &[]).unwrap();
        assert!(
            !f.worktree.exists(),
            "Clean up, which lists the files, still removes it"
        );
    }

    #[test]
    fn unchanged_copies_of_checkout_secrets_are_discarded_but_edited_ones_keep_the_worktree() {
        let f = Fixture::new("main");
        f.commit(&f.worktree, "merged\n");
        repo::git_exact(&f.repo, &["merge", "--ff-only", "feature"], Inspection).unwrap();
        fs::write(f.repo.join(".env"), "TOKEN=checkout").unwrap();
        fs::create_dir_all(f.repo.join("ignored")).unwrap();
        fs::write(f.repo.join("ignored/local.env"), "A=1").unwrap();
        fs::write(f.worktree.join(".env"), "TOKEN=checkout").unwrap();
        fs::create_dir_all(f.worktree.join("ignored")).unwrap();
        fs::write(f.worktree.join("ignored/local.env"), "A=2").unwrap();
        let entry = f.entry();
        let status = entry.cleanup.as_ref().unwrap();
        assert!(
            status
                .blocked_reason
                .as_ref()
                .unwrap()
                .contains("ignored/local.env"),
            "an edited copy is the task's own data: {status:?}"
        );
        fs::write(f.worktree.join("ignored/local.env"), "A=1").unwrap();
        let entry = f.entry();
        let status = entry.cleanup.as_ref().unwrap();
        assert_eq!(status.blocked_reason, None);
        assert!(status.discarded_paths.contains(&".env".to_string()));
        f.remove(&entry, &[]).unwrap();
        assert!(!f.worktree.exists());
        assert_eq!(
            fs::read_to_string(f.repo.join(".env")).unwrap(),
            "TOKEN=checkout"
        );
    }

    #[test]
    fn paths_reach_git_and_messages_in_git_form() {
        // Built with the platform separator, which is `\` on Windows.
        let nested = Path::new("ignored").join("deeper").join("local.env");
        assert_eq!(git_relative(&nested), "ignored/deeper/local.env");
        assert_eq!(
            git_relative(&Path::new(".jackalope").join("prepared.json")),
            PREPARATION_MARKER
        );
        let resolved = canonical(&std::env::temp_dir().to_string_lossy()).unwrap();
        assert!(
            !resolved.to_string_lossy().starts_with(r"\\?\"),
            "Git rejects verbatim paths: {}",
            resolved.display()
        );
    }

    #[test]
    /// Ignored build output, caches and logs are disposable whatever they are
    /// named; only the secret and local-data scan keeps a worktree.
    fn plain_ignored_files_and_folders_are_discarded_on_cleanup() {
        let f = Fixture::new("main");
        fs::write(f.worktree.join(".gitignore"), "ignored/\nout/\n*.log\n").unwrap();
        f.commit(&f.worktree, "ignore output\n");
        repo::git_exact(&f.repo, &["merge", "--ff-only", "feature"], Inspection).unwrap();
        fs::create_dir_all(f.worktree.join("ignored/nested")).unwrap();
        fs::write(f.worktree.join("ignored/nested/keep.txt"), "generated").unwrap();
        // A placeholder template, and a third-party fixture inside a dependency
        // tree, are both regenerable and must not keep the worktree.
        fs::write(f.worktree.join("ignored/.env.example"), "TOKEN=").unwrap();
        for tree in [
            "node_modules/pkg",
            ".venv/lib/site-packages/pkg",
            "Pods/lib",
            "SourcePackages/checkouts/pkg",
        ] {
            let dir = f.worktree.join("ignored").join(tree);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("test.pem"), "fixture").unwrap();
        }
        fs::create_dir(f.worktree.join("out")).unwrap();
        fs::write(f.worktree.join("out/bundle.js"), "generated").unwrap();
        fs::write(f.worktree.join("install.log"), "generated").unwrap();
        // Xcode output under JACKALOPE_DERIVED_DATA, with package checkouts' Git folders and
        // build databases inside, is excluded like the prepared marker and discarded.
        crate::commands::tasks::preparation::exclude_marker(&f.worktree);
        let derived = f.worktree.join(".jackalope/DerivedData");
        fs::create_dir_all(derived.join("SourcePackages/checkouts/pkg/.git")).unwrap();
        fs::create_dir_all(derived.join("Build/Intermediates.noindex/XCBuildData")).unwrap();
        fs::write(
            derived.join("Build/Intermediates.noindex/XCBuildData/build.db"),
            "",
        )
        .unwrap();
        let entry = f.entry();
        let status = entry.cleanup.as_ref().unwrap();
        assert_eq!(status.blocked_reason, None);
        assert!(!status.recoverable);
        assert_eq!(status.discarded_paths.len(), 4);
        f.remove(&entry, &[]).unwrap();
        assert!(!f.worktree.exists());
    }

    #[test]
    fn oversized_untracked_content_is_not_hashed_by_the_content_check() {
        let f = Fixture::new("main");
        fs::write(f.worktree.join("file.txt"), "integrated\n").unwrap();
        f.commit(&f.repo, "integrated\n");
        assert!(f.entry().cleanup.as_ref().unwrap().content_merged);
        fs::create_dir(f.worktree.join("target-agent")).unwrap();
        fs::File::create(f.worktree.join("target-agent/dep-graph.bin"))
            .unwrap()
            .set_len(CONTENT_CHECK_MAX_BYTES + 1)
            .unwrap();
        let objects = || repo::git_exact(&f.repo, &["count-objects"], Inspection).unwrap();
        let before = objects();
        let entry = f.entry();
        let status = entry.cleanup.as_ref().unwrap();
        assert!(!status.content_merged);
        assert!(status.recoverable);
        assert_eq!(objects(), before);
        assert!(f.remove(&entry, &[]).is_err());
        assert!(f.worktree.join("target-agent/dep-graph.bin").exists());
    }

    #[test]
    fn untracked_content_git_does_not_ignore_is_never_discarded() {
        let f = Fixture::new("main");
        fs::create_dir(f.worktree.join("dist")).unwrap();
        fs::write(f.worktree.join("dist/notes.txt"), "keep").unwrap();
        let entry = f.entry();
        let status = entry.cleanup.as_ref().unwrap();
        assert!(status.discarded_paths.is_empty());
        assert!(status.blocked_reason.is_some());
        assert!(f.remove(&entry, &[]).is_err());
        assert!(f.worktree.join("dist/notes.txt").exists());
    }

    #[test]
    fn tracked_edits_inside_generated_folders_still_need_archiving() {
        let f = Fixture::new("main");
        fs::write(f.worktree.join(".gitignore"), "dist/\n").unwrap();
        fs::write(f.worktree.join("package.json"), "{}").unwrap();
        fs::create_dir(f.worktree.join("dist")).unwrap();
        fs::write(f.worktree.join("dist/tracked.js"), "original").unwrap();
        repo::git_exact(
            &f.worktree,
            &["add", "--force", "dist/tracked.js"],
            Inspection,
        )
        .unwrap();
        f.commit(&f.worktree, "configured project\n");
        repo::git_exact(&f.repo, &["merge", "--ff-only", "feature"], Inspection).unwrap();
        fs::write(f.worktree.join("dist/tracked.js"), "local edit").unwrap();
        fs::write(f.worktree.join("dist/generated.js"), "generated").unwrap();
        let entry = f.entry();
        assert!(entry.cleanup.as_ref().unwrap().blocked_reason.is_some());
        assert!(entry.cleanup.as_ref().unwrap().recoverable);
        assert!(f.remove(&entry, &[]).is_err());
        assert_eq!(
            fs::read_to_string(f.worktree.join("dist/tracked.js")).unwrap(),
            "local edit"
        );
    }

    #[test]
    fn dirty_untracked_ignored_and_hidden_index_files_block_even_after_listing() {
        for kind in [
            "unstaged",
            "staged",
            "untracked",
            "ignored",
            "untracked-directory",
            "assume-unchanged",
            "skip-worktree",
        ] {
            let f = Fixture::new("main");
            let before = f.entry();
            match kind {
                "untracked" => fs::write(f.worktree.join("new.txt"), "keep").unwrap(),
                "ignored" => fs::write(f.worktree.join(".env"), "keep").unwrap(),
                "untracked-directory" => {
                    fs::create_dir_all(f.worktree.join("new").join("nested")).unwrap();
                    fs::write(f.worktree.join("new/nested/keep.txt"), "keep").unwrap();
                }
                _ => {
                    fs::write(f.worktree.join("file.txt"), "keep").unwrap();
                    match kind {
                        "staged" => {
                            repo::git_exact(&f.worktree, &["add", "file.txt"], Inspection).unwrap();
                        }
                        "assume-unchanged" => {
                            repo::git_exact(
                                &f.worktree,
                                &["update-index", "--assume-unchanged", "file.txt"],
                                Inspection,
                            )
                            .unwrap();
                        }
                        "skip-worktree" => {
                            repo::git_exact(
                                &f.worktree,
                                &["update-index", "--skip-worktree", "file.txt"],
                                Inspection,
                            )
                            .unwrap();
                        }
                        _ => {}
                    }
                }
            }
            assert!(
                f.entry().cleanup.as_ref().unwrap().blocked_reason.is_some(),
                "{kind}"
            );
            assert!(f.remove(&before, &[]).is_err(), "{kind}");
            assert!(f.worktree.exists());
        }
    }

    #[test]
    fn leftover_worktree_folders_are_listed_and_removed_but_live_ones_are_not() {
        let f = Fixture::new("main");
        let parent = f.repo.join(".worktrees");
        for name in ["leftover", "holds-secrets", "checkout", ".archive"] {
            fs::create_dir_all(parent.join(name)).unwrap();
        }
        fs::write(parent.join("leftover/bundle.js"), "generated").unwrap();
        fs::write(parent.join("holds-secrets/.env"), "TOKEN=1").unwrap();
        fs::create_dir(parent.join("checkout/.git")).unwrap();
        repo::git_exact(
            &f.repo,
            &[
                "worktree",
                "add",
                "-b",
                "live",
                parent.join("live").to_str().unwrap(),
            ],
            Inspection,
        )
        .unwrap();
        let repo = f.repo.to_str().unwrap();
        let found = orphans(repo, &[]).unwrap();
        let names: Vec<&str> = found.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["checkout", "holds-secrets", "leftover"]);
        assert_eq!(found[2].blocked_reason, None);
        assert_eq!(found[2].entries, 1);
        assert!(found[0].blocked_reason.as_ref().unwrap().contains("Git"));
        assert!(found[1]
            .blocked_reason
            .as_ref()
            .unwrap()
            .contains("secrets or local data"));
        for blocked in ["holds-secrets", "checkout"] {
            let path = parent.join(blocked);
            assert!(remove_orphan(repo, path.to_str().unwrap(), &[]).is_err());
            assert!(path.exists());
        }
        assert!(remove_orphan(repo, parent.join("live").to_str().unwrap(), &[]).is_err());
        assert!(parent.join("live").exists());
        remove_orphan(repo, parent.join("leftover").to_str().unwrap(), &[]).unwrap();
        assert!(!parent.join("leftover").exists());
        assert!(parent.join(".archive").exists());
    }

    #[test]
    fn locks_missing_paths_and_foreign_paths_are_kept() {
        let f = Fixture::new("main");
        let before = f.entry();
        repo::git_exact(
            &f.repo,
            &["worktree", "lock", f.worktree.to_str().unwrap()],
            Inspection,
        )
        .unwrap();
        assert!(f.remove(&before, &[]).unwrap_err().contains("Locked"));
        repo::git_exact(
            &f.repo,
            &["worktree", "unlock", f.worktree.to_str().unwrap()],
            Inspection,
        )
        .unwrap();
        let moved = f.root.join("moved");
        fs::rename(&f.worktree, &moved).unwrap();
        assert!(f.remove(&before, &[]).is_err());
        let mut foreign = before;
        foreign.path = moved.to_str().unwrap().into();
        assert!(f.remove(&foreign, &[]).unwrap_err().contains("registered"));
        assert!(moved.exists());
    }

    #[test]
    fn active_and_interrupted_tasks_block_cleanup_but_finished_history_remains() {
        let f = Fixture::new("main");
        let before = f.entry();
        for status in ["starting", "running", "stopping", "interrupted"] {
            assert!(f
                .remove(&before, &[f.run(status)])
                .unwrap_err()
                .contains("active or interrupted"));
        }
        f.remove(&before, &[f.run("review")]).unwrap();
        assert!(!f.worktree.exists());
    }

    #[test]
    fn missing_unrelated_task_workspace_does_not_block_merged_cleanup() {
        let f = Fixture::new("main");
        let mut run = f.run("interrupted");
        run.workspace = f
            .root
            .join("deleted task")
            .join("nested")
            .to_string_lossy()
            .into();
        let entries = f.entries(&[run.clone()]);
        assert_eq!(entries[1].cleanup.as_ref().unwrap().blocked_reason, None);
        f.remove(&entries[1], &[run]).unwrap();
        assert!(!f.worktree.exists());
    }

    #[test]
    fn missing_task_subdirectory_still_protects_its_worktree() {
        let f = Fixture::new("main");
        let mut run = f.run("interrupted");
        run.workspace = f
            .worktree
            .join("deleted subdirectory")
            .to_string_lossy()
            .into();
        assert!(f
            .remove(&f.entry(), &[run])
            .unwrap_err()
            .contains("active or interrupted"));
        assert!(f.worktree.exists());
    }

    #[test]
    fn missing_worktrees_have_actionable_status_and_locked_entries_survive_prune() {
        let f = Fixture::new("main");
        repo::git_exact(
            &f.repo,
            &["worktree", "lock", f.worktree.to_str().unwrap()],
            Inspection,
        )
        .unwrap();
        fs::rename(&f.worktree, f.root.join("moved")).unwrap();
        assert!(f.entry().cleanup.as_ref().unwrap().missing);
        assert_eq!(prune(f.repo.to_str().unwrap()).unwrap(), 0);
        repo::git_exact(
            &f.repo,
            &["worktree", "unlock", f.worktree.to_str().unwrap()],
            Inspection,
        )
        .unwrap();
        let entry = f.entry();
        let status = entry.cleanup.as_ref().unwrap();
        assert!(status.missing);
        assert!(!status.recoverable);
        assert!(status
            .blocked_reason
            .as_ref()
            .unwrap()
            .contains("Remove missing entries"));
        assert!(f.remove(&entry, &[]).is_err());
        assert_eq!(prune(f.repo.to_str().unwrap()).unwrap(), 1);
        assert!(f.root.join("moved").exists());
    }

    #[test]
    fn changed_heads_and_missing_target_refuse_stale_cleanup() {
        let f = Fixture::new("main");
        let before = f.entry();
        f.commit(&f.repo, "target advanced\n");
        assert!(f.remove(&before, &[]).unwrap_err().contains("changed"));
        let before = f.entry();
        repo::git_exact(&f.worktree, &["merge", "--ff-only", "main"], Inspection).unwrap();
        assert!(f.remove(&before, &[]).unwrap_err().contains("changed"));
        repo::git_exact(&f.repo, &["branch", "-m", "trunk"], Inspection).unwrap();
        assert_eq!(f.entry().cleanup.as_ref().unwrap().merged, None);
        assert!(f.remove(&before, &[]).is_err());
    }

    #[test]
    fn detached_worktrees_and_explicit_target_selection() {
        let f = Fixture::new("master");
        repo::git_exact(&f.worktree, &["checkout", "--detach"], Inspection).unwrap();
        repo::git_exact(&f.repo, &["branch", "main"], Inspection).unwrap();
        let wt = f.entry();
        assert!(wt.branch.is_empty());
        assert_eq!(
            wt.cleanup.as_ref().unwrap().target_branch.as_deref(),
            Some("main")
        );
        let explicit = inspect(f.repo.to_str().unwrap(), Some("master"), &[]).unwrap();
        assert_eq!(
            explicit[1]
                .cleanup
                .as_ref()
                .unwrap()
                .target_branch
                .as_deref(),
            Some("master")
        );
        f.remove(&wt, &[]).unwrap();
    }

    #[test]
    fn opened_linked_project_is_never_removed() {
        let f = Fixture::new("main");
        let entries = inspect(f.worktree.to_str().unwrap(), None, &[]).unwrap();
        assert!(entries[1]
            .cleanup
            .as_ref()
            .unwrap()
            .blocked_reason
            .as_ref()
            .unwrap()
            .contains("Current project"));
        assert!(remove(
            f.worktree.to_str().unwrap(),
            &entries[1].path,
            "main",
            &entries[1].head,
            &entries[1].head,
            &[],
            false,
            None,
        )
        .is_err());
    }

    #[test]
    fn archive_saves_recoverable_content_then_force_removes_a_dirty_unmerged_worktree() {
        let f = Fixture::new("main");
        repo::git_exact(
            &f.worktree,
            &["branch", "-m", "jackalope/task-1"],
            Inspection,
        )
        .unwrap();
        fs::write(f.worktree.join(".gitignore"), "node_modules/\n").unwrap();
        fs::write(f.worktree.join("package.json"), "{}").unwrap();
        f.commit(&f.worktree, "branch work\n");
        fs::write(f.worktree.join("file.txt"), "uncommitted edit\n").unwrap();
        fs::write(f.worktree.join("scratch.txt"), "untracked note\n").unwrap();
        fs::create_dir(f.worktree.join("node_modules")).unwrap();
        fs::write(f.worktree.join("node_modules/generated.js"), "generated").unwrap();

        let entry = f.entry();
        let status = entry.cleanup.as_ref().unwrap();
        assert!(status.recoverable);
        assert_eq!(status.merged, Some(false));

        let archived = archive(
            f.repo.to_str().unwrap(),
            &entry.path,
            "main",
            &entry.head,
            status.target_head.as_deref().unwrap(),
            &[],
        )
        .unwrap();
        let dir = PathBuf::from(&archived);

        assert!(!f.worktree.exists());
        assert_eq!(f.entries(&[]).len(), 1);
        assert!(
            repo::git_exact(
                &f.repo,
                &["show-ref", "--verify", "refs/heads/jackalope/task-1"],
                Inspection
            )
            .is_err(),
            "the jackalope branch is deleted (preserved in the bundle)"
        );

        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(dir.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(manifest["format"], "jackalope-worktree-archive");
        assert_eq!(
            manifest["untrackedFiles"],
            serde_json::json!(["scratch.txt"])
        );
        assert!(
            !dir.join("untracked/node_modules").exists(),
            "disposable dependencies stay out"
        );
        assert!(fs::read_to_string(dir.join("untracked/scratch.txt"))
            .unwrap()
            .contains("untracked note"));
        assert!(!fs::read(dir.join("uncommitted.patch")).unwrap().is_empty());

        repo::git_exact(
            &f.repo,
            &[
                "fetch",
                dir.join("branch.bundle").to_str().unwrap(),
                "HEAD:refs/heads/recovered",
            ],
            Inspection,
        )
        .unwrap();
        assert_eq!(
            repo::git_exact(
                &f.repo,
                &["log", "-1", "--format=%s", "recovered"],
                Inspection
            )
            .unwrap()
            .trim(),
            "change"
        );
    }

    /// Points `reference` at the current commit, like a turn checkpoint or rewind snapshot.
    fn hidden_ref(f: &Fixture, reference: &str) {
        let head = repo::git_exact(&f.repo, &["rev-parse", "HEAD"], Inspection).unwrap();
        repo::git_exact(&f.repo, &["update-ref", reference, head.trim()], Inspection).unwrap();
    }

    fn hidden_refs(f: &Fixture) -> Vec<String> {
        repo::git_exact(
            &f.repo,
            &["for-each-ref", "--format=%(refname)", "refs/jackalope"],
            Inspection,
        )
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
    }

    #[test]
    fn cleanup_removes_the_rewind_refs_of_tasks_that_worked_there() {
        let f = Fixture::new("master");
        let run = f.run("reviewed");
        let mut other = f.run("reviewed");
        other.id = "run-other".into();
        other.task_id = "task-other".into();
        other.workspace = f.root.join("still here").to_string_lossy().into_owned();
        fs::create_dir_all(&other.workspace).unwrap();
        for reference in [
            "refs/jackalope/checkpoints/task-fixture/run-fixture",
            "refs/jackalope/rewinds/task-fixture/rewind-1",
            "refs/jackalope/checkpoints/task-other/run-other",
        ] {
            hidden_ref(&f, reference);
        }
        let entry = f.entries(std::slice::from_ref(&run)).remove(1);
        f.remove(&entry, &[run, other]).unwrap();
        assert!(!f.worktree.exists());
        // Another task's refs stay while its workspace exists, and the removed task keeps
        // its safety snapshot because only Archive & remove bundles and deletes those.
        assert_eq!(
            hidden_refs(&f),
            [
                "refs/jackalope/checkpoints/task-other/run-other",
                "refs/jackalope/rewinds/task-fixture/rewind-1",
            ]
        );
    }

    #[test]
    fn archiving_bundles_rewind_snapshots_before_removing_their_refs() {
        let f = Fixture::new("main");
        repo::git_exact(
            &f.worktree,
            &["branch", "-m", "jackalope/task-1"],
            Inspection,
        )
        .unwrap();
        f.commit(&f.worktree, "branch work\n");
        hidden_ref(&f, "refs/jackalope/checkpoints/task-fixture/run-fixture");
        hidden_ref(&f, "refs/jackalope/rewinds/task-fixture/rewind-1");
        let run = f.run("reviewed");
        let entry = f.entries(std::slice::from_ref(&run)).remove(1);
        let status = entry.cleanup.as_ref().unwrap();
        let archived = archive(
            f.repo.to_str().unwrap(),
            &entry.path,
            "main",
            &entry.head,
            status.target_head.as_deref().unwrap(),
            &[run],
        )
        .unwrap();
        assert!(hidden_refs(&f).is_empty());
        let bundle = PathBuf::from(archived).join("rewinds-task-fixture.bundle");
        let listed = repo::git_exact(
            &f.repo,
            &["bundle", "list-heads", bundle.to_str().unwrap()],
            Inspection,
        )
        .unwrap();
        assert!(listed.contains("refs/jackalope/rewinds/task-fixture/rewind-1"));
    }

    #[test]
    fn archive_refuses_a_hard_blocked_worktree_and_leaves_it_in_place() {
        let f = Fixture::new("main");
        f.commit(&f.worktree, "unmerged\n");
        fs::write(f.worktree.join("dirty.txt"), "x").unwrap();
        let entry = f.entry();
        let target_head = entry.cleanup.as_ref().unwrap().target_head.clone().unwrap();
        for status in ["running", "interrupted"] {
            assert!(archive(
                f.repo.to_str().unwrap(),
                &entry.path,
                "main",
                &entry.head,
                &target_head,
                &[f.run(status)],
            )
            .unwrap_err()
            .contains("active or interrupted"));
        }
        assert!(f.worktree.exists());
        assert!(f.worktree.join("dirty.txt").exists());
    }

    #[test]
    fn prune_drops_registrations_for_deleted_worktree_folders() {
        let f = Fixture::new("main");
        assert_eq!(f.entries(&[]).len(), 2);
        fs::remove_dir_all(&f.worktree).unwrap();
        assert_eq!(prune(f.repo.to_str().unwrap()).unwrap(), 1);
        assert_eq!(f.entries(&[]).len(), 1);
    }
}
