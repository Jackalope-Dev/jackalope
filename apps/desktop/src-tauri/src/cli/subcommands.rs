//! The one-shot commands that print and exit: `status`, `ls`, `stop`, `diff`,
//! `merge` and `pr`.

use crate::connection::{resolve, short, unexpected, Connection};
use crate::git;
use crate::host::{self, ColdStart};
use crate::merge;
use crate::protocol::{
    self, profile, AgentState, AgentStatus, Project, Request, Response, SessionSummary,
};
use serde_json::json;

/// The project for this directory. A terminal tool should work where the user
/// already is rather than asking them to pick from a list.
pub fn here(connection: &mut Connection) -> Result<Project, String> {
    let directory = std::env::current_dir().map_err(|error| error.to_string())?;
    connection.project(&directory.to_string_lossy())
}

/// A running swarm in this project: its plan, round line and whether a
/// proposed round or deviation waits on the person.
pub struct Swarm {
    pub id: String,
    pub line: String,
    pub needs_you: bool,
}

/// This project's running swarms (beta), at most a few so status stays quick.
fn swarms(connection: &mut Connection, path: &str) -> Vec<Swarm> {
    let Ok(Response::Plans { plans }) = connection.call(&Request::Plans {
        project_path: path.into(),
    }) else {
        return vec![];
    };
    plans
        .into_iter()
        .filter(|plan| plan.status == "running")
        .take(5)
        .filter_map(|plan| {
            let Ok(Response::Plan { plan: view }) = connection.call(&Request::PlanDetail {
                plan_id: plan.id.clone(),
            }) else {
                return None;
            };
            let progress = view.progress.as_deref().filter(|_| view.swarm)?;
            Some(Swarm {
                id: plan.id.clone(),
                line: format!("{} · {progress}", view.title),
                needs_you: plan.needs_you,
            })
        })
        .collect()
}

/// The status row for a swarm.
pub fn swarm_row(swarm: &Swarm) -> String {
    let mut row = format!("{}  {}", short(&swarm.id), swarm.line);
    if swarm.needs_you {
        row.push_str(&format!(
            " · needs you: jackalope plan rounds {}",
            short(&swarm.id)
        ));
    }
    row
}

/// The most recent conversation in this project, for `--continue`. The host
/// lists conversations newest first.
pub fn latest(connection: &mut Connection, project: &Project) -> Result<Option<String>, String> {
    Ok(connection
        .sessions()?
        .into_iter()
        .find(|session| session.project_id == project.id)
        .map(|session| session.id))
}

/// What a conversation is waiting on, in a word or two.
fn state(session: &SessionSummary) -> String {
    if protocol::present(session.error.as_deref()).is_some() {
        "needs you".into()
    } else if session.paused {
        "paused".into()
    } else if session.pending > 0 {
        format!("{} queued", session.pending)
    } else {
        "open".into()
    }
}

/// How long ago an RFC 3339 time was, briefly.
fn age(timestamp: &str) -> String {
    let Ok(then) = chrono::DateTime::parse_from_rfc3339(timestamp) else {
        return String::new();
    };
    let seconds = (chrono::Utc::now() - then.with_timezone(&chrono::Utc))
        .num_seconds()
        .max(0);
    match seconds {
        0..60 => "just now".into(),
        60..3600 => format!("{}m ago", seconds / 60),
        3600..86400 => format!("{}h ago", seconds / 3600),
        _ => format!("{}d ago", seconds / 86400),
    }
}

pub fn list(preference: Option<ColdStart>, as_json: bool) -> Result<(), String> {
    let mut connection = host::ensure(preference)?;
    let sessions = connection.sessions()?;
    let projects = connection.projects().unwrap_or_default();
    let project_name = |id: &str| {
        projects
            .iter()
            .find(|project| project.id == id)
            .map(|project| project.name.clone())
            .unwrap_or_default()
    };
    if as_json {
        let rows: Vec<_> = sessions
            .iter()
            .map(|session| {
                json!({
                    "id": session.id,
                    "title": session.title,
                    "projectId": session.project_id,
                    "project": project_name(&session.project_id),
                    "state": state(session),
                    "paused": session.paused,
                    "pending": session.pending,
                    "error": protocol::present(session.error.as_deref()),
                    "updatedAt": session.updated_at,
                })
            })
            .collect();
        println!("{}", serde_json::Value::Array(rows));
        return Ok(());
    }
    if sessions.is_empty() {
        println!("No open conversations.");
        return Ok(());
    }
    for session in &sessions {
        let project = project_name(&session.project_id);
        let place = if project.is_empty() {
            String::new()
        } else {
            format!("{project} · ")
        };
        println!(
            "{}  {:<10}  {:>8}  {place}{}",
            short(&session.id),
            state(session),
            age(&session.updated_at),
            session.title
        );
        if let Some(error) = protocol::present(session.error.as_deref()) {
            println!("{:10}{error}", "");
        }
    }
    Ok(())
}

pub fn stop(preference: Option<ColdStart>, prefix: &str) -> Result<(), String> {
    let mut connection = host::ensure(preference)?;
    let id = resolve(&connection.sessions()?, prefix)?;
    let view = connection.session(&id)?;
    match view
        .run_id
        .filter(|_| protocol::working(view.status.as_ref()))
    {
        Some(run_id) => {
            connection.call(&Request::Stop { run_id })?;
            println!("Stopping {}.", view.title);
        }
        None => println!("Nothing is running in {}.", view.title),
    }
    Ok(())
}

/// The transcript as plain text: each message under who wrote it, then what
/// the agent is writing or asking now.
fn transcript_lines(view: &protocol::SessionView) -> Vec<String> {
    let agent = view.agent.as_deref().unwrap_or("agent");
    let mut lines = Vec::new();
    for message in &view.messages {
        let who = match (message.role.as_str(), message.sent) {
            ("agent", _) => agent.to_string(),
            (_, true) => "you".to_string(),
            (_, false) => "you (queued)".to_string(),
        };
        lines.push(format!("── {who}"));
        lines.extend(message.text.lines().map(str::to_string));
        lines.push(String::new());
    }
    if !view.partial.trim().is_empty() {
        lines.push(format!("── {agent} (writing)"));
        lines.extend(view.partial.lines().map(str::to_string));
        lines.push(String::new());
    }
    for question in &view.questions {
        lines.push(format!("── {agent} asks"));
        lines.push(question.question.clone());
        lines.push(String::new());
    }
    lines
}

/// `jackalope logs <id>`: prints a conversation's transcript.
pub fn logs(preference: Option<ColdStart>, prefix: &str) -> Result<(), String> {
    let mut connection = host::ensure(preference)?;
    let id = resolve(&connection.sessions()?, prefix)?;
    let view = connection.session(&id)?;
    println!("{} · {}\n", view.title, short(&id));
    for line in transcript_lines(&view) {
        println!("{line}");
    }
    Ok(())
}

/// `jackalope rm <id>`: archives a conversation, as Finish does in the app. It
/// leaves the open list and keeps its history; running work is refused, since
/// archiving does not stop it.
pub fn remove(preference: Option<ColdStart>, prefix: &str, yes: bool) -> Result<(), String> {
    let mut connection = host::ensure(preference)?;
    let id = resolve(&connection.sessions()?, prefix)?;
    let view = connection.session(&id)?;
    if protocol::working(view.status.as_ref()) {
        return Err(format!(
            "{} is still working. Stop it first with 'jackalope stop {}'.",
            view.title,
            short(&id)
        ));
    }
    let question = format!(
        "Archive {}? It leaves the open list; its history stays in the app.",
        view.title
    );
    if !approved(yes, &question)? {
        println!("Left open.");
        return Ok(());
    }
    connection.call(&Request::SessionAction {
        session_id: id,
        action: protocol::SessionCommand::Finish,
        message_id: None,
    })?;
    println!("Archived {}.", view.title);
    Ok(())
}

/// Shows the question a conversation is waiting on, or answers it. A number
/// picks that option, so `jackalope answer ab 1` approves without retyping it.
pub fn answer(
    preference: Option<ColdStart>,
    prefix: &str,
    text: Option<String>,
) -> Result<(), String> {
    let mut connection = host::ensure(preference)?;
    let id = resolve(&connection.sessions()?, prefix)?;
    let view = connection.session(&id)?;
    let question = view
        .questions
        .first()
        .cloned()
        .ok_or_else(|| format!("Nothing is waiting on you in {}.", view.title))?;
    let Some(text) = text else {
        println!("{}", question.question);
        for (index, option) in question.options.iter().enumerate() {
            println!("  {}. {option}", index + 1);
        }
        println!(
            "Reply with 'jackalope answer {} <number or text>'.",
            short(&id)
        );
        return Ok(());
    };
    let reply = crate::planning::checked_reply(&question, &text)?;
    connection.call(&Request::Answer {
        run_id: question.run_id,
        prompt_id: question.id,
        text: reply.clone(),
    })?;
    println!("Answered: {reply}");
    Ok(())
}

/// Prints what a conversation changed: its worktree against the commit where it
/// left the project's branch, uncommitted edits included, or the uncommitted
/// edits of a conversation that works in the project folder itself.
pub fn diff(preference: Option<ColdStart>, prefix: &str, stat: bool) -> Result<(), String> {
    let mut connection = host::ensure(preference)?;
    let sessions = connection.sessions()?;
    let id = resolve(&sessions, prefix)?;
    let view = connection.session(&id)?;
    let project_id = sessions
        .iter()
        .find(|session| session.id == id)
        .map(|session| session.project_id.clone())
        .unwrap_or_default();
    let project = connection
        .projects()?
        .into_iter()
        .find(|project| project.id == project_id)
        .ok_or("This conversation's project is no longer in Jackalope.")?;
    let workspace = protocol::present(view.workspace.as_deref()).unwrap_or(&project.path);
    let untracked = git::diff(workspace, &project.path, stat)?;
    if !untracked.is_empty() {
        eprintln!(
            "New files not yet added to Git, so not shown: {}",
            untracked.join(", ")
        );
    }
    match view.review_screenshots {
        Some(1) => eprintln!("1 review screenshot is in the Jackalope app, under Review."),
        Some(count) => {
            eprintln!("{count} review screenshots are in the Jackalope app, under Review.")
        }
        None => {}
    }
    Ok(())
}

/// Merges a conversation's latest reviewed attempt into the project's target
/// branch through the app's merge review. Shows the plan and asks before applying.
pub fn merge(
    preference: Option<ColdStart>,
    prefix: &str,
    message: Option<String>,
    yes: bool,
) -> Result<(), String> {
    let mut connection = host::ensure(preference)?;
    let id = resolve(&connection.sessions()?, prefix)?;
    let view = connection.session(&id)?;
    if protocol::working(view.status.as_ref()) {
        return Err("The agent is still working. Merge once it finishes.".into());
    }
    let mut call = |request: Request| connection.call(&request);
    let merge::Prepared { plan, paused_here } =
        merge::prepare(&mut call, &id, view.paused, message).map_err(|refusal| match refusal {
            merge::Refusal::Failed(error) => error,
            merge::Refusal::Conflicts {
                target_branch,
                files,
            } => format!(
                "{} conflicts with {target_branch}: {}. Resolve them in the app's merge review.",
                view.title,
                files.join(", ")
            ),
            merge::Refusal::Empty => "There are no changes to merge.".into(),
        })?;
    if paused_here {
        eprintln!(
            "Paused {} so no new message starts during the merge.",
            view.title
        );
    }
    let count = plan.files.len();
    eprintln!(
        "Merge {count} {} from {} into {}:",
        if count == 1 { "file" } else { "files" },
        view.title,
        plan.target_branch
    );
    for file in plan.files.iter().take(20) {
        eprintln!("  {file}");
    }
    if count > 20 {
        eprintln!("  … and {} more", count - 20);
    }
    eprintln!(
        "Commit message: {}",
        plan.commit_message.lines().next().unwrap_or_default()
    );
    if plan.cleanup {
        eprintln!("The worktree is removed afterwards, as your commit settings ask.");
    }
    if !approved(yes, "Merge now?")? {
        merge::release(&mut call, &id, paused_here);
        eprintln!("Not merged.");
        return Ok(());
    }
    let merged = merge::apply(&mut call, &id, paused_here, plan.id, plan.cleanup)?;
    println!("Merged {} into {}.", view.title, merged.target_branch);
    for error in merged.cleanup_errors {
        eprintln!("Could not remove the worktree: {error}");
    }
    Ok(())
}

/// Commits a conversation's remaining changes with the project's commit
/// settings, pushes its branch and opens a pull request with the person's
/// GitHub CLI, as the app's Create pull request does. Draft unless `ready`.
pub fn pull_request(
    preference: Option<ColdStart>,
    prefix: &str,
    title: Option<String>,
    ready: bool,
    yes: bool,
) -> Result<(), String> {
    let mut connection = host::ensure(preference)?;
    let id = resolve(&connection.sessions()?, prefix)?;
    let view = connection.session(&id)?;
    if protocol::working(view.status.as_ref()) {
        return Err("The agent is still working. Open a pull request once it finishes.".into());
    }
    let title = title
        .map(|title| title.trim().to_string())
        .filter(|title| !title.is_empty())
        .unwrap_or_else(|| view.title.trim().to_string());
    // An older host does not know this request; GitHub's words are kept then.
    let host = match connection.call(&Request::CodeHost {
        session_id: id.clone(),
    }) {
        Ok(Response::CodeHost { kind }) => Some(kind),
        _ => None,
    };
    let noun = protocol::change_request(host.as_deref());
    if title.is_empty() || title.contains('\n') {
        return Err(format!("Give the {noun} a one-line title with --title."));
    }
    let body = merge::pull_request_body(&view.result);
    let branch = view.branch.clone().unwrap_or_default();
    eprintln!(
        "Commit any remaining changes with your commit settings, push {} and open a {} {noun}:",
        if branch.is_empty() {
            "the branch".to_string()
        } else {
            branch
        },
        if ready { "ready" } else { "draft" }
    );
    eprintln!("  {title}");
    if !approved(yes, "Open it?")? {
        eprintln!("No {noun} opened.");
        return Ok(());
    }
    match connection.call(&Request::PullRequest {
        session_id: id,
        title,
        body,
        draft: !ready,
    })? {
        Response::PullRequest { url } => {
            println!("{url}");
            Ok(())
        }
        _ => Err(unexpected()),
    }
}

/// `--yes`, or a yes typed at a terminal. A script without `--yes` is refused
/// rather than left waiting for an answer nobody will type.
pub fn approved(yes: bool, question: &str) -> Result<bool, String> {
    use std::io::{BufRead, IsTerminal, Write};
    if yes {
        return Ok(true);
    }
    if !std::io::stdin().is_terminal() {
        return Err("Pass --yes to go ahead without a prompt.".into());
    }
    loop {
        eprint!("{question} [y/N] ");
        std::io::stderr()
            .flush()
            .map_err(|error| error.to_string())?;
        let mut line = String::new();
        if std::io::stdin()
            .lock()
            .read_line(&mut line)
            .map_err(|error| error.to_string())?
            == 0
        {
            return Ok(false);
        }
        match line.trim().to_ascii_lowercase().as_str() {
            "y" | "yes" => return Ok(true),
            "n" | "no" | "" => return Ok(false),
            _ => eprintln!("Please answer y or n."),
        }
    }
}

fn agents(connection: &mut Connection) -> Result<(Vec<AgentStatus>, String), String> {
    match connection.call(&Request::Overview)? {
        Response::Overview {
            agents,
            default_agent,
        } => Ok((agents, default_agent)),
        _ => Err(unexpected()),
    }
}

pub fn status(as_json: bool) -> Result<(), String> {
    let profile = profile::root()
        .map(|path| path.display().to_string())
        .unwrap_or_else(|| "unknown".into());
    let Some(mut connection) = host::attach_or_wait() else {
        if as_json {
            println!("{}", json!({ "running": false, "profile": profile }));
        } else {
            println!("Jackalope is not running. Run 'jackalope' to start it.");
        }
        return Ok(());
    };
    let handshake = connection.handshake().clone();
    // The project for this directory, when it is a repository.
    let project = here(&mut connection).ok();
    let branch = project
        .as_ref()
        .and_then(|project| git::branch(&project.path));
    let open_here = project.as_ref().and_then(|project| {
        connection.sessions().ok().map(|sessions| {
            sessions
                .iter()
                .filter(|session| session.project_id == project.id)
                .count()
        })
    });
    let overview = agents(&mut connection);
    let swarms = project
        .as_ref()
        .map(|project| swarms(&mut connection, &project.path))
        .unwrap_or_default();

    if as_json {
        let (agents, default_agent) = overview.clone().unwrap_or_default();
        let value = json!({
            "running": true,
            "windowed": handshake.windowed,
            "pid": handshake.pid,
            "endpoint": handshake.endpoint,
            "profile": profile,
            "project": project.as_ref().map(|project| json!({
                "id": project.id,
                "name": project.name,
                "path": project.path,
                "branch": branch,
            })),
            "openHere": open_here,
            "swarms": swarms.iter().map(|swarm| json!({
                "id": swarm.id,
                "rounds": swarm.line,
                "needsYou": swarm.needs_you,
            })).collect::<Vec<_>>(),
            "agents": agents.iter().map(|agent| json!({
                "id": agent.id,
                "name": agent.name,
                "state": agent.state,
                "account": agent.account,
                "default": agent.id == default_agent,
            })).collect::<Vec<_>>(),
            "agentsError": overview.as_ref().err(),
        });
        println!("{value}");
        return Ok(());
    }

    let row = |label: &str, value: &str| println!("{label:<11}{value}");
    row(
        "Jackalope",
        &format!(
            "running {} (pid {})",
            if handshake.windowed {
                "with the app open"
            } else {
                "in the background"
            },
            handshake.pid
        ),
    );
    if let Some(project) = &project {
        let branch = branch
            .map(|branch| format!(" · {branch}"))
            .unwrap_or_default();
        row("Project", &format!("{}{branch}", project.name));
    }
    if let Some(count) = open_here {
        row("Open", &format!("{count} conversation(s) here"));
    }
    for (index, swarm) in swarms.iter().enumerate() {
        row(if index == 0 { "Swarms" } else { "" }, &swarm_row(swarm));
    }
    match overview {
        Ok((agents, default_agent)) => {
            let mut first = true;
            for agent in agents.iter().filter(|agent| agent.state.is_usable()) {
                let state = match agent.state {
                    AgentState::Ready => agent.account.as_str(),
                    AgentState::SignIn => "sign-in needed",
                    _ => "installed",
                };
                let default = if agent.id == default_agent {
                    "  (default)"
                } else {
                    ""
                };
                row(
                    if first { "Agents" } else { "" },
                    &format!("{:<14}{state}{default}", agent.name),
                );
                first = false;
            }
            if first {
                row("Agents", "none installed yet");
            }
        }
        Err(message) => row("Agents", &message),
    }
    row("Profile", &profile);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_swarm_waiting_on_you_names_the_command_that_decides() {
        let mut swarm = Swarm {
            id: "ab12cd34-0000".into(),
            line: "Export · swarm (beta) round 2/5 · reviewing".into(),
            needs_you: false,
        };
        assert!(!swarm_row(&swarm).contains("needs you"));
        swarm.needs_you = true;
        assert!(swarm_row(&swarm).ends_with(&format!(
            "needs you: jackalope plan rounds {}",
            short(&swarm.id)
        )));
    }

    #[test]
    fn ages_read_briefly() {
        let ago = |seconds: i64| {
            age(&(chrono::Utc::now() - chrono::Duration::seconds(seconds)).to_rfc3339())
        };
        assert_eq!(ago(5), "just now");
        assert_eq!(ago(125), "2m ago");
        assert_eq!(ago(7200), "2h ago");
        assert_eq!(ago(3 * 86400), "3d ago");
        assert_eq!(age("not a time"), "");
    }

    #[test]
    fn a_transcript_prints_each_message_under_who_wrote_it() {
        let view: protocol::SessionView = serde_json::from_value(json!({
            "id": "s", "title": "Fix login", "paused": false, "error": null,
            "messages": [
                { "role": "you", "text": "Fix login\nand logout", "sent": true },
                { "role": "agent", "text": "Fixed.", "sent": true },
                { "role": "you", "text": "Thanks", "sent": false }
            ],
            "runId": null, "status": null, "agent": "Claude Code", "account": null,
            "model": null, "routing": null, "step": null, "stepDetail": null,
            "attempt": null, "workspace": null, "branch": null, "result": "",
            "questions": [], "partial": "Working on it"
        }))
        .unwrap();
        assert_eq!(
            transcript_lines(&view),
            [
                "── you",
                "Fix login",
                "and logout",
                "",
                "── Claude Code",
                "Fixed.",
                "",
                "── you (queued)",
                "Thanks",
                "",
                "── Claude Code (writing)",
                "Working on it",
                "",
            ]
        );
    }

    #[test]
    fn states_name_what_a_conversation_waits_on() {
        let mut session = SessionSummary {
            id: "s".into(),
            title: "t".into(),
            project_id: "p".into(),
            paused: false,
            pending: 0,
            error: Some("null".into()),
            updated_at: String::new(),
            status: None,
            asking: false,
            agent: None,
            step: None,
            branch: None,
        };
        assert_eq!(state(&session), "open");
        session.pending = 2;
        assert_eq!(state(&session), "2 queued");
        session.paused = true;
        assert_eq!(state(&session), "paused");
        session.error = Some("no account".into());
        assert_eq!(state(&session), "needs you");
    }
}
