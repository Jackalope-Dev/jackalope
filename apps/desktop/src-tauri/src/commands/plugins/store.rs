//! What this profile remembers about plugin marketplaces and installed plugins,
//! and where their files live. Everything is under the app data directory except
//! a project-scope install, which sits in the project's Git-excluded
//! `.jackalope/plugins` folder.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The marketplace Jackalope ships with: the `plugins` folder of its repository.
pub const DEFAULT_MARKETPLACE: &str = "jackalope";
pub const DEFAULT_REPOSITORY: &str = "Jackalope-Dev/jackalope";
pub const DEFAULT_PATH: &str = "plugins";

/// Where a marketplace catalog is fetched from.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Source {
    /// A GitHub repository as `owner/repo`.
    #[serde(rename_all = "camelCase")]
    Github {
        repo: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reference: Option<String>,
        /// The folder holding `.claude-plugin/marketplace.json`, when not the root.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
    },
    /// Any Git repository reached over HTTPS or SSH.
    #[serde(rename_all = "camelCase")]
    Git {
        url: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        reference: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        path: Option<String>,
    },
    /// A direct HTTPS link to a `marketplace.json`.
    Url { url: String },
}

impl Source {
    pub fn default_marketplace() -> Self {
        Source::Github {
            repo: DEFAULT_REPOSITORY.into(),
            reference: None,
            path: Some(DEFAULT_PATH.into()),
        }
    }

    /// The Git remote, for sources that are repositories.
    pub fn remote(&self) -> Option<String> {
        match self {
            Source::Github { repo, .. } => Some(format!("https://github.com/{repo}.git")),
            Source::Git { url, .. } => Some(url.clone()),
            Source::Url { .. } => None,
        }
    }

    pub fn reference(&self) -> Option<&str> {
        match self {
            Source::Github { reference, .. } | Source::Git { reference, .. } => {
                reference.as_deref()
            }
            Source::Url { .. } => None,
        }
    }

    pub fn path(&self) -> Option<&str> {
        match self {
            Source::Github { path, .. } | Source::Git { path, .. } => path.as_deref(),
            Source::Url { .. } => None,
        }
    }

    /// One line a person can recognise the source by.
    pub fn label(&self) -> String {
        let below = |path: &Option<String>| {
            path.as_deref()
                .map(|path| format!(" ({path})"))
                .unwrap_or_default()
        };
        match self {
            Source::Github { repo, path, .. } => format!("github.com/{repo}{}", below(path)),
            Source::Git { url, path, .. } => format!("{url}{}", below(path)),
            Source::Url { url } => url.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Marketplace {
    pub source: Source,
    /// A folder on this computer that is read in place, for a marketplace added
    /// by path. `source` then only names it and nothing is fetched.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub folder: Option<PathBuf>,
    /// The commit the local copy was fetched at; `None` for a URL catalog.
    #[serde(default)]
    pub commit: Option<String>,
    #[serde(default)]
    pub fetched_at: Option<String>,
    /// Why the last fetch failed.
    #[serde(default)]
    pub error: Option<String>,
}

impl Marketplace {
    /// A marketplace kept in `folder` on this computer, read at `now`.
    pub fn local(folder: PathBuf, now: String) -> Self {
        Self {
            source: Source::Url {
                url: format!("file://{}", folder.display()),
            },
            folder: Some(folder),
            commit: None,
            fetched_at: Some(now),
            error: None,
        }
    }

    /// One line a person can recognise the marketplace's origin by.
    pub fn label(&self) -> String {
        match &self.folder {
            Some(folder) => folder.display().to_string(),
            None => self.source.label(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Scope {
    /// Every project.
    User,
    #[serde(rename_all = "camelCase")]
    Project { project_id: String },
}

impl Scope {
    pub fn covers(&self, project_id: &str) -> bool {
        match self {
            Scope::User => true,
            Scope::Project { project_id: id } => id == project_id,
        }
    }
}

/// One installed plugin.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Install {
    /// `<plugin>@<marketplace>` plus the scope, unique among installs.
    pub id: String,
    /// The marketplace entry name.
    pub plugin: String,
    pub marketplace: String,
    pub scope: Scope,
    #[serde(default = "enabled")]
    pub enabled: bool,
    #[serde(default)]
    pub version: Option<String>,
    /// Where the files came from, as shown at consent.
    pub origin: String,
    #[serde(default)]
    pub commit: Option<String>,
    /// Hash of every installed file.
    pub hash: String,
    /// What the person approved to run: one line per hook, server and script.
    #[serde(default)]
    pub approved: Vec<String>,
    pub installed_at: String,
    /// The folder Claude Code loads.
    pub directory: PathBuf,
    /// Skill folders written for other agents.
    #[serde(default)]
    pub skill_folders: Vec<PathBuf>,
    /// Connections saved in Jackalope's store, as `(scope, id)`.
    #[serde(default)]
    pub connections: Vec<(String, String)>,
    /// Parts that could not be delivered to other agents, and why.
    #[serde(default)]
    pub notes: Vec<String>,
}

fn enabled() -> bool {
    true
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    /// Added marketplaces by their catalog name.
    pub marketplaces: BTreeMap<String, Marketplace>,
    pub installs: Vec<Install>,
    /// The person removed Jackalope's own marketplace; do not add it back.
    pub default_removed: bool,
}

impl State {
    /// Adds Jackalope's marketplace the first time, unless it was removed.
    pub fn with_default(mut self) -> Self {
        if !self.default_removed && !self.marketplaces.contains_key(DEFAULT_MARKETPLACE) {
            self.marketplaces.insert(
                DEFAULT_MARKETPLACE.into(),
                Marketplace {
                    source: Source::default_marketplace(),
                    folder: None,
                    commit: None,
                    fetched_at: None,
                    error: None,
                },
            );
        }
        self
    }
}

/// The folders under the app data directory.
#[derive(Clone, Debug)]
pub struct Paths {
    pub root: PathBuf,
}

impl Paths {
    pub fn new(data: &Path) -> Self {
        Self {
            root: data.join("plugins"),
        }
    }

    pub fn state(&self) -> PathBuf {
        self.root.join("state.json")
    }

    /// A marketplace's local copy: a checkout, or a folder holding its
    /// `.claude-plugin/marketplace.json` for a URL catalog.
    pub fn marketplace(&self, name: &str) -> PathBuf {
        self.root.join("marketplaces").join(name)
    }

    /// Plugins fetched to look at before installing.
    pub fn previews(&self) -> PathBuf {
        self.root.join("previews")
    }

    pub fn cache(&self) -> PathBuf {
        self.root.join("cache")
    }

    /// A plugin's own data folder, kept across updates.
    pub fn data(&self, plugin: &str, marketplace: &str) -> PathBuf {
        self.root
            .join("data")
            .join(format!("{plugin}-{marketplace}"))
    }

    pub fn staging(&self) -> PathBuf {
        self.root
            .join("staging")
            .join(uuid::Uuid::new_v4().to_string())
    }
}

pub fn load(paths: &Paths) -> State {
    crate::commands::history::read_bounded(&paths.state(), 4_000_000)
        .ok()
        .and_then(|bytes| serde_json::from_slice::<State>(&bytes).ok())
        .unwrap_or_default()
        .with_default()
}

pub fn save(paths: &Paths, state: &State) -> Result<(), String> {
    std::fs::create_dir_all(&paths.root).map_err(|error| error.to_string())?;
    let bytes = serde_json::to_vec_pretty(state).map_err(|error| error.to_string())?;
    crate::commands::history::write_atomic(&paths.state(), &bytes)
}

pub fn install_id(plugin: &str, marketplace: &str, scope: &Scope) -> String {
    match scope {
        Scope::User => format!("{plugin}@{marketplace}"),
        Scope::Project { project_id } => format!("{plugin}@{marketplace}#{project_id}"),
    }
}
