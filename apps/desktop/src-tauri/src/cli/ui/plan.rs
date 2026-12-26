//! Plan mode in the conversation view: `/plan <goal>` starts a read-only
//! planning interview, its questions use the usual question card, and the
//! pinned plan panel shows the draft, the approval gate and live progress.

use super::feed::Tone;
use super::pickers::PickerKind;
use super::App;
use crate::connection::short;
use crate::protocol::{PlanDeviation, PlanView, Question, Request, Response};
use std::time::{Duration, Instant};

/// Plans re-read at most this often while work is moving.
const REFRESH_EVERY: Duration = Duration::from_millis(700);

pub struct PlanPane {
    pub id: String,
    pub view: Option<PlanView>,
    pub open: bool,
    read_at: Option<Instant>,
    /// A change arrived too soon after the last read; read once it is due.
    stale: bool,
}

impl PlanPane {
    fn new(id: String, view: Option<PlanView>) -> Self {
        Self {
            id,
            view,
            open: true,
            read_at: Some(Instant::now()),
            stale: false,
        }
    }
}

/// The `/` commands plan mode handles.
pub const COMMANDS: &[&str] = &[
    "plan",
    "plans",
    "revise",
    "approve",
    "replan",
    "export",
    "deviation",
    "rounds",
];

/// What `/rounds <action>` sends and the note it leaves.
pub fn rounds_action(argument: &str) -> Result<(&'static str, &'static str), &'static str> {
    match argument.trim().to_ascii_lowercase().as_str() {
        "approve" => Ok(("approve", "Approved the next round · it starts now")),
        "pause" => Ok(("pause", "Paused the rounds")),
        "resume" => Ok(("resume", "Resumed the rounds")),
        "stop" => Ok(("stop", "Stopped the rounds")),
        _ => Err("Choose an action: /rounds approve, pause, resume or stop"),
    }
}

impl App {
    pub(super) fn plan_shown(&self) -> bool {
        self.plan.as_ref().is_some_and(|plan| plan.open)
    }

    pub(super) fn plan_view(&self) -> Option<&PlanView> {
        self.plan.as_ref()?.view.as_ref()
    }

    /// The planner's pending question, answered like any agent question.
    pub(super) fn plan_question(&self) -> Option<&Question> {
        self.plan_view()?.questions.first()
    }

    /// The open plan's oldest deviation waiting on the person. Dependent
    /// work stays paused until it is decided.
    pub(super) fn pending_deviation(&self) -> Option<&PlanDeviation> {
        self.plan_view()?
            .deviations
            .iter()
            .find(|deviation| deviation.status == "pending")
    }

    pub(super) fn open_plan(&mut self, id: String) {
        let _ = self.plan_request(Request::PlanDetail { plan_id: id });
    }

    /// Shows `view`; a background re-read keeps a hidden panel hidden.
    fn set_plan(&mut self, view: PlanView) {
        match &mut self.plan {
            Some(pane) if pane.id == view.id => {
                pane.view = Some(view);
                pane.read_at = Some(Instant::now());
            }
            _ => self.plan = Some(PlanPane::new(view.id.clone(), Some(view))),
        }
    }

    fn plan_request(&mut self, request: Request) -> Option<PlanView> {
        match self.request(request)? {
            Response::Plan { plan } => {
                let view = *plan;
                self.set_plan(view.clone());
                if let Some(pane) = self.plan.as_mut() {
                    pane.open = true;
                }
                Some(view)
            }
            Response::Exported { path } => {
                self.flash(format!("Saved to {path} · not committed"), Tone::Success);
                None
            }
            _ => None,
        }
    }

    /// Reads a plan change that arrived while reads were throttled, once due.
    pub(super) fn refresh_stale_plan(&mut self) -> bool {
        self.plan.as_ref().is_some_and(|pane| {
            pane.stale && pane.read_at.is_none_or(|at| at.elapsed() >= REFRESH_EVERY)
        }) && self.refresh_plan()
    }

    /// Re-reads the open plan after work changed. Returns whether it changed.
    pub(super) fn refresh_plan(&mut self) -> bool {
        let Some(pane) = self.plan.as_mut() else {
            return false;
        };
        if pane.read_at.is_some_and(|at| at.elapsed() < REFRESH_EVERY) {
            pane.stale = true;
            return false;
        }
        pane.stale = false;
        let id = pane.id.clone();
        let before = pane.view.as_ref().map(|view| {
            (
                view.status.clone(),
                view.revision,
                view.questions.len(),
                view.progress.clone(),
                pending_count(view),
            )
        });
        if let Ok(Response::Plan { plan }) =
            self.connection.send(&Request::PlanDetail { plan_id: id })
        {
            let after = (
                plan.status.clone(),
                plan.revision,
                plan.questions.len(),
                plan.progress.clone(),
                pending_count(&plan),
            );
            let drafted = before
                .as_ref()
                .is_some_and(|before| before.1 != plan.revision && plan.revision.is_some());
            let deviated = before.as_ref().is_some_and(|before| after.4 > before.4);
            let proposed = before.is_some()
                && !plan.next_round.is_empty()
                && self
                    .plan_view()
                    .is_some_and(|view| view.next_round.is_empty());
            self.set_plan(*plan);
            if drafted {
                self.note_tone(
                    "Plan ready · /approve to run it, /revise <comments> to keep planning, Ctrl+G to edit",
                    Tone::Success,
                );
            }
            if deviated {
                self.note_tone(
                    "The plan needs you · press Enter or /deviation to decide",
                    Tone::Warning,
                );
            }
            if proposed {
                self.note_tone(
                    "The next swarm round waits for you · /rounds approve or /rounds stop",
                    Tone::Warning,
                );
            }
            self.offer_question();
            self.sync_picker();
            return before.as_ref() != Some(&after);
        }
        false
    }

    fn current_plan(&mut self) -> Option<PlanView> {
        let view = self.plan_view().cloned();
        if view.is_none() {
            self.flash(
                "No plan is open. Start one with /plan <goal> or open one with /plans",
                Tone::Muted,
            );
        }
        view
    }

    /// Handles plan commands; false when `command` is not one of them.
    pub(super) fn plan_command(&mut self, command: &str, argument: &str) -> bool {
        match command {
            "plan" if argument.is_empty() => match &mut self.plan {
                Some(pane) => pane.open = !pane.open,
                None => self.flash(
                    "Plan before changing code: /plan <what you want>",
                    Tone::Muted,
                ),
            },
            "plan" => {
                if let Some(view) = self.plan_request(Request::PlanStart {
                    project_path: self.project.path.clone(),
                    goal: argument.into(),
                    agent: self.next_agent.clone(),
                }) {
                    self.note_tone(
                        format!(
                            "Planning {} · read-only · the planner asks a few questions, then drafts a plan",
                            short(&view.id)
                        ),
                        Tone::Muted,
                    );
                }
            }
            "plans" => self.open_picker(PickerKind::Plans),
            "revise" if argument.is_empty() => {
                self.flash("Add your comments: /revise <what to change>", Tone::Muted)
            }
            "revise" => self.plan_action("keep", argument, "Planning again with your comments"),
            "replan" => self.plan_action("replan", argument, "Re-planning from what is done"),
            "export" => {
                if let Some(view) = self.current_plan() {
                    let _ = self.plan_request(Request::PlanAction {
                        plan_id: view.id,
                        action: "export".into(),
                        text: argument.into(),
                        revision: None,
                        hash: None,
                    });
                }
            }
            "approve" => self.approve(argument),
            "deviation" => self.deviation(argument),
            "rounds" => self.rounds(argument),
            _ => return false,
        }
        true
    }

    fn plan_action(&mut self, action: &str, text: &str, done: &str) {
        let Some(view) = self.current_plan() else {
            return;
        };
        if self
            .plan_request(Request::PlanAction {
                plan_id: view.id,
                action: action.into(),
                text: text.into(),
                revision: None,
                hash: None,
            })
            .is_some()
        {
            self.flash(done.to_string(), Tone::Muted);
        }
    }

    fn approve(&mut self, argument: &str) {
        let Some(view) = self.current_plan() else {
            return;
        };
        let shape = if argument.is_empty() {
            view.shape.clone()
        } else {
            argument.to_ascii_lowercase()
        };
        if !["single", "subtasks", "swarm"].contains(&shape.as_str()) {
            self.flash(
                "Approve as single, subtasks or swarm: /approve subtasks",
                Tone::Muted,
            );
            return;
        }
        if view.planning || view.revision.is_none() {
            self.flash("There is no draft to approve yet", Tone::Muted);
            return;
        }
        let unchecked = view.verification.as_deref() == Some("review");
        if let Some(view) = self.plan_request(Request::PlanAction {
            plan_id: view.id.clone(),
            action: "approve".into(),
            text: shape.clone(),
            revision: view.revision,
            hash: view.hash.clone(),
        }) {
            self.flash(
                format!(
                    "Approved revision {} · running as {shape}",
                    view.revision.unwrap_or_default()
                ),
                Tone::Success,
            );
            if unchecked {
                self.note_tone(UNCHECKED, Tone::Warning);
            }
        }
    }

    /// `/rounds approve|pause|resume|stop` acts on a swarm's rounds.
    fn rounds(&mut self, argument: &str) {
        let Some(view) = self.current_plan() else {
            return;
        };
        let (action, done) = match rounds_action(argument) {
            Ok(choice) => choice,
            Err(hint) => {
                self.flash(hint, Tone::Muted);
                return;
            }
        };
        if action == "approve" && view.next_round.is_empty() {
            self.flash("No round is waiting for approval", Tone::Muted);
            return;
        }
        if self
            .plan_request(Request::PlanAction {
                plan_id: view.id,
                action: "rounds".into(),
                text: action.into(),
                revision: None,
                hash: None,
            })
            .is_some()
        {
            self.flash(done, Tone::Success);
        }
    }

    /// `/deviation` opens the three choices; `/deviation accept`, `redo` or
    /// `replan` decides directly.
    fn deviation(&mut self, argument: &str) {
        if self.current_plan().is_none() {
            return;
        }
        if self.pending_deviation().is_none() {
            self.flash("No deviation is waiting on you", Tone::Muted);
            return;
        }
        match argument {
            "accept" | "redo" | "replan" => self.resolve_deviation(argument),
            _ => self.open_picker(PickerKind::Deviation),
        }
    }

    /// Decides the oldest pending deviation: `accept`, `redo` or `replan`.
    pub(super) fn resolve_deviation(&mut self, action: &str) {
        let (Some(view), Some(deviation)) = (self.plan_view(), self.pending_deviation()) else {
            self.flash("No deviation is waiting on you", Tone::Muted);
            return;
        };
        let (plan_id, deviation_id) = (view.id.clone(), deviation.id.clone());
        let (action, done) = match action {
            "accept" => ("accept", "Amended the plan · work resumes"),
            "redo" => ("redo", "Redoing the work as planned"),
            _ => ("replan-deviation", "Re-planning what is left"),
        };
        if self
            .plan_request(Request::PlanAction {
                plan_id,
                action: action.into(),
                text: deviation_id,
                revision: None,
                hash: None,
            })
            .is_some()
        {
            self.flash(done.to_string(), Tone::Success);
        }
    }

    /// Ctrl+G: edit the plan in `$VISUAL` or `$EDITOR`, then save it as a
    /// new revision when it changed.
    pub(super) fn request_plan_edit(&mut self) {
        match self.plan_view() {
            Some(view) if view.markdown.is_some() && !view.planning => self.plan_edit = true,
            Some(_) => self.flash("The plan is still being drafted", Tone::Muted),
            None => self.flash("No plan is open", Tone::Muted),
        }
    }

    /// Ctrl+G: edits the open plan when nothing is being typed, and otherwise
    /// the draft.
    pub(super) fn request_edit(&mut self) {
        if self.editor.is_empty() && self.plan_view().is_some() {
            self.request_plan_edit();
        } else {
            self.prompt_edit = true;
        }
    }

    /// Opens the draft in `$VISUAL` or `$EDITOR` and puts what was saved back
    /// in the input.
    pub(super) fn edit_prompt_externally(
        &mut self,
        terminal: &mut ratatui::DefaultTerminal,
        enhanced: bool,
    ) -> Result<(), String> {
        let draft = self.editor.text().to_string();
        let path =
            std::env::temp_dir().join(format!("jackalope-message-{}.md", std::process::id()));
        std::fs::write(&path, &draft).map_err(|error| error.to_string())?;
        super::leave_modes(enhanced);
        ratatui::restore();
        let status = editor_command(&path).status();
        crossterm::terminal::enable_raw_mode().map_err(|error| error.to_string())?;
        crossterm::execute!(std::io::stdout(), crossterm::terminal::EnterAlternateScreen)
            .map_err(|error| error.to_string())?;
        super::enter_modes();
        terminal.clear().map_err(|error| error.to_string())?;
        let edited = std::fs::read_to_string(&path).map_err(|error| error.to_string());
        let _ = std::fs::remove_file(&path);
        match (status, edited) {
            (Ok(status), Ok(edited)) if status.success() => {
                // Editors end a file with a newline the message does not want.
                let edited = edited.replace("\r\n", "\n");
                self.editor.set(edited.trim_end_matches('\n').to_string());
            }
            (Ok(_), _) => self.flash(
                "The editor exited with an error; the draft is unchanged",
                Tone::Warning,
            ),
            (Err(error), _) => {
                self.note(format!("Could not open an editor: {error}. Set $EDITOR."))
            }
        }
        Ok(())
    }

    pub(super) fn edit_plan_externally(
        &mut self,
        terminal: &mut ratatui::DefaultTerminal,
        enhanced: bool,
    ) -> Result<(), String> {
        let Some(view) = self.plan_view().cloned() else {
            return Ok(());
        };
        let (Some(markdown), Some(revision)) = (view.markdown.clone(), view.revision) else {
            return Ok(());
        };
        let path = std::env::temp_dir().join(format!("jackalope-plan-{}.md", short(&view.id)));
        std::fs::write(&path, &markdown).map_err(|error| error.to_string())?;
        super::leave_modes(enhanced);
        ratatui::restore();
        let status = editor_command(&path).status();
        crossterm::terminal::enable_raw_mode().map_err(|error| error.to_string())?;
        crossterm::execute!(std::io::stdout(), crossterm::terminal::EnterAlternateScreen)
            .map_err(|error| error.to_string())?;
        super::enter_modes();
        terminal.clear().map_err(|error| error.to_string())?;
        let edited = std::fs::read_to_string(&path).map_err(|error| error.to_string());
        let _ = std::fs::remove_file(&path);
        match (status, edited) {
            (Ok(status), Ok(edited)) if status.success() => {
                if edited.replace("\r\n", "\n") == markdown {
                    self.flash("Plan unchanged", Tone::Muted);
                } else if self
                    .plan_request(Request::PlanAction {
                        plan_id: view.id,
                        action: "save".into(),
                        text: edited,
                        revision: Some(revision),
                        hash: None,
                    })
                    .is_some()
                {
                    self.flash("Saved your edit as a new revision", Tone::Success);
                }
            }
            (Ok(_), _) => self.flash(
                "The editor exited with an error; nothing saved",
                Tone::Warning,
            ),
            (Err(error), _) => {
                self.note(format!("Could not open an editor: {error}. Set $EDITOR."))
            }
        }
        Ok(())
    }
}

/// Shown when a plan runs without any check.
pub const UNCHECKED: &str =
    "No automatic check: results are reviewed but not test-verified. Add a check command in the app's Project settings.";

fn pending_count(view: &PlanView) -> usize {
    view.deviations
        .iter()
        .filter(|deviation| deviation.status == "pending")
        .count()
}

fn editor_command(path: &std::path::Path) -> std::process::Command {
    let configured = std::env::var("VISUAL")
        .ok()
        .or_else(|| std::env::var("EDITOR").ok());
    command_for_editor(configured, path)
}

fn command_for_editor(configured: Option<String>, path: &std::path::Path) -> std::process::Command {
    let editor = configured
        .filter(|editor| !editor.trim().is_empty())
        .unwrap_or_else(|| {
            if cfg!(windows) {
                "notepad".into()
            } else {
                "vi".into()
            }
        });
    // Editors are often configured with arguments, such as `code --wait`.
    let mut parts = editor.split_whitespace();
    let mut command = std::process::Command::new(parts.next().unwrap_or("vi"));
    command.args(parts).arg(path);
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_commands_appear_in_the_slash_menu() {
        for name in COMMANDS {
            assert!(
                super::super::commands::COMMANDS
                    .iter()
                    .any(|(listed, _)| listed == name),
                "/{name} is missing from the menu"
            );
        }
    }

    #[test]
    fn rounds_actions_parse_and_anything_else_explains_the_choices() {
        assert_eq!(rounds_action(" Approve").unwrap().0, "approve");
        for action in ["pause", "resume", "stop"] {
            assert_eq!(rounds_action(action).unwrap().0, action);
        }
        assert!(rounds_action("").is_err());
        assert!(rounds_action("skip").is_err());
    }

    #[test]
    fn editors_with_arguments_split_into_a_command() {
        let path = std::path::Path::new("plan.md");
        let command = command_for_editor(Some("code --wait".into()), path);
        assert_eq!(command.get_program(), "code");
        let args: Vec<_> = command.get_args().collect();
        assert_eq!(args, ["--wait", "plan.md"]);
        let fallback = if cfg!(windows) { "notepad" } else { "vi" };
        assert_eq!(
            command_for_editor(Some("  ".into()), path).get_program(),
            fallback
        );
    }
}
