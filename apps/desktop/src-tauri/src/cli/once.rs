//! `jackalope -p`: one message, one reply, for scripts and CI. The work runs
//! in the host like any conversation, so it also appears in the app and can be
//! rejoined with `jackalope attach`.

use crate::connection::{short, Connection};
use crate::host::{self, ColdStart};
use crate::protocol::{self, RunStatus, SessionView};
use crate::subcommands;
use std::io::{IsTerminal, Read, Write};
use std::time::{Duration, Instant};

pub struct Options {
    pub agent: Option<String>,
    pub model: Option<String>,
    /// Two or more agents each get the message in their own conversation.
    pub compare: Vec<String>,
    pub json: bool,
    pub stream: bool,
    pub timeout: Option<Duration>,
    pub cold_start: Option<ColdStart>,
    /// `--name`: the conversation's title, in place of one taken from the message.
    pub name: Option<String>,
}

/// Runs `message` and returns the process exit status.
pub fn run(message: String, options: Options) -> Result<i32, String> {
    let message = with_stdin(message)?;
    if message.trim().is_empty() {
        return Err(
            "Nothing to send. Pass a message: jackalope -p \"fix the failing test\"".into(),
        );
    }
    let mut connection = host::ensure(options.cold_start)?;
    let project = subcommands::here(&mut connection)?;
    if !options.compare.is_empty() {
        return compare(connection, &project.path, message, options);
    }
    let session_id = connection.start(&project.path, message, options.agent, options.model)?;
    if let Some(title) = options.name {
        // The work has started either way, so an app too old to rename only warns.
        if let Err(error) = connection.call(&protocol::Request::Rename {
            session_id: session_id.clone(),
            title,
        }) {
            eprintln!("Could not name the conversation: {error}");
        }
    }
    let progress = std::io::stderr().is_terminal() && !options.json;
    // The watch blocks, so it gets a connection of its own.
    let mut watcher = Connection::lazy(connection.handshake().clone());
    let deadline = options.timeout.map(|timeout| Instant::now() + timeout);
    let mut since = 0;
    let mut last_step = String::new();
    let mut events = options.stream.then(|| Events::start(&session_id));
    let mut seen_activity: Vec<String> = Vec::new();
    loop {
        let view = connection.session(&session_id)?;
        if let Some(events) = events.as_mut() {
            for event in events.advance(&view) {
                emit(&event);
            }
        }
        if progress {
            let step = step(&view);
            if !step.is_empty() && step != last_step {
                eprintln!("· {step}");
                last_step = step;
            }
            for entry in fresh(&seen_activity, &view.activity) {
                if let Some(line) = entry.lines().map(str::trim).find(|line| !line.is_empty()) {
                    eprintln!("  {}", line.chars().take(160).collect::<String>());
                }
            }
            seen_activity.clone_from(&view.activity);
        }
        let outcome = outcome(&view).or_else(|| {
            deadline
                .filter(|deadline| Instant::now() >= *deadline)
                .map(|_| Outcome::TimedOut)
        });
        if let Some(outcome) = outcome {
            if options.stream {
                let mut result = result_json(&view, &session_id, &outcome);
                result["event"] = "result".into();
                emit(&result);
                return Ok(outcome_code(&outcome));
            }
            return Ok(finish(&view, &session_id, outcome, options.json));
        }
        // Blocks until work moves. A dropped watch waits briefly and re-reads;
        // the connection finds a restarted host on its own.
        match watcher.watch(since) {
            Ok(revision) => since = revision,
            Err(_) => std::thread::sleep(Duration::from_millis(500)),
        }
    }
}

/// `--agents`: starts one conversation per agent, each in its own workspace,
/// waits until every one settles or the timeout passes, and prints each reply.
fn compare(
    mut connection: Connection,
    project_path: &str,
    message: String,
    options: Options,
) -> Result<i32, String> {
    let mut sessions = Vec::new();
    for agent in &options.compare {
        let id = connection.start(project_path, message.clone(), Some(agent.clone()), None)?;
        sessions.push((agent.clone(), id));
    }
    let progress = std::io::stderr().is_terminal() && !options.json;
    let mut watcher = Connection::lazy(connection.handshake().clone());
    let deadline = options.timeout.map(|timeout| Instant::now() + timeout);
    let mut since = 0;
    let mut steps = vec![String::new(); sessions.len()];
    loop {
        let views = sessions
            .iter()
            .map(|(_, id)| connection.session(id))
            .collect::<Result<Vec<_>, _>>()?;
        if progress {
            for (index, view) in views.iter().enumerate() {
                let step = step(view);
                if !step.is_empty() && step != steps[index] {
                    eprintln!("· {}: {step}", sessions[index].0);
                    steps[index] = step;
                }
            }
        }
        let timed_out = deadline.is_some_and(|deadline| Instant::now() >= deadline);
        let outcomes: Vec<Option<Outcome>> = views.iter().map(outcome).collect();
        if timed_out || outcomes.iter().all(Option::is_some) {
            let results: Vec<Compared> = views
                .iter()
                .zip(&sessions)
                .zip(outcomes)
                .map(|((view, (agent, id)), outcome)| Compared {
                    view,
                    agent,
                    session_id: id,
                    outcome: outcome.unwrap_or(Outcome::TimedOut),
                })
                .collect();
            return Ok(finish_comparison(&results, options.json));
        }
        match watcher.watch(since) {
            Ok(revision) => since = revision,
            Err(_) => std::thread::sleep(Duration::from_millis(500)),
        }
    }
}

struct Compared<'a> {
    view: &'a SessionView,
    agent: &'a str,
    session_id: &'a str,
    outcome: Outcome,
}

/// A comparison exits with its most serious outcome: a failure, then a
/// question, then a timeout.
fn comparison_code(outcomes: &[&Outcome]) -> i32 {
    [1, 2, 3]
        .into_iter()
        .find(|code| {
            outcomes
                .iter()
                .any(|outcome| outcome_code(outcome) == *code)
        })
        .unwrap_or(0)
}

fn outcome_code(outcome: &Outcome) -> i32 {
    match outcome {
        Outcome::Done => 0,
        Outcome::Failed(_) => 1,
        Outcome::Asked(_) => 2,
        Outcome::TimedOut => 3,
    }
}

fn finish_comparison(results: &[Compared], json: bool) -> i32 {
    let code = comparison_code(
        &results
            .iter()
            .map(|result| &result.outcome)
            .collect::<Vec<_>>(),
    );
    if json {
        let values: Vec<_> = results
            .iter()
            .map(|result| {
                let mut value = result_json(result.view, result.session_id, &result.outcome);
                value["requestedAgent"] = serde_json::json!(result.agent);
                value
            })
            .collect();
        println!("{}", serde_json::json!({ "results": values }));
        return code;
    }
    for result in results {
        let label = match &result.outcome {
            Outcome::Done => "done".to_string(),
            Outcome::Failed(error) => format!("failed: {error}"),
            Outcome::Asked(question) => format!("asked: {question}"),
            Outcome::TimedOut => "still running".to_string(),
        };
        println!(
            "── {} · {label} · jackalope attach {}",
            result.agent,
            short(result.session_id)
        );
        let text = reply(result.view);
        if !text.trim().is_empty() {
            println!("{}", text.trim_end());
        }
        println!();
    }
    code
}

fn result_json(view: &SessionView, session_id: &str, outcome: &Outcome) -> serde_json::Value {
    let (status, detail) = match outcome {
        Outcome::Done => ("done", None),
        Outcome::Failed(error) => ("failed", Some(error.clone())),
        Outcome::Asked(question) => ("question", Some(question.clone())),
        Outcome::TimedOut => ("timeout", None),
    };
    serde_json::json!({
        "sessionId": session_id,
        "status": status,
        "reply": reply(view),
        "error": matches!(outcome, Outcome::Failed(_)).then(|| detail.clone()).flatten(),
        "question": matches!(outcome, Outcome::Asked(_)).then(|| detail.clone()).flatten(),
        "agent": view.agent,
        "model": view.model,
        "branch": view.branch,
        "workspace": view.workspace,
    })
}

/// What `--stream-json` has already reported, so each line says only what is new.
struct Events {
    session_id: String,
    step: String,
    output: String,
    started: bool,
}

impl Events {
    fn start(session_id: &str) -> Self {
        Self {
            session_id: session_id.to_string(),
            step: String::new(),
            output: String::new(),
            started: false,
        }
    }

    /// Lines for what changed since the last view: the start, a new step and
    /// output the agent added. Output that was replaced rather than extended
    /// is sent whole with `replace`.
    fn advance(&mut self, view: &SessionView) -> Vec<serde_json::Value> {
        let mut events = Vec::new();
        if !self.started {
            self.started = true;
            events.push(serde_json::json!({
                "event": "started",
                "sessionId": self.session_id,
            }));
        }
        let step = step(view);
        if !step.is_empty() && step != self.step {
            events.push(serde_json::json!({
                "event": "step",
                "step": step,
                "detail": view.step_detail,
                "agent": view.agent,
                "model": view.model,
            }));
            self.step = step;
        }
        let output = &view.result;
        if output != &self.output {
            events.push(match output.strip_prefix(self.output.as_str()) {
                Some(added) => serde_json::json!({ "event": "output", "text": added }),
                None => serde_json::json!({ "event": "output", "text": output, "replace": true }),
            });
            self.output = output.clone();
        }
        events
    }
}

fn emit(event: &serde_json::Value) {
    let mut stdout = std::io::stdout().lock();
    // A closed pipe ends the reader's interest, not the work.
    let _ = writeln!(stdout, "{event}").and_then(|()| stdout.flush());
}

/// Entries of `current` not already in `seen`. Both are the tail of a list
/// that only grows at the end, so the overlap is a suffix of `seen`.
fn fresh<'a>(seen: &[String], current: &'a [String]) -> &'a [String] {
    let overlap = (0..=seen.len().min(current.len()))
        .rev()
        .find(|&count| seen[seen.len() - count..] == current[..count])
        .unwrap_or(0);
    &current[overlap..]
}

/// Piped input is appended to the message, as `git diff | jackalope -p "review"`.
fn with_stdin(message: String) -> Result<String, String> {
    let stdin = std::io::stdin();
    if stdin.is_terminal() {
        return Ok(message);
    }
    let mut piped = String::new();
    stdin
        .lock()
        .read_to_string(&mut piped)
        .map_err(|error| format!("Could not read standard input: {error}"))?;
    Ok(match (message.trim().is_empty(), piped.trim().is_empty()) {
        (_, true) => message,
        (true, false) => piped,
        (false, false) => format!("{message}\n\n{piped}"),
    })
}

#[derive(Debug, PartialEq)]
enum Outcome {
    Done,
    Failed(String),
    Asked(String),
    TimedOut,
}

/// The step a run reports, or else its status, for progress lines.
fn step(view: &SessionView) -> String {
    view.step
        .clone()
        .or_else(|| view.status.as_ref().map(RunStatus::to_string))
        .unwrap_or_default()
}

/// Whether the conversation has settled, and how.
fn outcome(view: &SessionView) -> Option<Outcome> {
    if let Some(error) = protocol::present(view.error.as_deref()) {
        return Some(Outcome::Failed(error.to_string()));
    }
    if let Some(question) = view.questions.first() {
        return Some(Outcome::Asked(question.question.clone()));
    }
    let status = view.status.as_ref();
    if protocol::working(status) {
        return None;
    }
    if view.paused {
        return Some(Outcome::Failed(
            "The conversation was paused before it finished.".into(),
        ));
    }
    // Queued messages dispatch shortly, and no status means routing has not
    // started a run yet.
    if !view.messages.iter().all(|message| message.sent) {
        return None;
    }
    let status = status?;
    if status.is_stopped() {
        return Some(Outcome::Failed(
            "The work was stopped before it finished.".into(),
        ));
    }
    if *status == RunStatus::Failed {
        return Some(Outcome::Failed(
            "The agent could not finish the work.".into(),
        ));
    }
    Some(Outcome::Done)
}

fn reply(view: &SessionView) -> String {
    view.messages
        .iter()
        .rev()
        .find(|message| message.role == "agent")
        .map(|message| message.text.clone())
        .unwrap_or_else(|| view.result.clone())
}

fn finish(view: &SessionView, session_id: &str, outcome: Outcome, json: bool) -> i32 {
    let code = outcome_code(&outcome);
    if json {
        println!("{}", result_json(view, session_id, &outcome));
        return code;
    }
    let text = reply(view);
    if !text.trim().is_empty() {
        println!("{}", text.trim_end());
    }
    let rejoin = format!("jackalope attach {}", short(session_id));
    match outcome {
        Outcome::Done => {}
        Outcome::Failed(error) => eprintln!("Failed: {error}"),
        Outcome::Asked(question) => {
            eprintln!("The agent asked: {question}");
            eprintln!("Answer with: {rejoin}");
        }
        Outcome::TimedOut => {
            eprintln!("Timed out; the work continues. Follow it with: {rejoin}");
        }
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::{Message, Question};

    fn view(status: Option<&str>, messages: &[(&str, bool)]) -> SessionView {
        SessionView {
            id: "s".into(),
            title: "t".into(),
            paused: false,
            error: None,
            messages: messages
                .iter()
                .map(|(role, sent)| Message {
                    role: (*role).into(),
                    text: format!("{role} text"),
                    sent: *sent,
                    attempt: None,
                    id: None,
                })
                .collect(),
            run_id: None,
            status: status.map(RunStatus::from),
            agent: None,
            account: None,
            model: None,
            routing: None,
            step: None,
            step_detail: None,
            attempt: None,
            workspace: None,
            branch: None,
            result: String::new(),
            activity: Vec::new(),
            questions: Vec::new(),
            partial: String::new(),
            review_screenshots: None,
            merged: false,
            draft: String::new(),
            draft_revision: 0,
            run: None,
        }
    }

    #[test]
    fn streamed_events_report_only_what_changed() {
        let mut events = Events::start("s1");
        let mut running = view(Some("running"), &[("you", true)]);
        running.result = "Reading".into();
        let first = events.advance(&running);
        let kinds: Vec<_> = first.iter().map(|event| event["event"].clone()).collect();
        assert_eq!(kinds, ["started", "step", "output"]);
        assert_eq!(first[2]["text"], "Reading");
        assert!(events.advance(&running).is_empty());
        running.result = "Reading files".into();
        assert_eq!(events.advance(&running)[0]["text"], " files");
        running.result = "Done".into();
        let replaced = events.advance(&running);
        assert_eq!(replaced[0]["text"], "Done");
        assert_eq!(replaced[0]["replace"], true);
    }

    #[test]
    fn only_new_activity_is_printed() {
        let lines = |items: &[&str]| {
            items
                .iter()
                .map(|item| item.to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(fresh(&[], &lines(&["a", "b"])), lines(&["a", "b"]));
        assert_eq!(
            fresh(&lines(&["a", "b"]), &lines(&["a", "b", "c"])),
            lines(&["c"])
        );
        assert_eq!(
            fresh(&lines(&["a", "b", "c"]), &lines(&["b", "c", "d"])),
            lines(&["d"])
        );
        assert!(fresh(&lines(&["a", "b"]), &lines(&["a", "b"])).is_empty());
    }

    #[test]
    fn a_run_settles_once_its_work_has_ended() {
        assert_eq!(outcome(&view(None, &[("you", false)])), None);
        assert_eq!(
            outcome(&view(None, &[("you", true)])),
            None,
            "not routed yet"
        );
        assert_eq!(outcome(&view(Some("running"), &[("you", true)])), None);
        assert_eq!(
            outcome(&view(Some("completed"), &[("you", true), ("agent", true)])),
            Some(Outcome::Done)
        );
        assert_eq!(
            outcome(&view(Some("completed"), &[("you", true), ("you", false)])),
            None,
            "a queued follow-up still has to run"
        );
        let mut failed = view(Some("failed"), &[("you", true)]);
        failed.error = Some("no account".into());
        assert_eq!(outcome(&failed), Some(Outcome::Failed("no account".into())));
        let mut asked = view(Some("running"), &[("you", true)]);
        asked.questions.push(Question {
            id: "q".into(),
            run_id: "r".into(),
            question: "Which branch?".into(),
            options: Vec::new(),
            ..Default::default()
        });
        assert_eq!(
            outcome(&asked),
            Some(Outcome::Asked("Which branch?".into()))
        );
        assert_eq!(
            reply(&view(None, &[("you", true), ("agent", true)])),
            "agent text"
        );
    }

    #[test]
    fn a_comparison_reports_its_most_serious_outcome() {
        let done = Outcome::Done;
        let asked = Outcome::Asked("?".into());
        let failed = Outcome::Failed("x".into());
        assert_eq!(comparison_code(&[&done, &done]), 0);
        assert_eq!(comparison_code(&[&done, &Outcome::TimedOut, &asked]), 2);
        assert_eq!(comparison_code(&[&asked, &failed]), 1);
    }

    #[test]
    fn stopped_paused_and_silent_failures_do_not_wait_forever() {
        for status in ["stopped", "interrupted", "failed"] {
            assert!(
                matches!(
                    outcome(&view(Some(status), &[("you", true)])),
                    Some(Outcome::Failed(_))
                ),
                "{status}"
            );
        }
        let mut paused = view(Some("completed"), &[("you", true), ("you", false)]);
        paused.paused = true;
        assert!(matches!(outcome(&paused), Some(Outcome::Failed(_))));
        let mut error = view(Some("completed"), &[("you", true)]);
        error.error = Some("null".into());
        assert_eq!(outcome(&error), Some(Outcome::Done), "a null error is none");
    }
}
