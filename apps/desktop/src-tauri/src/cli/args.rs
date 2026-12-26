//! The command line, parsed into what to do.

use crate::host::ColdStart;
use std::time::Duration;

#[derive(Debug, PartialEq)]
pub enum Command {
    /// The interactive conversation: a new one, the latest here, or one by id.
    Converse {
        resume: bool,
        attach: Option<String>,
        /// Open the conversation picker first (`--resume` without an id).
        pick: bool,
        /// `--agent` and `--model` for a new conversation, like `/agent` and `/model`.
        agent: Option<String>,
        model: Option<String>,
    },
    /// `-p` / `run`: one message, one reply.
    Once {
        message: String,
        agent: Option<String>,
        model: Option<String>,
        /// `--agents a,b`: the same message to each agent in its own conversation.
        compare: Vec<String>,
        json: bool,
        /// `--stream-json`: one JSON object per line as the work moves, ending
        /// with the same result `--json` prints.
        stream: bool,
        timeout: Option<Duration>,
    },
    List {
        json: bool,
    },
    Status {
        json: bool,
    },
    Stop {
        id: String,
    },
    /// Show or answer the question a conversation is waiting on.
    Answer {
        id: String,
        text: Option<String>,
    },
    /// A conversation's changes since its workspace left the project's branch.
    Diff {
        id: String,
        stat: bool,
    },
    /// Merge a conversation's reviewed work into the project's target branch.
    Merge {
        id: String,
        message: Option<String>,
        yes: bool,
    },
    /// Commit, push and open a pull request for a conversation's work.
    PullRequest {
        id: String,
        title: Option<String>,
        ready: bool,
        yes: bool,
    },
    /// `plan "<goal>"`: a read-only planning interview that ends in a draft.
    Plan {
        goal: String,
        agent: Option<String>,
        json: bool,
    },
    /// `plan show <id>`.
    PlanShow {
        id: String,
        json: bool,
    },
    /// `plan approve <id> [single|subtasks|swarm]`.
    PlanApprove {
        id: String,
        shape: Option<String>,
        yes: bool,
    },
    /// `plan rounds <id> [pause|resume|stop|approve]`: a swarm's rounds, or
    /// an action on them.
    PlanRounds {
        id: String,
        action: Option<String>,
        yes: bool,
    },
    /// `plans`: this project's plans.
    Plans {
        json: bool,
    },
    /// `board` / `agents`: the conversation view, opened on the board.
    Board,
    /// `doctor`: check what the command depends on.
    Doctor,
    /// `logs <id>`: print a conversation's transcript.
    Logs {
        id: String,
    },
    /// `rm <id>`: archive a conversation.
    Remove {
        id: String,
        yes: bool,
    },
    Help,
    Version,
}

#[derive(Debug, PartialEq)]
pub struct Cli {
    pub command: Command,
    pub cold_start: Option<ColdStart>,
    /// `--profile=<dir>`, which the app passes when opening a system terminal,
    /// since a terminal that is already running will not inherit its environment.
    pub profile: Option<String>,
    /// `--init`: create a repository in the current directory when it has none.
    pub init: bool,
    /// `--name <title>`: the title of the conversation `-p` starts.
    pub name: Option<String>,
}

const USAGE: &str = "Run 'jackalope help' to see what is available.";
/// The desktop compares at most four agents on one prompt.
pub const MAX_COMPARED: usize = 4;

pub fn parse(arguments: impl IntoIterator<Item = String>) -> Result<Cli, String> {
    let mut arguments = arguments.into_iter();
    let mut words: Vec<String> = Vec::new();
    let (mut print, mut json, mut resume, mut help, mut version, mut init) =
        (false, false, false, false, false, false);
    let (mut pick, mut stream, mut stat, mut yes, mut ready) = (false, false, false, false, false);
    let (mut message, mut title, mut run_name) = (None, None, None);
    let mut cold_start = None;
    let (mut agent, mut model, mut profile, mut timeout) = (None, None, None, None);
    let mut compare: Option<Vec<String>> = None;
    let mut only_words = false;
    while let Some(argument) = arguments.next() {
        // Anything after `--`, a lone `-`, and text with spaces (a quoted
        // message such as "-v is broken") are words, never options.
        if only_words || !argument.starts_with('-') || argument == "-" || argument.contains(' ') {
            words.push(argument);
            continue;
        }
        let (name, inline) = match argument.split_once('=') {
            Some((name, value)) => (name.to_string(), Some(value.to_string())),
            None => (argument.clone(), None),
        };
        let mut value = |name: &str| -> Result<String, String> {
            inline
                .clone()
                .or_else(|| arguments.next())
                .filter(|value| !value.is_empty())
                .ok_or_else(|| format!("{name} needs a value. {USAGE}"))
        };
        match name.as_str() {
            "--" => only_words = true,
            "-p" | "--print" => print = true,
            "--json" => json = true,
            "--stream-json" => stream = true,
            "--stat" => stat = true,
            "-y" | "--yes" => yes = true,
            "--ready" => ready = true,
            "-m" | "--message" => message = Some(value("--message")?),
            "--title" => title = Some(value("--title")?),
            "--name" => run_name = Some(value("--name")?),
            "-c" | "--continue" => resume = true,
            "-r" | "--resume" => pick = true,
            "-h" | "--help" => help = true,
            "-V" | "--version" => version = true,
            "--open" => cold_start = Some(ColdStart::Open),
            "--background" => cold_start = Some(ColdStart::Background),
            "--init" => init = true,
            "--agent" => agent = Some(value("--agent")?),
            "--model" => model = Some(value("--model")?),
            "--agents" => {
                let mut agents: Vec<String> = Vec::new();
                for agent in value("--agents")?.split(',').map(str::trim) {
                    if !agent.is_empty() && !agents.iter().any(|known| known == agent) {
                        agents.push(agent.to_string());
                    }
                }
                if !(2..=MAX_COMPARED).contains(&agents.len()) {
                    return Err(format!(
                        "--agents takes 2 to {MAX_COMPARED} different agents, as --agents claude,codex."
                    ));
                }
                compare = Some(agents);
            }
            "--profile" => profile = Some(value("--profile")?),
            "--timeout" => {
                let text = value("--timeout")?;
                let seconds: u64 = text
                    .parse()
                    .map_err(|_| format!("--timeout takes a number of seconds, not '{text}'."))?;
                timeout = Some(Duration::from_secs(seconds));
            }
            _ => return Err(format!("Unknown option '{argument}'. {USAGE}")),
        }
        if inline.is_some()
            && !matches!(
                name.as_str(),
                "--agent"
                    | "--agents"
                    | "--model"
                    | "--profile"
                    | "--timeout"
                    | "--message"
                    | "--title"
                    | "--name"
            )
        {
            return Err(format!("{name} does not take a value. {USAGE}"));
        }
    }

    // `--resume [id]` reads like Claude Code and Codex: the same as `resume [id]`.
    if pick && words.first().map(String::as_str) != Some("resume") {
        words.insert(0, "resume".into());
    }
    let first = words.first().map(String::as_str);
    let command = if help || (!print && first == Some("help")) {
        Command::Help
    } else if version {
        Command::Version
    } else if print || first == Some("run") {
        // A reply to an existing conversation would otherwise be sent as the
        // first message of a new one.
        if pick || resume {
            return Err(
                "-p starts a new conversation. To reply to one, use 'jackalope attach <id>', or 'jackalope answer <id>' for a waiting question.".into(),
            );
        }
        let skip = usize::from(!print);
        Command::Once {
            message: words[skip.min(words.len())..].join(" "),
            agent: agent.take(),
            model: model.take(),
            compare: compare.take().unwrap_or_default(),
            json: json || stream,
            stream,
            timeout,
        }
    } else {
        let argument = || words.get(1).cloned();
        let extra = |taken: usize| {
            words
                .get(taken)
                .map(|word| Err(format!("Unexpected '{word}'. {USAGE}")))
                .unwrap_or(Ok(()))
        };
        match first {
            None if !resume => Command::Converse {
                resume,
                attach: None,
                pick: false,
                agent: agent.take(),
                model: model.take(),
            },
            None => Command::Converse {
                resume,
                attach: None,
                pick: false,
                agent: None,
                model: None,
            },
            Some("resume") => {
                extra(2)?;
                match argument() {
                    Some(id) => Command::Converse {
                        resume: false,
                        attach: Some(id),
                        pick: false,
                        agent: None,
                        model: None,
                    },
                    None => Command::Converse {
                        resume: false,
                        attach: None,
                        pick: true,
                        agent: None,
                        model: None,
                    },
                }
            }
            Some("ls" | "sessions") => {
                extra(1)?;
                Command::List { json }
            }
            Some("status") => {
                extra(1)?;
                Command::Status { json }
            }
            Some("attach") => {
                extra(2)?;
                Command::Converse {
                    resume: false,
                    attach: Some(
                        argument().ok_or("Which conversation? Run 'jackalope ls' to see them.")?,
                    ),
                    pick: false,
                    agent: None,
                    model: None,
                }
            }
            Some("diff") => {
                extra(2)?;
                Command::Diff {
                    id: argument().ok_or("Which conversation? Run 'jackalope ls' to see them.")?,
                    stat,
                }
            }
            Some("merge") => {
                extra(2)?;
                Command::Merge {
                    id: argument().ok_or("Which conversation? Run 'jackalope ls' to see them.")?,
                    message: message.take(),
                    yes,
                }
            }
            Some("pr") => {
                extra(2)?;
                Command::PullRequest {
                    id: argument().ok_or("Which conversation? Run 'jackalope ls' to see them.")?,
                    title: title.take(),
                    ready,
                    yes,
                }
            }
            Some("plans") => {
                extra(1)?;
                Command::Plans { json }
            }
            Some("plan") => match words.get(1).map(String::as_str) {
                Some("show") => {
                    extra(3)?;
                    Command::PlanShow {
                        id: words
                            .get(2)
                            .cloned()
                            .ok_or("Which plan? Run 'jackalope plans' to see them.")?,
                        json,
                    }
                }
                Some("approve") => {
                    extra(4)?;
                    let shape = words.get(3).cloned();
                    if shape
                        .as_deref()
                        .is_some_and(|shape| !["single", "subtasks", "swarm"].contains(&shape))
                    {
                        return Err(format!("Approve as single, subtasks or swarm. {USAGE}"));
                    }
                    Command::PlanApprove {
                        id: words
                            .get(2)
                            .cloned()
                            .ok_or("Which plan? Run 'jackalope plans' to see them.")?,
                        shape,
                        yes,
                    }
                }
                Some("rounds") => {
                    extra(4)?;
                    let action = words.get(3).map(|word| word.to_ascii_lowercase());
                    if action.as_deref().is_some_and(|action| {
                        !["pause", "resume", "stop", "approve"].contains(&action)
                    }) {
                        return Err(format!("Choose pause, resume, stop or approve. {USAGE}"));
                    }
                    Command::PlanRounds {
                        id: words
                            .get(2)
                            .cloned()
                            .ok_or("Which plan? Run 'jackalope plans' to see them.")?,
                        action,
                        yes,
                    }
                }
                _ => Command::Plan {
                    goal: words[1.min(words.len())..].join(" "),
                    agent: agent.take(),
                    json,
                },
            },
            Some("answer") => Command::Answer {
                id: argument().ok_or("Which conversation? Run 'jackalope ls' to see them.")?,
                text: Some(words[2.min(words.len())..].join(" ")).filter(|text| !text.is_empty()),
            },
            Some("stop") => {
                extra(2)?;
                Command::Stop {
                    id: argument().ok_or("Which conversation? Run 'jackalope ls' to see them.")?,
                }
            }
            Some("board" | "agents") => {
                extra(1)?;
                Command::Board
            }
            Some("doctor") => {
                extra(1)?;
                Command::Doctor
            }
            Some("logs") => {
                extra(2)?;
                Command::Logs {
                    id: argument().ok_or("Which conversation? Run 'jackalope ls' to see them.")?,
                }
            }
            Some("rm") => {
                extra(2)?;
                Command::Remove {
                    id: argument().ok_or("Which conversation? Run 'jackalope ls' to see them.")?,
                    yes,
                }
            }
            Some(other) => {
                return Err(format!("Unknown command '{other}'. {USAGE}"));
            }
        }
    };

    let json_applies = matches!(
        command,
        Command::Once { .. }
            | Command::List { .. }
            | Command::Status { .. }
            | Command::Plan { .. }
            | Command::PlanShow { .. }
            | Command::Plans { .. }
    );
    if stream {
        match &command {
            Command::Once { compare, .. } if !compare.is_empty() => {
                return Err(format!(
                    "--stream-json follows one agent; use --json with --agents. {USAGE}"
                ));
            }
            Command::Once { .. } => {}
            _ => return Err(format!("--stream-json applies to -p. {USAGE}")),
        }
    }
    if stat && !matches!(command, Command::Diff { .. }) {
        return Err(format!("--stat applies to diff. {USAGE}"));
    }
    let delivers = matches!(
        command,
        Command::Merge { .. }
            | Command::PullRequest { .. }
            | Command::PlanApprove { .. }
            | Command::PlanRounds { .. }
            | Command::Remove { .. }
    );
    if yes && !delivers {
        return Err(format!(
            "--yes applies to merge, pr, rm, plan approve and plan rounds. {USAGE}"
        ));
    }
    match &command {
        Command::Once { compare, .. } if run_name.is_some() && !compare.is_empty() => {
            return Err(format!(
                "--name titles one conversation; use it without --agents. {USAGE}"
            ));
        }
        Command::Once { .. } => {}
        _ if run_name.is_some() => return Err(format!("--name applies to -p. {USAGE}")),
        _ => {}
    }
    if message.is_some() {
        return Err(format!("--message applies to merge. {USAGE}"));
    }
    if (title.is_some() || ready) && !matches!(command, Command::PullRequest { .. }) {
        return Err(format!("--title and --ready apply to pr. {USAGE}"));
    }
    if json && !json_applies {
        return Err(format!(
            "--json applies to -p, ls, status and plans. {USAGE}"
        ));
    }
    if compare.is_some() {
        return Err(format!("--agents applies to -p. {USAGE}"));
    }
    if let Command::Once {
        agent,
        model,
        compare,
        ..
    } = &command
    {
        if !compare.is_empty() && (agent.is_some() || model.is_some()) {
            return Err(format!(
                "--agents chooses the agents itself; use it without --agent or --model. {USAGE}"
            ));
        }
    }
    if agent.is_some() || model.is_some() {
        return Err(format!(
            "--agent and --model apply when starting a new conversation or -p. {USAGE}"
        ));
    }
    if timeout.is_some() && !matches!(command, Command::Once { .. }) {
        return Err(format!("--timeout applies to -p. {USAGE}"));
    }
    if resume && !matches!(command, Command::Converse { attach: None, .. }) {
        return Err(format!("--continue starts the conversation view. {USAGE}"));
    }
    if init
        && !matches!(
            command,
            Command::Converse { .. } | Command::Once { .. } | Command::Help | Command::Version
        )
    {
        return Err(format!(
            "--init applies when starting a conversation. {USAGE}"
        ));
    }
    Ok(Cli {
        command,
        cold_start,
        profile,
        init,
        name: run_name,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_line(line: &[&str]) -> Result<Cli, String> {
        parse(line.iter().map(|word| word.to_string()))
    }

    fn command(line: &[&str]) -> Command {
        parse_line(line).unwrap().command
    }

    #[test]
    fn plan_commands_parse_their_goal_shape_and_flags() {
        assert_eq!(
            command(&["plan", "add CSV export", "--agent", "claude"]),
            Command::Plan {
                goal: "add CSV export".into(),
                agent: Some("claude".into()),
                json: false,
            }
        );
        assert_eq!(
            command(&["plan", "approve", "ab12", "subtasks", "--yes"]),
            Command::PlanApprove {
                id: "ab12".into(),
                shape: Some("subtasks".into()),
                yes: true,
            }
        );
        assert_eq!(
            command(&["plan", "show", "ab12", "--json"]),
            Command::PlanShow {
                id: "ab12".into(),
                json: true,
            }
        );
        assert_eq!(command(&["plans"]), Command::Plans { json: false });
        assert!(parse_line(&["plan", "approve", "ab12", "everything"]).is_err());
        assert!(parse_line(&["plan", "approve"]).is_err());
        assert!(parse_line(&["plan", "show", "ab12", "--yes"]).is_err());
    }

    #[test]
    fn plan_rounds_parses_its_actions() {
        assert_eq!(
            command(&["plan", "rounds", "ab12"]),
            Command::PlanRounds {
                id: "ab12".into(),
                action: None,
                yes: false,
            }
        );
        for action in ["pause", "resume", "stop", "approve"] {
            assert_eq!(
                command(&["plan", "rounds", "ab12", action]),
                Command::PlanRounds {
                    id: "ab12".into(),
                    action: Some(action.into()),
                    yes: false,
                }
            );
        }
        assert_eq!(
            command(&["plan", "rounds", "ab12", "Approve", "--yes"]),
            Command::PlanRounds {
                id: "ab12".into(),
                action: Some("approve".into()),
                yes: true,
            }
        );
        assert!(parse_line(&["plan", "rounds"]).is_err());
        assert!(parse_line(&["plan", "rounds", "ab12", "skip"]).is_err());
        assert!(parse_line(&["plan", "rounds", "ab12", "stop", "now"]).is_err());
        assert!(parse_line(&["plan", "rounds", "ab12", "--json"]).is_err());
    }

    #[test]
    fn a_bare_command_opens_the_conversation() {
        let converse = |resume, attach: Option<&str>| Command::Converse {
            resume,
            attach: attach.map(String::from),
            pick: false,
            agent: None,
            model: None,
        };
        assert_eq!(command(&[]), converse(false, None));
        assert_eq!(command(&["-c"]), converse(true, None));
        assert_eq!(command(&["attach", "abc"]), converse(false, Some("abc")));
    }

    #[test]
    fn resume_matches_other_agent_clis() {
        let picker = Command::Converse {
            resume: false,
            attach: None,
            pick: true,
            agent: None,
            model: None,
        };
        let attach = Command::Converse {
            resume: false,
            attach: Some("ab".into()),
            pick: false,
            agent: None,
            model: None,
        };
        assert_eq!(command(&["--resume"]), picker);
        assert_eq!(command(&["-r"]), picker);
        assert_eq!(command(&["resume"]), picker);
        assert_eq!(command(&["--resume", "ab"]), attach);
        assert_eq!(command(&["resume", "ab"]), attach);
        assert!(parse_line(&["resume", "ab", "cd"]).is_err());
    }

    #[test]
    fn merge_and_pr_take_their_own_options() {
        assert_eq!(
            command(&["merge", "ab12", "-m", "Add search", "--yes"]),
            Command::Merge {
                id: "ab12".into(),
                message: Some("Add search".into()),
                yes: true
            }
        );
        assert_eq!(
            command(&["pr", "ab12", "--title", "Add search", "--ready"]),
            Command::PullRequest {
                id: "ab12".into(),
                title: Some("Add search".into()),
                ready: true,
                yes: false
            }
        );
        assert!(parse_line(&["merge"]).is_err());
        assert!(parse_line(&["pr", "ab12", "-m", "x"]).is_err());
        assert!(parse_line(&["merge", "ab12", "--ready"]).is_err());
        assert!(parse_line(&["ls", "--yes"]).is_err());
    }

    #[test]
    fn diff_names_a_conversation() {
        assert_eq!(
            command(&["diff", "ab12", "--stat"]),
            Command::Diff {
                id: "ab12".into(),
                stat: true
            }
        );
        assert!(parse_line(&["diff"]).is_err());
        assert!(parse_line(&["ls", "--stat"]).is_err());
    }

    #[test]
    fn streamed_json_implies_json_and_follows_one_run() {
        match command(&["-p", "--stream-json", "fix", "it"]) {
            Command::Once { json, stream, .. } => assert!(json && stream),
            other => panic!("{other:?}"),
        }
        assert!(parse_line(&["ls", "--stream-json"]).is_err());
        assert!(parse_line(&["-p", "--agents", "claude,codex", "--stream-json", "x"]).is_err());
        assert!(parse_line(&["-p", "--stream-json=1", "x"]).is_err());
    }

    #[test]
    fn options_take_values_either_way() {
        let once = |line: &[&str]| match command(line) {
            Command::Once {
                message,
                agent,
                timeout,
                ..
            } => (message, agent, timeout),
            other => panic!("{other:?}"),
        };
        assert_eq!(
            once(&["-p", "--agent", "codex", "fix", "it"]),
            ("fix it".into(), Some("codex".into()), None)
        );
        assert_eq!(
            once(&["run", "--agent=codex", "--timeout", "30", "fix"]),
            (
                "fix".into(),
                Some("codex".into()),
                Some(Duration::from_secs(30))
            )
        );
        let cli = parse_line(&["--profile", "/tmp/p", "status"]).unwrap();
        assert_eq!(cli.profile.as_deref(), Some("/tmp/p"));
        assert_eq!(cli.command, Command::Status { json: false });
    }

    #[test]
    fn messages_that_look_like_options_are_kept() {
        let message = |line: &[&str]| match command(line) {
            Command::Once { message, .. } => message,
            other => panic!("{other:?}"),
        };
        assert_eq!(message(&["-p", "-v is broken"]), "-v is broken");
        assert_eq!(message(&["-p", "--", "-v", "-q"]), "-v -q");
        assert_eq!(message(&["-p", "run", "the", "tests"]), "run the tests");
    }

    #[test]
    fn mistakes_are_reported_instead_of_ignored() {
        assert!(parse_line(&["-p", "--jsn", "x"]).is_err());
        assert!(parse_line(&["--agent"]).is_err());
        assert!(parse_line(&["--agent=codex", "ls"]).is_err());
        assert!(parse_line(&["-c", "--model", "gpt"]).is_err());
        assert!(parse_line(&["attach", "ab", "--agent", "codex"]).is_err());
        assert!(parse_line(&["--timeout", "5"]).is_err());
        assert!(parse_line(&["attach", "--json", "x"]).is_err());
        assert!(parse_line(&["-p", "--timeout", "soon", "x"]).is_err());
        assert!(parse_line(&["ls", "extra"]).is_err());
        assert!(parse_line(&["--json=1", "ls"]).is_err());
        assert!(parse_line(&["frobnicate"]).is_err());
        assert!(parse_line(&["stop"]).is_err());
        assert!(parse_line(&["--init", "ls"]).is_err());
    }

    #[test]
    fn new_conversations_take_an_agent_and_model() {
        assert_eq!(
            command(&["--agent", "claude", "--model=opus"]),
            Command::Converse {
                resume: false,
                attach: None,
                pick: false,
                agent: Some("claude".into()),
                model: Some("opus".into()),
            }
        );
        match command(&["-p", "--model", "gpt-5", "fix it"]) {
            Command::Once { model, message, .. } => {
                assert_eq!(
                    (model.as_deref(), message.as_str()),
                    (Some("gpt-5"), "fix it")
                )
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn one_message_can_go_to_several_agents() {
        match command(&["-p", "--agents", "claude, codex,claude", "fix it"]) {
            Command::Once { compare, .. } => assert_eq!(compare, ["claude", "codex"]),
            other => panic!("{other:?}"),
        }
        assert!(parse_line(&["-p", "--agents", "claude", "x"]).is_err());
        assert!(parse_line(&["-p", "--agents=a,b,c,d,e", "x"]).is_err());
        assert!(parse_line(&["-p", "--agents=a,b", "--agent", "c", "x"]).is_err());
        assert!(parse_line(&["-p", "--agents=a,b", "--model", "m", "x"]).is_err());
        assert!(parse_line(&["--agents=a,b"]).is_err());
    }

    #[test]
    fn the_board_doctor_logs_and_rm_parse() {
        assert_eq!(command(&["board"]), Command::Board);
        assert_eq!(command(&["agents"]), Command::Board);
        assert_eq!(command(&["doctor"]), Command::Doctor);
        assert_eq!(
            command(&["logs", "ab12"]),
            Command::Logs { id: "ab12".into() }
        );
        assert_eq!(
            command(&["rm", "ab12", "--yes"]),
            Command::Remove {
                id: "ab12".into(),
                yes: true,
            }
        );
        assert!(parse_line(&["logs"]).is_err());
        assert!(parse_line(&["rm"]).is_err());
        assert!(parse_line(&["doctor", "now"]).is_err());
        assert!(parse_line(&["board", "--json"]).is_err());
    }

    #[test]
    fn a_one_shot_run_can_name_its_conversation() {
        let named = parse_line(&["-p", "--name", "Nightly fix", "fix it"]).unwrap();
        assert_eq!(named.name.as_deref(), Some("Nightly fix"));
        assert_eq!(
            parse_line(&["-p", "--name=Nightly", "fix it"])
                .unwrap()
                .name,
            Some("Nightly".into())
        );
        assert_eq!(parse_line(&["-p", "fix it"]).unwrap().name, None);
        assert!(parse_line(&["ls", "--name", "x"]).is_err());
        assert!(parse_line(&["--name", "x"]).is_err());
        assert!(parse_line(&["-p", "--agents=a,b", "--name", "x", "fix"]).is_err());
    }

    #[test]
    fn init_applies_to_starting_a_conversation() {
        assert!(parse_line(&["--init"]).unwrap().init);
        assert!(parse_line(&["-p", "--init", "fix it"]).unwrap().init);
        assert!(!parse_line(&["-p", "fix it"]).unwrap().init);
    }

    #[test]
    fn help_and_version_win() {
        assert_eq!(command(&["help"]), Command::Help);
        assert_eq!(command(&["ls", "--help"]), Command::Help);
        assert_eq!(command(&["-V"]), Command::Version);
        assert_eq!(command(&["ls", "--json"]), Command::List { json: true });
        assert_eq!(command(&["stop", "ab"]), Command::Stop { id: "ab".into() });
        assert_eq!(
            command(&["answer", "ab"]),
            Command::Answer {
                id: "ab".into(),
                text: None
            }
        );
        assert_eq!(
            command(&["answer", "ab", "Allow", "once"]),
            Command::Answer {
                id: "ab".into(),
                text: Some("Allow once".into())
            }
        );
        assert!(parse_line(&["-p", "-r", "ab", "hello"]).is_err());
        assert!(parse_line(&["-p", "-c", "hello"]).is_err());
    }
}
