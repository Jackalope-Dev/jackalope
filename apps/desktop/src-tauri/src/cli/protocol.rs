//! The protocol between the `jackalope` command and the host that owns the
//! profile, plus the blocking client both ends use to speak it.
//!
//! Compiled directly into the desktop binary and the CLI binary from this one
//! file, so the two can never drift. The CLI deliberately does not link
//! `jackalope_lib`, which would pull in the whole Tauri graph, so everything
//! here stays on `std` plus `serde`.

// Compiled into both binaries, each of which uses a different subset.
#![allow(dead_code)]

use serde::{Deserialize, Serialize};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

#[path = "profile.rs"]
pub mod profile;
pub use profile::ProfilePaths;
#[path = "project_settings.rs"]
pub mod project_settings;
pub use project_settings::{ProjectSettingsPatch, WorkspaceMode};

/// An enum sent as one of a fixed set of strings. A string this build does not
/// know is kept as `Unknown` and sent back unchanged, so a newer peer's value
/// survives a round trip through an older one.
macro_rules! wire_enum {
    (
        $(#[$meta:meta])*
        pub enum $name:ident {
            $($(#[$doc:meta])* $variant:ident = $text:literal,)+
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$doc])* $variant,)+
            Unknown(String),
        }

        impl $name {
            pub fn as_str(&self) -> &str {
                match self {
                    $(Self::$variant => $text,)+
                    Self::Unknown(text) => text,
                }
            }
        }

        impl From<&str> for $name {
            fn from(text: &str) -> Self {
                match text {
                    $($text => Self::$variant,)+
                    other => Self::Unknown(other.to_string()),
                }
            }
        }

        impl std::fmt::Display for $name {
            fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(self.as_str())
            }
        }

        impl Serialize for $name {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_str(self.as_str())
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                Ok(Self::from(String::deserialize(deserializer)?.as_str()))
            }
        }
    };
}

/// Bumped when a request or response shape changes incompatibly. A client that
/// finds a different version refuses to attach rather than guessing.
pub const VERSION: u32 = 1;

/// Matches `identifier` in tauri.conf.json. The lib asserts they agree so this
/// cannot drift; the CLI needs it without loading Tauri's config.
pub const IDENTIFIER: &str = "dev.jackalope.desktop";

/// Written by the host inside its profile at `preferences/host.json`. It is the
/// single rendezvous point: the CLI reads it to attach, and a second app launch
/// reads it to promote the running host instead of starting a rival process.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Handshake {
    pub version: u32,
    pub pid: u32,
    /// Unix domain socket path, or a Windows named pipe name.
    pub endpoint: String,
    /// Whether the host currently shows a window.
    pub windowed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "request", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Request {
    /// Liveness probe. A handshake file can outlive its host, so clients
    /// confirm someone is actually listening before trusting it.
    Ping,
    /// Raise the host's window, building it first when the host is headless.
    ShowWindow,
    /// Every project the workspace knows about.
    Projects,
    /// The project for a repository, registering it when it is new.
    EnsureProject { path: String },
    /// Open conversations, newest first.
    Sessions,
    /// Begin a conversation in a repository and send its first message. With
    /// no agent, routing picks one.
    StartSession {
        project_path: String,
        text: String,
        #[serde(default)]
        agent: Option<String>,
        /// A model for the agent; absent uses the agent's default. Omitted
        /// when unset so hosts that predate it still accept the request.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
    },
    /// Add a message to a conversation.
    Send {
        session_id: String,
        text: String,
        /// The draft revision this message was typed in, so sending clears
        /// the shared draft. Sent only when known; older hosts refuse it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        draft_revision: Option<u64>,
    },
    /// Save the text being typed in a conversation, shared with the app, when
    /// `revision` is still the saved one.
    Draft {
        session_id: String,
        text: String,
        revision: u64,
    },
    /// A conversation and the state of its current work.
    SessionDetail { session_id: String },
    SessionAction {
        session_id: String,
        action: SessionCommand,
        /// The message a `cancel-message` takes back. Sent only then, since
        /// older hosts refuse fields they do not know.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message_id: Option<String>,
    },
    /// Answer a question an agent asked.
    Answer {
        run_id: String,
        prompt_id: String,
        text: String,
    },
    /// Stop the work a conversation is running.
    Stop { run_id: String },
    /// Waits until work changes, then returns. Clients use a second connection
    /// for this so it never blocks their other requests.
    Watch { since: u64 },
    /// Which agents are ready and which one routes by default. Probing sign-in
    /// can take seconds, so clients ask on a connection of their own.
    Overview,
    /// A repository's commit authorship settings.
    CommitPolicy { project_path: String },
    SetCommitAttribution {
        project_path: String,
        attribution: Attribution,
    },
    /// Open the app's Changes page on a checkout (the project or a worktree).
    ShowChanges { path: String },
    /// Set a project's theme accent (`#rrggbb`) in the app and every terminal.
    SetAccent { project_id: String, accent: String },
    /// Change a project's agent-approval or workspace setting in the app and
    /// every terminal. Omitted fields keep their current values. Answers with
    /// `Response::Project` carrying the saved settings.
    SetProjectSettings {
        project_id: String,
        /// Approve routine agent requests without asking.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        auto_approve: Option<bool>,
        /// `worktree`, `branch`, `current` or `ask`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        workspace_mode: Option<String>,
        /// Reflect on work in the background and keep learned lessons tidy.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        learn_automatically: Option<bool>,
        /// Reported tool calls between background reflections (10–1000).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        learning_cadence: Option<u32>,
        /// Include this project's learned lessons in account lesson sync.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        sync_lessons: Option<bool>,
        /// Also reflect with the default agent, spending its account's quota.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent_reflection: Option<bool>,
        /// Mirror active learned lessons into AGENTS.md and a Claude Code skill.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        export_lessons: Option<bool>,
        /// Most questions a planning interview may ask (0–12).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        question_cap: Option<u32>,
        /// Plan with this agent instead of the task's; empty plans with the
        /// task's agent.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        planner_agent: Option<String>,
        /// Capture before/after review screenshots from the preview command
        /// when work with changes finishes. Older hosts ignore it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        review_captures: Option<bool>,
    },
    /// Extract learnings from a conversation's history (up to the previous /learn,
    /// if present) and save them to project context.
    SessionLearn { session_id: String },
    /// Rewrite a draft into a deeper version of the same task with a helper
    /// agent. Nothing is sent. Answers with `Response::Sharpened`.
    Sharpen {
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        project_id: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        project_name: Option<String>,
    },
    /// A project's learned lessons, archived ones included. Answers with
    /// `Response::Learnings`.
    Learnings { project_id: String },
    /// One learned lesson and its recent history. Answers with
    /// `Response::Learning`.
    Learning {
        project_id: String,
        entry_id: String,
    },
    /// Archive or restore a learned lesson. Answers with `Response::Learning`.
    SetLearningArchived {
        project_id: String,
        entry_id: String,
        archived: bool,
    },
    /// Account quota windows, as the app's status bar shows them.
    Usage,
    /// Prepares a merge of a paused conversation's latest attempt into the
    /// project's target branch, as the app's merge review does. Nothing
    /// changes in the project until `MergeApply`.
    MergePrepare {
        session_id: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        message: Option<String>,
    },
    /// Applies a prepared merge; `cleanup` removes the merged worktree after.
    MergeApply { plan_id: String, cleanup: bool },
    /// Starts plan mode: a read-only interview that ends in a plan to approve.
    /// Answers with `Response::Plan`.
    PlanStart {
        project_path: String,
        goal: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent: Option<String>,
    },
    /// A project's plans, newest first. Answers with `Response::Plans`.
    Plans { project_path: String },
    /// One plan, reading any finished planning turn first. Answers with
    /// `Response::Plan`.
    PlanDetail { plan_id: String },
    /// Acts on a plan: `keep` and `replan` take comments in `text`; `approve`
    /// takes the shape (`single`, `subtasks` or `swarm`) in `text` with the
    /// exact `revision` and `hash` shown; `save` takes Markdown in `text` and
    /// the `revision` it was edited from; `export` takes an optional path;
    /// `accept`, `redo` and `replan-deviation` take a deviation ID in `text`;
    /// `rounds` takes `pause`, `resume`, `stop` or `approve` in `text`.
    PlanAction {
        plan_id: String,
        action: PlanCommand,
        #[serde(default, skip_serializing_if = "String::is_empty")]
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        revision: Option<u32>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        hash: Option<String>,
    },
    /// Commits a conversation's remaining changes with the project's commit
    /// settings, pushes its branch and opens a pull request through the
    /// person's GitHub CLI, as the app's Create pull request does.
    PullRequest {
        session_id: String,
        title: String,
        body: String,
        draft: bool,
    },
    /// A project's persistent agent browser. `open` opens it in a window to
    /// sign in (at `url` when given), creating it on first use; `done` closes
    /// that window. Answers with `Response::BrowserProfile`.
    BrowserProfile {
        project_id: String,
        #[serde(default, skip_serializing_if = "BrowserCommand::is_status")]
        action: BrowserCommand,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        url: Option<String>,
    },
    /// The conversation's computer: its bot's, or the one its task was given.
    /// Answers with `Response::Computer`.
    Computer {
        session_id: String,
        #[serde(default, skip_serializing_if = "ComputerCommand::is_status")]
        action: ComputerCommand,
    },
    /// The code host a conversation's work would be delivered to, so a pull
    /// request is named as that host names it. Answers with `Response::CodeHost`;
    /// older hosts refuse it, and clients then keep GitHub's words.
    CodeHost { session_id: String },
    /// What the conversation has used: context, tokens and estimated cost.
    /// Answers with `Response::Context`. Older hosts refuse this request and
    /// the ones after it, and clients say the app needs updating.
    Context { session_id: String },
    /// Gives the conversation a new title.
    Rename { session_id: String, title: String },
    /// The turns of a conversation that can be rewound to, and the rewind that
    /// can still be undone. Answers with `Response::RewindTurns`.
    RewindTurns { session_id: String },
    /// Rewinds the conversation to the turn `run_id` ran, as "Edit from here"
    /// does in the app. `latest_run_id` is the newest attempt the person saw,
    /// so newer work refuses the rewind. Answers with `Response::Rewound`.
    Rewind {
        session_id: String,
        run_id: String,
        latest_run_id: String,
    },
    /// Undoes the rewind kept on attempt `run_id`.
    UndoRewind { session_id: String, run_id: String },
    /// The project's tool connections, skills and standing permission rules.
    /// Answers with `Response::Capabilities`.
    Capabilities { project_id: String },
    /// Saves the image or text file at `path` as a prompt attachment of the
    /// project, as pasting it in the app does. Answers with `Response::Attached`.
    Attach { project_path: String, path: String },
    /// Raises the window on one of the app's pages, such as `feedback`.
    OpenPage { page: String },
}

impl Request {
    /// Whether sending this twice is harmless, so a client may retry it after
    /// a dropped connection.
    pub fn is_idempotent(&self) -> bool {
        match self {
            Self::Ping
            | Self::Projects
            | Self::EnsureProject { .. }
            | Self::Sessions
            | Self::SessionDetail { .. }
            | Self::Watch { .. }
            | Self::Overview
            | Self::CommitPolicy { .. }
            | Self::ShowWindow
            | Self::ShowChanges { .. }
            | Self::SetAccent { .. }
            | Self::SetProjectSettings { .. }
            | Self::Learnings { .. }
            | Self::Learning { .. }
            | Self::SetLearningArchived { .. }
            | Self::CodeHost { .. }
            | Self::Context { .. }
            | Self::Rename { .. }
            | Self::RewindTurns { .. }
            | Self::Capabilities { .. }
            | Self::OpenPage { .. } => true,
            Self::StartSession { .. }
            | Self::Send { .. }
            | Self::Draft { .. }
            | Self::SessionAction { .. }
            | Self::Answer { .. }
            | Self::Stop { .. }
            | Self::SetCommitAttribution { .. }
            | Self::SessionLearn { .. }
            | Self::Sharpen { .. }
            | Self::Usage
            | Self::MergePrepare { .. }
            | Self::MergeApply { .. }
            | Self::PlanStart { .. }
            | Self::Plans { .. }
            | Self::PlanDetail { .. }
            | Self::PlanAction { .. }
            | Self::PullRequest { .. }
            | Self::BrowserProfile { .. }
            | Self::Computer { .. }
            | Self::Rewind { .. }
            | Self::UndoRewind { .. }
            | Self::Attach { .. } => false,
        }
    }
}

/// A bot or task computer as a terminal shows it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ComputerView {
    pub name: String,
    /// The provider id, such as local-docker or agent37.
    pub provider: String,
    /// The provider's name as people see it. Absent from older apps.
    #[serde(default)]
    pub provider_label: Option<String>,
    /// not-created, stopped, running, starting or unavailable.
    pub state: String,
    pub phase: Option<String>,
    pub error: Option<String>,
    /// Idle time and when it stops, or that it is in use. Absent from older apps.
    #[serde(default)]
    pub usage: Option<String>,
    /// Stopped by the idle stop.
    #[serde(default)]
    pub stopped_idle: bool,
}

/// A persistent agent browser profile as a terminal shows it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowserProfileView {
    pub name: String,
    /// Domains holding cookies when the profile last closed.
    pub sites: Vec<String>,
    pub size_bytes: u64,
    pub last_used_at: Option<String>,
    /// What holds the profile now, if anything.
    pub in_use: Option<String>,
    /// Whether its sign-in window is open.
    pub window_open: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub id: String,
    pub name: String,
    pub path: String,
    /// The project's theme accent as `#rrggbb`, when the app has one for it.
    #[serde(default)]
    pub accent: Option<String>,
    /// Absent from older hosts, which mean the defaults.
    #[serde(flatten)]
    pub settings: ProjectSettingsPatch,
    /// The project's saved check, as the app mirrors it. Absent when none is
    /// saved or from older hosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verify_command: Option<String>,
    /// Whether finished work runs the saved check automatically. Absent from
    /// older hosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub auto_verify: Option<bool>,
    /// Most questions a planning interview asks. Absent from older hosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub question_cap: Option<u32>,
    /// The agent plans use instead of the task's. Absent when plans use the
    /// task's agent or from older hosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub planner_agent: Option<String>,
    /// The project's preview command. Absent when none is saved or from older
    /// hosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview_command: Option<String>,
}

/// A lesson Jackalope learned for a project.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Learning {
    pub id: String,
    pub title: String,
    pub content: String,
    /// `probation`, `active` or `archived`.
    pub status: String,
    /// `preference`, `correction`, `clarification`, `verification` and so on.
    pub kind: String,
    /// Distinct tasks the lesson was supplied to.
    pub uses: u64,
    /// Whether Jackalope may still change it; false once someone edited it.
    pub managed: bool,
    pub updated_at: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub archived_reason: Option<String>,
    /// Times the person restated it after it was supplied. Absent from older
    /// hosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub misses: Option<u64>,
    /// Why it needs a look: agents keep missing it, or it names something the
    /// project no longer has. Absent from older hosts and when nothing is wrong.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attention: Option<String>,
    /// The command or file a repository check enforces it with. Absent from
    /// older hosts and when no accepted task made it a check.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enforced: Option<String>,
}

/// One change in a learned lesson's history.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LearningEvent {
    pub at: String,
    /// `born`, `merged`, `patched`, `retired`, `promoted`, `archived`,
    /// `restored`, `edited`, `deleted`, `curated`, `missed`, `contradicted`,
    /// `stale`, `enforced`, `unenforced`, `unreported`, `ruled` or `unruled`.
    pub action: String,
    pub reason: String,
    /// Redacted excerpts of what prompted the change.
    #[serde(default)]
    pub evidence: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub id: String,
    pub title: String,
    pub project_id: String,
    pub paused: bool,
    /// Messages waiting to be sent to an agent.
    pub pending: usize,
    pub error: Option<String>,
    pub updated_at: String,
    /// The latest run's status, so a list can show which conversations are
    /// working. Absent from older hosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<RunStatus>,
    /// Whether an agent is waiting on an answer. Absent from older hosts.
    #[serde(default)]
    pub asking: bool,
    /// The latest run's agent and the step it is on, for the board. Absent
    /// from older hosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<String>,
    /// The branch the latest run works on, for the board. Absent when it has
    /// none or from older hosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
}

/// What a conversation has used so far, as `/context` shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContextView {
    /// Tokens in the latest turn's context, when the agent reports it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub used: Option<u64>,
    /// The model's context window, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub window: Option<u64>,
    /// Tokens across every turn of the conversation.
    #[serde(default)]
    pub input: u64,
    #[serde(default)]
    pub output: u64,
    #[serde(default)]
    pub cache_read: u64,
    #[serde(default)]
    pub cache_write: u64,
    /// Estimated cost in US dollars, when every turn that reported usage
    /// carried one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    /// Turns counted, and whether any of them reported no usage.
    #[serde(default)]
    pub turns: u32,
    #[serde(default)]
    pub unreported: bool,
}

/// A turn a conversation can be rewound to.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RewindTurn {
    pub run_id: String,
    /// The newest attempt when this was read; sent back with the rewind.
    pub latest_run_id: String,
    /// The turn's position among the turns in effect, from 1.
    pub turn: u32,
    /// Turns the rewind would undo: this one and every later one.
    pub undone: u32,
    /// The person's own messages that started the turn.
    pub prompt: String,
}

/// One row of `/mcp`, `/skills` or `/permissions`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CapabilityRow {
    pub name: String,
    #[serde(default)]
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Message {
    /// `you` or `agent`. An agent message carries the output of the work the
    /// preceding messages started.
    pub role: String,
    pub text: String,
    /// Whether this message has been dispatched to an agent yet.
    pub sent: bool,
    /// For an agent message, which attempt produced it when the work was
    /// retried; absent when there was only one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attempt: Option<u32>,
    /// Your message's id, so a queued one can be taken back. Older hosts omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Question {
    pub id: String,
    pub run_id: String,
    pub question: String,
    pub options: Vec<String>,
    /// A short label above the question. Absent from older hosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header: Option<String>,
    /// The option the agent recommends.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recommended: Option<String>,
    /// Several options may be chosen; the answer is a JSON array.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub multi_select: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rationale: Option<String>,
    /// Why checking the code cannot answer it; plan questions carry one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why_ask: Option<String>,
    /// `false` when only the options are valid answers, as for a permission
    /// request. Absent from older hosts, which accepted any answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub allow_other: Option<bool>,
}

/// A plan as a terminal shows it.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanView {
    pub id: String,
    pub title: String,
    /// `planning`, `draft`, `approved`, `running` or `done`.
    pub status: String,
    pub planning: bool,
    pub error: Option<String>,
    pub revision: Option<u32>,
    pub hash: Option<String>,
    pub markdown: Option<String>,
    /// The shape approval defaults to and the planner's reason for it.
    pub shape: String,
    pub shape_reason: String,
    pub workers: u32,
    pub swarm_connected: bool,
    pub assumptions: Vec<String>,
    pub tasks: Vec<PlanTask>,
    pub criteria: Vec<PlanCriterion>,
    pub questions: Vec<Question>,
    pub deviations: Vec<PlanDeviation>,
    /// Sections changed from the previous revision.
    pub changed: Vec<String>,
    /// A one-line summary of running work, when it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub progress: Option<String>,
    /// The plan runs as a swarm in rounds. Absent from older hosts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub swarm: bool,
    /// How approval would verify the work: `project`, `criteria` or `review`
    /// (no automatic check). Absent from older hosts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verification: Option<String>,
    /// The check approval would use, when there is one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<String>,
    /// Titles of a swarm's proposed next round while it waits for approval.
    /// Absent when nothing waits and from older hosts.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub next_round: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanTask {
    pub key: String,
    pub title: String,
    pub depends_on: Vec<String>,
    pub parallel: bool,
    pub covers: Vec<String>,
    /// Progress once running: `waiting`, `running`, `checked`,
    /// `needs-attention`, `merged`; or `done` when a re-plan kept it.
    pub state: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanCriterion {
    pub id: String,
    pub verify: String,
    pub text: String,
    /// `unassessed`, `agent-claimed`, `check-passed`, `check-failed` or
    /// `human-accepted`.
    pub state: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanDeviation {
    pub id: String,
    pub kind: String,
    pub summary: String,
    pub status: String,
    /// The amendment the agent proposed. Absent from older hosts.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub amendment: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanSummary {
    pub id: String,
    pub title: String,
    pub status: String,
    pub revision: Option<u32>,
    pub updated_at: String,
    /// A deviation waits on the person. Absent from older hosts.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub needs_you: bool,
}

/// What the terminal needs to render a conversation: the exchange, the work
/// currently running, and why Jackalope chose the agent it did.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionView {
    pub id: String,
    pub title: String,
    pub paused: bool,
    pub error: Option<String>,
    pub messages: Vec<Message>,
    pub run_id: Option<String>,
    pub status: Option<RunStatus>,
    pub agent: Option<String>,
    pub account: Option<String>,
    pub model: Option<String>,
    /// Why routing picked this agent, when it chose one.
    pub routing: Option<String>,
    /// The step work is on, such as preparing a workspace or starting an agent.
    pub step: Option<String>,
    pub step_detail: Option<String>,
    pub attempt: Option<u32>,
    pub workspace: Option<String>,
    pub branch: Option<String>,
    /// The agent's output so far.
    pub result: String,
    /// The newest steps the agent took, such as tool calls and narration,
    /// oldest first. Older hosts omit it.
    #[serde(default)]
    pub activity: Vec<String>,
    pub questions: Vec<Question>,
    /// Text the agent is writing right now, before its message completes.
    /// Empty when nothing is streaming or the host is older.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub partial: String,
    /// Review screenshots of the latest attempt, viewable in the app. Absent
    /// when there are none or the host is older.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub review_screenshots: Option<u32>,
    /// The latest attempt is merged. Older hosts omit it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub merged: bool,
    /// The message being typed, shared with the app, and its revision.
    /// Older hosts omit both.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub draft: String,
    #[serde(default)]
    pub draft_revision: u64,
    /// What the latest run has done so far, for its run card. Older hosts
    /// omit it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<RunSummary>,
}

/// The latest run in figures the host recorded: its stages, the steps it took
/// and its check. Counts come from the run's recorded activity, which keeps
/// only its newest entries; `trimmed` says older ones were dropped.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunSummary {
    /// Stages in the order they ran.
    #[serde(default)]
    pub stages: Vec<RunStage>,
    /// How long the run took, once it ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub reads: usize,
    #[serde(default)]
    pub searches: usize,
    #[serde(default)]
    pub commands: usize,
    /// Tool calls and commands that reported failure.
    #[serde(default)]
    pub failures: usize,
    #[serde(default)]
    pub trimmed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub check: Option<RunCheck>,
    /// The newest steps, oldest first, each with its kind.
    #[serde(default)]
    pub steps: Vec<RunStep>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStage {
    /// `route`, `prepare`, `work` or `check`.
    pub name: String,
    /// Absent while the stage runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub duration_ms: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunCheck {
    pub command: String,
    pub passed: bool,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RunStep {
    /// `read`, `edit`, `search`, `command`, `check`, `failure` or `note`.
    pub kind: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentStatus {
    pub id: String,
    pub name: String,
    pub state: AgentState,
    pub account: String,
    pub detail: String,
    /// Models configured for this agent in the app; empty when none are listed.
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub default_model: String,
}

/// One account's quota, as last observed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageAccount {
    pub agent: String,
    pub account: String,
    /// The capacity reader's status, such as `available` or `unavailable`.
    pub status: String,
    pub detail: String,
    pub observed_at: Option<String>,
    pub windows: Vec<UsageWindow>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageWindow {
    pub name: String,
    pub used_percent: Option<f64>,
    /// Unix seconds.
    pub resets_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "response", rename_all = "kebab-case")]
pub enum Response {
    Ok,
    Error {
        message: String,
    },
    Projects {
        projects: Vec<Project>,
    },
    Project {
        project: Project,
    },
    Sessions {
        sessions: Vec<SessionSummary>,
    },
    Session {
        revision: u64,
        // Boxed: far larger than every other response.
        session: Box<SessionView>,
    },
    Started {
        session_id: String,
    },
    /// A draft was saved as this revision.
    Draft {
        revision: u64,
    },
    /// Work changed; the client re-reads what it is showing.
    Changed {
        revision: u64,
    },
    Overview {
        agents: Vec<AgentStatus>,
        default_agent: String,
    },
    CommitPolicy {
        attribution: Attribution,
        name: String,
        email: String,
    },
    /// Result of extracting and saving learnings from a session.
    Learned {
        count: usize,
        lessons: Vec<String>,
        message: String,
    },
    /// A sharpened draft for the person to edit.
    Sharpened {
        text: String,
    },
    Usage {
        accounts: Vec<UsageAccount>,
    },
    Learnings {
        learnings: Vec<Learning>,
    },
    Learning {
        learning: Learning,
        history: Vec<LearningEvent>,
    },
    Merge {
        plan: MergePlan,
    },
    Plans {
        plans: Vec<PlanSummary>,
    },
    Plan {
        // Boxed: carries the plan document.
        plan: Box<PlanView>,
    },
    /// Where `export` wrote the plan, relative to the project.
    Exported {
        path: String,
    },
    PullRequest {
        url: String,
    },
    /// `github`, `gitlab` or `bitbucket`. A remote on a host Jackalope does not
    /// recognize is delivered through the GitHub CLI, so it reads `github`.
    CodeHost {
        kind: String,
    },
    /// Absent `profile` means the project has no browser profile yet.
    BrowserProfile {
        profile: Option<BrowserProfileView>,
    },
    /// Absent `computer` means the conversation has no computer.
    Computer {
        computer: Option<ComputerView>,
    },
    Context {
        context: ContextView,
    },
    /// `undo` is the attempt holding a rewind that can still be undone.
    RewindTurns {
        turns: Vec<RewindTurn>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        undo: Option<String>,
    },
    /// The rewound turn's prompt, to edit and send again.
    Rewound {
        prompt: String,
    },
    Capabilities {
        #[serde(default)]
        connections: Vec<CapabilityRow>,
        #[serde(default)]
        skills: Vec<CapabilityRow>,
        /// Standing rules that let matching commands run without asking.
        #[serde(default)]
        rules: Vec<String>,
    },
    /// Where the attachment was saved.
    Attached {
        path: String,
    },
}

/// What a code host calls a change request: GitLab's merge request, otherwise
/// a pull request.
pub fn change_request(kind: Option<&str>) -> &'static str {
    if kind == Some("gitlab") {
        "merge request"
    } else {
        "pull request"
    }
}

/// A prepared or applied merge, as a terminal shows it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MergePlan {
    pub id: String,
    /// `ready`, `conflicted`, `applying` or `applied`.
    pub status: String,
    pub target_branch: String,
    pub files: Vec<String>,
    pub conflicts: Vec<String>,
    pub commit_message: String,
    /// Whether the project's commit settings remove the worktree after a merge.
    pub cleanup: bool,
    /// Worktrees that could not be removed after the merge, with the reason.
    #[serde(default)]
    pub cleanup_errors: Vec<String>,
}

impl Response {
    pub fn error(message: impl Into<String>) -> Self {
        Self::Error {
            message: message.into(),
        }
    }
}

wire_enum! {
    /// A task run's status, saved and sent as its lowercase name.
    pub enum RunStatus {
        Starting = "starting",
        Running = "running",
        Stopping = "stopping",
        Stopped = "stopped",
        Interrupted = "interrupted",
        Failed = "failed",
        /// The agent finished; its result waits for review.
        Review = "review",
        Reviewed = "reviewed",
    }
}

impl RunStatus {
    /// The agent process exists or is being started or stopped.
    pub fn is_active(&self) -> bool {
        matches!(self, Self::Starting | Self::Running | Self::Stopping)
    }

    /// Active and not being stopped, so the agent can still act.
    pub fn is_running(&self) -> bool {
        matches!(self, Self::Starting | Self::Running)
    }

    /// Active, or interrupted with its process ownership unresolved, so it
    /// still holds its workspace.
    pub fn is_live(&self) -> bool {
        self.is_active() || *self == Self::Interrupted
    }

    /// The agent finished with a result.
    pub fn is_done(&self) -> bool {
        matches!(self, Self::Review | Self::Reviewed)
    }

    /// Ended for good: a result, a failure or a stop.
    pub fn is_terminal(&self) -> bool {
        self.is_done() || matches!(self, Self::Failed | Self::Stopped)
    }

    /// Ended without a result, so a retry makes sense.
    pub fn is_retryable(&self) -> bool {
        matches!(self, Self::Failed | Self::Stopped | Self::Interrupted)
    }

    /// Someone or something stopped the work before it finished.
    pub fn is_stopped(&self) -> bool {
        matches!(self, Self::Stopped | Self::Interrupted)
    }
}

impl Default for RunStatus {
    fn default() -> Self {
        Self::Unknown(String::new())
    }
}

wire_enum! {
    /// What a conversation is asked to do.
    pub enum SessionCommand {
        Pause = "pause",
        Resume = "resume",
        Finish = "finish",
        Retry = "retry",
        /// Take back the queued message named by `message_id`.
        CancelMessage = "cancel-message",
    }
}

wire_enum! {
    /// What a plan is asked to do; see `Request::PlanAction`.
    pub enum PlanCommand {
        Keep = "keep",
        Replan = "replan",
        Approve = "approve",
        Save = "save",
        Export = "export",
        Accept = "accept",
        Redo = "redo",
        ReplanDeviation = "replan-deviation",
        Rounds = "rounds",
    }
}

wire_enum! {
    /// What happens to a project's agent browser; `Status` only reads it.
    pub enum BrowserCommand {
        Status = "",
        Open = "open",
        Done = "done",
    }
}

impl Default for BrowserCommand {
    fn default() -> Self {
        Self::Status
    }
}

impl BrowserCommand {
    pub fn is_status(&self) -> bool {
        *self == Self::Status
    }
}

wire_enum! {
    /// What happens to a conversation's computer; `Status` only reads it.
    pub enum ComputerCommand {
        Status = "",
        Start = "start",
        Stop = "stop",
    }
}

impl Default for ComputerCommand {
    fn default() -> Self {
        Self::Status
    }
}

impl ComputerCommand {
    pub fn is_status(&self) -> bool {
        *self == Self::Status
    }
}

wire_enum! {
    /// Whether an agent can take work.
    pub enum AgentState {
        Ready = "ready",
        /// Installed, and its sign-in check found no signed-in account.
        SignIn = "sign-in",
        /// Installed; its sign-in cannot be checked ahead of a task.
        Installed = "installed",
        Missing = "missing",
        Disabled = "disabled",
    }
}

impl AgentState {
    /// Installed and not turned off, so work can be routed to it.
    pub fn is_usable(&self) -> bool {
        matches!(self, Self::Ready | Self::Installed | Self::SignIn)
    }
}

wire_enum! {
    /// Who commits are attributed to in a repository.
    pub enum Attribution {
        Agent = "agent",
        CoAuthor = "coAuthor",
        User = "user",
    }
}

impl Default for Attribution {
    fn default() -> Self {
        Self::User
    }
}

pub fn working(status: Option<&RunStatus>) -> bool {
    status.is_some_and(RunStatus::is_active)
}

/// An error worth showing. Stored errors can be blank, and older records hold
/// the literal text `null`.
pub fn present(error: Option<&str>) -> Option<&str> {
    error.filter(|error| !error.trim().is_empty() && *error != "null")
}

/// Where the host advertises itself.
pub fn handshake_path() -> Option<PathBuf> {
    Some(ProfilePaths::active()?.handshake())
}

/// Reads the advertisement without contacting anyone. A handshake can outlive
/// its host, so callers still have to connect before trusting it.
pub fn read_handshake() -> Option<Handshake> {
    let bytes = std::fs::read(handshake_path()?).ok()?;
    let handshake = serde_json::from_slice::<Handshake>(&bytes).ok()?;
    (handshake.version == VERSION).then_some(handshake)
}

#[cfg(unix)]
type Stream = std::os::unix::net::UnixStream;
#[cfg(windows)]
type Stream = std::fs::File;

/// Longest wait for one response. The host answers `watch` within 25 seconds
/// even when nothing changes, so anything slower means it is wedged.
const RESPONSE_TIMEOUT: Duration = Duration::from_secs(40);
/// Merging and pull requests run the repository's commit and push hooks, which
/// can take as long as its whole test suite.
const DELIVERY_TIMEOUT: Duration = Duration::from_secs(20 * 60);
/// A sharpen may try several helper agents, each bounded at two minutes.
const SHARPEN_TIMEOUT: Duration = Duration::from_secs(10 * 60);

fn response_timeout(request: &Request) -> Duration {
    match request {
        Request::MergePrepare { .. } | Request::MergeApply { .. } | Request::PullRequest { .. } => {
            DELIVERY_TIMEOUT
        }
        // A Codex rewind forks its thread, and a large tree takes a while to restore.
        Request::Sharpen { .. } | Request::Rewind { .. } | Request::UndoRewind { .. } => {
            SHARPEN_TIMEOUT
        }
        _ => RESPONSE_TIMEOUT,
    }
}

#[cfg(unix)]
fn open(endpoint: &str) -> std::io::Result<Stream> {
    std::os::unix::net::UnixStream::connect(endpoint)
}

#[cfg(windows)]
fn open(endpoint: &str) -> std::io::Result<Stream> {
    // ERROR_PIPE_BUSY: every instance is taken for a moment while the host
    // stands up the next one. Waiting briefly beats reporting it as absent.
    const PIPE_BUSY: i32 = 231;
    let deadline = std::time::Instant::now() + Duration::from_secs(2);
    loop {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(endpoint)
        {
            Err(error)
                if error.raw_os_error() == Some(PIPE_BUSY)
                    && std::time::Instant::now() < deadline =>
            {
                std::thread::sleep(Duration::from_millis(50));
            }
            result => return result,
        }
    }
}

/// A connection to the running host. One request per line, one response per
/// line, in order.
///
/// A thread of its own writes each request and reads its response, so a
/// wedged host times out on every platform: Windows pipes opened as files have
/// no read timeout. The same thread does both because synchronous I/O on a
/// Windows pipe is serialised, so a read waiting on one thread would hold up a
/// write from another.
pub struct Client {
    requests: Option<mpsc::Sender<Vec<u8>>>,
    responses: Receiver<std::io::Result<String>>,
    /// Set once a response is lost, since any later line would answer the
    /// wrong request.
    broken: bool,
    worker: std::thread::JoinHandle<()>,
    /// Shut down on drop to end a read the worker is blocked in.
    #[cfg(unix)]
    socket: Stream,
}

impl Client {
    pub fn connect(endpoint: &str) -> Result<Self, String> {
        let stream = open(endpoint).map_err(|error| error.to_string())?;
        #[cfg(unix)]
        let socket = stream.try_clone().map_err(|error| error.to_string())?;
        let (requests, pending) = mpsc::channel::<Vec<u8>>();
        let (answer, responses) = mpsc::channel();
        let worker = std::thread::spawn(move || {
            let mut stream = BufReader::new(stream);
            while let Ok(request) = pending.recv() {
                let exchanged = stream
                    .get_mut()
                    .write_all(&request)
                    .and_then(|()| stream.get_mut().flush())
                    .and_then(|()| {
                        let mut line = String::new();
                        match stream.read_line(&mut line)? {
                            0 => Err(std::io::ErrorKind::UnexpectedEof.into()),
                            _ => Ok(line),
                        }
                    });
                let failed = exchanged.is_err();
                if answer.send(exchanged).is_err() || failed {
                    return;
                }
            }
        });
        Ok(Self {
            requests: Some(requests),
            responses,
            broken: false,
            worker,
            #[cfg(unix)]
            socket,
        })
    }

    pub fn send(&mut self, request: &Request) -> Result<Response, String> {
        if self.broken {
            return Err("The connection to Jackalope was lost.".into());
        }
        let timeout = response_timeout(request);
        let mut encoded = serde_json::to_vec(request).map_err(|error| error.to_string())?;
        encoded.push(b'\n');
        let sent = self
            .requests
            .as_ref()
            .is_some_and(|requests| requests.send(encoded).is_ok());
        let line = match sent.then(|| self.responses.recv_timeout(timeout)) {
            Some(Ok(Ok(line))) => line,
            Some(Ok(Err(error))) if error.kind() != std::io::ErrorKind::UnexpectedEof => {
                self.broken = true;
                return Err(error.to_string());
            }
            Some(Err(RecvTimeoutError::Timeout)) => {
                self.broken = true;
                return Err("Jackalope did not answer in time.".into());
            }
            _ => {
                self.broken = true;
                return Err("The Jackalope host closed the connection.".into());
            }
        };
        serde_json::from_str(&line).map_err(|error| error.to_string())
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        // An idle worker ends when its requests stop; one blocked on a
        // wedged host is interrupted so the connection closes now.
        self.requests = None;
        if self.worker.is_finished() {
            return;
        }
        #[cfg(unix)]
        let _ = self.socket.shutdown(std::net::Shutdown::Both);
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            // SAFETY: the join handle keeps the thread handle valid, and
            // cancelling a thread's synchronous I/O only makes that call
            // return an error, which ends the worker.
            unsafe {
                windows_sys::Win32::System::IO::CancelSynchronousIo(self.worker.as_raw_handle());
            }
        }
    }
}

/// Connects to the advertised host and proves it is alive. Returns `None` when
/// nothing is running, including when a stale handshake outlived its host.
pub fn attach() -> Option<(Handshake, Client)> {
    let handshake = read_handshake()?;
    let mut client = Client::connect(&handshake.endpoint).ok()?;
    matches!(client.send(&Request::Ping), Ok(Response::Ok)).then_some((handshake, client))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_status_predicates_match_the_truth_table_shared_with_the_app() {
        type Table = std::collections::BTreeMap<String, std::collections::BTreeMap<String, bool>>;
        let table: Table = serde_json::from_str(include_str!(
            "../../../../../packages/contracts/test/run-status.json"
        ))
        .unwrap();
        assert_eq!(table.len(), 8);
        for (name, row) in &table {
            let status = RunStatus::from(name.as_str());
            assert!(!matches!(status, RunStatus::Unknown(_)), "{name}");
            for (predicate, expected) in row {
                let actual = match predicate.as_str() {
                    "isActive" => status.is_active(),
                    "isRunning" => status.is_running(),
                    "isLive" => status.is_live(),
                    "isDone" => status.is_done(),
                    "isTerminal" => status.is_terminal(),
                    "isRetryable" => status.is_retryable(),
                    other => panic!("RunStatus has no predicate for {other}"),
                };
                assert_eq!(actual, *expected, "{predicate}({name})");
            }
        }
    }

    #[test]
    fn run_status_keeps_every_saved_name_including_unknown_ones() {
        for name in [
            "starting",
            "running",
            "stopping",
            "stopped",
            "interrupted",
            "failed",
            "review",
            "reviewed",
            "queued",
            "",
        ] {
            let status: RunStatus = serde_json::from_str(&format!("\"{name}\"")).unwrap();
            assert_eq!(
                serde_json::to_string(&status).unwrap(),
                format!("\"{name}\"")
            );
        }
        assert_eq!(
            RunStatus::from("queued"),
            RunStatus::Unknown("queued".into())
        );
        assert!(!RunStatus::from("queued").is_active());
    }

    #[test]
    fn lesson_settings_stay_optional_for_older_hosts_and_terminals() {
        let older: Project = serde_json::from_value(serde_json::json!({
            "id": "p", "name": "n", "path": "/r", "accent": null,
            "autoApprove": true, "learnAutomatically": true, "learningCadence": 50,
        }))
        .unwrap();
        assert_eq!(
            (
                older.settings.sync_lessons,
                older.settings.agent_reflection,
                older.settings.export_lessons
            ),
            (None, None, None)
        );
        let request = serde_json::to_string(&Request::SetProjectSettings {
            project_id: "p".into(),
            auto_approve: None,
            workspace_mode: None,
            learn_automatically: None,
            learning_cadence: None,
            sync_lessons: Some(false),
            agent_reflection: None,
            export_lessons: None,
            question_cap: None,
            planner_agent: None,
            review_captures: None,
        })
        .unwrap();
        assert!(request.contains("\"sync_lessons\":false"), "{request}");
        assert!(!request.contains("agent_reflection") && !request.contains("export_lessons"));
        assert!(!request.contains("question_cap") && !request.contains("planner_agent"));
        assert!(!request.contains("review_captures"));
        assert_eq!(older.settings.review_captures, None);
        assert!(older.settings.resolve().review_captures);
        let parsed: Request = serde_json::from_str(
            r#"{"request":"set-project-settings","project_id":"p","auto_approve":true}"#,
        )
        .unwrap();
        assert!(matches!(
            parsed,
            Request::SetProjectSettings {
                sync_lessons: None,
                export_lessons: None,
                ..
            }
        ));
    }

    #[test]
    fn sharpen_requests_wait_for_helper_agents_and_omit_unknown_projects() {
        let request = Request::Sharpen {
            text: "Fix login".into(),
            project_id: None,
            project_name: None,
        };
        assert_eq!(
            serde_json::to_string(&request).unwrap(),
            r#"{"request":"sharpen","text":"Fix login"}"#
        );
        assert!(response_timeout(&request) > RESPONSE_TIMEOUT);
        let response: Response =
            serde_json::from_str(r#"{"response":"sharpened","text":"Fix login and add a test"}"#)
                .unwrap();
        assert!(matches!(response, Response::Sharpened { text } if text.ends_with("test")));
    }

    #[test]
    fn computer_requests_are_additive() {
        let status = serde_json::to_string(&Request::Computer {
            session_id: "s".into(),
            action: ComputerCommand::Status,
        })
        .unwrap();
        assert_eq!(status, r#"{"request":"computer","session_id":"s"}"#);
        let start: Request =
            serde_json::from_str(r#"{"request":"computer","session_id":"s","action":"start"}"#)
                .unwrap();
        assert!(
            matches!(start, Request::Computer { action, .. } if action == ComputerCommand::Start)
        );
        let none: Response =
            serde_json::from_str(r#"{"response":"computer","computer":null}"#).unwrap();
        assert!(matches!(none, Response::Computer { computer: None }));
    }

    #[test]
    fn terminal_convenience_requests_are_additive() {
        let context = serde_json::to_string(&Request::Context {
            session_id: "s".into(),
        })
        .unwrap();
        assert_eq!(context, r#"{"request":"context","session_id":"s"}"#);
        let rewind: Request = serde_json::from_str(
            r#"{"request":"rewind","session_id":"s","run_id":"r1","latest_run_id":"r3"}"#,
        )
        .unwrap();
        assert!(!rewind.is_idempotent());
        assert!(matches!(rewind, Request::Rewind { run_id, .. } if run_id == "r1"));
        // Figures a host does not report read as absent, not as zero context.
        let sparse: Response =
            serde_json::from_str(r#"{"response":"context","context":{"input":10}}"#).unwrap();
        assert!(matches!(
            sparse,
            Response::Context { context } if context.input == 10 && context.used.is_none()
        ));
        let turns: Response =
            serde_json::from_str(r#"{"response":"rewind-turns","turns":[]}"#).unwrap();
        assert!(matches!(turns, Response::RewindTurns { undo: None, .. }));
        let rows: Response = serde_json::from_str(
            r#"{"response":"capabilities","connections":[{"name":"github"}]}"#,
        )
        .unwrap();
        assert!(matches!(
            rows,
            Response::Capabilities { connections, skills, rules }
                if connections[0].name == "github" && skills.is_empty() && rules.is_empty()
        ));
        // A conversation list from an older host has no branches.
        let summary: SessionSummary = serde_json::from_str(
            r#"{"id":"s","title":"t","projectId":"p","paused":false,"pending":0,"error":null,"updatedAt":""}"#,
        )
        .unwrap();
        assert_eq!(summary.branch, None);
    }

    #[test]
    fn browser_profile_requests_are_additive() {
        let status = serde_json::to_string(&Request::BrowserProfile {
            project_id: "p".into(),
            action: BrowserCommand::Status,
            url: None,
        })
        .unwrap();
        assert_eq!(status, r#"{"request":"browser-profile","project_id":"p"}"#);
        let open: Request = serde_json::from_str(
            r#"{"request":"browser-profile","project_id":"p","action":"open","url":"https://example.com"}"#,
        )
        .unwrap();
        assert!(
            matches!(open, Request::BrowserProfile { action, url: Some(_), .. } if action == BrowserCommand::Open)
        );
        let response: Response =
            serde_json::from_str(r#"{"response":"browser-profile","profile":null}"#).unwrap();
        assert!(matches!(
            response,
            Response::BrowserProfile { profile: None }
        ));
    }
}
