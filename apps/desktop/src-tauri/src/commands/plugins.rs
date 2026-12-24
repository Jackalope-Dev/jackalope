//! Plugins and the marketplaces they come from. A plugin is a Claude Code
//! plugin (`.claude-plugin/plugin.json` with skills, commands, agents, hooks and
//! MCP servers) and a marketplace is a Claude Code marketplace
//! (`.claude-plugin/marketplace.json`), so both work here unchanged.
//!
//! Marketplace and plugin content is untrusted data. Browsing only reads files;
//! installing copies them into the app data directory (or a project's
//! Git-excluded `.jackalope/plugins`) after the person approves the exact
//! content they were shown. A plugin's hooks and servers run only inside an
//! agent that supports them: Claude Code loads the installed folder through
//! `--plugin-dir` (see [`claude_args`]); other agents get skills and MCP
//! connections (see `projection`).

use super::mcp::McpServerConfig;
use super::tasks::TaskRuntime;
use manifest::{Catalog, Change, Entry, Inventory, PluginSource};
use projection::{SkillStep, Support};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock};
use store::{Install, Marketplace, Paths, Scope, Source};
use tauri::State;

pub mod fetch;
pub mod manifest;
pub mod projection;
pub mod store;
#[cfg(test)]
mod tests;

macro_rules! tauri_commands {
    ($next:ident $finish:ident [$($done:tt)*] $($rest:tt)*) => {
        $next!($finish [$($done)*
            commands::plugins::plugins_overview,
            commands::plugins::plugins_marketplace_add,
            commands::plugins::plugins_marketplace_refresh,
            commands::plugins::plugins_marketplace_remove,
            commands::plugins::plugins_inspect,
            commands::plugins::plugins_install,
            commands::plugins::plugins_uninstall,
            commands::plugins::plugins_set_enabled,
        ] $($rest)*)
    };
}
pub(crate) use tauri_commands;

const NOT_ADDED: &str = "That marketplace is not added.";
const NOT_INSTALLED: &str = "That plugin is not installed.";
const NOT_LISTED: &str = "That plugin is no longer listed in its marketplace.";
const LINK_ONLY: &str =
    "This marketplace was added by link. Add its repository to install plugins kept inside it.";
const CHANGED: &str = "The plugin changed after you reviewed it. Review it again.";

#[derive(Clone)]
struct Project {
    id: String,
    name: String,
    path: PathBuf,
}

/// What a command needs from the runtime, taken before work moves off the
/// async thread.
#[derive(Clone)]
struct Context {
    paths: Paths,
    projects: Vec<Project>,
}

impl Context {
    fn new(runtime: &TaskRuntime) -> Self {
        Self {
            paths: Paths::new(runtime.data_directory()),
            projects: super::project_registry::list(runtime)
                .into_iter()
                .map(|project| Project {
                    id: project.id,
                    name: project.name,
                    path: PathBuf::from(project.path),
                })
                .collect(),
        }
    }

    fn project(&self, id: &str) -> Result<&Project, String> {
        self.projects
            .iter()
            .find(|project| project.id == id)
            .ok_or_else(|| super::project_registry::NOT_REGISTERED.to_string())
    }
}

/// Held while saved state or installed folders change. Never held across a
/// network fetch.
fn lock() -> MutexGuard<'static, ()> {
    static LOCK: Mutex<()> = Mutex::new(());
    LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|error| error.to_string())?
}

fn now() -> String {
    chrono::Utc::now().to_rfc3339()
}

/// Inventories already read this run, by where they were read from. Folders
/// under these keys never change in place: a refresh or update writes a new one.
fn cached(
    key: String,
    read: impl FnOnce() -> Result<Inventory, String>,
) -> Result<Inventory, String> {
    static CACHE: OnceLock<Mutex<HashMap<String, Inventory>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(found) = cache.lock().ok().and_then(|cache| cache.get(&key).cloned()) {
        return Ok(found);
    }
    let inventory = read()?;
    if let Ok(mut cache) = cache.lock() {
        if cache.len() > 2_000 {
            cache.clear();
        }
        cache.insert(key, inventory.clone());
    }
    Ok(inventory)
}

#[derive(Serialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct Counts {
    pub skills: usize,
    pub commands: usize,
    pub agents: usize,
    pub hooks: usize,
    pub mcp_servers: usize,
}

impl Counts {
    fn of(inventory: &Inventory) -> Self {
        Self {
            skills: inventory.skills.len(),
            commands: inventory.commands.len(),
            agents: inventory.agents.len(),
            hooks: inventory.hooks.len(),
            mcp_servers: inventory.mcp_servers.len(),
        }
    }
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MarketplaceView {
    pub name: String,
    pub source: String,
    pub owner: Option<String>,
    pub description: Option<String>,
    pub commit: Option<String>,
    pub fetched_at: Option<String>,
    pub error: Option<String>,
    pub plugins: usize,
    /// Entries left out because they were malformed.
    pub skipped: usize,
    /// Jackalope's own directory.
    pub own: bool,
    /// A folder on this computer, read in place.
    pub local: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct PluginCard {
    /// `<plugin>@<marketplace>`.
    pub id: String,
    pub name: String,
    pub marketplace: String,
    pub description: String,
    pub author: Option<String>,
    pub category: Option<String>,
    pub keywords: Vec<String>,
    pub version: Option<String>,
    pub origin: String,
    pub pinned: bool,
    /// Why it cannot be installed here.
    pub unavailable: Option<String>,
    /// Known once the files are on this computer.
    pub counts: Option<Counts>,
    pub installed: Vec<String>,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct InstallView {
    pub id: String,
    pub plugin: String,
    pub marketplace: String,
    pub scope: Scope,
    /// The project's name for a one-project install.
    pub project: Option<String>,
    pub enabled: bool,
    pub version: Option<String>,
    pub origin: String,
    pub commit: Option<String>,
    pub installed_at: String,
    /// The installed folder is gone.
    pub missing: bool,
    /// Its marketplace still lists it.
    pub listed: bool,
    pub update_available: bool,
    pub inventory: Option<Inventory>,
    pub notes: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct AddRequest {
    /// `owner/repo`, a Git address or an HTTPS link to a `marketplace.json`.
    pub source: String,
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
}

/// A marketplace the person already added to Claude Code.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct ClaudeMarketplace {
    pub name: String,
    pub source: String,
    pub add: AddRequest,
    pub added: bool,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub marketplaces: Vec<MarketplaceView>,
    pub plugins: Vec<PluginCard>,
    pub installs: Vec<InstallView>,
    pub claude_marketplaces: Vec<ClaudeMarketplace>,
    pub support: Vec<Support>,
}

/// The folder holding a marketplace's `.claude-plugin/marketplace.json`.
fn catalog_root(paths: &Paths, name: &str, marketplace: &Marketplace) -> PathBuf {
    if let Some(folder) = &marketplace.folder {
        return folder.clone();
    }
    let mut root = paths.marketplace(name);
    for part in marketplace
        .source
        .path()
        .into_iter()
        .flat_map(|path| path.split('/'))
    {
        root.push(part);
    }
    root
}

fn read_catalog(root: &Path) -> Result<Catalog, String> {
    let bytes = super::history::read_bounded(
        &root.join(".claude-plugin").join("marketplace.json"),
        manifest::MAX_MARKETPLACE_BYTES,
    )
    .map_err(|_| "This marketplace has no .claude-plugin/marketplace.json.".to_string())?;
    manifest::parse_catalog(&bytes)
}

/// The inventory of a plugin kept inside its marketplace's local copy.
fn local_inventory(
    name: &str,
    marketplace: &Marketplace,
    root: &Path,
    entry: &Entry,
) -> Result<Inventory, String> {
    let PluginSource::Relative(path) = &entry.source else {
        return Err("The plugin is not kept inside its marketplace.".into());
    };
    if marketplace.folder.is_none() && matches!(marketplace.source, Source::Url { .. }) {
        return Err(LINK_ONLY.into());
    }
    let directory = manifest::resolve_inside(root, path)?;
    // A local folder changes in place, so it is read every time.
    if marketplace.folder.is_some() {
        return manifest::read_inventory(&directory, Some(&entry.raw));
    }
    cached(
        format!(
            "market:{name}:{}:{}",
            marketplace.commit.as_deref().unwrap_or_default(),
            entry.name
        ),
        || manifest::read_inventory(&directory, Some(&entry.raw)),
    )
}

fn unsupported(kind: &str) -> &'static str {
    match kind {
        "npm" => "Plugins published to npm can't be installed here yet.",
        "archive" => "Plugins published as an archive can't be installed here yet.",
        "command" => {
            "This plugin comes from a command run on your computer, which Jackalope does not run."
        }
        _ => "This entry does not say where the plugin's files are.",
    }
}

fn card(
    name: &str,
    marketplace: &Marketplace,
    root: &Path,
    entry: &Entry,
    installs: &[Install],
) -> PluginCard {
    let (unavailable, counts) = match &entry.source {
        PluginSource::Relative(_) => match local_inventory(name, marketplace, root, entry) {
            Ok(inventory) => (None, Some(Counts::of(&inventory))),
            Err(error) => (Some(error), None),
        },
        PluginSource::Unsupported(kind) => (Some(unsupported(kind).to_string()), None),
        _ => (None, None),
    };
    PluginCard {
        id: format!("{}@{name}", entry.name),
        name: entry.name.clone(),
        marketplace: name.into(),
        description: entry.description.clone(),
        author: entry.author.clone(),
        category: entry.category.clone(),
        keywords: entry.keywords.clone(),
        version: entry.version.clone(),
        origin: entry.source.label(),
        pinned: entry.source.pinned(),
        unavailable,
        counts,
        installed: installs
            .iter()
            .filter(|install| install.marketplace == name && install.plugin == entry.name)
            .map(|install| install.id.clone())
            .collect(),
    }
}

/// The address and optional branch and folder of a marketplace to add.
pub fn parse_source(request: &AddRequest) -> Result<Source, String> {
    let text = request.source.trim();
    let trimmed = |value: &Option<String>| {
        value
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_string)
    };
    let invalid_reference = || "That branch, tag or commit is not valid.".to_string();
    let reference = match trimmed(&request.reference) {
        Some(reference) if manifest::valid_reference(&reference) => Some(reference),
        Some(_) => return Err(invalid_reference()),
        None => None,
    };
    let path = match trimmed(&request.path) {
        Some(path) => {
            let path = manifest::safe_relative(&path).ok_or("That folder is not valid.")?;
            (!path.is_empty()).then_some(path)
        }
        None => None,
    };
    if let Some(rest) = text.strip_prefix("https://github.com/") {
        let repo = rest.trim_end_matches('/').trim_end_matches(".git");
        if manifest::valid_repo(repo) {
            return Ok(Source::Github {
                repo: repo.into(),
                reference,
                path,
            });
        }
    }
    let file = text.split(['?', '#']).next().unwrap_or_default();
    if text.starts_with("https://") && file.ends_with(".json") {
        return reqwest::Url::parse(text)
            .map(|_| Source::Url { url: text.into() })
            .map_err(|_| "That link is not valid.".to_string());
    }
    // `owner/repo`, optionally followed by `@branch` or `#branch`.
    let (repo, inline) = text
        .split_once(['@', '#'])
        .map_or((text, None), |(repo, reference)| (repo, Some(reference)));
    if manifest::valid_repo(repo) {
        let reference = match inline {
            Some(inline) if manifest::valid_reference(inline) => Some(inline.to_string()),
            Some(_) => return Err(invalid_reference()),
            None => reference,
        };
        return Ok(Source::Github {
            repo: repo.into(),
            reference,
            path,
        });
    }
    if manifest::valid_remote(text) {
        return Ok(Source::Git {
            url: text.into(),
            reference,
            path,
        });
    }
    Err("Enter owner/repo, a Git address or an HTTPS link to a marketplace.json.".into())
}

/// Marketplaces recorded in Claude Code's `known_marketplaces.json`, read only.
fn claude_marketplaces(state: &store::State) -> Vec<ClaudeMarketplace> {
    let Some(base) = std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| super::platform::home_dir().map(|home| home.join(".claude")))
    else {
        return vec![];
    };
    let Ok(bytes) = super::history::read_bounded(
        &base.join("plugins").join("known_marketplaces.json"),
        1_000_000,
    ) else {
        return vec![];
    };
    let Ok(serde_json::Value::Object(known)) = serde_json::from_slice::<serde_json::Value>(&bytes)
    else {
        return vec![];
    };
    known
        .iter()
        .take(200)
        .filter_map(|(name, record)| {
            let source = &record["source"];
            let field = |key: &str| source[key].as_str().map(str::to_string);
            let add = match source["source"].as_str()? {
                "github" => AddRequest {
                    source: field("repo")?,
                    reference: field("ref"),
                    path: field("path"),
                },
                "git" => AddRequest {
                    source: field("url")?,
                    reference: field("ref"),
                    path: field("path"),
                },
                "url" => AddRequest {
                    source: field("url")?,
                    reference: None,
                    path: None,
                },
                _ => return None,
            };
            let parsed = parse_source(&add).ok()?;
            manifest::valid_id(name).then(|| ClaudeMarketplace {
                name: name.clone(),
                source: parsed.label(),
                added: state.marketplaces.contains_key(name)
                    || state
                        .marketplaces
                        .values()
                        .any(|marketplace| marketplace.source == parsed),
                add,
            })
        })
        .collect()
}

fn overview(context: &Context) -> Overview {
    let state = store::load(&context.paths);
    let mut marketplaces = Vec::new();
    let mut plugins = Vec::new();
    let mut catalogs: HashMap<&str, (PathBuf, Catalog)> = HashMap::new();
    for (name, marketplace) in &state.marketplaces {
        let root = catalog_root(&context.paths, name, marketplace);
        let (catalog, problem) = match marketplace.fetched_at {
            Some(_) => match read_catalog(&root) {
                Ok(catalog) => (Some(catalog), None),
                Err(error) => (None, Some(error)),
            },
            None => (None, None),
        };
        marketplaces.push(MarketplaceView {
            name: name.clone(),
            source: marketplace.label(),
            owner: catalog.as_ref().map(|catalog| catalog.owner.clone()),
            description: catalog
                .as_ref()
                .and_then(|catalog| catalog.description.clone()),
            commit: marketplace.commit.clone(),
            fetched_at: marketplace.fetched_at.clone(),
            error: marketplace.error.clone().or(problem),
            plugins: catalog.as_ref().map_or(0, |catalog| catalog.plugins.len()),
            skipped: catalog.as_ref().map_or(0, |catalog| catalog.skipped),
            own: name == store::DEFAULT_MARKETPLACE
                && marketplace.source == Source::default_marketplace(),
            local: marketplace.folder.is_some(),
        });
        if let Some(catalog) = catalog {
            for entry in &catalog.plugins {
                plugins.push(card(name, marketplace, &root, entry, &state.installs));
            }
            catalogs.insert(name.as_str(), (root, catalog));
        }
    }
    let installs = state
        .installs
        .iter()
        .map(|install| {
            let missing = !install.directory.is_dir();
            let inventory = (!missing)
                .then(|| {
                    cached(format!("dir:{}", install.directory.display()), || {
                        manifest::read_inventory(&install.directory, None)
                    })
                    .ok()
                })
                .flatten();
            let listing = state.marketplaces.get(&install.marketplace);
            let entry = catalogs
                .get(install.marketplace.as_str())
                .and_then(|(root, catalog)| {
                    catalog
                        .plugins
                        .iter()
                        .find(|entry| entry.name == install.plugin)
                        .map(|entry| (root, entry))
                });
            let update_available = match (entry, listing) {
                (Some((root, entry)), Some(listing)) => match &entry.source {
                    PluginSource::Relative(_) => {
                        local_inventory(&install.marketplace, listing, root, entry)
                            .is_ok_and(|inventory| inventory.hash != install.hash)
                    }
                    PluginSource::Github { sha: Some(sha), .. }
                    | PluginSource::Git { sha: Some(sha), .. }
                    | PluginSource::Subdir { sha: Some(sha), .. } => {
                        install.commit.as_deref() != Some(sha.as_str())
                    }
                    _ => false,
                },
                _ => false,
            };
            InstallView {
                id: install.id.clone(),
                plugin: install.plugin.clone(),
                marketplace: install.marketplace.clone(),
                scope: install.scope.clone(),
                project: match &install.scope {
                    Scope::User => None,
                    Scope::Project { project_id } => Some(
                        context
                            .project(project_id)
                            .map_or_else(|_| "A removed project".to_string(), |p| p.name.clone()),
                    ),
                },
                enabled: install.enabled,
                version: install.version.clone(),
                origin: install.origin.clone(),
                commit: install.commit.clone(),
                installed_at: install.installed_at.clone(),
                missing,
                listed: entry.is_some(),
                update_available,
                inventory,
                notes: install.notes.clone(),
            }
        })
        .collect();
    Overview {
        marketplaces,
        plugins,
        installs,
        claude_marketplaces: claude_marketplaces(&state),
        support: super::agents::builtin()
            .map(|agent| {
                projection::support(
                    &agent.id,
                    &agent.name,
                    agent.shared_skills,
                    &agent.capabilities.direct,
                )
            })
            .collect(),
    }
}

struct Fetched {
    staging: PathBuf,
    catalog: Catalog,
    commit: Option<String>,
}

fn fill_staging(
    staging: &Path,
    source: &Source,
    body: Option<Vec<u8>>,
) -> Result<(Catalog, Option<String>), String> {
    let commit = match (source.remote(), body) {
        (Some(remote), _) => Some(fetch::fetch_repository(
            &remote,
            source.reference(),
            source.path(),
            staging,
        )?),
        (None, Some(body)) => {
            let folder = staging.join(".claude-plugin");
            std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
            std::fs::write(folder.join("marketplace.json"), body)
                .map_err(|error| error.to_string())?;
            None
        }
        (None, None) => return Err("The marketplace could not be reached.".into()),
    };
    let root = match source.path() {
        Some(path) => manifest::resolve_inside(staging, path)
            .map_err(|_| "That folder is not in the repository.".to_string())?,
        None => staging.to_path_buf(),
    };
    let catalog = read_catalog(&root)?;
    let anthropic = matches!(
        source,
        Source::Github { repo, .. } if repo.to_ascii_lowercase().starts_with("anthropics/")
    );
    manifest::allowed_marketplace_name(&catalog.name, anthropic)?;
    Ok((catalog, commit))
}

/// Fetches a marketplace into a staging folder and reads its catalog. `body`
/// is the downloaded file of a URL catalog.
fn fetch_marketplace(
    paths: &Paths,
    source: &Source,
    body: Option<Vec<u8>>,
) -> Result<Fetched, String> {
    let staging = paths.staging();
    match fill_staging(&staging, source, body) {
        Ok((catalog, commit)) => Ok(Fetched {
            staging,
            catalog,
            commit,
        }),
        Err(error) => {
            let _ = fetch::remove_tree(&staging);
            Err(error)
        }
    }
}

async fn catalog_body(source: &Source) -> Result<Option<Vec<u8>>, String> {
    match source {
        Source::Url { url } => fetch::fetch_catalog(url).await.map(Some),
        _ => Ok(None),
    }
}

fn keep_marketplace(
    paths: &Paths,
    state: &mut store::State,
    source: Source,
    fetched: Fetched,
) -> Result<(), String> {
    fetch::replace(&fetched.staging, &paths.marketplace(&fetched.catalog.name))?;
    state.marketplaces.insert(
        fetched.catalog.name,
        Marketplace {
            source,
            folder: None,
            commit: fetched.commit,
            fetched_at: Some(now()),
            error: None,
        },
    );
    store::save(paths, state)
}

fn refresh_one(
    context: &Context,
    name: &str,
    source: Source,
    body: Result<Option<Vec<u8>>, String>,
) -> Result<(), String> {
    let fetched = body.and_then(|body| fetch_marketplace(&context.paths, &source, body));
    let _guard = lock();
    let mut state = store::load(&context.paths);
    if !state.marketplaces.contains_key(name) {
        if let Ok(fetched) = fetched {
            let _ = fetch::remove_tree(&fetched.staging);
        }
        return Ok(());
    }
    let problem = match fetched {
        Ok(fetched) if fetched.catalog.name == name => {
            return keep_marketplace(&context.paths, &mut state, source, fetched);
        }
        Ok(fetched) => {
            let _ = fetch::remove_tree(&fetched.staging);
            format!(
                "This marketplace now calls itself {}. {RENAMED}",
                fetched.catalog.name
            )
        }
        Err(error) => error,
    };
    if let Some(marketplace) = state.marketplaces.get_mut(name) {
        marketplace.error = Some(problem);
    }
    store::save(&context.paths, &state)
}

const RENAMED: &str = "Remove it and add it again.";

/// The folder an absolute path names, for a marketplace kept on this computer.
/// `~/` stands for the home folder.
fn local_folder(text: &str) -> Option<PathBuf> {
    let text = text.trim().trim_matches('"');
    if text.contains('\0') {
        return None;
    }
    if let Some(rest) = text.strip_prefix("~/") {
        return super::platform::home_dir().map(|home| home.join(rest));
    }
    let path = Path::new(text);
    path.is_absolute().then(|| path.to_path_buf())
}

/// Adds a folder on this computer as a marketplace that is read in place:
/// nothing is copied until a plugin from it is installed. A folder that uses
/// the name of Jackalope's own marketplace stands in for it until removed.
fn add_local(context: &Context, folder: &Path) -> Result<String, String> {
    let folder = dunce::canonicalize(folder)
        .ok()
        .filter(|folder| folder.is_dir())
        .ok_or("That folder does not exist on this computer.")?;
    let catalog = read_catalog(&folder)?;
    manifest::allowed_marketplace_name(&catalog.name, false)?;
    let _guard = lock();
    let mut state = store::load(&context.paths);
    if state
        .marketplaces
        .values()
        .any(|marketplace| marketplace.folder.as_deref() == Some(folder.as_path()))
    {
        return Err("That marketplace is already added.".into());
    }
    let replaces_default = match state.marketplaces.get(&catalog.name) {
        Some(existing)
            if catalog.name == store::DEFAULT_MARKETPLACE
                && existing.folder.is_none()
                && existing.source == Source::default_marketplace() =>
        {
            true
        }
        Some(_) => {
            return Err(format!(
                "A marketplace named {} is already added. Remove it to add this one.",
                catalog.name
            ))
        }
        None => false,
    };
    state
        .marketplaces
        .insert(catalog.name.clone(), Marketplace::local(folder, now()));
    store::save(&context.paths, &state)?;
    if replaces_default {
        let _ = fetch::remove_tree(&context.paths.marketplace(&catalog.name));
    }
    Ok(catalog.name)
}

/// Reads a local marketplace's catalog again and records whether it still loads.
fn refresh_local(context: &Context, name: &str, folder: &Path) -> Result<(), String> {
    let outcome = read_catalog(folder).and_then(|catalog| {
        if catalog.name == name {
            Ok(())
        } else {
            Err(format!(
                "This marketplace now calls itself {}. {RENAMED}",
                catalog.name
            ))
        }
    });
    let _guard = lock();
    let mut state = store::load(&context.paths);
    let Some(marketplace) = state
        .marketplaces
        .get_mut(name)
        .filter(|marketplace| marketplace.folder.as_deref() == Some(folder))
    else {
        return Ok(());
    };
    match outcome {
        Ok(()) => {
            marketplace.fetched_at = Some(now());
            marketplace.error = None;
        }
        Err(error) => marketplace.error = Some(error),
    }
    store::save(&context.paths, &state)
}

struct Located {
    listing: Marketplace,
    root: PathBuf,
    entry: Entry,
}

fn locate(paths: &Paths, marketplace: &str, plugin: &str) -> Result<Located, String> {
    let listing = store::load(paths)
        .marketplaces
        .get(marketplace)
        .cloned()
        .ok_or(NOT_ADDED)?;
    let root = catalog_root(paths, marketplace, &listing);
    let entry = read_catalog(&root)?
        .plugins
        .into_iter()
        .find(|entry| entry.name == plugin)
        .ok_or(NOT_LISTED)?;
    Ok(Located {
        listing,
        root,
        entry,
    })
}

/// A plugin's files on this computer, ready to read.
struct Materialized {
    directory: PathBuf,
    commit: Option<String>,
}

/// Finds or fetches the files of a marketplace entry. `reuse` accepts files
/// fetched earlier even when the entry follows a branch, so an install gets
/// exactly what was reviewed.
fn materialize(paths: &Paths, located: &Located, reuse: bool) -> Result<Materialized, String> {
    let (remote, sparse, reference, sha) = match &located.entry.source {
        PluginSource::Relative(path) => {
            if located.listing.folder.is_none()
                && matches!(located.listing.source, Source::Url { .. })
            {
                return Err(LINK_ONLY.into());
            }
            return Ok(Materialized {
                directory: manifest::resolve_inside(&located.root, path)?,
                commit: located.listing.commit.clone(),
            });
        }
        PluginSource::Github {
            repo,
            reference,
            sha,
        } => (
            format!("https://github.com/{repo}.git"),
            None,
            reference,
            sha,
        ),
        PluginSource::Git {
            url,
            reference,
            sha,
        } => (url.clone(), None, reference, sha),
        PluginSource::Subdir {
            url,
            path,
            reference,
            sha,
        } => (url.clone(), Some(path.as_str()), reference, sha),
        PluginSource::Unsupported(kind) => return Err(unsupported(kind).into()),
    };
    let revision = sha.as_deref().or(reference.as_deref());
    let key: String = Sha256::digest(format!(
        "{remote}\0{}\0{}",
        sparse.unwrap_or_default(),
        revision.unwrap_or_default()
    ))
    .iter()
    .take(8)
    .map(|byte| format!("{byte:02x}"))
    .collect();
    let directory = paths.previews().join(&key);
    let commit_file = paths.previews().join(format!("{key}.commit"));
    let inside = |directory: &Path| match sparse {
        Some(path) => manifest::resolve_inside(directory, path),
        None => Ok(directory.to_path_buf()),
    };
    if (reuse || sha.is_some()) && directory.is_dir() {
        if let Ok(commit) = std::fs::read_to_string(&commit_file) {
            return Ok(Materialized {
                directory: inside(&directory)?,
                commit: Some(commit.trim().to_string()),
            });
        }
    }
    let staging = paths.staging();
    let commit = match fetch::fetch_repository(&remote, revision, sparse, &staging) {
        Ok(commit) => commit,
        Err(error) => {
            let _ = fetch::remove_tree(&staging);
            return Err(error);
        }
    };
    if sha.as_ref().is_some_and(|sha| *sha != commit) {
        let _ = fetch::remove_tree(&staging);
        return Err("The fetched commit is not the one the marketplace pins.".into());
    }
    fetch::replace(&staging, &directory)?;
    std::fs::write(&commit_file, &commit).map_err(|error| error.to_string())?;
    Ok(Materialized {
        directory: inside(&directory)?,
        commit: Some(commit),
    })
}

fn examine(
    context: &Context,
    marketplace: &str,
    plugin: &str,
    reuse: bool,
) -> Result<(Located, Materialized, Inventory), String> {
    if !manifest::valid_id(marketplace) || !manifest::valid_id(plugin) {
        return Err(NOT_LISTED.into());
    }
    let located = locate(&context.paths, marketplace, plugin)?;
    let files = materialize(&context.paths, &located, reuse)?;
    let inventory = manifest::read_inventory(&files.directory, Some(&located.entry.raw))?;
    Ok((located, files, inventory))
}

/// How an installed copy compares with what the marketplace offers now.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct InstalledCopy {
    pub id: String,
    pub scope: Scope,
    /// The same files are installed.
    pub same: bool,
    /// What it would run differently from what was approved.
    pub change: Change,
}

/// Everything shown before installing: what the plugin adds, what it runs and
/// where it comes from.
#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    pub plugin: String,
    pub marketplace: String,
    pub marketplace_source: String,
    pub origin: String,
    pub commit: Option<String>,
    pub pinned: bool,
    pub inventory: Inventory,
    /// One line for each thing the plugin can run.
    pub runs: Vec<String>,
    pub installed: Vec<InstalledCopy>,
}

fn origin(located: &Located) -> String {
    match &located.entry.source {
        PluginSource::Relative(path) if path.is_empty() => located.listing.label(),
        PluginSource::Relative(path) => format!("{} · {path}", located.listing.label()),
        source => source.label(),
    }
}

struct Pending {
    /// The install whose saved connections are recorded afterwards.
    id: Option<String>,
    save: Vec<McpServerConfig>,
    delete: Vec<(String, String)>,
}

fn owner(install: &Install) -> String {
    format!("{}@{}", install.plugin, install.marketplace)
}

/// Removes what was delivered to other agents and returns the saved
/// connections to delete.
fn withdraw(install: &mut Install) -> Vec<(String, String)> {
    let owner = owner(install);
    for folder in install.skill_folders.drain(..) {
        projection::remove_skill(&folder, &owner);
    }
    std::mem::take(&mut install.connections)
}

/// Writes the plugin's skills for other agents and returns the connections to
/// save for its MCP servers. What cannot be delivered is noted on the install.
fn deliver(
    context: &Context,
    inventory: &Inventory,
    install: &mut Install,
) -> Vec<McpServerConfig> {
    let owner = owner(install);
    install.notes.clear();
    install.skill_folders.clear();
    if install.scope != Scope::User {
        if !inventory.skill_folders.is_empty() {
            install
                .notes
                .push("Skills from a one-project install reach Claude Code only.".into());
        }
    } else if let Some(target) = projection::skills_folder() {
        for step in projection::plan_skills(
            &inventory.skill_folders,
            &target,
            &owner,
            projection::existing,
        ) {
            match step {
                SkillStep::Write { name, from, to } => {
                    match projection::write_skill(&install.directory, &from, &to, &owner) {
                        Ok(()) => install.skill_folders.push(to),
                        Err(error) => install.notes.push(format!(
                            "The {name} skill was not copied for other agents: {error}."
                        )),
                    }
                }
                SkillStep::Skip { name, reason } => install.notes.push(format!(
                    "The {name} skill was not copied for other agents: {reason}."
                )),
            }
        }
    }
    let agents: Vec<(String, Vec<String>)> = super::agents::builtin()
        .filter(|agent| agent.id != "claude")
        .map(|agent| (agent.id.clone(), agent.capabilities.direct.clone()))
        .collect();
    let (connections, notes) = projection::connections(
        inventory,
        &install.plugin,
        &install.marketplace,
        &install.directory,
        &context.paths.data(&install.plugin, &install.marketplace),
        &agents,
    );
    install.notes.extend(notes);
    let scope = match &install.scope {
        Scope::User => "global".to_string(),
        Scope::Project { project_id } => format!("project:{project_id}"),
    };
    connections
        .into_iter()
        .map(|connection| McpServerConfig {
            id: connection.id,
            name: connection.name,
            scope: scope.clone(),
            transport: connection.transport,
            command: connection.command,
            args: connection.args,
            env: connection.env.into_iter().collect(),
            url: connection.url,
            description: Some(connection.description),
            enabled: Some(true),
            discovery: false,
            managed: true,
            agents: Some(connection.agents),
            extra: serde_json::Map::new(),
        })
        .collect()
}

/// Removes an installed copy, only from a folder Jackalope installs into.
fn remove_copy(context: &Context, directory: &Path) {
    let ours = directory.starts_with(context.paths.cache())
        || context
            .projects
            .iter()
            .any(|project| directory.starts_with(project.path.join(".jackalope").join("plugins")));
    if ours {
        let _ = fetch::remove_tree(directory);
    }
}

fn install(
    context: &Context,
    marketplace: &str,
    plugin: &str,
    scope: Scope,
    hash: &str,
) -> Result<Pending, String> {
    let (located, files, inventory) = examine(context, marketplace, plugin, true)?;
    if inventory.hash != hash {
        return Err(CHANGED.into());
    }
    let project = match &scope {
        Scope::User => None,
        Scope::Project { project_id } => Some(context.project(project_id)?),
    };
    let short = &inventory.hash[..12];
    let directory = match project {
        Some(project) => project.path.join(".jackalope").join("plugins"),
        None => context.paths.cache(),
    }
    .join(marketplace)
    .join(plugin)
    .join(short);
    if !directory.is_dir() {
        let parent = directory
            .parent()
            .ok_or("The install folder is not valid.")?;
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
        let staging = parent.join(format!("{short}.{}.tmp", uuid::Uuid::new_v4()));
        let copied = manifest::walk(&files.directory)
            .and_then(|tree| manifest::copy_tree(&files.directory, &tree, &staging))
            .and_then(|()| {
                if inventory.has_manifest {
                    return Ok(());
                }
                // Claude Code reads a marketplace entry as the manifest of a plugin
                // without one; `--plugin-dir` sees only the folder, so write it.
                let folder = staging.join(".claude-plugin");
                std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
                let manifest = manifest::manifest_from_entry(&located.entry.raw);
                std::fs::write(
                    folder.join("plugin.json"),
                    serde_json::to_vec_pretty(&manifest).map_err(|error| error.to_string())?,
                )
                .map_err(|error| error.to_string())
            })
            .and_then(|()| {
                std::fs::rename(&staging, &directory).map_err(|error| error.to_string())
            });
        if let Err(error) = copied {
            let _ = fetch::remove_tree(&staging);
            return Err(error);
        }
    }
    if let Some(project) = project {
        super::tasks::preparation::exclude_marker(&project.path);
    }
    let _guard = lock();
    let mut state = store::load(&context.paths);
    let id = store::install_id(plugin, marketplace, &scope);
    let mut delete = Vec::new();
    if let Some(index) = state.installs.iter().position(|install| install.id == id) {
        let mut previous = state.installs.remove(index);
        delete = withdraw(&mut previous);
        if previous.directory != directory
            && !state
                .installs
                .iter()
                .any(|other| other.directory == previous.directory)
        {
            remove_copy(context, &previous.directory);
        }
    }
    let mut install = Install {
        id: id.clone(),
        plugin: plugin.into(),
        marketplace: marketplace.into(),
        scope,
        enabled: true,
        version: inventory.version.clone(),
        origin: origin(&located),
        commit: files.commit,
        hash: inventory.hash.clone(),
        approved: inventory.runs(),
        installed_at: now(),
        directory,
        skill_folders: Vec::new(),
        connections: Vec::new(),
        notes: Vec::new(),
    };
    let save = deliver(context, &inventory, &mut install);
    state.installs.push(install);
    store::save(&context.paths, &state)?;
    Ok(Pending {
        id: Some(id),
        save,
        delete,
    })
}

/// Applies connection changes in Jackalope's MCP store and records which ones
/// an install now owns.
async fn settle(context: &Context, pending: Pending) -> Result<(), String> {
    for (scope, id) in pending.delete {
        let _ = super::mcp::mcp_delete_server(id, scope).await;
    }
    let mut saved = Vec::new();
    let mut notes = Vec::new();
    for server in pending.save {
        let key = (server.scope.clone(), server.id.clone());
        let name = server.name.clone();
        match super::mcp::mcp_save_server(server).await {
            Ok(()) => saved.push(key),
            Err(error) => notes.push(format!(
                "{name} was not connected for other agents: {error}"
            )),
        }
    }
    let Some(id) = pending.id else {
        return Ok(());
    };
    if saved.is_empty() && notes.is_empty() {
        return Ok(());
    }
    let paths = context.paths.clone();
    blocking(move || {
        let _guard = lock();
        let mut state = store::load(&paths);
        if let Some(install) = state.installs.iter_mut().find(|install| install.id == id) {
            install.connections = saved;
            install.notes.extend(notes);
        }
        store::save(&paths, &state)
    })
    .await
}

#[tauri::command]
pub async fn plugins_overview(runtime: State<'_, TaskRuntime>) -> Result<Overview, String> {
    let context = Context::new(&runtime);
    blocking(move || Ok(overview(&context))).await
}

#[tauri::command]
pub async fn plugins_marketplace_add(
    runtime: State<'_, TaskRuntime>,
    request: AddRequest,
) -> Result<Overview, String> {
    let context = Context::new(&runtime);
    if let Some(folder) = local_folder(&request.source) {
        return blocking(move || {
            add_local(&context, &folder)?;
            Ok(overview(&context))
        })
        .await;
    }
    let source = parse_source(&request)?;
    let body = catalog_body(&source).await?;
    blocking(move || {
        if store::load(&context.paths)
            .marketplaces
            .values()
            .any(|marketplace| marketplace.source == source)
        {
            return Err("That marketplace is already added.".into());
        }
        let fetched = fetch_marketplace(&context.paths, &source, body)?;
        let _guard = lock();
        let mut state = store::load(&context.paths);
        if state.marketplaces.contains_key(&fetched.catalog.name) {
            let _ = fetch::remove_tree(&fetched.staging);
            return Err(format!(
                "A marketplace named {} is already added. Remove it to add this one.",
                fetched.catalog.name
            ));
        }
        keep_marketplace(&context.paths, &mut state, source, fetched)?;
        Ok(overview(&context))
    })
    .await
}

/// Fetches one marketplace again, or all of them. A failure is recorded on the
/// marketplace and its last good copy stays in use.
#[tauri::command]
pub async fn plugins_marketplace_refresh(
    runtime: State<'_, TaskRuntime>,
    name: Option<String>,
) -> Result<Overview, String> {
    let context = Context::new(&runtime);
    let targets: Vec<(String, Marketplace)> = store::load(&context.paths)
        .marketplaces
        .into_iter()
        .filter(|(known, _)| name.as_ref().is_none_or(|name| name == known))
        .collect();
    for (known, marketplace) in targets {
        let context = context.clone();
        if let Some(folder) = marketplace.folder {
            blocking(move || refresh_local(&context, &known, &folder)).await?;
            continue;
        }
        let source = marketplace.source;
        let body = catalog_body(&source).await;
        blocking(move || refresh_one(&context, &known, source, body)).await?;
    }
    blocking(move || Ok(overview(&context))).await
}

/// Forgets a marketplace. Plugins installed from it keep working from their
/// own copies.
#[tauri::command]
pub async fn plugins_marketplace_remove(
    runtime: State<'_, TaskRuntime>,
    name: String,
) -> Result<Overview, String> {
    let context = Context::new(&runtime);
    blocking(move || {
        let _guard = lock();
        let mut state = store::load(&context.paths);
        if !manifest::valid_id(&name) {
            return Err(NOT_ADDED.into());
        }
        let removed = state.marketplaces.remove(&name).ok_or(NOT_ADDED)?;
        // Removing a local stand-in leaves the choice about Jackalope's own
        // marketplace as it was, so the default comes back unless it was removed.
        if name == store::DEFAULT_MARKETPLACE && removed.folder.is_none() {
            state.default_removed = true;
        }
        store::save(&context.paths, &state)?;
        // A local marketplace has no copy here; its own folder is never touched.
        let _ = fetch::remove_tree(&context.paths.marketplace(&name));
        Ok(overview(&context))
    })
    .await
}

/// Reads what a plugin adds, fetching its files first when the marketplace
/// keeps them elsewhere. Nothing from the plugin runs.
#[tauri::command]
pub async fn plugins_inspect(
    runtime: State<'_, TaskRuntime>,
    marketplace: String,
    plugin: String,
) -> Result<Detail, String> {
    let context = Context::new(&runtime);
    blocking(move || {
        let (located, files, inventory) = examine(&context, &marketplace, &plugin, false)?;
        let runs = inventory.runs();
        let installed = store::load(&context.paths)
            .installs
            .iter()
            .filter(|install| install.marketplace == marketplace && install.plugin == plugin)
            .map(|install| InstalledCopy {
                id: install.id.clone(),
                scope: install.scope.clone(),
                same: install.hash == inventory.hash,
                change: manifest::runs_change(&install.approved, &runs),
            })
            .collect();
        Ok(Detail {
            plugin,
            marketplace,
            marketplace_source: located.listing.label(),
            origin: origin(&located),
            commit: files.commit,
            pinned: located.entry.source.pinned(),
            inventory,
            runs,
            installed,
        })
    })
    .await
}

/// Installs or updates a plugin. `hash` is the content hash the person was
/// shown; different content is refused so approval always covers what is
/// installed.
#[tauri::command]
pub async fn plugins_install(
    runtime: State<'_, TaskRuntime>,
    marketplace: String,
    plugin: String,
    scope: Scope,
    hash: String,
) -> Result<Overview, String> {
    let context = Context::new(&runtime);
    let pending = {
        let context = context.clone();
        blocking(move || install(&context, &marketplace, &plugin, scope, &hash)).await?
    };
    settle(&context, pending).await?;
    blocking(move || Ok(overview(&context))).await
}

#[tauri::command]
pub async fn plugins_uninstall(
    runtime: State<'_, TaskRuntime>,
    id: String,
) -> Result<Overview, String> {
    let context = Context::new(&runtime);
    let pending = {
        let context = context.clone();
        blocking(move || {
            let _guard = lock();
            let mut state = store::load(&context.paths);
            let index = state
                .installs
                .iter()
                .position(|install| install.id == id)
                .ok_or(NOT_INSTALLED)?;
            let mut removed = state.installs.remove(index);
            let delete = withdraw(&mut removed);
            if !state
                .installs
                .iter()
                .any(|other| other.directory == removed.directory)
            {
                remove_copy(&context, &removed.directory);
            }
            store::save(&context.paths, &state)?;
            Ok(Pending {
                id: None,
                save: Vec::new(),
                delete,
            })
        })
        .await?
    };
    settle(&context, pending).await?;
    blocking(move || Ok(overview(&context))).await
}

/// Turns an installed plugin on or off without removing its files. Off, no
/// agent receives any part of it.
#[tauri::command]
pub async fn plugins_set_enabled(
    runtime: State<'_, TaskRuntime>,
    id: String,
    enabled: bool,
) -> Result<Overview, String> {
    let context = Context::new(&runtime);
    let pending = {
        let context = context.clone();
        blocking(move || {
            let _guard = lock();
            let mut state = store::load(&context.paths);
            let install = state
                .installs
                .iter_mut()
                .find(|install| install.id == id)
                .ok_or(NOT_INSTALLED)?;
            let mut pending = Pending {
                id: Some(install.id.clone()),
                save: Vec::new(),
                delete: Vec::new(),
            };
            if install.enabled != enabled {
                if enabled {
                    let inventory = manifest::read_inventory(&install.directory, None)?;
                    pending.save = deliver(&context, &inventory, install);
                } else {
                    pending.delete = withdraw(install);
                }
                install.enabled = enabled;
            }
            store::save(&context.paths, &state)?;
            Ok(pending)
        })
        .await?
    };
    settle(&context, pending).await?;
    blocking(move || Ok(overview(&context))).await
}

/// The `--plugin-dir` arguments for the plugins `project_id` has installed and
/// enabled. A one-project install wins over the same plugin installed for
/// every project.
pub fn launch_args(installs: &[Install], project_id: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut args = Vec::new();
    for project_scope in [true, false] {
        for install in installs {
            if !install.enabled
                || !install.scope.covers(project_id)
                || matches!(install.scope, Scope::Project { .. }) != project_scope
                || !install.directory.is_dir()
                || !seen.insert(install.plugin.as_str())
            {
                continue;
            }
            args.push("--plugin-dir".to_string());
            args.push(install.directory.to_string_lossy().into_owned());
        }
    }
    args
}

/// Launch arguments that load a project's installed plugins into one Claude
/// Code session. Claude Code loads each folder in place for that session only,
/// so nothing is written to the person's Claude Code settings.
pub fn claude_args(runtime: &TaskRuntime, project_id: &str) -> Vec<String> {
    launch_args(
        &store::load(&Paths::new(runtime.data_directory())).installs,
        project_id,
    )
}
