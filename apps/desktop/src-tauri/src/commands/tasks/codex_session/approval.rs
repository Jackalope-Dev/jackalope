//! Codex approval requests, decided the way Claude Code's permission requests are.
//!
//! Codex runs every command and edit in its sandbox without asking; with the
//! `on-request` approval policy it asks only to go beyond it (a command outside the
//! sandbox or with network access, a write outside the workspace, extra permissions or an
//! input a connection asks for). Each request goes through the project's standing rules,
//! then its auto-approval setting ([`permission_risk::settle`]), then a question to the
//! person on the attempt. A command the risk check classes as plainly risky is never
//! covered by a standing rule. A read-only plan session never escalates: it is denied.
//!
//! [`permission_risk::settle`]: crate::commands::permission_risk::settle

use super::super::*;
use crate::commands::{permission_risk, permission_rules};
use serde_json::json;
use std::sync::atomic::{AtomicBool, Ordering};

const ALLOW_ONCE: &str = "Allow once";
const ALWAYS_PREFIX: &str = "Always allow ";
const DENY: &str = "Deny";

/// What Codex asks to do, in the terms the permission flow assesses: Claude Code style
/// tool requests.
#[derive(Debug, PartialEq)]
pub(super) struct Subject {
    /// The tool the request is assessed as, such as `Bash` or `Write`.
    pub tool: String,
    /// One tool input per thing the request covers, such as each file a change writes.
    pub inputs: Vec<Value>,
    /// The short form for activity lines.
    pub label: String,
    /// The question shown to the person.
    pub question: String,
    /// Whether auto-approval may decide it; anything Jackalope cannot assess asks.
    pub assessable: bool,
}

/// The program and script of a shell wrapper Codex runs a command in, such as
/// `/bin/zsh -lc 'pnpm test'`, or the command itself when it is not wrapped. `None` when
/// the wrapped script uses quoting this cannot undo exactly.
pub(super) fn script(command: &str) -> Option<String> {
    let command = command.trim();
    let mut words = command.splitn(3, ' ');
    let (Some(program), Some(flag), Some(rest)) = (words.next(), words.next(), words.next()) else {
        return Some(command.to_string());
    };
    let shell = program.rsplit('/').next().unwrap_or(program);
    if !["sh", "bash", "zsh", "dash"].contains(&shell) || !["-c", "-lc"].contains(&flag) {
        return Some(command.to_string());
    }
    let rest = rest.trim();
    match rest
        .strip_prefix('\'')
        .and_then(|rest| rest.strip_suffix('\''))
    {
        Some(inner) if !inner.contains('\'') => Some(inner.to_string()),
        Some(_) => None,
        None if !rest.contains(['\'', '"', '\\']) => Some(rest.to_string()),
        None => None,
    }
}

fn reason_line(params: &Value) -> String {
    params["reason"]
        .as_str()
        .filter(|reason| !reason.trim().is_empty())
        .map(|reason| {
            format!(
                "\nCodex says: {}",
                reason.chars().take(300).collect::<String>()
            )
        })
        .unwrap_or_default()
}

/// The request as a [`Subject`], or `None` for a request Jackalope does not answer.
pub(super) fn subject(method: &str, params: &Value, files: &[String]) -> Option<Subject> {
    match method {
        "item/commandExecution/requestApproval" => {
            let command = params["command"].as_str().unwrap_or_default();
            if params["kind"] == "writeStdin" {
                return Some(Subject {
                    tool: "Bash".into(),
                    inputs: vec![],
                    label: "Bash: input to a running command".into(),
                    question: format!(
                        "Allow Codex to send input to a running command?\n{}{}",
                        command.chars().take(3000).collect::<String>(),
                        reason_line(params)
                    ),
                    assessable: false,
                });
            }
            let shown = script(command).unwrap_or_else(|| command.to_string());
            let network = params["networkApprovalContext"].is_object();
            Some(Subject {
                tool: "Bash".into(),
                inputs: vec![json!({"command": shown})],
                label: format!("Bash: {shown}"),
                question: format!(
                    "Allow Codex to run this command outside its sandbox{}?\n{}{}",
                    if network { " with network access" } else { "" },
                    shown.chars().take(3000).collect::<String>(),
                    reason_line(params)
                ),
                assessable: !command.is_empty(),
            })
        }
        "item/fileChange/requestApproval" => {
            let mut paths = files.to_vec();
            paths.extend(params["grantRoot"].as_str().map(str::to_string));
            let listed: Vec<&str> = paths.iter().take(20).map(String::as_str).collect();
            Some(Subject {
                tool: "Write".into(),
                inputs: paths
                    .iter()
                    .map(|path| json!({"file_path": path}))
                    .collect(),
                label: format!("Write: {}", listed.join(", ")),
                question: format!(
                    "Allow Codex to change {}?{}",
                    if listed.is_empty() {
                        "files outside its sandbox".to_string()
                    } else {
                        listed.join(", ")
                    },
                    reason_line(params)
                ),
                assessable: !paths.is_empty(),
            })
        }
        "item/permissions/requestApproval" => Some(Subject {
            tool: "Permissions".into(),
            inputs: vec![],
            label: "Permissions: more access".into(),
            question: format!(
                "Allow Codex more access for this turn?\n{}{}",
                params["permissions"]
                    .to_string()
                    .chars()
                    .take(3000)
                    .collect::<String>(),
                reason_line(params)
            ),
            assessable: false,
        }),
        "mcpServer/elicitation/request" => {
            let server = params["serverName"].as_str().unwrap_or("A connection");
            Some(Subject {
                tool: format!("mcp__{server}"),
                inputs: vec![],
                label: format!(
                    "{server}: {}",
                    params["message"].as_str().unwrap_or("request")
                ),
                question: format!(
                    "{server} asks through Codex:\n{}",
                    params["message"]
                        .as_str()
                        .unwrap_or_default()
                        .chars()
                        .take(3000)
                        .collect::<String>()
                ),
                assessable: false,
            })
        }
        _ => None,
    }
}

/// Whether an elicitation can be accepted without filling in a form.
fn confirmation_only(params: &Value) -> bool {
    match params["mode"].as_str() {
        Some("form") => params["requestedSchema"]["properties"]
            .as_object()
            .is_none_or(|properties| properties.is_empty()),
        _ => false,
    }
}

/// The answer Codex expects for `method` when the request is allowed or not.
pub(super) fn reply(method: &str, params: &Value, allowed: bool) -> Value {
    match method {
        "item/permissions/requestApproval" if allowed => {
            json!({"permissions": params["permissions"], "scope": "turn"})
        }
        "item/permissions/requestApproval" => json!({"permissions": {}, "scope": "turn"}),
        "mcpServer/elicitation/request" if allowed => {
            json!({"action": "accept", "content": {}, "_meta": null})
        }
        "mcpServer/elicitation/request" => {
            json!({"action": "decline", "content": null, "_meta": null})
        }
        _ => json!({"decision": if allowed { "accept" } else { "decline" }}),
    }
}

/// Decides one approval request of attempt `run_id` and returns Codex's answer. Blocks
/// while the person is asked, until they answer, the attempt stops or Codex sets
/// `settled` because it no longer waits for an answer; then there is none to send.
pub(super) fn answer(
    runtime: &TaskRuntime,
    run_id: &str,
    read_only: bool,
    method: &str,
    params: &Value,
    files: &[String],
    settled: &AtomicBool,
) -> Option<Value> {
    let Some(subject) = subject(method, params, files) else {
        return Some(reply(method, params, false));
    };
    if read_only {
        runtime.update(run_id, |run| {
            activity(
                run,
                &format!(
                    "Denied: this is a read-only plan session ({})",
                    subject.label
                ),
            )
        });
        return Some(reply(method, params, false));
    }
    if method == "mcpServer/elicitation/request" && !confirmation_only(params) {
        runtime.update(run_id, |run| {
            activity(
                run,
                &format!(
                    "Declined: Jackalope cannot fill in this form ({})",
                    subject.label
                ),
            )
        });
        return Some(reply(method, params, false));
    }
    let Some(run) = runtime.run_snapshot(run_id) else {
        return Some(reply(method, params, false));
    };
    let rules = permission_rules::path(&runtime.preferences_directory());
    let verdict = subject.assessable.then(|| {
        permission_risk::classify(runtime, &run, |scope| {
            permission_risk::assess_each(&subject.tool, &subject.inputs, scope)
        })
    });
    let command = (subject.tool == "Bash")
        .then(|| subject.inputs.first())
        .flatten()
        .filter(|_| {
            verdict
                .as_ref()
                .is_some_and(permission_risk::standing_rules_apply)
        });
    let standing = command
        .filter(|input| script(input["command"].as_str().unwrap_or_default()).is_some())
        .and_then(|input| permission_rules::rule_for("Bash", input));
    if command.is_some_and(|input| permission_rules::allows(&rules, &run.project_id, "Bash", input))
    {
        runtime.update(run_id, |run| {
            activity(run, &format!("Allowed by a saved rule: {}", subject.label))
        });
        return Some(reply(method, params, true));
    }
    let escalation = match verdict {
        Some(verdict) => match permission_risk::settle(runtime, run_id, &subject.label, verdict) {
            permission_risk::Decision::Approve => return Some(reply(method, params, true)),
            permission_risk::Decision::Ask(reason) => reason,
        },
        None => None,
    };
    if !crate::commands::harness::can_ask(&run) {
        runtime.update(run_id, |run| {
            activity(
                run,
                &format!(
                    "Denied: this task has asked too many questions to ask about {}",
                    subject.label
                ),
            )
        });
        return Some(reply(method, params, false));
    }
    let always = standing
        .as_ref()
        .map(|(_, label)| format!("{ALWAYS_PREFIX}{label} in {}", run.project_name));
    let mut options = vec![ALLOW_ONCE.to_string()];
    options.extend(always.clone());
    options.push(DENY.into());
    let question = format!(
        "{}{}",
        subject.question,
        escalation
            .map(|reason| format!("\nJackalope is asking because {reason}."))
            .unwrap_or_default()
    );
    let answer = match ask(runtime, run_id, question, options, settled) {
        Asked::Answered(answer) => Some(answer),
        Asked::Settled => return None,
        Asked::Unanswered => None,
    };
    let allowed = match (answer.as_deref(), &always, &standing) {
        (Some(ALLOW_ONCE), _, _) => true,
        (Some(answer), Some(always), Some((rule, _))) if answer == always => {
            if let Err(error) = permission_rules::remember(&rules, &run.project_id, rule) {
                runtime.update(run_id, |run| {
                    activity(run, &format!("Could not save the permission rule: {error}"))
                });
            }
            true
        }
        _ => false,
    };
    runtime.update(run_id, |run| {
        activity(
            run,
            &format!(
                "Codex permission {}: {}",
                if allowed { "allowed" } else { "denied" },
                subject.label
            ),
        )
    });
    Some(reply(method, params, allowed))
}

enum Asked {
    Answered(String),
    /// Codex settled the request before the person answered.
    Settled,
    /// The attempt stopped or the person did not answer in time.
    Unanswered,
}

/// How long a permission question waits for the person.
const ASK_LIMIT: Duration = Duration::from_secs(1800);

/// Asks the person on attempt `run_id` and waits for the answer. A question Codex settles
/// first is closed, so it no longer waits on the person.
fn ask(
    runtime: &TaskRuntime,
    run_id: &str,
    question: String,
    options: Vec<String>,
    settled: &AtomicBool,
) -> Asked {
    let prompt = crate::commands::harness::PendingUserPrompt {
        id: uuid::Uuid::new_v4().to_string(),
        run_id: run_id.into(),
        question,
        input_type: "choice".into(),
        options,
        default_value: None,
        status: "pending".into(),
        answer: None,
        created_at: Utc::now().to_rfc3339(),
        answered_at: None,
        presentation: Default::default(),
        autonomy: Default::default(),
    };
    runtime.record_prompt(&prompt);
    let started = std::time::Instant::now();
    loop {
        if settled.load(Ordering::SeqCst) {
            runtime.update(run_id, |run| {
                if let Some(open) = run
                    .prompts
                    .iter_mut()
                    .find(|saved| saved.id == prompt.id && saved.status != "answered")
                {
                    open.status = "answered".into();
                    open.answer = Some(SETTLED.into());
                    open.answered_at = Some(Utc::now().to_rfc3339());
                }
                activity(
                    run,
                    "Codex settled a permission request before it was answered.",
                );
            });
            return Asked::Settled;
        }
        let answer = runtime
            .inner
            .lock()
            .unwrap()
            .runs
            .get(run_id)
            .and_then(|run| run.prompts.iter().find(|saved| saved.id == prompt.id))
            .and_then(|saved| saved.answer.clone());
        if let Some(answer) = answer {
            return Asked::Answered(answer);
        }
        // Checked after the settlement, which arrives just before a turn that ends.
        if started.elapsed() >= ASK_LIMIT || !runtime.process_alive(run_id) {
            return Asked::Unanswered;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// The answer a closed question shows when Codex settled it first.
pub(super) const SETTLED: &str = "Codex no longer needed an answer.";
