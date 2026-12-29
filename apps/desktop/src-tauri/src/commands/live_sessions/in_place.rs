//! Question turns that work in the project folder.
//!
//! A question needs no worktree, preparation or automatic checks, so a turn whose
//! messages only ask is answered in the project folder as it is. The first turn that asks
//! for changes moves the conversation into a prepared worktree and starts a new agent
//! session there, since an agent's own session belongs to the folder it began in; the
//! earlier exchange is handed to it as text.
//!
//! The wording rules match `isQuestionOnly` in the app's `lib/question-intent.ts`, which
//! skips the planning check for the same requests. Anything ambiguous counts as work, so a
//! wrong guess costs setup time and never edits the checkout: an in-place turn is told to
//! change nothing.
//!
//! Nothing but that instruction stops an in-place turn from editing, so a request that
//! does more than ask and merely says it wants no file changes still gets its worktree.
//! Only the worktree's dependency setup waits, for the first turn that asks for a change.

use super::{LiveSession, SessionBatch, SessionMessage};
use crate::commands::tasks::TaskRun;
use regex::Regex;
use std::sync::OnceLock;

/// What an in-place turn is told ahead of its messages.
pub(super) const NOTE: &str = "This turn only asks a question, so Jackalope prepared no worktree, setup or automatic checks and you are working in the person's own project folder as it is. Read and run what you need to answer, but do not edit, create or delete files there. If answering well would take a change, describe it and say that asking for it moves this conversation into an isolated worktree where you can make it.\n";

/// How much of the last answer a moved conversation carries into its worktree.
const ANSWER_CHARS: usize = 6000;
/// How many earlier messages a moved conversation carries.
const CARRIED_MESSAGES: usize = 12;

fn asking() -> &'static Regex {
    static ASKING: OnceLock<Regex> = OnceLock::new();
    ASKING.get_or_init(|| {
        Regex::new(r"(?i)^(how|what|why|where|when|which|who|whose|does|do|did|is|are|was|were|can|could|should|would|will|explain|describe|summarize|summarise|tell me|show me|walk me through|list)\b").unwrap()
    })
}

fn changing() -> &'static Regex {
    static CHANGING: OnceLock<Regex> = OnceLock::new();
    CHANGING.get_or_init(|| {
        Regex::new(r"(?i)\b(fix|add|implement|change|update|refactor|remove|delete|create|build|write|make|rename|migrate|bump|upgrade|install|replace|move|convert|generate|commit|merge|deploy|push|publish|ship|rebase|cherry[- ]pick|open (a|an|the) (pull|merge) request|open (a|an|the) (pr|mr)|edit|modify|rewrite|set up|setup|clean up|cleanup|tidy|improve|optimi[sz]e|simplify|revert|undo|enable|disable|turn on|turn off|tweak|adjust|polish|restyle|redesign|scaffold|wire up|hook up)\b").unwrap()
    })
}

/// A short request that only asks for information.
pub(super) fn question_only(text: &str) -> bool {
    let value = text.trim();
    if value.is_empty() || value.chars().count() > 400 || value.lines().count() > 4 {
        return false;
    }
    if changing().is_match(value) {
        return false;
    }
    value.ends_with('?') || asking().is_match(value)
}

fn no_changes() -> &'static Regex {
    static NO_CHANGES: OnceLock<Regex> = OnceLock::new();
    // The statement must end its sentence: "do not change any files in tests" limits work
    // instead of ruling it out.
    NO_CHANGES.get_or_init(|| {
        Regex::new(r"(?i)\b(?:(?:do not|don['’]t|dont|never|without|no need to)\s+(?:chang|modif|edit|touch|alter|writ)\w*\s+(?:any\s+|the\s+|my\s+)?(?:files?|code|anything)|(?:make|making)\s+no\s+(?:file\s+|code\s+)?(?:changes|edits)|no\s+(?:file|code)\s+(?:changes|edits))\s*(?:$|[.!,;)\n])").unwrap()
    })
}

fn runs_the_project() -> &'static Regex {
    static RUNS: OnceLock<Regex> = OnceLock::new();
    RUNS.get_or_init(|| {
        Regex::new(r"(?i)\b(run|rerun|test|tests|build|compile|lint|typecheck|type-check|start|serve|launch|execute|benchmark|profile|reproduce|debug)\b").unwrap()
    })
}

/// A request that says outright it wants no file changes, such as "open the page and tell
/// me the price. Do not change any files." Apart from that statement it must not ask for
/// a change or for the project to be run, either of which needs the project set up.
pub(super) fn changes_nothing(text: &str) -> bool {
    let value = text.trim();
    if value.is_empty() || !no_changes().is_match(value) {
        return false;
    }
    let rest = no_changes().replace_all(value, " ");
    !changing().is_match(&rest) && !runs_the_project().is_match(&rest)
}

/// What a turn is told when its new worktree's setup command has not run.
pub(super) fn setup_waits_note(command: &str) -> String {
    format!(
        "This request asks for no file changes, so Jackalope has not run the project's setup command (`{}`) in this worktree yet and installed dependencies may be missing. It runs before the first request that asks for changes. If you cannot answer without it, run it yourself.\n",
        command.trim()
    )
}

/// Whether a turn that works in a worktree can leave the worktree's dependency setup for a
/// later turn: every message only asks or says it wants no file changes. An agent that
/// edits anyway still does so in its worktree; only the setup is late.
pub(super) fn setup_can_wait(session: &LiveSession, messages: &[&SessionMessage]) -> bool {
    !session.request.non_code
        && session.persona.is_none()
        && session.continues.is_none()
        && !messages.is_empty()
        && messages.iter().all(|message| {
            message.origin.is_none()
                && (question_only(&message.text) || changes_nothing(&message.text))
        })
}

/// Whether these messages, as one turn of this conversation, only ask. Bots, wake-ups,
/// answers to cards and conversations continued from outside Jackalope always count as
/// work, and non-code conversations already work in the folder.
pub(super) fn asks_only(session: &LiveSession, messages: &[&SessionMessage]) -> bool {
    !session.request.non_code
        && session.persona.is_none()
        && session.continues.is_none()
        && !messages.is_empty()
        && messages
            .iter()
            .all(|message| message.origin.is_none() && question_only(&message.text))
}

/// Whether a turn works in the project folder: it only asks, and the conversation has no
/// worktree yet, because every turn before it was answered in place too.
pub(super) fn turn_in_place(
    session: &LiveSession,
    messages: &[&SessionMessage],
    previous: Option<&TaskRun>,
) -> bool {
    asks_only(session, messages) && previous.is_none_or(|run| run.non_code)
}

/// Whether a turn that follows `previous` moves the conversation out of the project folder:
/// its earlier turns were answered in place and this one asks for work.
pub(super) fn moves_to_worktree(
    session: &LiveSession,
    messages: &[&SessionMessage],
    previous: Option<&TaskRun>,
) -> bool {
    !session.request.non_code
        && previous.is_some_and(|run| run.non_code)
        && !asks_only(session, messages)
}

/// The in-place answer a batch without a previous attempt moved on from: the latest
/// earlier batch of the conversation that was answered in the project folder.
pub(super) fn moved_from<'a>(
    session: &LiveSession,
    batch: &SessionBatch,
    runs: &'a [TaskRun],
) -> Option<&'a TaskRun> {
    if session.request.non_code || batch.previous_run_id.is_some() {
        return None;
    }
    let position = session
        .batches
        .iter()
        .position(|other| other.run_id == batch.run_id)?;
    session.batches[..position]
        .iter()
        .rev()
        .find_map(|earlier| {
            runs.iter()
                .find(|run| run.id == earlier.run_id && run.non_code)
        })
}

/// What a moved conversation's new agent session is told about the exchange so far.
pub(super) fn carried(session: &LiveSession, batch: &SessionBatch, answered: &TaskRun) -> String {
    let mut text = String::from("Earlier in this conversation the person asked questions, which were answered in their project folder. This turn asks for work, so you now have a new isolated worktree of the same project and no memory of that exchange beyond what follows. Apply only the new batch below.\n\nEarlier user messages:\n");
    let earlier: Vec<_> = session
        .messages
        .iter()
        .filter(|message| {
            !message.canceled
                && message.run_id.is_some()
                && message.run_id.as_deref() != Some(&batch.run_id)
        })
        .rev()
        .take(CARRIED_MESSAGES)
        .collect();
    for message in earlier.into_iter().rev() {
        text.push_str(&format!("\n{}\n", message.text));
    }
    let answer = answered.result.trim();
    if !answer.is_empty() {
        let shown: String = answer.chars().take(ANSWER_CHARS).collect();
        text.push_str(&format!("\nThe last answer given:\n{shown}\n"));
        if answer.chars().count() > ANSWER_CHARS {
            text.push_str("(The answer continues; it was shortened here.)\n");
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn questions_are_told_from_requests_for_changes() {
        for question in [
            "how does auth work in this repo?",
            "What does this function do",
            "why is the login page slow?",
            "explain the release pipeline",
            "is there a rate limiter on the API?",
            "  where are sessions stored?  ",
        ] {
            assert!(question_only(question), "{question}");
        }
        for work in [
            "",
            "fix the login redirect",
            "can you rename the helper?",
            "could you clean up the header?",
            "why is this failing? fix it",
            "make the sidebar narrower",
            "Look into the flaky test",
            "should we add a cache here?",
            "can you push this branch?",
            "could you open a PR for the current changes?",
            "will you open the merge request?",
            "can you ship it?",
            "could you publish the package?",
            "can you rebase onto main?",
            "would you cherry-pick that onto the release branch?",
        ] {
            assert!(!question_only(work), "{work}");
        }
        assert!(!question_only(&format!("why {}?", "x".repeat(400))));
        assert!(!question_only("what\nis\ngoing\non\nhere?"));
    }

    #[test]
    fn requests_that_rule_out_file_changes_are_recognised() {
        for request in [
            "Using the browser, open https://example.com and tell me the page title. Do not change any files.",
            "Look at how the cart total is computed and report back, without changing any files.",
            "Check the pricing page in the browser. Don't edit anything!",
            "Compare the two config formats for me; make no changes",
            "Read the release notes and list what is new. No file changes.",
        ] {
            assert!(changes_nothing(request), "{request}");
        }
        for request in [
            "",
            "Open the pricing page and tell me the price.",
            "Fix the cart total. Do not change any files in tests.",
            "Fix the header, but do not change any files.",
            "Do not change any files in src/legacy while you work on the header.",
            "Run the tests and tell me which fail. Do not change any files.",
            "Build the app and report the bundle size without changing any files.",
            "Do not change the layout of the files list.",
        ] {
            assert!(!changes_nothing(request), "{request}");
        }
        assert!(setup_waits_note(" npm install ").contains("(`npm install`)"));
    }
}
