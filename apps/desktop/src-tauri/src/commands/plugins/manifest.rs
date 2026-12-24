//! Reads Claude Code marketplaces (`.claude-plugin/marketplace.json`) and plugins
//! (`.claude-plugin/plugin.json` plus the standard folders) as untrusted data.
//! Nothing here runs plugin code: files are listed within fixed limits, links are
//! never followed, and every declared path must stay inside the plugin folder.

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use std::path::{Path, PathBuf};

pub const MAX_MARKETPLACE_BYTES: u64 = 2_000_000;
const MAX_MANIFEST_BYTES: u64 = 256_000;
pub const MAX_FILES: usize = 2_000;
pub const MAX_BYTES: u64 = 20_000_000;
const MAX_FILE_BYTES: u64 = 5_000_000;
const MAX_DEPTH: usize = 12;
const MAX_LISTED: usize = 2_000;
const MAX_SCRIPTS: usize = 200;

/// Marketplace names Claude Code keeps for Anthropic's own catalogs.
const RESERVED_OFFICIAL: &[&str] = &[
    "claude-code-marketplace",
    "claude-code-plugins",
    "claude-plugins-official",
    "anthropic-marketplace",
    "anthropic-plugins",
    "agent-skills",
    "anthropic-agent-skills",
    "life-sciences",
    "knowledge-work-plugins",
    "claude-for-legal",
    "claude-for-financial-services",
    "financial-services-plugins",
    "first-party-plugins",
    "claude-tag-plugins",
    "claude-community",
    "claude-plugins-community",
    "healthcare",
    "anthropic-plugin-directory",
    "claude-plugin-directory",
];

/// Names Claude Code uses for plugins that come from no marketplace.
const RESERVED_ORIGINS: &[&str] = &[
    "inline",
    "builtin",
    "skills-dir",
    "synced",
    "claude-plugin-test",
];

/// A marketplace or plugin name: letters, digits, `.`, `_` and `-`, starting
/// with a letter or digit, without `..`.
pub fn valid_id(name: &str) -> bool {
    let bytes = name.as_bytes();
    (1..=100).contains(&bytes.len())
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(byte))
        && !name.contains("..")
}

/// Whether a marketplace may use `name` when fetched from `anthropic`, a
/// repository under `github.com/anthropics/`.
pub fn allowed_marketplace_name(name: &str, anthropic: bool) -> Result<(), String> {
    if !valid_id(name) {
        return Err(
            "The marketplace name may use letters, digits, dots, dashes and underscores.".into(),
        );
    }
    let lower = name.to_ascii_lowercase();
    if RESERVED_ORIGINS.contains(&lower.as_str()) || lower.starts_with("claudeai-") {
        return Err(format!("Claude Code reserves the marketplace name {name}."));
    }
    if RESERVED_OFFICIAL.contains(&lower.as_str()) && !anthropic {
        return Err(format!(
            "The marketplace name {name} belongs to Anthropic and only loads from github.com/anthropics."
        ));
    }
    Ok(())
}

/// A path inside a folder as its `/`-separated parts, or `None` when it could
/// leave the folder. `./` and `.` mean the folder itself.
pub fn safe_relative(text: &str) -> Option<String> {
    if text.len() > 300 || text.contains(['\\', '\0', ':']) {
        return None;
    }
    let text = text.strip_prefix("./").unwrap_or(text);
    let text = text.trim_end_matches('/');
    if text.is_empty() || text == "." {
        return Some(String::new());
    }
    if text.starts_with('/') {
        return None;
    }
    text.split('/')
        .all(|part| !part.is_empty() && part != "." && part != ".." && part.trim() == part)
        .then(|| text.to_string())
}

/// `root` joined with a safe relative path, confirmed to resolve inside `root`.
pub fn resolve_inside(root: &Path, relative: &str) -> Result<PathBuf, String> {
    let outside = || "A path leaves its folder.".to_string();
    let relative = safe_relative(relative).ok_or_else(outside)?;
    let mut path = root.to_path_buf();
    for part in relative.split('/').filter(|part| !part.is_empty()) {
        path.push(part);
    }
    let real_root = dunce::canonicalize(root).map_err(|error| error.to_string())?;
    let real = dunce::canonicalize(&path).map_err(|_| "A listed folder is missing.".to_string())?;
    if real.starts_with(&real_root) {
        Ok(path)
    } else {
        Err(outside())
    }
}

/// Where a marketplace says a plugin's files are.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PluginSource {
    /// A folder inside the marketplace, as a safe relative path.
    Relative(String),
    Github {
        repo: String,
        reference: Option<String>,
        sha: Option<String>,
    },
    Git {
        url: String,
        reference: Option<String>,
        sha: Option<String>,
    },
    Subdir {
        url: String,
        path: String,
        reference: Option<String>,
        sha: Option<String>,
    },
    /// A source type Jackalope does not install from, by its name.
    Unsupported(String),
}

impl PluginSource {
    pub fn label(&self) -> String {
        let pin = |reference: &Option<String>, sha: &Option<String>| match (sha, reference) {
            (Some(sha), _) => format!(" at {}", &sha[..sha.len().min(12)]),
            (None, Some(reference)) => format!(" at {reference}"),
            (None, None) => String::new(),
        };
        match self {
            PluginSource::Relative(path) if path.is_empty() => "The marketplace itself".into(),
            PluginSource::Relative(path) => format!("{path} in the marketplace"),
            PluginSource::Github {
                repo,
                reference,
                sha,
            } => format!("github.com/{repo}{}", pin(reference, sha)),
            PluginSource::Git {
                url,
                reference,
                sha,
            } => format!("{url}{}", pin(reference, sha)),
            PluginSource::Subdir {
                url,
                path,
                reference,
                sha,
            } => format!("{url} ({path}){}", pin(reference, sha)),
            PluginSource::Unsupported(kind) => format!("{kind} source"),
        }
    }

    /// Pinned to a full commit, so the files cannot change under the entry.
    pub fn pinned(&self) -> bool {
        match self {
            PluginSource::Relative(_) => true,
            PluginSource::Github { sha, .. }
            | PluginSource::Git { sha, .. }
            | PluginSource::Subdir { sha, .. } => sha.is_some(),
            PluginSource::Unsupported(_) => false,
        }
    }
}

/// One plugin as its marketplace lists it.
#[derive(Clone, Debug)]
pub struct Entry {
    pub name: String,
    pub description: String,
    pub version: Option<String>,
    pub author: Option<String>,
    pub category: Option<String>,
    pub keywords: Vec<String>,
    pub source: PluginSource,
    /// The whole entry, which is the manifest of a plugin without its own.
    pub raw: Value,
}

#[derive(Clone, Debug)]
pub struct Catalog {
    pub name: String,
    pub owner: String,
    pub description: Option<String>,
    pub plugins: Vec<Entry>,
    /// Entries left out because they were malformed.
    pub skipped: usize,
}

fn text(value: &Value, limit: usize) -> Option<String> {
    let text: String = value
        .as_str()?
        .chars()
        .filter(|c| !c.is_control())
        .take(limit)
        .collect();
    let text = text.trim().to_string();
    (!text.is_empty()).then_some(text)
}

fn author(value: &Value) -> Option<String> {
    text(&value["name"], 120).or_else(|| text(value, 120))
}

fn full_sha(value: &Value) -> Result<Option<String>, ()> {
    match value {
        Value::Null => Ok(None),
        Value::String(sha)
            if sha.len() == 40
                && sha
                    .bytes()
                    .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)) =>
        {
            Ok(Some(sha.clone()))
        }
        _ => Err(()),
    }
}

/// A branch or tag name safe to hand to Git as a revision.
pub fn valid_reference(reference: &str) -> bool {
    (1..=200).contains(&reference.len())
        && !reference.starts_with('-')
        && !reference.contains("..")
        && reference
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"._-/".contains(&byte))
}

pub fn valid_repo(repo: &str) -> bool {
    let mut parts = repo.split('/');
    let part = |part: Option<&str>| {
        part.is_some_and(|part| {
            (1..=100).contains(&part.len())
                && !part.starts_with(['-', '.'])
                && part
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
        })
    };
    part(parts.next()) && part(parts.next()) && parts.next().is_none()
}

/// A Git remote Jackalope will fetch: HTTPS, or SSH for private hosts. Never a
/// local path or a transport that runs a command.
pub fn valid_remote(url: &str) -> bool {
    if url.len() > 500 || url.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return false;
    }
    if let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("ssh://"))
    {
        return !rest.is_empty() && !rest.starts_with(['-', '/']);
    }
    // The scp form `git@host:owner/repo.git`.
    url.split_once('@').is_some_and(|(user, rest)| {
        !user.is_empty()
            && user.bytes().all(|byte| byte.is_ascii_alphanumeric())
            && rest.split_once(':').is_some_and(|(host, path)| {
                !host.is_empty()
                    && host
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b".-".contains(&byte))
                    && !path.is_empty()
                    && !path.starts_with('-')
            })
    })
}

fn reference(value: &Value) -> Result<Option<String>, ()> {
    match value {
        Value::Null => Ok(None),
        Value::String(reference) if valid_reference(reference) => Ok(Some(reference.clone())),
        _ => Err(()),
    }
}

fn plugin_source(value: &Value, plugin_root: Option<&str>) -> PluginSource {
    let invalid = || PluginSource::Unsupported("invalid".into());
    if let Some(path) = value.as_str() {
        let relative = if path == "." || path.starts_with("./") {
            safe_relative(path)
        } else if !path.contains('/') {
            // A bare name resolves under `metadata.pluginRoot`.
            plugin_root
                .and_then(safe_relative)
                .filter(|root| !root.is_empty())
                .and_then(|root| safe_relative(&format!("{root}/{path}")))
        } else {
            None
        };
        return relative.map(PluginSource::Relative).unwrap_or_else(invalid);
    }
    let kind = value["source"].as_str().unwrap_or_default();
    let pins = || {
        Some((
            reference(&value["ref"]).ok()?,
            full_sha(&value["sha"]).ok()?,
        ))
    };
    match kind {
        "github" => value["repo"]
            .as_str()
            .filter(|repo| valid_repo(repo))
            .zip(pins())
            .map(|(repo, (reference, sha))| PluginSource::Github {
                repo: repo.into(),
                reference,
                sha,
            })
            .unwrap_or_else(invalid),
        "url" => value["url"]
            .as_str()
            .filter(|url| valid_remote(url))
            .zip(pins())
            .map(|(url, (reference, sha))| PluginSource::Git {
                url: url.into(),
                reference,
                sha,
            })
            .unwrap_or_else(invalid),
        "git-subdir" => {
            let url = value["url"].as_str().map(|url| {
                if valid_repo(url) {
                    format!("https://github.com/{url}.git")
                } else {
                    url.to_string()
                }
            });
            let path = value["path"]
                .as_str()
                .and_then(safe_relative)
                .filter(|path| !path.is_empty());
            match (url.filter(|url| valid_remote(url)), path, pins()) {
                (Some(url), Some(path), Some((reference, sha))) => PluginSource::Subdir {
                    url,
                    path,
                    reference,
                    sha,
                },
                _ => invalid(),
            }
        }
        "npm" | "archive" | "command" => PluginSource::Unsupported(kind.into()),
        _ => invalid(),
    }
}

/// Parses a `marketplace.json`. One malformed entry is skipped, as Claude Code
/// does; a malformed catalog is an error.
pub fn parse_catalog(bytes: &[u8]) -> Result<Catalog, String> {
    let unreadable = || "The marketplace file is not a valid marketplace.json.".to_string();
    let root: Value = serde_json::from_slice(bytes).map_err(|_| unreadable())?;
    let name = root["name"].as_str().ok_or_else(unreadable)?.to_string();
    if !valid_id(&name) {
        return Err(
            "The marketplace name may use letters, digits, dots, dashes and underscores.".into(),
        );
    }
    let owner = text(&root["owner"]["name"], 120).ok_or_else(unreadable)?;
    let entries = root["plugins"].as_array().ok_or_else(unreadable)?;
    let plugin_root = root["metadata"]["pluginRoot"].as_str();
    let mut seen = HashSet::new();
    let mut plugins = Vec::new();
    let mut skipped = 0;
    for entry in entries.iter().take(MAX_LISTED) {
        let Some(name) = entry["name"]
            .as_str()
            .filter(|name| valid_id(name) && seen.insert(name.to_string()))
        else {
            skipped += 1;
            continue;
        };
        if entry["source"].is_null() {
            skipped += 1;
            continue;
        }
        plugins.push(Entry {
            name: name.into(),
            description: text(&entry["description"], 600).unwrap_or_default(),
            version: text(&entry["version"], 60),
            author: author(&entry["author"]),
            category: text(&entry["category"], 60),
            keywords: entry["keywords"]
                .as_array()
                .or(entry["tags"].as_array())
                .into_iter()
                .flatten()
                .filter_map(|word| text(word, 40))
                .take(12)
                .collect(),
            source: plugin_source(&entry["source"], plugin_root),
            raw: entry.clone(),
        });
    }
    skipped += entries.len().saturating_sub(MAX_LISTED);
    Ok(Catalog {
        name,
        owner,
        description: text(&root["description"], 600)
            .or_else(|| text(&root["metadata"]["description"], 600)),
        plugins,
        skipped,
    })
}

/// Every regular file under a folder, relative to it, within the limits.
#[derive(Clone, Debug, Default)]
pub struct Tree {
    pub files: Vec<String>,
    pub bytes: u64,
    /// Links and unreadable names that were left out.
    pub skipped: Vec<String>,
}

pub fn walk(root: &Path) -> Result<Tree, String> {
    let mut tree = Tree::default();
    let mut stack = vec![(root.to_path_buf(), String::new(), 0usize)];
    let mut visited = 0usize;
    let too_large = || {
        format!(
            "The plugin is larger than Jackalope installs ({MAX_FILES} files, {} MB).",
            MAX_BYTES / 1_000_000
        )
    };
    while let Some((dir, prefix, depth)) = stack.pop() {
        let entries = std::fs::read_dir(&dir).map_err(|error| error.to_string())?;
        for entry in entries.flatten() {
            visited += 1;
            if visited > MAX_FILES * 4 {
                return Err(too_large());
            }
            let Ok(name) = entry.file_name().into_string() else {
                tree.skipped.push(format!("{prefix}/(unreadable name)"));
                continue;
            };
            if prefix.is_empty() && name == ".git" {
                continue;
            }
            let relative = if prefix.is_empty() {
                name
            } else {
                format!("{prefix}/{name}")
            };
            let Ok(kind) = entry.file_type() else {
                continue;
            };
            if kind.is_symlink() {
                tree.skipped.push(relative);
                continue;
            }
            if kind.is_dir() {
                if depth + 1 >= MAX_DEPTH {
                    return Err("The plugin's folders are nested too deeply.".into());
                }
                stack.push((entry.path(), relative, depth + 1));
                continue;
            }
            if !kind.is_file() {
                continue;
            }
            let size = entry.metadata().map_err(|error| error.to_string())?.len();
            if size > MAX_FILE_BYTES {
                return Err(format!(
                    "{relative} is larger than {} MB.",
                    MAX_FILE_BYTES / 1_000_000
                ));
            }
            tree.bytes += size;
            if tree.files.len() >= MAX_FILES || tree.bytes > MAX_BYTES {
                return Err(too_large());
            }
            tree.files.push(relative);
        }
    }
    tree.files.sort();
    Ok(tree)
}

fn joined(root: &Path, relative: &str) -> PathBuf {
    let mut path = root.to_path_buf();
    for part in relative.split('/') {
        path.push(part);
    }
    path
}

fn hex<'a>(bytes: impl Iterator<Item = &'a u8>) -> String {
    bytes.map(|byte| format!("{byte:02x}")).collect()
}

/// Copies the listed files into `destination`, which must not exist.
pub fn copy_tree(root: &Path, tree: &Tree, destination: &Path) -> Result<(), String> {
    std::fs::create_dir_all(destination).map_err(|error| error.to_string())?;
    for file in &tree.files {
        let target = joined(destination, file);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        }
        std::fs::copy(joined(root, file), &target).map_err(|error| error.to_string())?;
    }
    Ok(())
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Named {
    pub name: String,
    pub description: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Hook {
    pub event: String,
    pub matcher: Option<String>,
    /// `command`, `prompt`, `http` or `agent`.
    pub kind: String,
    /// The command line, URL or prompt, in full.
    pub command: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Server {
    pub name: String,
    /// `stdio`, `http` or `sse`.
    pub transport: String,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub url: Option<String>,
}

impl Server {
    /// The command line or address, in full.
    pub fn line(&self) -> String {
        match (&self.command, &self.url) {
            (Some(command), _) => std::iter::once(command.as_str())
                .chain(self.args.iter().map(String::as_str))
                .collect::<Vec<_>>()
                .join(" "),
            (None, Some(url)) => url.clone(),
            (None, None) => String::new(),
        }
    }
}

/// Something else in the plugin that starts a process: a language server, a
/// monitor or a packaged MCP bundle.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Runs {
    pub kind: String,
    pub name: String,
    pub command: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Script {
    pub path: String,
    pub digest: String,
}

/// Everything a plugin adds, read from its manifest and folders.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Inventory {
    pub name: String,
    pub display_name: Option<String>,
    pub version: Option<String>,
    pub description: String,
    pub author: Option<String>,
    pub homepage: Option<String>,
    pub license: Option<String>,
    pub skills: Vec<Named>,
    pub commands: Vec<Named>,
    pub agents: Vec<Named>,
    pub hooks: Vec<Hook>,
    pub mcp_servers: Vec<Server>,
    pub also_runs: Vec<Runs>,
    /// Scripts and programs among the files, which hooks or an agent may run.
    pub scripts: Vec<Script>,
    /// Other things Claude Code loads from the plugin, such as output styles.
    pub other: Vec<String>,
    pub files: usize,
    pub bytes: u64,
    pub hash: String,
    /// Declared parts that were left out, and why.
    pub problems: Vec<String>,
    /// Whether the folder has its own `.claude-plugin/plugin.json`.
    pub has_manifest: bool,
    /// Each skill's folder, relative to the plugin.
    #[serde(skip)]
    pub skill_folders: Vec<(String, String)>,
}

const MANIFEST: &str = ".claude-plugin/plugin.json";
const SCRIPT_TYPES: &[&str] = &[
    "sh", "bash", "zsh", "fish", "ps1", "bat", "cmd", "js", "mjs", "cjs", "ts", "py", "rb", "pl",
    "exe", "jar",
];

struct Reader<'a> {
    root: &'a Path,
    files: HashSet<&'a str>,
    problems: Vec<String>,
}

impl Reader<'_> {
    fn read(&mut self, declared: &str) -> Option<Vec<u8>> {
        let Some(relative) = safe_relative(declared) else {
            self.problems.push(format!(
                "{declared} leaves the plugin folder and was ignored."
            ));
            return None;
        };
        if !self.files.contains(relative.as_str()) {
            return None;
        }
        crate::commands::history::read_bounded(&joined(self.root, &relative), MAX_MANIFEST_BYTES)
            .ok()
    }

    fn json(&mut self, declared: &str) -> Option<Value> {
        let bytes = self.read(declared)?;
        match serde_json::from_slice(&bytes) {
            Ok(value) => Some(value),
            Err(_) => {
                self.problems
                    .push(format!("{declared} is not valid JSON and was ignored."));
                None
            }
        }
    }

    fn description(&mut self, file: &str) -> String {
        self.read(file)
            .map(|bytes| {
                crate::commands::skills::detect::frontmatter_description(&String::from_utf8_lossy(
                    &bytes,
                ))
            })
            .unwrap_or_default()
    }

    /// Calls `each` with every object a manifest field names: inline, in a JSON
    /// file, or a list of either. Other strings go to `bundle`.
    fn declared(
        &mut self,
        value: &Value,
        each: &mut dyn FnMut(&Value),
        bundle: &mut dyn FnMut(&str),
    ) {
        match value {
            Value::String(path) if path.ends_with(".json") && !path.contains("://") => {
                if let Some(parsed) = self.json(path) {
                    each(&parsed);
                }
            }
            Value::String(path) => bundle(path),
            Value::Object(_) => each(value),
            Value::Array(items) => {
                for item in items.iter().take(50) {
                    self.declared(item, each, bundle);
                }
            }
            _ => {}
        }
    }
}

fn paths(value: &Value) -> Vec<String> {
    match value {
        Value::String(path) => vec![path.clone()],
        Value::Array(items) => items
            .iter()
            .filter_map(|item| item.as_str().map(str::to_string))
            .take(50)
            .collect(),
        _ => vec![],
    }
}

fn hooks_from(value: &Value, out: &mut Vec<Hook>) {
    let events = match value.get("hooks") {
        Some(inner) if inner.is_object() => inner,
        _ => value,
    };
    let Some(events) = events.as_object() else {
        return;
    };
    for (event, groups) in events {
        let Some(groups) = groups.as_array() else {
            continue;
        };
        for group in groups {
            let matcher = text(&group["matcher"], 300);
            let handlers = group["hooks"]
                .as_array()
                .cloned()
                .unwrap_or_else(|| vec![group.clone()]);
            for handler in handlers {
                let kind = handler["type"].as_str().unwrap_or("command").to_string();
                let mut command = ["command", "url", "prompt"]
                    .iter()
                    .find_map(|key| handler[*key].as_str().map(str::to_string))
                    .unwrap_or_else(|| handler.to_string());
                for arg in handler["args"].as_array().into_iter().flatten() {
                    if let Some(arg) = arg.as_str() {
                        command.push(' ');
                        command.push_str(arg);
                    }
                }
                out.push(Hook {
                    event: event.clone(),
                    matcher: matcher.clone(),
                    kind,
                    command,
                });
            }
        }
    }
}

fn servers_from(value: &Value, out: &mut Vec<Server>) {
    let map = match value.get("mcpServers") {
        Some(inner) if inner.is_object() => inner,
        _ => value,
    };
    for (name, spec) in map.as_object().into_iter().flatten() {
        let command = spec["command"].as_str().map(str::to_string);
        let url = spec["url"].as_str().map(str::to_string);
        if command.is_none() && url.is_none() {
            continue;
        }
        let transport = match spec["type"].as_str().or(spec["transport"].as_str()) {
            Some("sse") => "sse",
            Some("stdio") => "stdio",
            Some(_) => "http",
            None if url.is_some() && command.is_none() => "http",
            None => "stdio",
        };
        let server = Server {
            name: name.clone(),
            transport: transport.into(),
            command,
            args: spec["args"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|arg| match arg {
                    Value::String(arg) => arg.clone(),
                    other => other.to_string(),
                })
                .collect(),
            env: spec["env"]
                .as_object()
                .into_iter()
                .flatten()
                .map(|(key, value)| {
                    (
                        key.clone(),
                        match value {
                            Value::String(value) => value.clone(),
                            other => other.to_string(),
                        },
                    )
                })
                .collect(),
            url,
        };
        out.retain(|existing: &Server| existing.name != server.name);
        out.push(server);
    }
}

fn processes_from(kind: &str, value: &Value, out: &mut Vec<Runs>) {
    let mut push = |name: &str, spec: &Value| {
        let Some(command) = spec["command"].as_str() else {
            return;
        };
        let mut line = command.to_string();
        for arg in spec["args"].as_array().into_iter().flatten() {
            if let Some(arg) = arg.as_str() {
                line.push(' ');
                line.push_str(arg);
            }
        }
        out.push(Runs {
            kind: kind.into(),
            name: name.into(),
            command: line,
        });
    };
    match value {
        Value::Array(items) => {
            for item in items {
                push(item["name"].as_str().unwrap_or("unnamed"), item);
            }
        }
        Value::Object(map) => {
            for (name, spec) in map {
                push(name, spec);
            }
        }
        _ => {}
    }
}

/// Markdown files a `commands` or `agents` path names: the file itself, or
/// every `.md` below the folder.
fn markdown(files: &[String], declared: &str) -> Vec<String> {
    let Some(relative) = safe_relative(declared) else {
        return vec![];
    };
    let prefix = format!("{relative}/");
    files
        .iter()
        .filter(|file| {
            file.ends_with(".md")
                && (**file == relative || relative.is_empty() || file.starts_with(&prefix))
        })
        .cloned()
        .collect()
}

fn stem(file: &str) -> String {
    let name = file.rsplit('/').next().unwrap_or(file);
    name.strip_suffix(".md").unwrap_or(name).to_string()
}

fn count_below(files: &[String], folder: &str) -> usize {
    let prefix = format!("{folder}/");
    files
        .iter()
        .filter(|file| file.starts_with(&prefix))
        .count()
}

/// Reads what the plugin in `root` adds. `entry` is its marketplace entry,
/// which stands in for a missing `plugin.json`.
pub fn read_inventory(root: &Path, entry: Option<&Value>) -> Result<Inventory, String> {
    let tree = walk(root)?;
    let mut hasher = Sha256::new();
    let mut scripts = Vec::new();
    for file in &tree.files {
        let bytes = crate::commands::history::read_bounded(&joined(root, file), MAX_FILE_BYTES)?;
        hasher.update(file.as_bytes());
        hasher.update([0]);
        hasher.update(&bytes);
        hasher.update([0]);
        let extension = file.rsplit('.').next().unwrap_or_default();
        let script = file.starts_with("bin/")
            || (file.contains('.')
                && SCRIPT_TYPES.contains(&extension.to_ascii_lowercase().as_str()));
        if script && scripts.len() < MAX_SCRIPTS {
            scripts.push(Script {
                path: file.clone(),
                digest: hex(Sha256::digest(&bytes).iter().take(6)),
            });
        }
    }
    let hash = hex(hasher.finalize().iter());
    let mut reader = Reader {
        root,
        files: tree.files.iter().map(String::as_str).collect(),
        problems: tree
            .skipped
            .iter()
            .map(|path| format!("{path} is a link and was left out."))
            .collect(),
    };
    let has_manifest = reader.files.contains(MANIFEST);
    let manifest = if has_manifest {
        let bytes = reader
            .read(MANIFEST)
            .ok_or("The plugin's plugin.json could not be read.")?;
        serde_json::from_slice::<Value>(&bytes)
            .ok()
            .filter(Value::is_object)
            .ok_or("The plugin's plugin.json is not valid.")?
    } else {
        entry
            .filter(|entry| entry.is_object())
            .cloned()
            .unwrap_or_else(|| serde_json::json!({}))
    };
    let fallback = |key: &str, limit: usize| {
        text(&manifest[key], limit).or_else(|| entry.and_then(|entry| text(&entry[key], limit)))
    };
    let name = fallback("name", 100)
        .filter(|name| valid_id(name))
        .ok_or("The plugin has no valid name.")?;

    let mut skills = Vec::new();
    let mut skill_folders = Vec::new();
    let mut skill_roots = vec!["./skills".to_string()];
    skill_roots.extend(paths(&manifest["skills"]));
    for declared in skill_roots {
        let Some(relative) = safe_relative(&declared) else {
            reader.problems.push(format!(
                "{declared} leaves the plugin folder and was ignored."
            ));
            continue;
        };
        let prefix = if relative.is_empty() {
            String::new()
        } else {
            format!("{relative}/")
        };
        for file in &tree.files {
            let Some(rest) = file
                .strip_prefix(&prefix)
                .and_then(|rest| rest.strip_suffix("SKILL.md"))
            else {
                continue;
            };
            // `SKILL.md` directly in the folder, or one level down.
            if !(rest.is_empty() || rest.ends_with('/')) {
                continue;
            }
            let folder = rest.trim_end_matches('/');
            if folder.contains('/') {
                continue;
            }
            let skill_folder = format!("{prefix}{folder}")
                .trim_end_matches('/')
                .to_string();
            let skill_name = skill_folder.rsplit('/').next().unwrap_or(&name).to_string();
            if skill_name.is_empty()
                || skill_folders
                    .iter()
                    .any(|(_, known)| *known == skill_folder)
            {
                continue;
            }
            skills.push(Named {
                name: skill_name.clone(),
                description: reader.description(file),
            });
            skill_folders.push((skill_name, skill_folder));
        }
    }

    let mut commands = Vec::new();
    match &manifest["commands"] {
        Value::Object(map) => {
            for (name, spec) in map.iter().take(200) {
                commands.push(Named {
                    name: name.clone(),
                    description: text(&spec["description"], 300).unwrap_or_default(),
                });
            }
        }
        Value::Null => {
            for file in markdown(&tree.files, "./commands") {
                commands.push(Named {
                    name: stem(&file),
                    description: reader.description(&file),
                });
            }
        }
        declared => {
            for path in paths(declared) {
                for file in markdown(&tree.files, &path) {
                    commands.push(Named {
                        name: stem(&file),
                        description: reader.description(&file),
                    });
                }
            }
        }
    }

    let mut agents = Vec::new();
    let agent_paths = match &manifest["agents"] {
        Value::Null => vec!["./agents".to_string()],
        declared => paths(declared),
    };
    for path in agent_paths {
        for file in markdown(&tree.files, &path) {
            agents.push(Named {
                name: stem(&file),
                description: reader.description(&file),
            });
        }
    }

    let mut also_runs = Vec::new();
    let mut hooks = Vec::new();
    if let Some(file) = reader.json("./hooks/hooks.json") {
        hooks_from(&file, &mut hooks);
    }
    reader.declared(
        &manifest["hooks"].clone(),
        &mut |value: &Value| hooks_from(value, &mut hooks),
        &mut |_: &str| {},
    );

    let mut mcp_servers = Vec::new();
    if let Some(file) = reader.json("./.mcp.json") {
        servers_from(&file, &mut mcp_servers);
    }
    let mut bundles = Vec::new();
    reader.declared(
        &manifest["mcpServers"].clone(),
        &mut |value: &Value| servers_from(value, &mut mcp_servers),
        &mut |path: &str| bundles.push(path.to_string()),
    );
    for bundle in bundles {
        also_runs.push(Runs {
            kind: "MCP bundle".into(),
            name: bundle.rsplit('/').next().unwrap_or(&bundle).to_string(),
            command: bundle,
        });
    }

    if let Some(file) = reader.json("./.lsp.json") {
        processes_from("Language server", &file, &mut also_runs);
    }
    reader.declared(
        &manifest["lspServers"].clone(),
        &mut |value: &Value| processes_from("Language server", value, &mut also_runs),
        &mut |_: &str| {},
    );
    if let Some(file) = reader.json("./monitors/monitors.json") {
        processes_from("Monitor", &file, &mut also_runs);
    }
    reader.declared(
        &manifest["experimental"]["monitors"].clone(),
        &mut |value: &Value| processes_from("Monitor", value, &mut also_runs),
        &mut |_: &str| {},
    );

    let mut other = Vec::new();
    for (folder, label) in [
        ("output-styles", "output styles"),
        ("themes", "themes"),
        ("workflows", "workflows"),
        ("bin", "programs on the shell path"),
    ] {
        let count = count_below(&tree.files, folder);
        if count > 0 {
            other.push(format!("{count} {label}"));
        }
    }

    Ok(Inventory {
        display_name: fallback("displayName", 120),
        version: fallback("version", 60),
        description: fallback("description", 600).unwrap_or_default(),
        author: author(&manifest["author"])
            .or_else(|| entry.and_then(|entry| author(&entry["author"]))),
        homepage: fallback("homepage", 300).filter(|url| url.starts_with("https://")),
        license: fallback("license", 60),
        name,
        skills,
        commands,
        agents,
        hooks,
        mcp_servers,
        also_runs,
        scripts,
        other,
        files: tree.files.len(),
        bytes: tree.bytes,
        hash,
        problems: reader.problems,
        has_manifest,
        skill_folders,
    })
}

/// The manifest written for a plugin that has none, from its marketplace entry.
pub fn manifest_from_entry(entry: &Value) -> Value {
    let mut manifest = entry.as_object().cloned().unwrap_or_default();
    for key in ["source", "category", "tags", "strict", "relevance"] {
        manifest.remove(key);
    }
    Value::Object(manifest)
}

impl Inventory {
    /// One line for everything the plugin can run, in a stable order. This is
    /// what a person approves; a later version with different lines asks again.
    pub fn runs(&self) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for hook in &self.hooks {
            lines.push(format!(
                "Hook on {}{} ({}): {}",
                hook.event,
                hook.matcher
                    .as_deref()
                    .map(|matcher| format!(" for {matcher}"))
                    .unwrap_or_default(),
                hook.kind,
                hook.command
            ));
        }
        for server in &self.mcp_servers {
            let env = server
                .env
                .iter()
                .map(|(key, value)| format!(" {key}={value}"))
                .collect::<String>();
            lines.push(format!(
                "MCP server {} ({}): {}{env}",
                server.name,
                server.transport,
                server.line()
            ));
        }
        for process in &self.also_runs {
            lines.push(format!(
                "{} {}: {}",
                process.kind, process.name, process.command
            ));
        }
        for script in &self.scripts {
            lines.push(format!("Script {} [{}]", script.path, script.digest));
        }
        lines.sort();
        lines.dedup();
        lines
    }
}

/// What changed between the approved lines and a new version's.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

impl Change {
    pub fn is_empty(&self) -> bool {
        self.added.is_empty() && self.removed.is_empty()
    }
}

pub fn runs_change(approved: &[String], current: &[String]) -> Change {
    let old: HashSet<&String> = approved.iter().collect();
    let new: HashSet<&String> = current.iter().collect();
    Change {
        added: current
            .iter()
            .filter(|line| !old.contains(line))
            .cloned()
            .collect(),
        removed: approved
            .iter()
            .filter(|line| !new.contains(line))
            .cloned()
            .collect(),
    }
}
