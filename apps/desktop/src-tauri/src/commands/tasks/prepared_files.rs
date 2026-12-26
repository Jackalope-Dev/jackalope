//! Files that workspace preparation (setup files, dependency cloning, the setup command) left
//! in an attempt's workspace. While one still holds exactly what preparation wrote, it is not
//! the attempt's change: review, counts, checkpoints and merges take the base's version of it.
//! Once the agent or the person edits it, it is a change like any other.

use crate::commands::repo::{self, Index, Policy, Seed};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

/// Most files recorded for one workspace. A setup command that writes more than this into
/// paths Git does not ignore keeps the first by path; the rest stay the attempt's changes.
const LIMIT: usize = 2_000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreparedFile {
    /// Relative to the workspace, with `/` between folders.
    pub path: String,
    /// The Git blob preparation left there, or `None` when it removed the file.
    #[serde(default)]
    pub blob: Option<String>,
}

struct Change {
    path: String,
    old_mode: String,
    old: String,
    new: String,
}

/// The blob an object name from `diff-tree` stands for; all zeros means no file.
fn content(id: &str) -> Option<String> {
    (!id.bytes().all(|byte| byte == b'0')).then(|| id.to_string())
}

/// Parses `git diff-tree -r -z --no-renames`: each change is
/// ":<old mode> <new mode> <old id> <new id> <status>", then its path.
fn parse(raw: &str) -> Vec<Change> {
    let mut fields = raw.split('\0');
    let mut changes = Vec::new();
    while let (Some(change), Some(path)) = (fields.next(), fields.next()) {
        let parts: Vec<&str> = change.trim_start_matches(':').split(' ').collect();
        if let [old_mode, _, old, new, _] = parts.as_slice() {
            changes.push(Change {
                path: path.to_string(),
                old_mode: old_mode.to_string(),
                old: old.to_string(),
                new: new.to_string(),
            });
        }
    }
    changes
}

fn changes(workspace: &Path, from: &str, to: &str) -> Result<Vec<Change>, String> {
    Ok(parse(&repo::git_exact(
        workspace,
        &["diff-tree", "-r", "-z", "--no-renames", from, to],
        Policy::Snapshot,
    )?))
}

/// Runs `command` with `input` on its standard input and returns its standard output. The
/// input is written from another thread, so a command that answers as it reads cannot stall.
fn feed(mut command: Command, input: String) -> Result<String, String> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let mut stdin = child.stdin.take().ok_or("Cannot open Git input.")?;
    let writer = std::thread::spawn(move || stdin.write_all(input.as_bytes()));
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    let written = writer
        .join()
        .map_err(|_| "Cannot write Git input.".to_string())?;
    if !output.status.success() {
        return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
    }
    written.map_err(|error| error.to_string())?;
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

/// The tree of every file in the workspace that Git does not ignore, staged or not, built in
/// a private index kept in `directory`.
pub(in crate::commands) fn tree(workspace: &Path, directory: &Path) -> Result<String, String> {
    repo::with_temp_index(
        workspace,
        directory,
        Seed::CurrentIndex,
        Policy::Snapshot,
        |index| {
            index.git(&["add", "--all", "--", "."])?;
            index.git(&["write-tree"])
        },
    )
}

/// The files preparation left, given the workspace's [`tree`] from `before` it ran. `carried`
/// holds what earlier preparation of the same workspace left. A file that already differed
/// from `base` before preparation is someone's work and is recorded only when it was itself a
/// carried file, untouched since.
pub(in crate::commands) fn capture(
    workspace: &Path,
    base: &str,
    before: &str,
    carried: &[PreparedFile],
    directory: &Path,
) -> Result<Vec<PreparedFile>, String> {
    if base.is_empty() {
        return Ok(carried.to_vec());
    }
    let after = tree(workspace, directory)?;
    let earlier: HashMap<String, Option<String>> = changes(workspace, base, before)?
        .into_iter()
        .map(|change| {
            let held = content(&change.new);
            (change.path, held)
        })
        .collect();
    let mut files: BTreeMap<String, Option<String>> = carried
        .iter()
        .map(|file| (file.path.clone(), file.blob.clone()))
        .collect();
    for change in changes(workspace, before, &after)? {
        let own = earlier
            .get(&change.path)
            .is_none_or(|held| files.get(&change.path) == Some(held));
        if own {
            let left = content(&change.new);
            files.insert(change.path, left);
        }
    }
    Ok(files
        .into_iter()
        .take(LIMIT)
        .map(|(path, blob)| PreparedFile { path, blob })
        .collect())
}

/// Gives every prepared file that `index` still holds exactly as preparation left it the entry
/// `base` has for it, or none. Files on disk are not touched.
pub(in crate::commands) fn set_aside(
    index: &Index,
    base: &str,
    files: &[PreparedFile],
) -> Result<(), String> {
    if files.is_empty() || base.is_empty() {
        return Ok(());
    }
    let tree = index.git(&["write-tree"])?;
    let raw = index.git(&["diff-tree", "-r", "-z", "--no-renames", base, &tree])?;
    let left: HashMap<&str, &Option<String>> = files
        .iter()
        .map(|file| (file.path.as_str(), &file.blob))
        .collect();
    let mut input = String::new();
    for change in parse(&raw) {
        if left
            .get(change.path.as_str())
            .is_some_and(|blob| **blob == content(&change.new))
        {
            // Mode 0 with an all-zero name removes the entry, which is how a file the base
            // does not have is written here.
            input.push_str(&format!(
                "{} {}\t{}\0",
                change.old_mode, change.old, change.path
            ));
        }
    }
    if input.is_empty() {
        return Ok(());
    }
    feed(
        index.command(&["update-index", "--add", "--replace", "-z", "--index-info"]),
        input,
    )
    .map(|_| ())
    .map_err(|error| format!("Cannot set aside the files workspace setup left: {error}"))
}

/// The prepared files whose content in the workspace is still what preparation left. A file
/// that cannot be read counts as changed.
pub(in crate::commands) fn untouched(workspace: &Path, files: &[PreparedFile]) -> HashSet<String> {
    let mut same = HashSet::new();
    let mut present = Vec::new();
    for file in files {
        match (
            &file.blob,
            std::fs::symlink_metadata(workspace.join(&file.path)),
        ) {
            (None, Err(error)) if error.kind() == std::io::ErrorKind::NotFound => {
                same.insert(file.path.clone());
            }
            (Some(blob), Ok(metadata)) if metadata.is_file() && !file.path.contains('\n') => {
                present.push((file.path.as_str(), blob.as_str()));
            }
            _ => {}
        }
    }
    if present.is_empty() {
        return same;
    }
    let names: String = present
        .iter()
        .map(|(path, _)| format!("{path}\n"))
        .collect();
    // Hashing by path applies the same line-ending and filter rules as adding the file.
    let Ok(output) = feed(
        repo::command(
            workspace,
            &["hash-object", "--stdin-paths"],
            Policy::Inspection,
        ),
        names,
    ) else {
        return same;
    };
    let ids: Vec<&str> = output.lines().collect();
    if ids.len() == present.len() {
        for ((path, blob), id) in present.iter().zip(ids) {
            if id == *blob {
                same.insert(path.to_string());
            }
        }
    }
    same
}

/// Whether the workspace has uncommitted changes and every one of them is a prepared file,
/// untouched since.
pub(in crate::commands) fn accounts_for_changes(workspace: &Path, files: &[PreparedFile]) -> bool {
    if files.is_empty() {
        return false;
    }
    let Ok(status) = repo::git_exact(
        workspace,
        &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
        Policy::Inspection,
    ) else {
        return false;
    };
    let same = untouched(workspace, files);
    let entries = repo::parse_status(&status);
    !entries.is_empty()
        && entries
            .iter()
            .all(|entry| entry.old_path.is_none() && same.contains(&entry.path))
}

/// `patch` without the sections of `git diff` output for the paths in `hidden`.
pub(in crate::commands) fn without_sections(patch: &str, hidden: &HashSet<String>) -> String {
    if hidden.is_empty() {
        return patch.to_string();
    }
    let mut kept = String::with_capacity(patch.len());
    let mut skip = false;
    for line in patch.split_inclusive('\n') {
        if let Some(header) = line.strip_prefix("diff --git ") {
            let header = header.trim_end();
            skip = hidden
                .iter()
                .any(|path| header == format!("a/{path} b/{path}"));
        }
        if !skip {
            kept.push_str(line);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    struct Fixture {
        root: PathBuf,
        scratch: PathBuf,
        base: String,
    }

    impl Fixture {
        /// A repository whose base commit holds a manifest, a lockfile, a source file and a
        /// file that preparation will remove.
        fn new() -> Self {
            let home =
                std::env::temp_dir().join(format!("jackalope-prepared-{}", uuid::Uuid::new_v4()));
            let root = home.join("repo");
            std::fs::create_dir_all(&root).unwrap();
            let mut fixture = Self {
                root,
                scratch: home.join("scratch"),
                base: String::new(),
            };
            fixture.git(&["init", "-q", "--initial-branch=main"]);
            fixture.write("package.json", "{}\n");
            fixture.write("yarn.lock", "resolved: none\n");
            fixture.write("src.txt", "one\ntwo\n");
            fixture.write("stale.txt", "left over\n");
            fixture.git(&["add", "."]);
            fixture.git(&[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "commit",
                "-qm",
                "base",
            ]);
            fixture.base = fixture.git(&["rev-parse", "HEAD"]);
            fixture
        }

        fn git(&self, args: &[&str]) -> String {
            repo::git(&self.root, args, Policy::Isolated).unwrap()
        }

        fn write(&self, name: &str, text: &str) {
            std::fs::write(self.root.join(name), text).unwrap();
        }

        fn tree(&self) -> String {
            tree(&self.root, &self.scratch).unwrap()
        }

        /// What an install does: a new lockfile, a rewritten tracked one and a removed file.
        fn prepare(&self, carried: &[PreparedFile]) -> Vec<PreparedFile> {
            let before = self.tree();
            self.write("package-lock.json", "{\"lockfileVersion\": 3}\n");
            self.write("yarn.lock", "resolved: everything, at length\n");
            let _ = std::fs::remove_file(self.root.join("stale.txt"));
            capture(&self.root, &self.base, &before, carried, &self.scratch).unwrap()
        }

        /// The paths that differ from the base once prepared files are set aside.
        fn changed(&self, files: &[PreparedFile]) -> Vec<String> {
            let tree = repo::with_temp_index(
                &self.root,
                &self.scratch,
                Seed::CurrentIndex,
                Policy::Snapshot,
                |index| {
                    index.git(&["add", "--all", "--", "."])?;
                    set_aside(index, &self.base, files)?;
                    index.git(&["write-tree"])
                },
            )
            .unwrap();
            changes(&self.root, &self.base, &tree)
                .unwrap()
                .into_iter()
                .map(|change| change.path)
                .collect()
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(self.root.parent().unwrap());
        }
    }

    fn paths(files: &[PreparedFile]) -> Vec<&str> {
        files.iter().map(|file| file.path.as_str()).collect()
    }

    #[test]
    fn preparation_output_is_recorded_and_is_not_the_attempts_change() {
        let fixture = Fixture::new();
        let files = fixture.prepare(&[]);
        assert_eq!(
            paths(&files),
            ["package-lock.json", "stale.txt", "yarn.lock"]
        );
        assert_eq!(files[1].blob, None, "a removed file is recorded as removed");
        assert!(files[0].blob.is_some() && files[2].blob.is_some());
        assert!(fixture.changed(&files).is_empty());
        assert!(accounts_for_changes(&fixture.root, &files));
        assert_eq!(untouched(&fixture.root, &files).len(), 3);

        fixture.write("src.txt", "one\n2\nthree\n");
        fixture.write("new.txt", "added by the agent\n");
        assert_eq!(fixture.changed(&files), ["new.txt", "src.txt"]);
        assert!(!accounts_for_changes(&fixture.root, &files));
        assert_eq!(
            fixture.changed(&[]),
            [
                "new.txt",
                "package-lock.json",
                "src.txt",
                "stale.txt",
                "yarn.lock"
            ],
            "without a record every file counts"
        );
        // Setting files aside reads the workspace and leaves it as it was.
        assert!(fixture.root.join("package-lock.json").is_file());
        assert!(!fixture.root.join("stale.txt").exists());
    }

    #[test]
    fn a_prepared_file_the_agent_edits_becomes_a_change_again() {
        let fixture = Fixture::new();
        let files = fixture.prepare(&[]);
        fixture.write(
            "package-lock.json",
            "{\"lockfileVersion\": 3, \"packages\": {}}\n",
        );
        fixture.write("stale.txt", "written again\n");
        assert_eq!(fixture.changed(&files), ["package-lock.json", "stale.txt"]);
        let same = untouched(&fixture.root, &files);
        assert!(same.contains("yarn.lock"));
        assert!(!same.contains("package-lock.json") && !same.contains("stale.txt"));
        assert!(!accounts_for_changes(&fixture.root, &files));
    }

    #[test]
    fn staged_and_committed_prepared_files_are_still_set_aside() {
        let fixture = Fixture::new();
        let files = fixture.prepare(&[]);
        fixture.git(&["add", "--all"]);
        assert!(fixture.changed(&files).is_empty());
        assert!(accounts_for_changes(&fixture.root, &files));
        fixture.git(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@t",
            "commit",
            "-qm",
            "agent commit",
        ]);
        assert!(fixture.changed(&files).is_empty());
    }

    #[test]
    fn work_that_was_there_before_preparation_is_never_recorded() {
        let fixture = Fixture::new();
        // The person's own uncommitted lockfile edit and note, in a checkout used in place.
        fixture.write("yarn.lock", "resolved: by hand\n");
        fixture.write("package-lock.json", "{\"mine\": true}\n");
        let files = fixture.prepare(&[]);
        assert_eq!(paths(&files), ["stale.txt"]);
        assert_eq!(fixture.changed(&files), ["package-lock.json", "yarn.lock"]);
    }

    #[test]
    fn preparing_a_reused_workspace_keeps_the_earlier_record() {
        let fixture = Fixture::new();
        let first = fixture.prepare(&[]);
        fixture.write("src.txt", "one\n2\n");
        // A retry prepares the same workspace again; an unchanged install writes nothing new.
        let again = fixture.prepare(&first);
        assert_eq!(again, first);
        assert_eq!(fixture.changed(&again), ["src.txt"]);

        // An install that resolves differently replaces the record for the file it rewrote,
        // because the file was still as the first install left it.
        let before = fixture.tree();
        fixture.write(
            "package-lock.json",
            "{\"lockfileVersion\": 3, \"again\": 1}\n",
        );
        let updated = capture(
            &fixture.root,
            &fixture.base,
            &before,
            &again,
            &fixture.scratch,
        )
        .unwrap();
        assert_ne!(updated[0].blob, again[0].blob);
        assert_eq!(fixture.changed(&updated), ["src.txt"]);

        // Once the agent has edited a prepared file, preparation writing it again does not
        // take the edit out of the attempt's changes.
        fixture.write("yarn.lock", "resolved: edited by the agent\n");
        let before = fixture.tree();
        fixture.write("yarn.lock", "resolved: reinstalled over the edit\n");
        let kept = capture(
            &fixture.root,
            &fixture.base,
            &before,
            &updated,
            &fixture.scratch,
        )
        .unwrap();
        assert_eq!(kept, updated);
        assert_eq!(fixture.changed(&kept), ["src.txt", "yarn.lock"]);
    }

    #[test]
    fn a_patch_loses_only_the_sections_of_hidden_paths() {
        let fixture = Fixture::new();
        let files = fixture.prepare(&[]);
        fixture.write("src.txt", "one\n2\n");
        let patch = fixture.git(&["diff", "--no-ext-diff", &fixture.base, "--"]);
        assert!(patch.contains("yarn.lock") && patch.contains("stale.txt"));
        let shown = without_sections(&patch, &untouched(&fixture.root, &files));
        assert!(
            shown.starts_with("diff --git a/src.txt b/src.txt"),
            "{shown}"
        );
        assert!(!shown.contains("yarn.lock") && !shown.contains("stale.txt"));
        assert_eq!(without_sections(&patch, &HashSet::new()), patch);
    }

    #[test]
    fn a_record_saved_without_a_blob_reads_as_a_removed_file() {
        let file: PreparedFile = serde_json::from_str(r#"{"path":"stale.txt"}"#).unwrap();
        assert_eq!(file.blob, None);
        assert_eq!(
            serde_json::to_string(&PreparedFile {
                path: "a".into(),
                blob: Some("b".into())
            })
            .unwrap(),
            r#"{"path":"a","blob":"b"}"#
        );
    }
}
