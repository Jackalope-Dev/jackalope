//! Delivers one installed copy of a plugin to each agent. Claude Code loads the
//! whole plugin folder itself. Other agents get the parts that map cleanly:
//! skills as Agent Skills in the shared personal skills folder, for the agents
//! the catalog marks `sharedSkills`, and MCP servers
//! as connections in Jackalope's store. Hooks, commands and agents are not
//! translated.

use super::manifest::{self, Inventory};
use serde::Serialize;
use std::path::{Path, PathBuf};

/// The file that marks a skill folder as written by Jackalope for a plugin. It
/// holds `<plugin>@<marketplace>`; only a folder with a matching marker is ever
/// replaced or removed.
pub const MARKER: &str = ".jackalope-plugin";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Delivery {
    /// The agent loads it from the plugin itself.
    Native,
    /// Jackalope copies or connects it for the agent.
    Jackalope,
    No,
}

/// Which parts of a plugin reach one agent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Support {
    pub agent: String,
    pub name: String,
    pub skills: Delivery,
    pub commands: Delivery,
    pub agents: Delivery,
    pub hooks: Delivery,
    pub mcp_servers: Delivery,
}

/// `shared_skills` says whether the agent reads the shared `~/.agents/skills`
/// folder; `direct` lists the MCP transports it accepts without discovery.
pub fn support(agent: &str, name: &str, shared_skills: bool, direct: &[String]) -> Support {
    let native = agent == "claude";
    let all = if native {
        Delivery::Native
    } else {
        Delivery::No
    };
    Support {
        agent: agent.into(),
        name: name.into(),
        skills: if native {
            Delivery::Native
        } else if shared_skills {
            Delivery::Jackalope
        } else {
            Delivery::No
        },
        commands: all,
        agents: all,
        hooks: all,
        mcp_servers: if native {
            Delivery::Native
        } else if direct.is_empty() {
            Delivery::No
        } else {
            Delivery::Jackalope
        },
    }
}

/// The personal skills folder shared by agents other than Claude Code.
pub fn skills_folder() -> Option<PathBuf> {
    crate::commands::skills::detect::personal_dirs()
        .into_iter()
        .find(|(root, _)| *root == crate::commands::skills::detect::Root::Agents)
        .map(|(_, folder)| folder)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Existing {
    Free,
    /// Written earlier for the same plugin.
    Ours,
    /// Someone else's skill; never touched.
    Foreign,
}

pub fn existing(folder: &Path, owner: &str) -> Existing {
    if std::fs::symlink_metadata(folder).is_err() {
        return Existing::Free;
    }
    match std::fs::read_to_string(folder.join(MARKER)) {
        Ok(text) if text.trim() == owner => Existing::Ours,
        _ => Existing::Foreign,
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SkillStep {
    Write {
        name: String,
        /// The skill's folder inside the plugin.
        from: String,
        to: PathBuf,
    },
    Skip {
        name: String,
        reason: String,
    },
}

/// What to do with each of a plugin's skills in `target`.
pub fn plan_skills(
    skills: &[(String, String)],
    target: &Path,
    owner: &str,
    existing: impl Fn(&Path, &str) -> Existing,
) -> Vec<SkillStep> {
    skills
        .iter()
        .map(|(name, from)| {
            if !crate::commands::skills::detect::valid_name(name) {
                return SkillStep::Skip {
                    name: name.clone(),
                    reason: "its name is not a valid skill name".into(),
                };
            }
            let to = target.join(name);
            match existing(&to, owner) {
                Existing::Foreign => SkillStep::Skip {
                    name: name.clone(),
                    reason: "a skill with that name already exists".into(),
                },
                Existing::Free | Existing::Ours => SkillStep::Write {
                    name: name.clone(),
                    from: from.clone(),
                    to,
                },
            }
        })
        .collect()
}

/// Copies one skill folder out of the installed plugin and marks it.
pub fn write_skill(plugin: &Path, from: &str, to: &Path, owner: &str) -> Result<(), String> {
    let source = manifest::resolve_inside(plugin, from)?;
    let tree = manifest::walk(&source)?;
    if existing(to, owner) == Existing::Foreign {
        return Err("a skill with that name already exists".into());
    }
    super::fetch::remove_tree(to)?;
    manifest::copy_tree(&source, &tree, to)?;
    std::fs::write(to.join(MARKER), owner).map_err(|error| error.to_string())
}

/// Removes a skill folder written for `owner`; anything else is left alone.
pub fn remove_skill(folder: &Path, owner: &str) {
    if existing(folder, owner) == Existing::Ours {
        let _ = super::fetch::remove_tree(folder);
    }
}

/// A plugin's MCP server as a connection for agents other than Claude Code.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Connection {
    pub id: String,
    pub name: String,
    pub transport: String,
    pub command: Option<String>,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub url: Option<String>,
    pub agents: Vec<String>,
    pub description: String,
}

fn connection_id(plugin: &str, server: &str) -> String {
    format!("plugin-{plugin}-{server}")
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '-'
            }
        })
        .take(120)
        .collect()
}

/// The connections to save for a plugin's MCP servers, and a note for each
/// server that cannot be delivered. `agents` pairs each agent other than
/// Claude Code with the transports it accepts directly.
pub fn connections(
    inventory: &Inventory,
    plugin: &str,
    marketplace: &str,
    root: &Path,
    data: &Path,
    agents: &[(String, Vec<String>)],
) -> (Vec<Connection>, Vec<String>) {
    let root = root.to_string_lossy();
    let data = data.to_string_lossy();
    let fill = |text: &str| {
        text.replace("${CLAUDE_PLUGIN_ROOT}", &root)
            .replace("${CLAUDE_PLUGIN_DATA}", &data)
    };
    let mut connections = Vec::new();
    let mut notes = Vec::new();
    for server in &inventory.mcp_servers {
        let needs_options = server
            .command
            .iter()
            .chain(&server.args)
            .chain(server.env.values())
            .chain(&server.url)
            .any(|text| text.contains("${user_config."));
        if needs_options {
            notes.push(format!(
                "The {} server needs plugin options, which only Claude Code asks for.",
                server.name
            ));
            continue;
        }
        let accepts: Vec<String> = agents
            .iter()
            .filter(|(_, direct)| direct.contains(&server.transport))
            .map(|(agent, _)| agent.clone())
            .collect();
        if accepts.is_empty() {
            notes.push(format!(
                "No other agent accepts the {} server's connection type.",
                server.name
            ));
            continue;
        }
        connections.push(Connection {
            id: connection_id(plugin, &server.name),
            name: format!("{} ({plugin})", server.name),
            transport: server.transport.clone(),
            command: server.command.as_deref().map(fill),
            args: server.args.iter().map(|arg| fill(arg)).collect(),
            env: server
                .env
                .iter()
                .map(|(key, value)| (key.clone(), fill(value)))
                .collect(),
            url: server.url.as_deref().map(fill),
            agents: accepts,
            description: format!("From the {plugin} plugin ({marketplace})."),
        });
    }
    (connections, notes)
}
