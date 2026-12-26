//! Pickers: filterable lists over conversations, projects, agents, settings,
//! history, learned lessons and an agent's question.

use super::feed::Tone;
use super::App;
use crate::brand;
use crate::connection::short;
use crate::files;
use crate::host::{self, ColdStart};
use crate::protocol::{
    self, AgentState, AgentStatus, Attribution, Learning, Project, ProjectSettingsPatch, Request,
    Response, RewindTurn, SessionSummary, WorkspaceMode,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// What choosing a picker row does.
#[derive(Clone)]
pub enum Action {
    NewConversation,
    Session(String),
    Project(Project),
    Agent(String),
    ColdStart,
    Attribution,
    AutoApprove,
    WorkspaceMode,
    LearnAutomatically,
    SyncLessons,
    AgentReflection,
    ExportLessons,
    /// Turn review screenshots from the preview command on or off.
    ReviewCaptures,
    /// Step the most questions a planning interview may ask.
    QuestionCap,
    /// Step the agent plans use.
    PlannerAgent,
    OpenApp,
    /// Open a plan in the plan panel.
    OpenPlan(String),
    /// Decide a deviation: `accept`, `redo` or `replan`.
    ResolveDeviation(&'static str),
    /// Offer what can be done with a learned lesson.
    Learning(Learning),
    /// Show a learned lesson and its recent history in the feed.
    ShowLearning(String),
    /// Archive (`true`) or restore a learned lesson.
    ArchiveLearning(String, bool),
    /// Route the next new conversation to this agent; `None` lets Jackalope choose.
    NextAgent(Option<String>),
    /// Use this model for the next new conversation; `None` uses the default.
    NextModel(Option<String>),
    /// Answer the question with this id with this option.
    Answer {
        prompt: String,
        text: String,
    },
    /// Tick or untick an option of a question that takes several.
    Toggle(String),
    /// Send the ticked options as the answer to the question with this id.
    SendChosen(String),
    /// Type a free-form answer instead of choosing an option.
    TypeAnswer,
    /// Put an earlier input back in the composer.
    Recall(String),
    /// Decline a prepared merge, resuming what preparing it paused.
    CancelMerge,
    /// Apply a prepared merge.
    ApplyMerge {
        plan_id: String,
        cleanup: bool,
    },
    /// Push the branch and open a pull request.
    OpenPullRequest {
        title: String,
        draft: bool,
    },
    /// Run this slash command, as a row that says where a thing is changed.
    Tell(&'static str),
    /// Show this page of the app.
    OpenPage(&'static str),
    /// Ask before rewinding to before this turn.
    ConfirmRewind(RewindTurn),
    /// Rewind to before this turn.
    Rewind(RewindTurn),
    /// Undo the rewind held by this attempt.
    UndoRewind(String),
    /// Close the list without doing anything.
    Dismiss,
}

pub struct Item {
    pub label: String,
    pub detail: String,
    pub action: Action,
}

#[derive(Clone, Copy, PartialEq)]
pub enum PickerKind {
    Sessions,
    /// Every open conversation at a glance, drawn in place of the transcript.
    Board,
    Projects,
    Agents,
    Settings,
    NextAgent,
    NextModel,
    Question,
    History,
    Learnings,
    LearningActions,
    Plans,
    Deviation,
    /// Confirming a merge or pull request.
    Delivery,
    /// A list built by the command that opened it, never rebuilt.
    Choices,
}

pub struct Picker {
    pub kind: PickerKind,
    pub title: String,
    pub items: Vec<Item>,
    /// Typed to narrow the rows, matched fuzzily against label and detail.
    pub filter: String,
    /// An index into `shown()`.
    pub selected: usize,
    /// The question or deviation this list decides, so it is replaced once
    /// that is decided elsewhere, such as in the app.
    pub subject: Option<String>,
    /// Options ticked on a question that takes several.
    pub checked: Vec<String>,
}

impl Picker {
    /// Indexes of the rows matching the filter, best match first; every row,
    /// in order, when there is no filter.
    pub fn shown(&self) -> Vec<usize> {
        if self.filter.is_empty() {
            return (0..self.items.len()).collect();
        }
        let mut scored: Vec<(i64, usize)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                let label = files::score(&item.label, &self.filter);
                let detail = files::score(&item.detail, &self.filter).map(|score| score - 1000);
                label.max(detail).map(|score| (score, index))
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        scored.into_iter().map(|(_, index)| index).collect()
    }

    pub(super) fn chosen(&self) -> Option<&Item> {
        self.shown()
            .get(self.selected)
            .map(|index| &self.items[*index])
    }

    pub fn step(&mut self, down: bool) {
        let last = self.shown().len().saturating_sub(1);
        self.selected = if down {
            (self.selected + 1).min(last)
        } else {
            self.selected.saturating_sub(1)
        };
    }
}

fn cold_start_label(choice: Option<ColdStart>) -> &'static str {
    match choice {
        None => "Ask each time",
        Some(ColdStart::Open) => "Open the app",
        Some(ColdStart::Background) => "Run in the background",
    }
}

fn workspace_mode_label(mode: WorkspaceMode) -> &'static str {
    match mode {
        WorkspaceMode::Worktree => "isolated worktree",
        WorkspaceMode::Branch => "new branch in the checkout",
        WorkspaceMode::Current => "current branch, directly",
        WorkspaceMode::Ask => "ask each time",
    }
}

fn attribution_label(attribution: Option<&Attribution>) -> &'static str {
    match attribution {
        Some(Attribution::User) => "You",
        Some(Attribution::CoAuthor) => "You, with agents as co-authors",
        Some(Attribution::Agent) => "The agents",
        Some(Attribution::Unknown(_)) | None => "Loading…",
    }
}

pub fn agent_glyph(state: &AgentState) -> &'static str {
    brand::mark_glyph(match state {
        AgentState::Ready => brand::Mark::Full,
        AgentState::Installed => brand::Mark::Partial,
        AgentState::SignIn => brand::Mark::Attention,
        _ => brand::Mark::Empty,
    })
}

pub fn agent_state_label(agent: &AgentStatus) -> String {
    match agent.state {
        AgentState::Ready => agent.account.clone(),
        AgentState::Installed => "installed".into(),
        AgentState::SignIn => "sign-in needed".into(),
        AgentState::Disabled => "disabled".into(),
        _ => "not installed".into(),
    }
}

/// A learned lesson's status and use count, as a picker shows it.
pub fn learning_detail(learning: &Learning) -> String {
    let status = match learning.status.as_str() {
        "probation" => "new",
        "archived" => "archived",
        _ => "active",
    };
    let uses = match learning.uses {
        1 => "used once".to_string(),
        uses => format!("used {uses} times"),
    };
    let edited = if learning.managed { "" } else { " · edited" };
    let enforced = learning
        .enforced
        .as_deref()
        .map(|by| format!(" · enforced by {by}"))
        .unwrap_or_default();
    let attention = learning
        .attention
        .as_deref()
        .map(|note| format!(" · {note}"))
        .unwrap_or_default();
    format!("{status} · {uses}{edited}{enforced}{attention}")
}

impl App {
    /// Whether the open picker is docked in the input's place, leaving the
    /// conversation to scroll and select as usual.
    pub(super) fn picker_is(&self, kind: PickerKind) -> bool {
        self.picker
            .as_ref()
            .is_some_and(|picker| picker.kind == kind)
    }

    pub(super) fn picker_docked(&self) -> bool {
        self.picker
            .as_ref()
            .is_some_and(|picker| picker.kind == PickerKind::Question)
    }

    /// A click on the open picker's row at `position`: it ticks an option of a
    /// question that takes several, and otherwise chooses the row.
    pub(super) fn choose_row(&mut self, position: usize) {
        let Some(picker) = self.picker.as_mut() else {
            return;
        };
        if position >= picker.shown().len() {
            return;
        }
        picker.selected = position;
        let toggles = matches!(
            picker.chosen().map(|item| &item.action),
            Some(Action::Toggle(_))
        );
        let key = if toggles {
            KeyCode::Char(' ')
        } else {
            KeyCode::Enter
        };
        self.picker_key(KeyEvent::new(key, KeyModifiers::NONE));
    }

    pub(super) fn picker_key(&mut self, key: KeyEvent) {
        if self.picker_docked() && matches!(key.code, KeyCode::PageUp | KeyCode::PageDown) {
            let page = super::keys::page(self.body_area.get().height);
            self.scroll(if key.code == KeyCode::PageUp {
                page
            } else {
                -page
            });
            return;
        }
        let Some(picker) = self.picker.as_mut() else {
            return;
        };
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            // Esc clears a filter before it closes the list.
            KeyCode::Esc if !picker.filter.is_empty() => {
                picker.filter.clear();
                picker.selected = 0;
            }
            KeyCode::Esc => {
                // Closing the merge question declines the merge.
                if picker.kind == PickerKind::Delivery {
                    self.picker = None;
                    self.release_merge_pause();
                } else {
                    self.picker = None;
                }
            }
            KeyCode::Up => picker.step(false),
            KeyCode::Down | KeyCode::Tab => picker.step(true),
            KeyCode::Char('p') if control => picker.step(false),
            KeyCode::Char('n') if control => picker.step(true),
            // Ctrl+R again steps to the next older match, as in a shell.
            KeyCode::Char('r') if control => picker.step(true),
            KeyCode::PageUp => (0..10).for_each(|_| picker.step(false)),
            KeyCode::PageDown => (0..10).for_each(|_| picker.step(true)),
            // Space on the board peeks at the conversation without leaving.
            KeyCode::Char(' ') if picker.kind == PickerKind::Board && picker.filter.is_empty() => {
                if let Some(Action::Session(id)) = picker.chosen().map(|item| item.action.clone()) {
                    self.open_peek(id);
                }
            }
            // Space ticks an option of a question that takes several.
            KeyCode::Char(' ')
                if matches!(
                    picker.chosen().map(|item| &item.action),
                    Some(Action::Toggle(_))
                ) =>
            {
                if let Some(Action::Toggle(option)) =
                    picker.chosen().map(|item| item.action.clone())
                {
                    self.toggle(option);
                }
            }
            KeyCode::Enter => {
                if let Some(action) = picker.chosen().map(|item| item.action.clone()) {
                    self.choose(action);
                }
            }
            KeyCode::Backspace => {
                picker.filter.pop();
                picker.selected = 0;
            }
            KeyCode::Char('u') if control => {
                picker.filter.clear();
                picker.selected = 0;
            }
            KeyCode::Char(character) if !control => {
                picker.filter.push(character);
                picker.selected = 0;
            }
            _ => {}
        }
    }

    /// What a picker of `kind` decides right now: the waiting question or the
    /// pending deviation.
    pub(super) fn picker_subject(&self, kind: PickerKind) -> Option<String> {
        match kind {
            PickerKind::Question => self.question().map(|question| question.id.clone()),
            PickerKind::Deviation => self
                .pending_deviation()
                .map(|deviation| deviation.id.clone()),
            _ => None,
        }
    }

    /// Keeps an open list current after a refresh: lists of live state are
    /// rebuilt, and a decision already made elsewhere is closed or replaced so
    /// a stale choice never lands on something else.
    pub(super) fn sync_picker(&mut self) {
        let Some(picker) = self.picker.as_ref() else {
            return;
        };
        let kind = picker.kind;
        match kind {
            PickerKind::Sessions | PickerKind::Board | PickerKind::Settings => {
                self.open_picker(kind)
            }
            // The work it would deliver changed, so the prepared merge is stale.
            PickerKind::Delivery
                if picker.subject != self.view.as_ref().and_then(|view| view.run_id.clone()) =>
            {
                self.picker = None;
                self.release_merge_pause();
            }
            PickerKind::Deviation if picker.subject != self.picker_subject(kind) => {
                self.picker = None;
                if self.pending_deviation().is_some() {
                    self.open_picker(kind);
                } else {
                    self.flash("The deviation was decided elsewhere", Tone::Muted);
                }
            }
            _ => {}
        }
    }

    fn choose(&mut self, action: Action) {
        let (checked, subject) = self
            .picker
            .as_ref()
            .map(|picker| (picker.checked.clone(), picker.subject.clone()))
            .unwrap_or_default();
        // Settings rows change in place; everything else closes the list.
        if !matches!(
            action,
            Action::ColdStart
                | Action::Attribution
                | Action::AutoApprove
                | Action::WorkspaceMode
                | Action::LearnAutomatically
                | Action::SyncLessons
                | Action::AgentReflection
                | Action::ExportLessons
                | Action::ReviewCaptures
                | Action::QuestionCap
                | Action::PlannerAgent
                | Action::Toggle(_)
        ) {
            self.picker = None;
        }
        match action {
            Action::NewConversation => self.command("new"),
            Action::Session(id) => self.show(Some(id)),
            Action::Project(project) => {
                self.note(format!(
                    "Switched to {}. Type a message to begin.",
                    project.name
                ));
                self.switch_project(project);
            }
            Action::Agent(id) => {
                let agent = self
                    .overview
                    .as_ref()
                    .and_then(|overview| overview.as_ref().ok())
                    .and_then(|overview| overview.agents.iter().find(|agent| agent.id == id));
                if let Some(agent) = agent {
                    self.note(format!("{}: {}", agent.name, agent.detail));
                }
            }
            Action::ColdStart => {
                match host::remembered_choice() {
                    None => host::remember_choice(ColdStart::Open),
                    Some(ColdStart::Open) => host::remember_choice(ColdStart::Background),
                    Some(ColdStart::Background) => host::forget_choice(),
                }
                self.open_picker(PickerKind::Settings);
            }
            Action::AutoApprove => {
                let next = !self.project.settings.resolve().auto_approve;
                self.save_settings(ProjectSettingsPatch {
                    auto_approve: Some(next),
                    ..Default::default()
                });
                self.open_picker(PickerKind::Settings);
            }
            Action::LearnAutomatically => {
                let next = !self.project.settings.resolve().learn_automatically;
                self.save_settings(ProjectSettingsPatch {
                    learn_automatically: Some(next),
                    ..Default::default()
                });
                self.open_picker(PickerKind::Settings);
            }
            Action::SyncLessons => {
                let next = !self.project.settings.resolve().sync_lessons;
                self.save_settings(ProjectSettingsPatch {
                    sync_lessons: Some(next),
                    ..Default::default()
                });
                self.open_picker(PickerKind::Settings);
            }
            Action::AgentReflection => {
                let next = !self.project.settings.resolve().agent_reflection;
                self.save_settings(ProjectSettingsPatch {
                    agent_reflection: Some(next),
                    ..Default::default()
                });
                self.open_picker(PickerKind::Settings);
            }
            Action::ExportLessons => {
                let next = !self.project.settings.resolve().export_lessons;
                self.save_settings(ProjectSettingsPatch {
                    export_lessons: Some(next),
                    ..Default::default()
                });
                self.open_picker(PickerKind::Settings);
            }
            Action::ReviewCaptures => {
                let next = !self.project.settings.resolve().review_captures;
                self.save_settings(ProjectSettingsPatch {
                    review_captures: Some(next),
                    ..Default::default()
                });
                self.open_picker(PickerKind::Settings);
            }
            Action::QuestionCap => {
                let current = self.project.question_cap.unwrap_or(5);
                let next = QUESTION_CAPS
                    .iter()
                    .copied()
                    .find(|cap| *cap > current)
                    .unwrap_or(QUESTION_CAPS[0]);
                self.save_planning(Some(next), None);
                self.open_picker(PickerKind::Settings);
            }
            Action::PlannerAgent => {
                let agents: Vec<String> = self
                    .overview
                    .as_ref()
                    .and_then(|overview| overview.as_ref().ok())
                    .map(|overview| {
                        overview
                            .agents
                            .iter()
                            .filter(|agent| {
                                matches!(agent.state, AgentState::Ready | AgentState::Installed)
                            })
                            .map(|agent| agent.id.clone())
                            .collect()
                    })
                    .unwrap_or_default();
                // The task's agent, then each ready agent in turn.
                let next = match &self.project.planner_agent {
                    None => agents.first().cloned(),
                    Some(current) => agents
                        .iter()
                        .position(|agent| agent == current)
                        .and_then(|index| agents.get(index + 1).cloned()),
                };
                self.save_planning(None, Some(next.unwrap_or_default()));
                self.open_picker(PickerKind::Settings);
            }
            Action::OpenPlan(id) => self.open_plan(id),
            Action::ResolveDeviation(action) => {
                if subject == self.picker_subject(PickerKind::Deviation) {
                    self.resolve_deviation(action);
                } else {
                    self.flash("That deviation was already decided", Tone::Muted);
                }
            }
            Action::Learning(learning) => self.open_learning_actions(learning),
            Action::ShowLearning(id) => self.show_learning(&id),
            Action::ArchiveLearning(id, archived) => self.archive_learning(&id, archived),
            Action::WorkspaceMode => {
                // A mode this build does not know steps back to the first.
                let next = match self.project.settings.workspace_mode.as_deref() {
                    None => WorkspaceMode::default().next(),
                    Some(mode) => WorkspaceMode::parse(mode)
                        .map_or(WorkspaceMode::Worktree, WorkspaceMode::next),
                };
                self.save_settings(ProjectSettingsPatch {
                    workspace_mode: Some(next.as_str().into()),
                    ..Default::default()
                });
                self.open_picker(PickerKind::Settings);
            }
            Action::Attribution => {
                let next = match self.attribution {
                    Some(Attribution::User) => Attribution::CoAuthor,
                    Some(Attribution::CoAuthor) => Attribution::Agent,
                    _ => Attribution::User,
                };
                if let Some(Response::CommitPolicy { attribution, .. }) =
                    self.request(Request::SetCommitAttribution {
                        project_path: self.project.path.clone(),
                        attribution: next,
                    })
                {
                    self.attribution = Some(attribution);
                }
                self.open_picker(PickerKind::Settings);
            }
            Action::NextAgent(agent) => {
                let name = agent
                    .as_ref()
                    .map(|id| self.agent_name(id))
                    .unwrap_or_else(|| "Jackalope's choice".into());
                if self.next_agent != agent {
                    // Models belong to an agent.
                    self.next_model = None;
                }
                self.next_agent = agent;
                self.note(if self.session.is_some() {
                    format!("{name} will take your next new conversation (/new). This one stays with its agent.")
                } else {
                    format!("{name} will take this conversation.")
                });
            }
            Action::NextModel(model) => self.choose_model(model),
            Action::Answer { prompt, text } => self.answer_to(&prompt, text),
            Action::Toggle(option) => self.toggle(option),
            Action::SendChosen(prompt) => match self.question() {
                Some(question) if question.id == prompt => {
                    // Kept in the question's order, as the app sends them.
                    let chosen: Vec<String> = question
                        .options
                        .iter()
                        .filter(|option| checked.contains(*option))
                        .cloned()
                        .collect();
                    if chosen.is_empty() {
                        self.flash(
                            "Tick at least one option with Space, then send",
                            Tone::Warning,
                        );
                        self.open_picker(PickerKind::Question);
                    } else {
                        let text = serde_json::to_string(&chosen).unwrap_or_default();
                        self.answer_to(&prompt, text);
                    }
                }
                _ => self.flash("That question was already answered", Tone::Muted),
            },
            Action::TypeAnswer => self.flash("Type your answer and press Enter", Tone::Muted),
            Action::Recall(entry) => {
                self.editor.set(entry);
                self.history_index = None;
            }
            Action::OpenApp => self.open_app(),
            Action::ApplyMerge { plan_id, cleanup } => self.apply_merge(plan_id, cleanup),
            Action::CancelMerge => self.release_merge_pause(),
            Action::OpenPullRequest { title, draft } => self.open_pull_request(title, draft),
            Action::Tell(command) => self.command(command),
            Action::OpenPage(page) => self.open_page(page, "Opened in the app"),
            Action::ConfirmRewind(turn) => self.confirm_rewind(turn),
            Action::Rewind(turn) => self.apply_rewind(turn),
            Action::UndoRewind(run_id) => self.undo_rewind(run_id),
            Action::Dismiss => {}
        }
    }

    pub(super) fn open_app(&mut self) {
        if self.request(Request::ShowWindow).is_some() {
            self.handshake.windowed = true;
            self.flash("Opened Jackalope", Tone::Muted);
        }
    }

    fn session_item(&self, session: &SessionSummary) -> Item {
        let project = if session.project_id == self.project.id {
            String::new()
        } else {
            format!("{} · ", self.project_name(&session.project_id))
        };
        let state = if protocol::present(session.error.as_deref()).is_some() {
            "needs you"
        } else if session.paused {
            "paused"
        } else if Some(&session.id) == self.session.as_ref() {
            "showing"
        } else {
            "open"
        };
        let queued = if session.pending > 0 {
            format!(" · {} queued", session.pending)
        } else {
            String::new()
        };
        Item {
            label: session.title.clone(),
            detail: format!("{project}{state}{queued} · {}", short(&session.id)),
            action: Action::Session(session.id.clone()),
        }
    }

    fn agent_items(&self) -> Vec<Item> {
        let mut items = Vec::new();
        if let Some(Ok(overview)) = &self.overview {
            let mut agents = overview.agents.clone();
            // Usable agents first; the order is otherwise the host's.
            agents.sort_by_key(|agent| {
                [
                    AgentState::Ready,
                    AgentState::Installed,
                    AgentState::SignIn,
                    AgentState::Disabled,
                    AgentState::Missing,
                ]
                .iter()
                .position(|state| *state == agent.state)
            });
            for agent in agents {
                let default = if agent.id == overview.default_agent {
                    " · default"
                } else {
                    ""
                };
                items.push(Item {
                    label: format!("{} {}", agent_glyph(&agent.state), agent.name),
                    detail: format!("{}{default}", agent_state_label(&agent)),
                    action: Action::Agent(agent.id),
                });
            }
        }
        items.push(Item {
            label: "Manage agents in the app".into(),
            detail: "sign in, accounts, models".into(),
            action: Action::OpenApp,
        });
        items
    }

    /// Saves a change to this project's settings in the host, which the app
    /// and every terminal then share.
    fn save_settings(&mut self, settings: ProjectSettingsPatch) {
        self.save_project(settings, None, None);
    }

    /// Saves this project's planning question cap or planning agent; an empty
    /// agent plans with the task's agent.
    fn save_planning(&mut self, question_cap: Option<u32>, planner_agent: Option<String>) {
        self.save_project(ProjectSettingsPatch::default(), question_cap, planner_agent);
    }

    fn save_project(
        &mut self,
        settings: ProjectSettingsPatch,
        question_cap: Option<u32>,
        planner_agent: Option<String>,
    ) {
        let ProjectSettingsPatch {
            auto_approve,
            workspace_mode,
            learn_automatically,
            learning_cadence,
            sync_lessons,
            agent_reflection,
            export_lessons,
            review_captures,
        } = settings;
        if let Some(Response::Project { project }) = self.request(Request::SetProjectSettings {
            project_id: self.project.id.clone(),
            auto_approve,
            workspace_mode,
            learn_automatically,
            learning_cadence,
            sync_lessons,
            agent_reflection,
            export_lessons,
            question_cap,
            planner_agent,
            review_captures,
        }) {
            if project.accent != self.project.accent {
                brand::set_accent(project.accent.as_deref());
            }
            self.project = project;
        }
    }

    fn learning_items(&mut self) -> Vec<Item> {
        let learnings = match self.request(Request::Learnings {
            project_id: self.project.id.clone(),
        }) {
            Some(Response::Learnings { learnings }) => learnings,
            _ => Vec::new(),
        };
        learnings
            .into_iter()
            .map(|learning| Item {
                label: learning.title.clone(),
                detail: learning_detail(&learning),
                action: Action::Learning(learning),
            })
            .collect()
    }

    fn open_learning_actions(&mut self, learning: Learning) {
        let archived = learning.status == "archived";
        let items = vec![
            Item {
                label: "Show lesson and history".into(),
                detail: learning_detail(&learning),
                action: Action::ShowLearning(learning.id.clone()),
            },
            Item {
                label: if archived { "Restore" } else { "Archive" }.into(),
                detail: if archived {
                    "supply it to matching tasks again".into()
                } else {
                    "stop supplying it; restore any time".into()
                },
                action: Action::ArchiveLearning(learning.id.clone(), !archived),
            },
            Item {
                label: "Edit or delete in the app".into(),
                detail: "Project, then Context".into(),
                action: Action::OpenApp,
            },
        ];
        self.picker = Some(Picker {
            kind: PickerKind::LearningActions,
            title: learning.title,
            items,
            filter: String::new(),
            selected: 0,
            subject: None,
            checked: Vec::new(),
        });
    }

    fn show_learning(&mut self, id: &str) {
        if let Some(Response::Learning { learning, history }) = self.request(Request::Learning {
            project_id: self.project.id.clone(),
            entry_id: id.into(),
        }) {
            self.note_learning(&learning, &history);
        }
    }

    fn archive_learning(&mut self, id: &str, archived: bool) {
        if let Some(Response::Learning { learning, .. }) =
            self.request(Request::SetLearningArchived {
                project_id: self.project.id.clone(),
                entry_id: id.into(),
                archived,
            })
        {
            let done = if archived { "Archived" } else { "Restored" };
            self.flash(format!("{done} {}", learning.title), Tone::Success);
        }
    }

    fn note_learning(&mut self, learning: &Learning, history: &[protocol::LearningEvent]) {
        self.note_tone(
            format!("{} · {}", learning.title, learning_detail(learning)),
            Tone::Success,
        );
        for line in learning.content.lines() {
            self.note(format!("  {line}"));
        }
        let recent = &history[history.len().saturating_sub(5)..];
        if !recent.is_empty() {
            self.note_tone("  History", Tone::Muted);
        }
        for event in recent {
            let day = event.at.get(..10).unwrap_or(&event.at);
            self.note_tone(
                format!("  {day} {} · {}", event.action, event.reason),
                Tone::Muted,
            );
            if let Some(evidence) = event.evidence.first() {
                self.note_tone(
                    format!("    {}", brand::ellipsize(evidence, 100)),
                    Tone::Muted,
                );
            }
        }
    }

    fn settings_items(&mut self) -> Vec<Item> {
        let settings = self.project.settings.resolve();
        if self.attribution.is_none() {
            if let Some(Response::CommitPolicy { attribution, .. }) =
                self.request(Request::CommitPolicy {
                    project_path: self.project.path.clone(),
                })
            {
                self.attribution = Some(attribution);
            }
        }
        let default_agent = self
            .overview
            .as_ref()
            .and_then(|overview| overview.as_ref().ok())
            .map(|overview| self.agent_name(&overview.default_agent))
            .unwrap_or_else(|| "Checking…".into());
        vec![
            Item {
                label: "When Jackalope isn't running".into(),
                detail: cold_start_label(host::remembered_choice()).into(),
                action: Action::ColdStart,
            },
            Item {
                label: format!("Auto-approve agent requests in {}", self.project.name),
                detail: if settings.auto_approve {
                    "on · asks only for risky actions".into()
                } else {
                    "off · asks for every request".into()
                },
                action: Action::AutoApprove,
            },
            Item {
                label: format!("Where tasks work in {}", self.project.name),
                detail: workspace_mode_label(settings.workspace_mode).into(),
                action: Action::WorkspaceMode,
            },
            Item {
                label: format!("Learn automatically in {}", self.project.name),
                detail: if settings.learn_automatically {
                    format!(
                        "on · reflects every {} tool calls and when work ends",
                        settings.learning_cadence
                    )
                } else {
                    "off · /learn still saves lessons on request".into()
                },
                action: Action::LearnAutomatically,
            },
            Item {
                label: format!("Reflect with an agent in {}", self.project.name),
                detail: if settings.agent_reflection {
                    "on · uses your default agent's quota when work ends".into()
                } else {
                    "off · reflection makes no model calls".into()
                },
                action: Action::AgentReflection,
            },
            Item {
                label: format!("Sync learned lessons from {}", self.project.name),
                detail: if settings.sync_lessons {
                    "included · when lesson sync is on in the app".into()
                } else {
                    "excluded · lessons stay on this computer".into()
                },
                action: Action::SyncLessons,
            },
            Item {
                label: format!("Write lessons to AGENTS.md in {}", self.project.name),
                detail: if settings.export_lessons {
                    "on · managed AGENTS.md section and Claude Code skill".into()
                } else {
                    "off · lessons stay in Jackalope".into()
                },
                action: Action::ExportLessons,
            },
            Item {
                label: format!("Review screenshots in {}", self.project.name),
                detail: review_captures_label(
                    settings.review_captures,
                    self.project.preview_command.is_some(),
                )
                .into(),
                action: Action::ReviewCaptures,
            },
            Item {
                label: format!("Planning questions in {}", self.project.name),
                detail: match self.project.question_cap.unwrap_or(5) {
                    0 => "none · the planner records its assumptions".into(),
                    1 => "at most 1 per plan".into(),
                    cap => format!("at most {cap} per plan"),
                },
                action: Action::QuestionCap,
            },
            Item {
                label: format!("Planning agent in {}", self.project.name),
                detail: match &self.project.planner_agent {
                    Some(agent) => format!("{} · plans with this agent", self.agent_name(agent)),
                    None => "the task's agent".into(),
                },
                action: Action::PlannerAgent,
            },
            Item {
                label: format!("Commit author in {}", self.project.name),
                detail: attribution_label(self.attribution.as_ref()).into(),
                action: Action::Attribution,
            },
            Item {
                label: "Default agent".into(),
                detail: format!("{default_agent} · change in the app"),
                action: Action::OpenApp,
            },
            Item {
                label: "Open Jackalope".into(),
                detail: "every other setting".into(),
                action: Action::OpenApp,
            },
        ]
    }

    /// The agent the next conversation will use, when one is chosen or set as
    /// the default; routing ("auto") has no single model list.
    pub(super) fn model_agent(&self) -> Option<&AgentStatus> {
        let Some(Ok(overview)) = &self.overview else {
            return None;
        };
        let id = self
            .next_agent
            .as_deref()
            .unwrap_or(overview.default_agent.as_str());
        overview.agents.iter().find(|agent| agent.id == id)
    }

    fn next_model_items(&self) -> Vec<Item> {
        let default = self
            .model_agent()
            .map(|agent| agent.default_model.trim())
            .filter(|model| !model.is_empty())
            .map(|model| format!("uses {model}"))
            .unwrap_or_else(|| "the agent decides".into());
        let mut items = vec![Item {
            label: "Agent default".into(),
            detail: if self.next_model.is_none() {
                "current".into()
            } else {
                default
            },
            action: Action::NextModel(None),
        }];
        if let Some(agent) = self.model_agent() {
            for model in &agent.models {
                items.push(Item {
                    label: model.clone(),
                    detail: if self.next_model.as_deref() == Some(model.as_str()) {
                        "current".into()
                    } else {
                        agent.name.clone()
                    },
                    action: Action::NextModel(Some(model.clone())),
                });
            }
        }
        items
    }

    /// Ticks or unticks an option of the open question, keeping the row chosen.
    fn toggle(&mut self, option: String) {
        let Some(picker) = self
            .picker
            .as_mut()
            .filter(|picker| picker.kind == PickerKind::Question)
        else {
            return;
        };
        if let Some(index) = picker.checked.iter().position(|value| *value == option) {
            picker.checked.remove(index);
        } else {
            picker.checked.push(option);
        }
        self.open_picker(PickerKind::Question);
    }

    pub(super) fn choose_model(&mut self, model: Option<String>) {
        let agent = self
            .model_agent()
            .map(|agent| agent.name.clone())
            .unwrap_or_else(|| "the agent".into());
        let name = model
            .clone()
            .unwrap_or_else(|| format!("{agent}'s default model"));
        self.next_model = model;
        self.note(if self.session.is_some() {
            format!("{name} will run your next new conversation (/new). This one keeps its model.")
        } else {
            format!("{name} will run this conversation.")
        });
    }

    fn next_agent_items(&self) -> Vec<Item> {
        let mut items = vec![Item {
            label: "Let Jackalope choose".into(),
            detail: if self.next_agent.is_none() {
                "current".into()
            } else {
                "routes each conversation".into()
            },
            action: Action::NextAgent(None),
        }];
        if let Some(Ok(overview)) = &self.overview {
            for agent in overview
                .agents
                .iter()
                .filter(|agent| matches!(agent.state, AgentState::Ready | AgentState::Installed))
            {
                items.push(Item {
                    label: format!("{} {}", agent_glyph(&agent.state), agent.name),
                    detail: if self.next_agent.as_deref() == Some(agent.id.as_str()) {
                        "current".into()
                    } else {
                        agent_state_label(agent)
                    },
                    action: Action::NextAgent(Some(agent.id.clone())),
                });
            }
        }
        items
    }

    /// Builds (or rebuilds, keeping the highlighted row and filter) a picker.
    pub(super) fn open_picker(&mut self, kind: PickerKind) {
        let rebuilding = self
            .picker
            .as_ref()
            .is_some_and(|picker| picker.kind == kind);
        let (selected, filter) = self
            .picker
            .as_ref()
            .filter(|_| rebuilding)
            .map(|picker| (picker.selected, picker.filter.clone()))
            .unwrap_or_default();
        if !rebuilding
            && matches!(
                kind,
                PickerKind::Agents | PickerKind::NextAgent | PickerKind::NextModel
            )
        {
            // Agents, sign-ins and models change in the app; the list updates
            // when the read lands.
            self.refresh_overview(std::time::Duration::from_secs(10));
        }
        let subject = self.picker_subject(kind);
        // Ticks carry over only while the list still shows the same question.
        let checked = self
            .picker
            .as_ref()
            .filter(|picker| rebuilding && picker.subject == subject)
            .map(|picker| picker.checked.clone())
            .unwrap_or_default();
        let (title, items) = match kind {
            PickerKind::Sessions => {
                // The list shows what is known now and updates when the
                // refresh lands, which rebuilds it.
                if !rebuilding {
                    self.refresh();
                }
                let mut items = vec![Item {
                    label: "+ New conversation".into(),
                    detail: String::new(),
                    action: Action::NewConversation,
                }];
                for id in self.session_order() {
                    if let Some(session) = self.sessions.iter().find(|session| session.id == id) {
                        items.push(self.session_item(session));
                    }
                }
                ("Conversations · Ctrl+N/P to step".to_string(), items)
            }
            PickerKind::Board => {
                if !rebuilding {
                    self.refresh();
                }
                let mut sessions: Vec<&SessionSummary> = self.sessions.iter().collect();
                // Needs you, then working, then the rest, newest first within each.
                sessions.sort_by_key(|session| {
                    if super::conversation::needs_you(session) {
                        0
                    } else if protocol::working(session.status.as_ref()) {
                        1
                    } else {
                        2
                    }
                });
                let items = sessions
                    .into_iter()
                    .map(|session| Item {
                        label: session.title.clone(),
                        detail: session.agent.clone().unwrap_or_default(),
                        action: Action::Session(session.id.clone()),
                    })
                    .collect();
                ("Board".to_string(), items)
            }
            PickerKind::Projects => {
                let projects = match self.request(Request::Projects) {
                    Some(Response::Projects { projects }) => projects,
                    _ => Vec::new(),
                };
                let items = projects
                    .into_iter()
                    .map(|project| Item {
                        detail: if project.id == self.project.id {
                            format!("current · {}", project.path)
                        } else {
                            project.path.clone()
                        },
                        label: project.name.clone(),
                        action: Action::Project(project),
                    })
                    .collect();
                ("Projects".to_string(), items)
            }
            PickerKind::Agents => ("Agents".to_string(), self.agent_items()),
            PickerKind::Learnings => (
                format!("Learned in {}", self.project.name),
                self.learning_items(),
            ),
            // Built by `open_learning_actions`, which knows the lesson.
            PickerKind::LearningActions => return,
            PickerKind::Settings => ("Settings".to_string(), self.settings_items()),
            PickerKind::NextAgent => (
                "Agent for the next conversation".to_string(),
                self.next_agent_items(),
            ),
            PickerKind::NextModel => (
                "Model for the next conversation".to_string(),
                self.next_model_items(),
            ),
            PickerKind::History => {
                // Newest first.
                let items = self
                    .history
                    .iter()
                    .rev()
                    .map(|entry| Item {
                        label: entry.replace('\n', " ⏎ "),
                        detail: String::new(),
                        action: Action::Recall(entry.clone()),
                    })
                    .collect();
                ("History · type to search".to_string(), items)
            }
            PickerKind::Plans => ("Plans · Enter to open".to_string(), self.plan_items()),
            // Built with its prepared merge or pull request, never rebuilt.
            PickerKind::Delivery | PickerKind::Choices => return,
            PickerKind::Deviation => {
                let summary = self
                    .pending_deviation()
                    .map(|deviation| deviation.summary.clone())
                    .unwrap_or_else(|| "No deviation is waiting on you".into());
                (format!("Plan paused · {summary}"), deviation_items())
            }
            PickerKind::Question => {
                let question = self.question().cloned();
                let prompt = question
                    .as_ref()
                    .map(|question| question.id.clone())
                    .unwrap_or_default();
                let multiple = question
                    .as_ref()
                    .is_some_and(|question| question.multi_select);
                let recommended = question
                    .as_ref()
                    .and_then(|question| question.recommended.clone());
                let mut items: Vec<Item> = question
                    .iter()
                    .flat_map(|question| question.options.clone())
                    .map(|option| {
                        let mark = if recommended.as_ref() == Some(&option) {
                            " (recommended)"
                        } else {
                            ""
                        };
                        if multiple {
                            let tick = brand::mark_glyph(if checked.contains(&option) {
                                brand::Mark::Ticked
                            } else {
                                brand::Mark::Unticked
                            });
                            Item {
                                label: format!("{tick} {option}{mark}"),
                                detail: String::new(),
                                action: Action::Toggle(option),
                            }
                        } else {
                            Item {
                                label: format!("{option}{mark}"),
                                detail: String::new(),
                                action: Action::Answer {
                                    prompt: prompt.clone(),
                                    text: option,
                                },
                            }
                        }
                    })
                    .collect();
                if multiple {
                    items.push(Item {
                        label: match checked.len() {
                            0 => "Send · tick options with Space first".into(),
                            1 => "Send 1 chosen option".into(),
                            count => format!("Send {count} chosen options"),
                        },
                        detail: String::new(),
                        action: Action::SendChosen(prompt),
                    });
                }
                if question
                    .as_ref()
                    .is_none_or(|question| question.allow_other != Some(false))
                {
                    items.push(Item {
                        label: "Type a different answer…".into(),
                        detail: String::new(),
                        action: Action::TypeAnswer,
                    });
                }
                let stopped = question
                    .as_ref()
                    .is_some_and(|question| self.ended_on(question).is_some());
                (
                    question
                        .map(|question| {
                            let mut title = if question.multi_select {
                                format!("{} · Space ticks, Enter sends", question.question)
                            } else {
                                question.question
                            };
                            // Why the answer matters, beneath the question.
                            for line in question.rationale.into_iter().chain(
                                question.why_ask.map(|why| format!("Why ask: {why}")),
                            ) {
                                title.push('\n');
                                title.push_str(&line);
                            }
                            if stopped {
                                title.push_str(
                                    "\nThe agent stopped first · your answer continues the conversation",
                                );
                            }
                            title
                        })
                        .unwrap_or_else(|| "Question".into()),
                    items,
                )
            }
        };
        // A fresh question starts on the recommended option.
        let selected = if kind == PickerKind::Question && !rebuilding {
            items
                .iter()
                .position(|item| item.label.ends_with(" (recommended)"))
                .unwrap_or(0)
        } else {
            selected
        };
        let mut picker = Picker {
            kind,
            title,
            items,
            filter,
            selected: 0,
            subject,
            checked,
        };
        picker.selected = selected.min(picker.shown().len().saturating_sub(1));
        self.picker = Some(picker);
    }

    fn plan_items(&mut self) -> Vec<Item> {
        let plans = match self.request(Request::Plans {
            project_path: self.project.path.clone(),
        }) {
            Some(Response::Plans { plans }) => plans,
            _ => Vec::new(),
        };
        plans.iter().map(plan_item).collect()
    }
}

/// Steps for the planning question limit.
const QUESTION_CAPS: [u32; 6] = [0, 3, 5, 8, 10, 12];

/// A plan as a `/plans` row: its title, then status, revision and when it
/// last changed.
pub fn plan_item(plan: &protocol::PlanSummary) -> Item {
    let status = if plan.needs_you {
        "needs you".to_string()
    } else {
        plan.status.clone()
    };
    let updated = plan
        .updated_at
        .get(..16)
        .unwrap_or(&plan.updated_at)
        .replace('T', " ");
    Item {
        label: plan.title.clone(),
        detail: format!(
            "{status} · r{} · {updated} · {}",
            plan.revision.unwrap_or_default(),
            short(&plan.id)
        ),
        action: Action::OpenPlan(plan.id.clone()),
    }
}

fn deviation_items() -> Vec<Item> {
    vec![
        Item {
            label: "Accept and amend the plan".into(),
            detail: "adds it to the plan as a new revision; work resumes".into(),
            action: Action::ResolveDeviation("accept"),
        },
        Item {
            label: "Redo".into(),
            detail: "the agent returns to the plan as written".into(),
            action: Action::ResolveDeviation("redo"),
        },
        Item {
            label: "Re-plan".into(),
            detail: "the planner revises what is left; you approve again".into(),
            action: Action::ResolveDeviation("replan"),
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_in_a_picker_narrows_and_ranks_its_rows() {
        let item = |label: &str, detail: &str| Item {
            label: label.into(),
            detail: detail.into(),
            action: Action::TypeAnswer,
        };
        let mut picker = Picker {
            kind: PickerKind::Sessions,
            title: String::new(),
            items: vec![
                item("Fix login redirect", "web"),
                item("Refactor billing", "api"),
                item("Update docs", "web"),
            ],
            filter: String::new(),
            selected: 0,
            subject: None,
            checked: Vec::new(),
        };
        assert_eq!(picker.shown(), [0, 1, 2]);
        picker.filter = "bill".into();
        assert_eq!(picker.shown(), [1]);
        // Labels outrank details.
        picker.filter = "web".into();
        assert_eq!(picker.shown(), [0, 2]);
        picker.step(true);
        assert_eq!(picker.chosen().unwrap().label, "Update docs");
        picker.step(true);
        assert_eq!(picker.selected, 1, "stops at the last match");
    }

    #[test]
    fn plan_rows_show_status_revision_and_when_they_changed() {
        let row = plan_item(&protocol::PlanSummary {
            id: "0123456789abcdef".into(),
            title: "Add CSV export".into(),
            status: "running".into(),
            revision: Some(3),
            updated_at: "2026-10-28T09:15:42Z".into(),
            needs_you: true,
        });
        assert_eq!(row.label, "Add CSV export");
        assert!(
            row.detail.starts_with("needs you · r3 · 2026-10-28 09:15"),
            "{}",
            row.detail
        );
        assert!(matches!(row.action, Action::OpenPlan(ref id) if id == "0123456789abcdef"));
    }

    #[test]
    fn learning_rows_name_why_a_lesson_needs_a_look() {
        let mut learning: Learning = serde_json::from_str(
            r#"{"id":"a","title":"Checks","content":"Run the checks.","status":"active","kind":"preference","uses":3,"managed":true,"updatedAt":""}"#,
        )
        .unwrap();
        assert!(
            learning.attention.is_none()
                && learning.misses.is_none()
                && learning.enforced.is_none()
        );
        assert_eq!(learning_detail(&learning), "active · used 3 times");
        learning.attention = Some("agents keep missing this".into());
        assert_eq!(
            learning_detail(&learning),
            "active · used 3 times · agents keep missing this"
        );
        learning.attention = None;
        learning.status = "archived".into();
        learning.enforced = Some("pnpm lint:paths".into());
        assert_eq!(
            learning_detail(&learning),
            "archived · used 3 times · enforced by pnpm lint:paths"
        );
    }
}

fn review_captures_label(enabled: bool, preview: bool) -> &'static str {
    match (enabled, preview) {
        (false, _) => "off · no screenshots after work finishes",
        (true, true) => "on · before/after shots from the preview, shown in the app",
        (true, false) => "on · save a preview command in the app to start",
    }
}
