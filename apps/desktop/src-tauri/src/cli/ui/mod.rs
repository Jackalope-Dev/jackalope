//! The interactive conversation.
//!
//! Several threads feed one loop: keystrokes and the mouse, change
//! notifications from the host (on their own connection, since a watch
//! blocks), the agent overview (also its own connection, since probing sign-in
//! can take seconds), a refresher that re-reads the conversation off the loop
//! whenever the host says work moved, `!command` output, and a ticker for
//! animation. Nothing the user types waits on an agent: messages queue behind
//! running work.
//!
//! `App` holds the state; its behaviour is split by concern across the
//! submodules, each adding an `impl App` block.

mod changes;
mod commands;
mod conversation;
mod delivery;
mod drafts;
mod editor;
mod events;
mod feed;
mod find;
#[cfg(all(test, unix))]
mod harness;
mod keys;
mod peek;
mod pickers;
mod plan;
mod refresh;
mod render;
mod selection;
mod sharpen;
mod tools;

use crate::connection::Connection;
use crate::protocol::{AgentStatus, Attribution, Handshake, Project, SessionSummary, SessionView};
use crate::{brand, git, history, shell};
use crossterm::event::{
    DisableBracketedPaste, DisableFocusChange, DisableMouseCapture, EnableBracketedPaste,
    EnableFocusChange, EnableMouseCapture, KeyEvent, KeyboardEnhancementFlags, MouseEvent,
    PopKeyboardEnhancementFlags, PushKeyboardEnhancementFlags,
};
use crossterm::terminal::SetTitle;
use editor::Editor;
use feed::{Placed, Tone};
use pickers::{Picker, PickerKind};
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use selection::Selection;
use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::sync::mpsc::{self, Sender};
use std::time::Instant;

enum Event {
    Key(KeyEvent),
    /// Mouse wheel: positive scrolls back through the conversation.
    Scroll(i16),
    /// A press, drag or release of the left button, for selecting text.
    Select(MouseEvent),
    /// The pointer moved to this column and row, for hover highlights.
    Hover(u16, u16),
    Paste(String),
    /// The terminal window gained (`true`) or lost focus, where it reports it.
    Focus(bool),
    Shell(shell::Update),
    Resize,
    Changed,
    Snapshot(Box<refresh::Snapshot>),
    Overview(Result<Overview, String>),
    Files {
        directory: String,
        files: Vec<String>,
    },
    /// A `/sharpen` rewrite finished, or failed with a message.
    Sharpened {
        original: String,
        result: Result<String, String>,
    },
    Tick,
}

/// What clicking part of the interface does.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Click {
    /// Runs a slash command, as if typed.
    Command(&'static str),
    /// Starts the input with this text, opening its menu.
    Type(&'static str),
    /// Shows the open conversation at this position in the tabs.
    Tab(usize),
    /// Closes the tab at this position.
    CloseTab(usize),
    /// Chooses the open picker's row at this position, as Enter would.
    Row(usize),
    /// Chooses the command or mention menu's row at this position.
    Menu(usize),
    /// Shows this changed file in the changes panel.
    File(usize),
}

/// Something an `@` can name: an agent to hand the message to, or a file.
#[derive(Clone, PartialEq, Debug)]
enum Mention {
    Agent { id: String, name: String },
    File(String),
}

#[derive(Clone)]
struct Overview {
    agents: Vec<AgentStatus>,
    default_agent: String,
}

/// The state the window title and bell announce.
#[derive(Clone, PartialEq, Debug)]
enum Signal {
    Idle,
    Working,
    NeedsYou,
}

/// The workspace's files for `@` mentions.
struct FileIndex {
    directory: String,
    files: Vec<String>,
    listed: Instant,
    /// Bumped on each listing, keying the cached matches.
    generation: u64,
}

struct App {
    connection: Connection,
    /// For threads the loop starts later, such as `!` commands.
    events: Sender<Event>,
    refresher: Sender<refresh::Request>,
    handshake: Handshake,
    project: Project,
    branch: Option<String>,
    session: Option<String>,
    /// Bumped whenever the conversation or project on screen changes, so a
    /// refresh begun for the previous one is dropped when it lands.
    context: u64,
    view: Option<SessionView>,
    /// Bumped whenever `view` changes, keying the rendered transcript.
    view_version: u64,
    /// Open conversations across the workspace, newest first.
    sessions: Vec<SessionSummary>,
    projects: Vec<Project>,
    overview: Option<Result<Overview, String>>,
    /// When the agent overview was last asked for, and whether that read is
    /// still running, so app changes to agents reach this terminal.
    overview_asked: (Instant, bool),
    /// Why the host cannot be reached, while it cannot.
    offline: Option<String>,
    /// The last host error a refresh reported, so it is noted once.
    problem: Option<String>,
    /// This project's commit authorship, fetched when settings open.
    attribution: Option<Attribution>,
    picker: Option<Picker>,
    /// The highlighted row of the slash-command or mention menu.
    slash: usize,
    editor: Editor,
    /// The agent for the next new conversation, when the user chose one.
    next_agent: Option<String>,
    /// The model for the next new conversation; `None` uses the agent's default.
    next_model: Option<String>,
    /// Questions already offered as a picker, so dismissing one does not
    /// reopen it on every refresh.
    offered: HashSet<String>,
    /// Conversations opened in this terminal, kept as tabs once visited.
    opened: HashSet<String>,
    /// Each conversation as last read, shown at once when switching back to it.
    seen_views: std::collections::HashMap<String, SessionView>,
    /// Each conversation's changed files as last read, for the same reason.
    seen_changes: std::collections::HashMap<String, Vec<crate::git::FileChange>>,
    /// The top bar with the project and tabs is hidden (`/tabs`, Ctrl+T).
    top_bar_hidden: bool,
    /// Conversations whose tab was closed, kept out of the tabs until opened
    /// again or until they start needing you.
    closed: HashSet<String>,
    history: Vec<String>,
    history_index: Option<usize>,
    files: Option<FileIndex>,
    /// A listing is running for this directory.
    indexing: Option<String>,
    /// A `/sharpen` request is running.
    sharpening: bool,
    /// The last rewrite, for `/sharpen undo`.
    sharpen_undo: Option<sharpen::Sharpened>,
    /// Matches for the last mention query: (query, generation, paths).
    mention_cache: RefCell<Option<(String, u64, Vec<String>)>>,
    /// Esc closed the `@` menu; it reopens once the mention changes.
    mention_closed: bool,
    /// Esc was pressed once while work ran; a second press stops it.
    stop_armed: Option<Instant>,
    /// Ctrl+Z asked to hand the terminal back to the shell.
    suspend: bool,
    /// What the window title and bell last reflected.
    signalled: Option<Signal>,
    /// Jackalope's own lines — help, errors, confirmations and `!` output —
    /// shown in the conversation they were added in and never sent to an agent.
    feed: Vec<Placed>,
    shells: Vec<shell::Run>,
    /// A short confirmation in the status line, such as "Copied".
    flash: Option<(String, Tone, Instant)>,
    /// When the current run was first seen working, for its elapsed time.
    work_started: Option<(String, Instant)>,
    /// What the running work last reported and when that changed, to tell
    /// a long step from one that has gone quiet.
    last_progress: Option<(String, Instant)>,
    /// Files the open conversation changed, and a count of list updates.
    changes: Vec<crate::git::FileChange>,
    changes_version: u64,
    panel: changes::Panel,
    selection: Option<Selection>,
    /// The last drawn screen while a selection is active, which it copies from.
    screen: Option<Buffer>,
    /// Where the transcript was drawn, measured while drawing.
    body_area: Cell<Rect>,
    input_width: Cell<u16>,
    /// The first transcript row shown when scrolled back; `None` follows the
    /// newest output. Anchoring to the top keeps text still as output arrives.
    scroll_top: Option<usize>,
    /// Furthest the transcript can scroll, measured while drawing.
    max_scroll: Cell<usize>,
    transcript: RefCell<Option<render::transcript::Cache>>,
    /// Where the last frame drew something clickable.
    hits: RefCell<Vec<(Rect, Click)>>,
    /// Where the pointer last was, so the clickable piece under it highlights.
    hover: Option<(u16, u16)>,
    /// The open conversation's draft, shared with the app.
    draft_sync: Option<drafts::DraftSync>,
    /// How long the work that just stopped ran, for the done message.
    last_run_took: Option<std::time::Duration>,
    /// The conversation `/merge` paused while its merge is prepared and asked
    /// about, resumed if the merge does not go ahead.
    merge_paused: Option<String>,
    /// The run whose result just arrived and when, so its card decodes into
    /// place once.
    reveal: Option<(String, Instant)>,
    /// The newest step the run card shows and when it appeared, so it
    /// resolves as it arrives.
    newest_step: RefCell<Option<(String, Instant)>>,
    /// When the start screen was first drawn, for the wordmark's light sweep.
    intro: Cell<Option<Instant>>,
    /// Animation frame for the working indicator.
    tick: usize,
    /// The terminal window has focus, as far as it reports; idle motion such
    /// as the wordmark's glitch waits while it is in the background.
    focused: bool,
    /// Currently displayed rotating tip.
    tip_index: usize,
    /// The last frame drew the framed layout, whose tip changes only when
    /// something is sent rather than on a timer.
    framed: Cell<bool>,
    last_tip_change: Instant,
    /// The plan open in this terminal, from `/plan` or `/plans`.
    plan: Option<plan::PlanPane>,
    /// Ctrl+G asked to edit the plan in an external editor.
    plan_edit: bool,
    /// Ctrl+G asked to edit the draft in an external editor.
    prompt_edit: bool,
    /// The transcript row each message starts on, measured while drawing, for
    /// `/find` and stepping between your own messages.
    message_rows: RefCell<Vec<usize>>,
    /// The search `/find` started, while its matches are being stepped through.
    find: Option<find::Find>,
    /// Messages that arrived since the transcript was scrolled back.
    new_below: usize,
    /// The conversation the board is peeking at (Space).
    peek: Option<peek::Peek>,
    /// The terminal reports modified keys, as `enter_modes` found.
    enhanced: bool,
    quit: bool,
}

/// What the conversation view opens on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Start {
    Conversation,
    /// The conversation picker (`--resume` without an id).
    Sessions,
    /// The board of every open conversation (`jackalope board`).
    Board,
}

/// Agent and model chosen on the command line for the first new conversation.
pub struct NextStart {
    pub agent: Option<String>,
    pub model: Option<String>,
}

pub fn run(
    connection: Connection,
    project: Project,
    session: Option<String>,
    start: Start,
    next: NextStart,
) -> Result<(), String> {
    let handshake = connection.handshake().clone();
    let (events, inbox) = mpsc::channel();
    events::spawn_input(events.clone());
    events::spawn_watcher(handshake.clone(), events.clone());
    events::spawn_overview(handshake.clone(), events.clone());
    events::spawn_ticker(events.clone());
    let refresher = refresh::spawn(handshake.clone(), events.clone());

    let mut app = App::new(connection, project, session, next, events, refresher);
    // The first read happens here rather than on the refresher, so the
    // conversation is on screen from the first frame.
    app.refresh_now();
    match start {
        Start::Conversation => {}
        Start::Sessions => app.open_picker(PickerKind::Sessions),
        Start::Board => app.open_picker(PickerKind::Board),
    }

    let mut terminal = ratatui::init();
    let enhanced = enter_modes();
    app.enhanced = enhanced;
    let result = events::event_loop(&mut terminal, &mut app, &inbox, enhanced);
    // `!` commands belong to this terminal, unlike agent work.
    for run in app.shells.iter().filter(|run| run.running()) {
        run.interrupt();
    }
    leave_modes(enhanced);
    let _ = crossterm::execute!(std::io::stdout(), SetTitle(""));
    ratatui::restore();
    if let Some(id) = &app.session {
        // Leaving is not stopping: the work belongs to the host.
        println!("Conversation continues in Jackalope. Rejoin with: jackalope attach {id}");
    }
    result
}

impl App {
    /// The view's state before its first read, sending what it starts to
    /// `events` and refreshes to `refresher`.
    fn new(
        connection: Connection,
        project: Project,
        session: Option<String>,
        next: NextStart,
        events: Sender<Event>,
        refresher: Sender<refresh::Request>,
    ) -> Self {
        let handshake = connection.handshake().clone();
        App {
            connection,
            events,
            refresher,
            branch: git::branch(&project.path),
            handshake,
            project,
            session,
            context: 0,
            view: None,
            view_version: 0,
            sessions: Vec::new(),
            projects: Vec::new(),
            overview: None,
            overview_asked: (Instant::now(), true),
            offline: None,
            problem: None,
            attribution: None,
            picker: None,
            slash: 0,
            editor: Editor::default(),
            next_agent: next.agent,
            next_model: next.model,
            offered: HashSet::new(),
            opened: HashSet::new(),
            seen_views: std::collections::HashMap::new(),
            seen_changes: std::collections::HashMap::new(),
            closed: HashSet::new(),
            top_bar_hidden: feed::top_bar_hidden(),
            history: history::load(),
            history_index: None,
            files: None,
            indexing: None,
            sharpening: false,
            sharpen_undo: None,
            mention_cache: RefCell::new(None),
            mention_closed: false,
            stop_armed: None,
            suspend: false,
            signalled: None,
            feed: Vec::new(),
            shells: Vec::new(),
            flash: None,
            work_started: None,
            last_progress: None,
            merge_paused: None,
            reveal: None,
            newest_step: RefCell::new(None),
            changes: Vec::new(),
            changes_version: 0,
            panel: changes::Panel::default(),
            selection: None,
            screen: None,
            body_area: Cell::new(Rect::default()),
            input_width: Cell::new(1),
            scroll_top: None,
            max_scroll: Cell::new(0),
            transcript: RefCell::new(None),
            hits: RefCell::new(Vec::new()),
            hover: None,
            draft_sync: None,
            intro: Cell::new(None),
            last_run_took: None,
            tick: 0,
            focused: true,
            tip_index: 0,
            framed: Cell::new(false),
            last_tip_change: Instant::now(),
            plan: None,
            plan_edit: false,
            prompt_edit: false,
            message_rows: RefCell::new(Vec::new()),
            find: None,
            new_below: 0,
            peek: None,
            enhanced: false,
            quit: false,
        }
    }
}

/// Turns on what the interface relies on beyond raw mode, returning whether
/// the terminal reports modified keys (so Shift+Enter is distinguishable).
///
/// Without mouse capture the wheel scrolls the terminal's own scrollback,
/// which from the alternate screen shows empty space above the interface.
/// Captured, it scrolls the conversation instead, and dragging selects and
/// copies through the interface. Option (macOS) or Shift held while dragging
/// still reaches the terminal's own selection.
fn enter_modes() -> bool {
    let mut stdout = std::io::stdout();
    let _ = crossterm::execute!(
        stdout,
        EnableMouseCapture,
        EnableBracketedPaste,
        EnableFocusChange
    );
    // Windows consoles report modifiers natively and reject the escape.
    let enhanced =
        cfg!(not(windows)) && crossterm::terminal::supports_keyboard_enhancement().unwrap_or(false);
    if enhanced {
        let _ = crossterm::execute!(
            stdout,
            PushKeyboardEnhancementFlags(KeyboardEnhancementFlags::DISAMBIGUATE_ESCAPE_CODES)
        );
    }
    enhanced
}

fn leave_modes(enhanced: bool) {
    let mut stdout = std::io::stdout();
    if enhanced {
        let _ = crossterm::execute!(stdout, PopKeyboardEnhancementFlags);
    }
    let _ = crossterm::execute!(
        stdout,
        DisableFocusChange,
        DisableBracketedPaste,
        DisableMouseCapture
    );
}

/// Ctrl+Z: restores the terminal, stops this process as a shell's job, and
/// takes the screen back when `fg` continues it.
#[cfg(unix)]
fn suspend(terminal: &mut ratatui::DefaultTerminal, enhanced: bool) -> Result<(), String> {
    leave_modes(enhanced);
    ratatui::restore();
    let _ = std::process::Command::new("kill")
        .args(["-TSTP", &std::process::id().to_string()])
        .status();
    // Execution resumes here after `fg`.
    crossterm::terminal::enable_raw_mode().map_err(|error| error.to_string())?;
    crossterm::execute!(std::io::stdout(), crossterm::terminal::EnterAlternateScreen)
        .map_err(|error| error.to_string())?;
    enter_modes();
    terminal.clear().map_err(|error| error.to_string())
}

impl App {
    /// Replaces the conversation on screen, or clears it for a new one.
    fn show(&mut self, session: Option<String>) {
        if session != self.session {
            self.leave_draft();
        }
        // Coming back to the start screen plays the wordmark's sweep again.
        self.intro.set(None);
        if let Some(id) = &session {
            self.opened.insert(id.clone());
            self.closed.remove(id);
        }
        // The conversation as last seen shows at once; the read that follows
        // brings it up to date, so switching never flashes the start screen.
        let seen = session
            .as_ref()
            .and_then(|id| self.seen_views.get(id).cloned());
        self.session = session;
        self.set_view(seen);
        self.context += 1;
        self.scroll_top = None;
        self.find = None;
        self.selection = None;
        self.work_started = None;
        self.last_run_took = None;
        self.last_progress = None;
        self.reset_panel();
        if let Some(changes) = self
            .session
            .as_ref()
            .and_then(|id| self.seen_changes.get(id).cloned())
        {
            self.set_changes(changes);
        }
        self.refresh();
    }

    /// Replaces the conversation shown. The transcript is laid out again only
    /// when something in it changed: refreshes arrive constantly while agents
    /// work, and a long conversation's markdown is the costliest thing to draw.
    fn set_view(&mut self, view: Option<SessionView>) {
        let unchanged = match (&self.view, &view) {
            (Some(shown), Some(next)) => {
                // The shared draft is in the input, not the transcript.
                let mut next = next.clone();
                next.draft.clone_from(&shown.draft);
                next.draft_revision = shown.draft_revision;
                *shown == next
            }
            (None, None) => true,
            _ => false,
        };
        if let Some(view) = &view {
            self.seen_views.insert(view.id.clone(), view.clone());
        }
        let arrived = match (&self.view, &view) {
            (Some(shown), Some(next)) if shown.id == next.id => {
                next.messages.len().saturating_sub(shown.messages.len())
            }
            _ => 0,
        };
        self.new_below = if self.scroll_top.is_some() {
            self.new_below + arrived
        } else {
            0
        };
        self.view = view;
        if !unchanged {
            self.view_version += 1;
        }
        self.settle_feed();
    }

    /// Switches to another project with no conversation open.
    fn switch_project(&mut self, project: Project) {
        self.branch = git::branch(&project.path);
        brand::set_accent(project.accent.as_deref());
        if project.id != self.project.id {
            self.attribution = None;
        }
        self.project = project;
        self.show(None);
    }
}
