//! Brings marketplace and plugin files onto this computer: a shallow fetch with
//! the system Git into a folder under the app data directory, or one bounded
//! HTTPS request for a catalog file. A fetch only writes files. Repository
//! links are checked out as plain text files and the Git metadata is removed,
//! so a copy holds nothing that points outside itself.

use super::manifest;
use crate::commands::repo::{self, Policy};
use std::path::Path;
use std::time::Duration;

const GIT_TIMEOUT: Duration = Duration::from_secs(120);
const HTTP_TIMEOUT: Duration = Duration::from_secs(20);

fn git(directory: &Path, args: &[&str]) -> Result<String, String> {
    let mut command = repo::command(directory, args, Policy::Isolated);
    command
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_LFS_SKIP_SMUDGE", "1");
    let result = crate::commands::process_control::run(command, GIT_TIMEOUT)?;
    if result.timed_out {
        return Err("Git took too long to answer. Check your connection and retry.".into());
    }
    if !result.success {
        let reason = result
            .stderr
            .lines()
            .rev()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("Git could not fetch it.")
            .trim()
            .chars()
            .take(300)
            .collect::<String>();
        return Err(reason);
    }
    Ok(result.stdout.trim().to_string())
}

/// Fetches one revision of `remote` into the new folder `destination` and
/// returns its commit. `sparse` limits the files to one folder of the
/// repository. The folder is left without Git metadata.
pub fn fetch_repository(
    remote: &str,
    revision: Option<&str>,
    sparse: Option<&str>,
    destination: &Path,
) -> Result<String, String> {
    if !manifest::valid_remote(remote) {
        return Err("Use an HTTPS or SSH Git address.".into());
    }
    if revision.is_some_and(|revision| !manifest::valid_reference(revision)) {
        return Err("That branch, tag or commit is not valid.".into());
    }
    std::fs::create_dir_all(destination).map_err(|error| error.to_string())?;
    git(destination, &["init", "--quiet"])?;
    git(destination, &["remote", "add", "origin", remote])?;
    git(destination, &["config", "core.symlinks", "false"])?;
    // Marketplace repositories can hold deeply nested files, and the cache already sits deep
    // inside the profile; without this Windows refuses paths past 260 characters.
    git(destination, &["config", "core.longpaths", "true"])?;
    let mut fetch = vec![
        "fetch",
        "--quiet",
        "--depth",
        "1",
        "--no-tags",
        "--no-recurse-submodules",
    ];
    if let Some(path) = sparse {
        git(destination, &["sparse-checkout", "set", "--", path])?;
        fetch.push("--filter=blob:none");
    }
    fetch.extend(["origin", revision.unwrap_or("HEAD")]);
    git(destination, &fetch)?;
    git(
        destination,
        &["checkout", "--quiet", "--detach", "FETCH_HEAD"],
    )?;
    let commit = git(destination, &["rev-parse", "HEAD"])?;
    remove_tree(&destination.join(".git"))?;
    Ok(commit)
}

/// Downloads a `marketplace.json` over HTTPS. Redirects are not followed.
pub async fn fetch_catalog(url: &str) -> Result<Vec<u8>, String> {
    let address = reqwest::Url::parse(url)
        .ok()
        .filter(|address| {
            address.scheme() == "https"
                && address.username().is_empty()
                && address.password().is_none()
        })
        .ok_or("Use an HTTPS link to a marketplace.json.")?;
    let client = crate::commands::http::client(HTTP_TIMEOUT)?;
    let mut response = client
        .get(address)
        .send()
        .await
        .map_err(|_| "The marketplace could not be reached.".to_string())?;
    if !response.status().is_success() {
        return Err(format!(
            "The marketplace answered with status {}.",
            response.status().as_u16()
        ));
    }
    crate::commands::http::read_bounded(&mut response, manifest::MAX_MARKETPLACE_BYTES as usize)
        .await
        .map_err(|error| match error {
            crate::commands::http::BodyError::TooLarge => {
                "The marketplace file is larger than 2 MB.".to_string()
            }
            crate::commands::http::BodyError::Interrupted => {
                "The connection dropped while reading the marketplace.".to_string()
            }
        })
}

#[allow(clippy::permissions_set_readonly_false)]
fn make_writable(path: &Path) {
    let Ok(entries) = std::fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if kind.is_dir() {
            make_writable(&entry.path());
        } else if let Ok(metadata) = entry.metadata() {
            let mut permissions = metadata.permissions();
            if permissions.readonly() {
                permissions.set_readonly(false);
                let _ = std::fs::set_permissions(entry.path(), permissions);
            }
        }
    }
}

/// Removes a folder Jackalope created, including the read-only files Git
/// leaves on Windows. A missing folder is fine.
pub fn remove_tree(path: &Path) -> Result<(), String> {
    if std::fs::symlink_metadata(path).is_err() {
        return Ok(());
    }
    if std::fs::remove_dir_all(path).is_ok() {
        return Ok(());
    }
    make_writable(path);
    std::fs::remove_dir_all(path).map_err(|error| error.to_string())
}

/// Moves the freshly written folder `from` to `to`, replacing what was there.
pub fn replace(from: &Path, to: &Path) -> Result<(), String> {
    if let Some(parent) = to.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    remove_tree(to)?;
    std::fs::rename(from, to).map_err(|error| error.to_string())
}
