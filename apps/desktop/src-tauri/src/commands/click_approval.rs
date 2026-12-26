//! The person's approval for an agent's click on a control that pays, sends or deletes.
//!
//! The browser and desktop tools refuse such a click (`browser::view::consequence` names
//! the kinds) and note it here. The bridge then asks the person, and "Allow once" lets
//! exactly that click through one time. Nothing an agent sends approves its own click, and
//! no project setting approves one without the person: a project that auto-approves agent
//! requests still escalates these, the way it escalates any risky request.

use super::{
    harness::{self, AskUserInput, QuestionPresentation},
    permission_risk::{self, Decision, Verdict},
    tasks::{TaskRun, TaskRuntime},
};
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
    time::{Duration, Instant},
};

const ALLOW_ONCE: &str = "Allow once";
const DENY: &str = "Deny";
/// How long an approval waits for the agent to repeat the click.
const APPROVAL_LIFETIME: Duration = Duration::from_secs(120);
/// A refused click older than this belongs to a call that never asked about it.
const REFUSAL_LIFETIME: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_secs(1);

/// A click the person has to allow.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct RiskyClick {
    /// The control's label, shortened.
    pub label: String,
    /// What the label announces, from `browser::view::consequence`.
    pub kind: &'static str,
    /// Where the control is, as the end of a sentence: "on example.com", "in Mail".
    pub place: String,
}

impl RiskyClick {
    pub(crate) fn new(label: &str, kind: &'static str, place: String) -> Self {
        Self {
            label: label.trim().chars().take(80).collect(),
            kind,
            place,
        }
    }

    fn described(&self) -> String {
        format!("\u{201c}{}\u{201d} {}", self.label, self.place)
    }

    fn question(&self) -> String {
        format!(
            "The agent wants to click {}, which looks like {}. Allow it?",
            self.described(),
            self.kind
        )
    }

    /// What the agent is told when its click is refused before the person was asked.
    pub(crate) fn refusal(&self) -> String {
        format!(
            "\u{201c}{}\u{201d} looks like {}, so the person is asked before it is clicked.",
            self.label, self.kind
        )
    }

    fn allowed(&self) -> String {
        format!(
            "The person allowed clicking {}. Send this click again now, with any steps after it; the approval covers one click and lasts two minutes.",
            self.described()
        )
    }

    fn denied(&self) -> String {
        format!(
            "The person did not allow clicking {}. Do not click it or reach the same result another way; report what is blocked.",
            self.described()
        )
    }

    fn waiting(&self) -> String {
        format!(
            "The person has not yet decided whether you may click {}. Send the same click again to keep waiting; do not try another way.",
            self.described()
        )
    }
}

#[derive(Default)]
struct State {
    /// The click each attempt's tool last refused, until the bridge asks about it.
    refused: HashMap<String, (RiskyClick, Instant)>,
    /// Open questions by attempt and click.
    asked: HashMap<(String, RiskyClick), String>,
    /// Clicks the person allowed that the agent has not made yet.
    allowed: Vec<(String, RiskyClick, Instant)>,
}

fn state() -> &'static Mutex<State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(Default::default)
}

/// Whether the person allowed exactly this click, which uses the approval up. Otherwise
/// the click is noted for [`settle`], and the tool refuses it with [`RiskyClick::refusal`].
pub(crate) fn permitted(run_id: &str, click: &RiskyClick) -> bool {
    let mut state = state().lock().unwrap();
    state
        .allowed
        .retain(|(_, _, since)| since.elapsed() < APPROVAL_LIFETIME);
    if let Some(index) = state
        .allowed
        .iter()
        .position(|(run, allowed, _)| run == run_id && allowed == click)
    {
        state.allowed.remove(index);
        return true;
    }
    state
        .refused
        .insert(run_id.to_string(), (click.clone(), Instant::now()));
    false
}

/// Forgets a refused click nobody asked about, before a tool call that may refuse another.
pub(crate) fn begin(run_id: &str) {
    state().lock().unwrap().refused.remove(run_id);
}

/// What became of the click a tool call refused.
#[derive(Debug, PartialEq)]
pub(crate) enum Outcome {
    /// The call refused no click.
    None,
    /// The person allowed it; the same click now goes through once.
    Allowed(String),
    /// The person declined, has not answered within the wait, or cannot be asked.
    Refused(String),
}

fn decided(run_id: &str, click: &RiskyClick, answer: Option<&str>) -> Outcome {
    let mut state = state().lock().unwrap();
    match answer {
        Some(ALLOW_ONCE) => {
            state
                .allowed
                .push((run_id.to_string(), click.clone(), Instant::now()));
            Outcome::Allowed(click.allowed())
        }
        Some(_) => Outcome::Refused(click.denied()),
        None => Outcome::Refused(click.waiting()),
    }
}

/// The answer to an open question: `None` when it is gone, `Some(None)` while it waits.
async fn answer_of(
    runtime: &TaskRuntime,
    run_id: &str,
    prompt_id: &str,
    wait: Duration,
) -> Option<Option<String>> {
    let deadline = Instant::now() + wait;
    loop {
        let run = runtime.run_snapshot(run_id)?;
        let prompt = run.prompts.iter().find(|prompt| prompt.id == prompt_id)?;
        if prompt.answer.is_some() {
            return Some(prompt.answer.clone());
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Some(None);
        }
        tokio::time::sleep(left.min(POLL)).await;
    }
}

/// Asks the person about the click the attempt's last tool call refused, waiting up to
/// `wait` for the answer. A question that is still open is waited on again, not repeated.
pub(crate) async fn settle(runtime: &TaskRuntime, run: &TaskRun, wait: Duration) -> Outcome {
    let refused = state().lock().unwrap().refused.remove(&run.id);
    let Some(click) = refused
        .filter(|(_, since)| since.elapsed() < REFUSAL_LIFETIME)
        .map(|(click, _)| click)
    else {
        return Outcome::None;
    };
    let key = (run.id.clone(), click.clone());
    let open = state().lock().unwrap().asked.get(&key).cloned();
    let answer = match open {
        Some(prompt_id) => answer_of(runtime, &run.id, &prompt_id, wait).await,
        None => None,
    };
    let answer = match answer {
        Some(answer) => answer,
        None => {
            let reason = format!("it looks like {}", click.kind);
            let label = format!("click {}", click.described());
            // A risky verdict always asks; a project's auto-approval only records why.
            if permission_risk::decide(runtime, &run.id, &label, |_| Verdict::Risky(reason))
                == Decision::Approve
            {
                Some(ALLOW_ONCE.to_string())
            } else if !harness::can_ask(run) {
                state().lock().unwrap().asked.remove(&key);
                return Outcome::Refused(format!(
                    "{} {}",
                    harness::QUESTION_LIMIT_REACHED,
                    click.denied()
                ));
            } else {
                let question = AskUserInput {
                    question: click.question(),
                    input_type: "choice".into(),
                    options: vec![ALLOW_ONCE.into(), DENY.into()],
                    default_value: None,
                    presentation: QuestionPresentation {
                        allow_other: Some(false),
                        ..Default::default()
                    },
                    category: None,
                };
                let prompt = harness::ask_user_async(&run.id, question, wait, |prompt| {
                    runtime.record_prompt(prompt)
                })
                .await;
                runtime.record_prompt(&prompt);
                state()
                    .lock()
                    .unwrap()
                    .asked
                    .insert(key.clone(), prompt.id.clone());
                prompt.answer
            }
        }
    };
    if answer.is_some() {
        state().lock().unwrap().asked.remove(&key);
        let allowed = answer.as_deref() == Some(ALLOW_ONCE);
        runtime.update(&run.id, |run| {
            run.activity.push(format!(
                "You {} the agent's click on {}.",
                if allowed { "allowed" } else { "declined" },
                click.described()
            ))
        });
    }
    decided(&run.id, &click, answer.as_deref())
}

/// A tool result after [`settle`]: a batch keeps what its earlier steps did and reports
/// `message` for the step that stopped it; a single action is refused with `message`.
pub(crate) fn report(
    result: Result<serde_json::Value, String>,
    message: String,
) -> Result<serde_json::Value, String> {
    match result {
        Ok(mut value) if value.get("done").is_some() => {
            let step = value["done"].as_u64().unwrap_or(0) + 1;
            value["ok"] = serde_json::json!(false);
            value["error"] = serde_json::json!(format!("Step {step}: {message}"));
            Ok(value)
        }
        _ => Err(message),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn click(label: &str) -> RiskyClick {
        RiskyClick::new(label, "a payment", "on shop.example".into())
    }

    #[test]
    fn only_the_persons_allow_lets_the_same_click_through_once() {
        let run = format!("run-{}", uuid::Uuid::new_v4());
        let order = click("Place order");
        assert!(!permitted(&run, &order));
        assert_eq!(
            decided(&run, &order, None),
            Outcome::Refused(order.waiting())
        );
        assert!(!permitted(&run, &order));
        assert_eq!(
            decided(&run, &order, Some(DENY)),
            Outcome::Refused(order.denied())
        );
        assert!(!permitted(&run, &order));
        // Any answer other than the allow option declines.
        assert_eq!(
            decided(&run, &order, Some("yes")),
            Outcome::Refused(order.denied())
        );
        assert!(!permitted(&run, &order));

        assert_eq!(
            decided(&run, &order, Some(ALLOW_ONCE)),
            Outcome::Allowed(order.allowed())
        );
        // The approval is for this click of this attempt, one time.
        assert!(!permitted(&run, &click("Buy now")));
        assert!(!permitted("another-run", &order));
        assert!(permitted(&run, &order));
        assert!(!permitted(&run, &order));
    }

    #[test]
    fn the_wording_names_the_control_its_place_and_its_consequence() {
        let order = RiskyClick::new("  Place order  ", "a payment", "on shop.example".into());
        assert_eq!(
            order.question(),
            "The agent wants to click \u{201c}Place order\u{201d} on shop.example, which looks like a payment. Allow it?"
        );
        assert!(order.refusal().contains("the person is asked"));
        assert!(order.denied().contains("did not allow"));
        assert_eq!(
            RiskyClick::new(&"x".repeat(200), "deleting", String::new())
                .label
                .len(),
            80
        );
    }

    #[test]
    fn a_batch_keeps_its_earlier_steps_and_a_single_action_is_refused() {
        let batch = report(
            Ok(serde_json::json!({"done": 1, "ok": true})),
            "declined".into(),
        )
        .unwrap();
        assert_eq!(batch["ok"], false);
        assert_eq!(batch["error"], "Step 2: declined");
        assert_eq!(
            report(Err("refused".into()), "declined".into()),
            Err("declined".into())
        );
        assert_eq!(
            report(Ok(serde_json::json!({"ok": true})), "declined".into()),
            Err("declined".into())
        );
    }

    #[tokio::test]
    async fn a_call_that_refused_no_click_asks_nothing() {
        let directory = std::env::temp_dir().join(format!("jl-click-{}", uuid::Uuid::new_v4()));
        let runtime = TaskRuntime::new(directory.join("history")).unwrap();
        let run = TaskRun {
            id: format!("run-{}", uuid::Uuid::new_v4()),
            ..Default::default()
        };
        assert!(!permitted(&run.id, &click("Place order")));
        begin(&run.id);
        assert_eq!(settle(&runtime, &run, Duration::ZERO).await, Outcome::None);
        drop(runtime);
        let _ = std::fs::remove_dir_all(directory);
    }
}
