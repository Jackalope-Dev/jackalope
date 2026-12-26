//! `jackalope doctor` and `/doctor`: what the command depends on, checked one
//! item at a time, with what to do about each one that fails.

use crate::brand;
use crate::host;
use crate::notify;
use crate::protocol::{profile, AgentState, AgentStatus, Handshake, Request, Response, VERSION};
use std::io::IsTerminal;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Ok,
    /// Works, with something worth knowing.
    Warn,
    Fail,
}

pub struct Check {
    pub name: &'static str,
    pub state: State,
    pub detail: String,
    /// What to do about it, when it is not fine.
    pub fix: Option<String>,
}

impl Check {
    fn ok(name: &'static str, detail: impl Into<String>) -> Self {
        Self {
            name,
            state: State::Ok,
            detail: detail.into(),
            fix: None,
        }
    }

    fn problem(
        name: &'static str,
        state: State,
        detail: impl Into<String>,
        fix: impl Into<String>,
    ) -> Self {
        Self {
            name,
            state,
            detail: detail.into(),
            fix: Some(fix.into()),
        }
    }

    /// The check as lines of text: the result, then its fix.
    pub fn lines(&self) -> Vec<String> {
        let mark = match self.state {
            State::Ok => "ok  ",
            State::Warn => "note",
            State::Fail => "FAIL",
        };
        let mut lines = vec![format!("{mark}  {:<10}{}", self.name, self.detail)];
        if let Some(fix) = &self.fix {
            lines.push(format!("      {:<10}→ {fix}", ""));
        }
        lines
    }
}

/// Where `jackalope` is installed on PATH, if it is.
fn on_path() -> Option<PathBuf> {
    let name = if cfg!(windows) {
        "jackalope.exe"
    } else {
        "jackalope"
    };
    std::env::split_paths(&std::env::var_os("PATH")?)
        .map(|directory| directory.join(name))
        .find(|candidate| candidate.is_file())
}

fn git_version() -> Option<String> {
    let output = std::process::Command::new("git")
        .arg("--version")
        .stdin(std::process::Stdio::null())
        .output()
        .ok()
        .filter(|output| output.status.success())?;
    Some(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn agent_check(agent: &AgentStatus) -> Check {
    let who = if agent.account.is_empty() {
        agent.name.clone()
    } else {
        format!("{} · {}", agent.name, agent.account)
    };
    let detail = |fallback: &str| {
        if agent.detail.is_empty() {
            format!("{who}: {fallback}")
        } else {
            format!("{who}: {}", agent.detail)
        }
    };
    match &agent.state {
        AgentState::Ready => Check::ok("Agent", format!("{who}: ready")),
        AgentState::Installed => Check::ok(
            "Agent",
            format!("{who}: installed (sign-in is checked when it runs)"),
        ),
        AgentState::SignIn => Check::problem(
            "Agent",
            State::Warn,
            detail("not signed in"),
            format!(
                "Sign in on the app's Agents page, or run the {} command once and sign in there.",
                agent.id
            ),
        ),
        AgentState::Missing => Check::problem(
            "Agent",
            State::Warn,
            detail("not installed"),
            "Install it from the app's Agents page.",
        ),
        AgentState::Disabled => Check::problem(
            "Agent",
            State::Warn,
            detail("turned off"),
            "Turn it on in the app's Agents page.",
        ),
        other => Check::problem(
            "Agent",
            State::Warn,
            detail(other.as_str()),
            "Open the app's Agents page to see what it needs.",
        ),
    }
}

/// Every check, in the order a person would fix them. `host` is the running
/// app's handshake, `agents` what it reports about agents (`None` when it was
/// not asked), and `keyboard` whether the terminal reports modified keys, when
/// that was probed.
pub fn checks(
    host: Option<&Handshake>,
    agents: Option<Result<Vec<AgentStatus>, String>>,
    keyboard: Option<bool>,
) -> Vec<Check> {
    let mut checks = Vec::new();
    match host {
        Some(handshake) => {
            checks.push(Check::ok(
                "App",
                format!(
                    "running {} (process {})",
                    if handshake.windowed {
                        "with its window open"
                    } else {
                        "in the background"
                    },
                    handshake.pid
                ),
            ));
            checks.push(if handshake.version == VERSION {
                Check::ok("Protocol", format!("version {VERSION}, same as the app"))
            } else {
                Check::problem(
                    "Protocol",
                    State::Fail,
                    format!(
                        "this command speaks version {VERSION}, the app version {}",
                        handshake.version
                    ),
                    "Update Jackalope, then restart it so the app and the command match.",
                )
            });
        }
        None => checks.push(Check::problem(
            "App",
            State::Fail,
            "not running",
            "Open Jackalope, or run 'jackalope --background' to start it without a window.",
        )),
    }
    checks.push(match profile::root() {
        Some(root) if root.is_dir() => Check::ok("Profile", root.display().to_string()),
        Some(root) => Check::problem(
            "Profile",
            State::Warn,
            format!("{} does not exist yet", root.display()),
            "It is created the first time Jackalope starts.",
        ),
        None => Check::problem(
            "Profile",
            State::Fail,
            "no profile folder could be worked out",
            "Set JACKALOPE_PROFILE_DIR to an absolute path, or pass --profile <dir>.",
        ),
    });
    match agents {
        Some(Ok(agents)) => {
            if !agents.iter().any(|agent| agent.state.is_usable()) {
                checks.push(Check::problem(
                    "Agents",
                    State::Fail,
                    "no agent can take work",
                    "Install and sign in to one on the app's Agents page.",
                ));
            }
            checks.extend(
                agents
                    .iter()
                    .filter(|agent| agent.state != AgentState::Disabled)
                    .map(agent_check),
            );
        }
        Some(Err(error)) => checks.push(Check::problem(
            "Agents",
            State::Warn,
            format!("could not be read: {error}"),
            "Try again once the app has finished starting.",
        )),
        None => {}
    }
    checks.push(match git_version() {
        Some(version) => Check::ok("Git", version),
        None => Check::problem(
            "Git",
            State::Fail,
            "not found on PATH",
            "Install Git: agents work in Git worktrees.",
        ),
    });
    checks.push(match on_path() {
        Some(path) => Check::ok("Command", format!("{} is on PATH", path.display())),
        None => Check::problem(
            "Command",
            State::Warn,
            "jackalope is not on PATH, so new terminals will not find it",
            "Use Install command in the app's Settings.",
        ),
    });
    checks.push(if !brand::colored() {
        Check::problem(
            "Colour",
            State::Warn,
            "off, because NO_COLOR is set",
            "Unset NO_COLOR to see colour.",
        )
    } else if brand::truecolor() {
        Check::ok("Colour", "24-bit")
    } else {
        Check::problem(
            "Colour",
            State::Warn,
            "256 colours",
            "Set COLORTERM=truecolor if this terminal draws 24-bit colour.",
        )
    });
    match keyboard {
        Some(true) => checks.push(Check::ok(
            "Keys",
            "the terminal reports modified keys, so Shift+Enter starts a new line",
        )),
        Some(false) if cfg!(windows) => checks.push(Check::ok(
            "Keys",
            "the Windows console reports modified keys itself",
        )),
        Some(false) => checks.push(Check::problem(
            "Keys",
            State::Warn,
            "the terminal does not report modified keys",
            "Start a new line with \\ Enter, Alt+Enter or Ctrl+J.",
        )),
        None => {}
    }
    checks.push(match (notify::kind(), notify::off()) {
        (_, true) => Check::ok("Notify", "off (JACKALOPE_NOTIFY=0); the bell still rings"),
        (Some(kind), _) => Check::ok(
            "Notify",
            format!("{} when the terminal is in the background", kind.label()),
        ),
        (None, _) => Check::problem(
            "Notify",
            State::Warn,
            "this terminal is not known to show notifications",
            "The bell still rings when work finishes or needs you.",
        ),
    });
    let editor = std::env::var("VISUAL")
        .ok()
        .or_else(|| std::env::var("EDITOR").ok())
        .filter(|editor| !editor.trim().is_empty());
    checks.push(match editor {
        Some(editor) => Check::ok("Editor", format!("Ctrl+G opens {editor}")),
        None => Check::problem(
            "Editor",
            State::Warn,
            format!(
                "$EDITOR is not set, so Ctrl+G opens {}",
                if cfg!(windows) { "notepad" } else { "vi" }
            ),
            "Set EDITOR, for example to 'code --wait'.",
        ),
    });
    checks
}

/// `jackalope doctor`: prints every check. The exit status is 1 when one fails.
pub fn run() -> Result<i32, String> {
    let mut connection = host::attach_or_wait();
    let handshake = connection
        .as_ref()
        .map(|connection| connection.handshake().clone());
    let agents = connection
        .as_mut()
        .map(|connection| match connection.call(&Request::Overview) {
            Ok(Response::Overview { agents, .. }) => Ok(agents),
            Ok(_) => Err(crate::connection::unexpected()),
            Err(error) => Err(error),
        });
    // The probe asks the terminal a question, so it needs one to answer.
    let keyboard = std::io::stdout().is_terminal().then(|| {
        cfg!(not(windows)) && crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false)
    });
    let checks = checks(handshake.as_ref(), agents, keyboard);
    for check in &checks {
        for line in check.lines() {
            println!("{line}");
        }
    }
    let failed = checks
        .iter()
        .filter(|check| check.state == State::Fail)
        .count();
    if failed == 0 {
        println!("\nEverything Jackalope needs is in place.");
        Ok(0)
    } else {
        println!(
            "\n{failed} {} fixing.",
            if failed == 1 {
                "item needs"
            } else {
                "items need"
            }
        );
        Ok(1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn agent(id: &str, state: &str, detail: &str) -> AgentStatus {
        AgentStatus {
            id: id.into(),
            name: id.into(),
            state: state.into(),
            account: String::new(),
            detail: detail.into(),
            models: Vec::new(),
            default_model: String::new(),
        }
    }

    #[test]
    fn every_failing_item_says_how_to_fix_it() {
        let found = checks(
            None,
            Some(Ok(vec![
                agent("claude", "missing", ""),
                agent("codex", "missing", "codex was not found"),
            ])),
            Some(false),
        );
        for check in &found {
            assert_eq!(
                check.fix.is_some(),
                check.state != State::Ok,
                "{}: {}",
                check.name,
                check.detail
            );
        }
        let app = &found[0];
        assert_eq!((app.name, app.state), ("App", State::Fail));
        assert!(app.lines()[1].contains("jackalope --background"));
        assert!(found
            .iter()
            .any(|check| check.name == "Agents" && check.state == State::Fail));
        assert!(found
            .iter()
            .any(|check| check.detail == "codex: codex was not found"));
    }

    #[test]
    fn a_matching_host_and_a_ready_agent_pass() {
        let handshake = Handshake {
            version: VERSION,
            pid: 7,
            endpoint: String::new(),
            windowed: true,
        };
        let found = checks(
            Some(&handshake),
            Some(Ok(vec![agent("claude", "ready", "")])),
            None,
        );
        assert_eq!(found[0].detail, "running with its window open (process 7)");
        assert_eq!((found[1].name, found[1].state), ("Protocol", State::Ok));
        assert!(found
            .iter()
            .any(|check| check.detail == "claude: ready" && check.state == State::Ok));
        assert!(found.iter().all(|check| check.name != "Keys"));
        let older = Handshake {
            version: VERSION + 1,
            ..handshake
        };
        assert_eq!(checks(Some(&older), None, None)[1].state, State::Fail);
    }
}
