//! Installs or updates a supported agent CLI after the person clicks Install or Update.
//!
//! Only agents with an npm package in the catalog can be installed here, and
//! the command is fixed by agent ID, never taken from the renderer. It runs in
//! an owned terminal served by the sign-in poll, input and stop commands, so the
//! person sees npm's output and can cancel it. OpenCode can instead use the
//! private runner (`managed_runtime_prepare`), which needs no Node.js. An update runs
//! the catalog's `updateCommand` the same way, through npm or the agent's own command.

use super::agent_sign_in::{self, SignInService};
use portable_pty::CommandBuilder;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::State;

const NODE_MISSING: &str = "Installing this agent needs Node.js with npm. Install the Node.js LTS release from nodejs.org, restart Jackalope, then try again.";

fn package(agent: &str) -> Option<&'static str> {
    super::agents::find(agent)?.npm_package.as_deref()
}

fn install_args(package: &str) -> [&str; 3] {
    ["install", "-g", package]
}

/// The command shown to the person, exactly as it runs apart from npm's path.
fn display_command(agent: &str) -> Option<String> {
    package(agent).map(|package| format!("npm {}", install_args(package).join(" ")))
}

/// Where npm usually lives when the app was started without it on PATH.
fn npm_directories() -> Vec<PathBuf> {
    let mut directories: Vec<PathBuf> =
        std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).collect();
    if cfg!(windows) {
        for variable in ["ProgramFiles", "ProgramFiles(x86)"] {
            if let Some(root) = std::env::var_os(variable) {
                directories.push(PathBuf::from(root).join("nodejs"));
            }
        }
        if let Some(local) = std::env::var_os("LOCALAPPDATA") {
            directories.push(PathBuf::from(local).join("Programs/nodejs"));
        }
    } else {
        directories.push(PathBuf::from("/usr/local/bin"));
        directories.push(PathBuf::from("/opt/homebrew/bin"));
        directories.push(PathBuf::from("/usr/bin"));
    }
    directories
}

fn find_npm() -> Option<PathBuf> {
    super::platform::find_in(npm_directories(), "npm")
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallPlan {
    /// The npm command, or `None` when this agent installs another way.
    command: Option<String>,
    /// Whether npm was found.
    npm: bool,
    /// OpenCode's private runner can be prepared instead, without Node.js.
    managed: bool,
}

fn plan(agent: &str, npm: bool, managed_supported: bool) -> InstallPlan {
    InstallPlan {
        command: display_command(agent),
        npm,
        managed: agent == "opencode" && managed_supported,
    }
}

fn install_command(agent: &str, npm: &Path) -> Result<CommandBuilder, String> {
    let package = package(agent)
        .ok_or("Jackalope cannot install this agent. Follow its install guide instead.")?;
    let mut command = CommandBuilder::new(npm);
    command.args(install_args(package));
    if let Some(home) = super::platform::home_dir() {
        command.cwd(home);
    }
    command.env("TERM", "xterm-256color");
    command.env("NPM_CONFIG_FUND", "false");
    command.env("NPM_CONFIG_UPDATE_NOTIFIER", "false");
    for name in super::process_control::inherited_credentials() {
        command.env_remove(name);
    }
    Ok(command)
}

/// The catalog's update command for `agent` as a program and its arguments.
fn update_parts(agent: &str) -> Option<(&'static str, Vec<&'static str>)> {
    let mut words = super::agents::find(agent)?
        .update_command
        .as_deref()?
        .split_whitespace();
    Some((words.next()?, words.collect()))
}

/// The update runs through npm or the agent's own executable, found by `locate`; a
/// catalog command that names any other program is refused.
fn update_command(
    agent: &str,
    npm: Option<&Path>,
    locate: impl FnOnce(&str) -> Option<PathBuf>,
) -> Result<CommandBuilder, String> {
    const UNSUPPORTED: &str = "Jackalope cannot update this agent. Follow its setup guide instead.";
    let (program, args) = update_parts(agent).ok_or(UNSUPPORTED)?;
    let own = super::agents::find(agent).and_then(|spec| spec.binary.as_deref());
    let path = if program == "npm" {
        npm.ok_or(NODE_MISSING)?.to_path_buf()
    } else if Some(program) == own {
        locate(program).ok_or(
            "This agent's command was not found on this computer. Install it, then check again.",
        )?
    } else {
        return Err(UNSUPPORTED.into());
    };
    let mut command = CommandBuilder::new(path);
    command.args(args);
    if let Some(home) = super::platform::home_dir() {
        command.cwd(home);
    }
    command.env("TERM", "xterm-256color");
    command.env("NPM_CONFIG_FUND", "false");
    command.env("NPM_CONFIG_UPDATE_NOTIFIER", "false");
    for name in super::process_control::inherited_credentials() {
        command.env_remove(name);
    }
    Ok(command)
}

macro_rules! tauri_commands {
    ($next:ident $finish:ident [$($done:tt)*] $($rest:tt)*) => {
        $next!($finish [$($done)*
            commands::agent_install::agent_install_plan,
            commands::agent_install::agent_install,
            commands::agent_install::agent_update,
        ] $($rest)*)
    };
}
pub(crate) use tauri_commands;

/// How an agent can be installed from the app.
#[tauri::command]
pub fn agent_install_plan(agent: String) -> InstallPlan {
    plan(
        &agent,
        find_npm().is_some(),
        super::managed_runtime::supported(),
    )
}

/// Starts the agent's npm install in an owned terminal and returns its session,
/// which the `agent_profile_sign_in_*` commands poll and stop.
#[tauri::command]
pub async fn agent_install(
    app: tauri::AppHandle,
    agent: String,
    cols: Option<u16>,
    rows: Option<u16>,
) -> Result<String, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let service: State<'_, SignInService> = app.state();
        let npm = find_npm().ok_or(NODE_MISSING)?;
        let command = install_command(&agent, &npm)?;
        agent_sign_in::start_terminal(
            &service,
            command,
            cols.unwrap_or(80),
            rows.unwrap_or(16),
            "Could not start npm. Check your Node.js installation and try again.",
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Starts the agent's catalog update command in an owned terminal and returns its
/// session, served like an install's.
#[tauri::command]
pub async fn agent_update(
    app: tauri::AppHandle,
    agent: String,
    cols: Option<u16>,
    rows: Option<u16>,
) -> Result<String, String> {
    use tauri::Manager;
    tauri::async_runtime::spawn_blocking(move || {
        let service: State<'_, SignInService> = app.state();
        let command = update_command(&agent, find_npm().as_deref(), super::tasks::locate)?;
        agent_sign_in::start_terminal(
            &service,
            command,
            cols.unwrap_or(80),
            rows.unwrap_or(16),
            "Could not start the update. Check that the agent is installed and try again.",
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv(command: &CommandBuilder) -> Vec<String> {
        command
            .get_argv()
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect()
    }

    #[test]
    fn only_catalog_update_commands_run_through_npm_or_the_agents_own_command() {
        let found = |name: &str| Some(PathBuf::from(name));
        let npm = Some(Path::new("npm"));
        for id in ["acp", "codex; rm -rf /", "missing"] {
            assert!(update_command(id, npm, found).is_err(), "{id}");
        }
        assert_eq!(
            argv(&update_command("gemini", npm, found).unwrap()),
            ["npm", "install", "-g", "@google/gemini-cli@latest"]
        );
        assert_eq!(
            argv(&update_command("claude", None, found).unwrap()),
            ["claude", "update"]
        );
        assert_eq!(
            update_command("codex", None, found).err().as_deref(),
            Some(NODE_MISSING)
        );
        assert!(update_command("claude", npm, |_| None).is_err());
        // Every catalog command is one this can run, and runs exactly as displayed.
        for agent in crate::commands::agents::all() {
            let Some(shown) = agent.update_command.as_deref() else {
                continue;
            };
            let command = update_command(&agent.id, npm, found)
                .unwrap_or_else(|error| panic!("{}: {error}", agent.id));
            assert_eq!(argv(&command).join(" "), shown, "{}", agent.id);
        }
    }

    #[test]
    fn only_catalog_packages_can_be_installed() {
        assert_eq!(display_command("antigravity"), None);
        assert_eq!(display_command("acp"), None);
        assert_eq!(display_command("codex; rm -rf /"), None);
        assert!(install_command("acp", Path::new("npm")).is_err());
        let command = install_command("gemini", Path::new("npm")).unwrap();
        let argv: Vec<String> = command
            .get_argv()
            .iter()
            .map(|arg| arg.to_string_lossy().into_owned())
            .collect();
        assert_eq!(argv, ["npm", "install", "-g", "@google/gemini-cli"]);
    }

    #[test]
    fn opencode_prefers_the_private_runner_where_supported() {
        assert!(plan("opencode", false, true).managed);
        assert!(!plan("opencode", true, false).managed);
        assert!(!plan("codex", true, true).managed);
        assert_eq!(
            plan("codex", false, true),
            InstallPlan {
                command: Some("npm install -g @openai/codex".into()),
                npm: false,
                managed: false,
            }
        );
    }
}
