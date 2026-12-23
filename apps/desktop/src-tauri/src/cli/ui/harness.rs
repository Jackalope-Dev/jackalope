//! A harness for testing the interactive view without a terminal or the app.
//!
//! A fake host on a private socket answers the view's requests from fixture
//! conversations and records every request it receives. Keys, typing, slash
//! commands and clicks drive `App` the way the event loop does, refreshes are
//! read back through the real refresh path, and frames render to plain text.
//! The profile directory points at an empty temporary folder, so the view can
//! never reach a running Jackalope.
//!
//! To look at the frames a test draws:
//! `JACKALOPE_TUI_PRINT=1 cargo test --bin jackalope ui::harness -- --nocapture`

use super::refresh;
use super::{App, Click, Event, NextStart, Overview};
use crate::connection::Connection;
use crate::protocol::{
    AgentStatus, Handshake, Message, Project, Question, Request, Response, RunCheck, RunStage,
    RunStatus, RunStep, RunSummary, SessionSummary, SessionView, VERSION,
};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
use ratatui::backend::TestBackend;
use ratatui::Terminal;
use std::collections::HashMap;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixListener;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, OnceLock};

type Reply = Box<dyn Fn(&Request) -> Option<Response> + Send>;

/// What the fake host knows, and what it has been asked.
#[derive(Default)]
pub struct Host {
    pub projects: Vec<Project>,
    pub sessions: Vec<SessionSummary>,
    pub views: HashMap<String, SessionView>,
    /// Every request received, oldest first.
    pub requests: Vec<Request>,
    /// Answers requests the fixtures do not cover; anything else gets `Ok`.
    pub reply: Option<Reply>,
}

impl Host {
    fn answer(&mut self, request: &Request) -> Response {
        self.requests.push(request.clone());
        if let Some(response) = self.reply.as_ref().and_then(|reply| reply(request)) {
            return response;
        }
        match request {
            Request::Sessions => Response::Sessions {
                sessions: self.sessions.clone(),
            },
            Request::Projects => Response::Projects {
                projects: self.projects.clone(),
            },
            Request::SessionDetail { session_id } => match self.views.get(session_id) {
                Some(view) => Response::Session {
                    revision: 0,
                    session: Box::new(view.clone()),
                },
                None => Response::Error {
                    message: format!("No conversation {session_id}"),
                },
            },
            _ => Response::Ok,
        }
    }
}

/// Points the profile at an empty folder once per test process, so no
/// connection reads the real host's handshake.
fn isolate_profile() {
    static PROFILE: OnceLock<()> = OnceLock::new();
    PROFILE.get_or_init(|| {
        let directory =
            std::env::temp_dir().join(format!("jackalope-tui-profile-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&directory);
        std::env::set_var("JACKALOPE_PROFILE_DIR", directory);
    });
}

/// Serves `host` on a fresh socket and returns its path. Kept short, since
/// macOS limits socket paths to about 104 bytes.
fn serve(host: Arc<Mutex<Host>>) -> String {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let path = format!(
        "/tmp/jackalope-tui-{}-{}.sock",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    );
    let _ = std::fs::remove_file(&path);
    let listener = UnixListener::bind(&path).expect("bind the fake host");
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let host = host.clone();
            std::thread::spawn(move || {
                let mut writer = stream.try_clone().expect("clone the stream");
                for line in BufReader::new(stream).lines().map_while(Result::ok) {
                    let response = match serde_json::from_str::<Request>(&line) {
                        Ok(request) => host.lock().unwrap().answer(&request),
                        Err(error) => Response::Error {
                            message: format!("fake host could not read {line}: {error}"),
                        },
                    };
                    let mut text = serde_json::to_string(&response).expect("serialize");
                    text.push('\n');
                    if writer.write_all(text.as_bytes()).is_err() {
                        return;
                    }
                }
            });
        }
    });
    path
}

/// The project the harness opens in.
pub fn project() -> Project {
    serde_json::from_value(serde_json::json!({
        "id": "project-1",
        "name": "demo-app",
        // Not a repository, so no branch is read from it.
        "path": std::env::temp_dir().to_string_lossy(),
    }))
    .expect("project fixture")
}

/// A conversation with `messages` as (`you` or `agent`, text) pairs, idle.
pub fn conversation(id: &str, title: &str, messages: &[(&str, &str)]) -> SessionView {
    SessionView {
        id: id.into(),
        title: title.into(),
        paused: false,
        error: None,
        messages: messages
            .iter()
            .map(|(role, text)| Message {
                role: (*role).into(),
                text: (*text).into(),
                sent: true,
                attempt: None,
                id: None,
            })
            .collect(),
        run_id: Some(format!("run-{id}")),
        status: Some(RunStatus::Review),
        agent: Some("Claude Code".into()),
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

/// What a run that read, searched, ran commands and passed its check
/// reports, through `work` (`None` while it runs).
pub fn run_summary(work: Option<u64>) -> RunSummary {
    let stage = |name: &str, duration_ms: Option<u64>| RunStage {
        name: name.into(),
        duration_ms,
    };
    let step = |kind: &str, text: &str| RunStep {
        kind: kind.into(),
        text: text.into(),
    };
    let mut stages = vec![stage("route", Some(300)), stage("prepare", Some(4_100))];
    stages.push(stage("work", work));
    if work.is_some() {
        stages.push(stage("check", Some(8_200)));
    }
    RunSummary {
        stages,
        duration_ms: work.map(|work| work + 12_600),
        reads: 14,
        searches: 3,
        commands: 2,
        failures: 0,
        trimmed: false,
        check: work.map(|_| RunCheck {
            command: "pnpm test".into(),
            passed: true,
            duration_ms: 8_200,
        }),
        steps: vec![
            step("search", "Searching the project"),
            step("read", "Reading src/auth/session.ts"),
            step("read", "Reading src/auth/redirect.ts"),
            step("edit", "Editing src/auth/session.ts"),
            step("command", "Running pnpm"),
        ],
    }
}

/// Files a run changed, as the workspace's Git state reports them.
pub fn changes() -> Vec<crate::git::FileChange> {
    let change = |path: &str, status: char, added: usize, removed: usize| crate::git::FileChange {
        path: path.into(),
        status,
        added: Some(added),
        removed: Some(removed),
    };
    vec![
        change("src/auth/session.ts", 'M', 31, 12),
        change("src/auth/redirect.ts", 'M', 12, 7),
        change("src/auth/session.test.ts", 'A', 5, 0),
    ]
}

/// A question with options that the agent of `view` is waiting on.
pub fn question(view: &SessionView, text: &str, options: &[&str]) -> Question {
    serde_json::from_value(serde_json::json!({
        "id": format!("question-{}", view.id),
        "runId": view.run_id.clone().unwrap_or_default(),
        "question": text,
        "options": options,
    }))
    .expect("question fixture")
}

pub struct Harness {
    pub app: App,
    pub host: Arc<Mutex<Host>>,
    _events: mpsc::Receiver<Event>,
    refreshes: mpsc::Receiver<refresh::Request>,
}

impl Harness {
    /// The start screen of `project()`, with one ready agent.
    pub fn new() -> Self {
        isolate_profile();
        let host = Arc::new(Mutex::new(Host {
            projects: vec![project()],
            ..Host::default()
        }));
        let endpoint = serve(host.clone());
        let handshake = Handshake {
            version: VERSION,
            pid: std::process::id(),
            endpoint,
            windowed: false,
        };
        let (events, inbox) = mpsc::channel();
        let (refresher, refreshes) = mpsc::channel();
        let mut app = App::new(
            Connection::lazy(handshake),
            project(),
            None,
            NextStart {
                agent: None,
                model: None,
            },
            events,
            refresher,
        );
        app.overview = Some(Ok(Overview {
            agents: vec![AgentStatus {
                id: "claude".into(),
                name: "Claude Code".into(),
                state: "ready".into(),
                account: String::new(),
                detail: String::new(),
                models: Vec::new(),
                default_model: String::new(),
            }],
            default_agent: "claude".into(),
        }));
        // Tests share one profile, so a choice saved by another starts over.
        app.top_bar_hidden = false;
        app.refresh_now();
        Self {
            app,
            host,
            _events: inbox,
            refreshes,
        }
    }

    /// Adds `view` to the host as an open conversation in `project()`.
    pub fn add(&mut self, view: SessionView) {
        let mut host = self.host.lock().unwrap();
        host.sessions.retain(|session| session.id != view.id);
        host.sessions.insert(
            0,
            SessionSummary {
                id: view.id.clone(),
                title: view.title.clone(),
                project_id: project().id,
                paused: view.paused,
                pending: 0,
                error: view.error.clone(),
                updated_at: "2026-01-01T00:00:00Z".into(),
                status: view.status.clone(),
                asking: !view.questions.is_empty(),
                agent: view.agent.clone(),
                step: view.step.clone(),
                branch: view.branch.clone(),
            },
        );
        host.views.insert(view.id.clone(), view);
    }

    /// Replaces a conversation the host already has, as when work moves.
    pub fn update(&mut self, id: &str, change: impl FnOnce(&mut SessionView)) {
        let mut view = self.host.lock().unwrap().views[id].clone();
        change(&mut view);
        self.add(view);
        self.sync();
    }

    /// Shows the conversation `id`, as a tab click or `/sessions` would.
    pub fn open(&mut self, id: &str) {
        self.app.show(Some(id.into()));
        self.sync();
    }

    /// Reads the host again when the view asked to, as the refresher would.
    pub fn sync(&mut self) {
        while self.refreshes.try_recv().is_ok() {}
        self.app.refresh_now();
    }

    pub fn key(&mut self, code: KeyCode) {
        self.key_with(code, KeyModifiers::NONE);
    }

    pub fn key_with(&mut self, code: KeyCode, modifiers: KeyModifiers) {
        self.app.key(KeyEvent::new(code, modifiers));
        if self.refreshes.try_recv().is_ok() {
            self.sync();
        }
    }

    pub fn type_text(&mut self, text: &str) {
        for character in text.chars() {
            self.key(KeyCode::Char(character));
        }
    }

    /// Types `line` (a message, `/command` or `!command`) and presses Enter.
    pub fn submit(&mut self, line: &str) {
        self.type_text(line);
        self.key(KeyCode::Enter);
    }

    /// Clicks the first thing the last frame drew that does `click`.
    pub fn click(&mut self, click: Click) {
        let area = self
            .app
            .hits
            .borrow()
            .iter()
            .find(|(_, candidate)| *candidate == click)
            .map(|(area, _)| *area)
            .unwrap_or_else(|| panic!("nothing on screen does {click:?}"));
        for kind in [
            MouseEventKind::Down(MouseButton::Left),
            MouseEventKind::Up(MouseButton::Left),
        ] {
            self.app.select(MouseEvent {
                kind,
                column: area.x,
                row: area.y,
                modifiers: KeyModifiers::NONE,
            });
        }
        if self.refreshes.try_recv().is_ok() {
            self.sync();
        }
    }

    /// Draws a `width` by `height` frame and returns its text, one line per
    /// row with trailing spaces trimmed. Prints it with `JACKALOPE_TUI_PRINT=1`.
    pub fn render(&mut self, width: u16, height: u16) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).expect("terminal");
        let frame = terminal
            .draw(|frame| super::render::draw(frame, &self.app))
            .expect("draw");
        let buffer = frame.buffer;
        let text = (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
                    .trim_end()
                    .to_string()
            })
            .collect::<Vec<_>>()
            .join("\n");
        if std::env::var_os("JACKALOPE_TUI_PRINT").is_some() {
            eprintln!(
                "{}\n{text}\n{}",
                "─".repeat(width as usize),
                "─".repeat(width as usize)
            );
        }
        text
    }

    /// Requests the host has received, oldest first.
    pub fn requests(&self) -> Vec<Request> {
        self.host.lock().unwrap().requests.clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The rows of `screen` from `first`, as one string.
    fn rows_from(screen: &str, first: usize) -> String {
        screen.lines().skip(first).collect::<Vec<_>>().join("\n")
    }

    #[test]
    fn the_start_screen_leads_with_the_project_name() {
        let mut harness = Harness::new();
        let screen = harness.render(100, 30);
        let header = screen.lines().next().unwrap();
        assert!(header.contains("demo-app"), "{screen}");
        assert!(
            !header.to_ascii_lowercase().contains("jackalope"),
            "{screen}"
        );
    }

    #[test]
    fn a_question_docks_in_place_of_the_input_and_esc_returns_it() {
        let mut harness = Harness::new();
        let mut view = conversation(
            "c1",
            "Pick a database",
            &[
                ("you", "Set up reporting"),
                ("agent", "I looked at the schema and the nightly jobs."),
            ],
        );
        view.status = Some(RunStatus::Running);
        view.questions = vec![question(
            &view,
            "Which database should the reporting service use?",
            &["Postgres", "SQLite"],
        )];
        harness.add(view);
        harness.open("c1");

        let screen = harness.render(100, 30);
        let bottom = rows_from(&screen, 15);
        assert!(
            bottom.contains("Which database should the reporting service use?"),
            "{screen}"
        );
        assert!(
            bottom.contains("Postgres") && bottom.contains("SQLite"),
            "{screen}"
        );
        assert!(
            screen.contains("I looked at the schema"),
            "the reply stays in view: {screen}"
        );
        assert!(
            !screen.contains("Type your answer"),
            "the input is docked away: {screen}"
        );

        harness.key(KeyCode::Esc);
        let screen = harness.render(100, 30);
        assert!(screen.contains("Type your answer"), "{screen}");

        harness.submit("/answer");
        harness.key(KeyCode::Enter);
        assert!(
            harness.requests().iter().any(|request| matches!(
                request,
                Request::Answer { text, .. } if text == "Postgres"
            )),
            "Enter answers with the highlighted option"
        );
    }

    #[test]
    fn the_top_bar_hides_and_returns_with_ctrl_t_or_tabs() {
        let mut harness = Harness::new();
        harness.add(conversation("c1", "Fix login", &[("you", "Fix login")]));
        harness.add(conversation("c2", "Add search", &[("you", "Add search")]));
        harness.open("c1");
        harness.open("c2");
        let mut asking = conversation("c3", "Pick a database", &[("you", "Set up reporting")]);
        asking.questions = vec![question(&asking, "Which database?", &["Postgres"])];
        harness.add(asking);
        harness.sync();
        let shown = harness.render(120, 30);
        assert!(
            shown.lines().next().unwrap().contains("Fix login"),
            "{shown}"
        );

        harness.key_with(KeyCode::Char('t'), KeyModifiers::CONTROL);
        let hidden = harness.render(120, 30);
        assert!(
            !hidden.lines().next().unwrap().contains("Fix login"),
            "{hidden}"
        );
        assert!(!hidden.contains("demo-app"), "{hidden}");
        assert!(
            hidden.lines().last().unwrap().contains("1 other needs you"),
            "the status line still says what needs you: {hidden}"
        );

        harness.submit("/tabs");
        let back = harness.render(120, 30);
        assert!(back.lines().next().unwrap().contains("demo-app"), "{back}");
    }

    #[test]
    fn tabs_close_with_their_button_or_close_and_work_keeps_running() {
        let mut harness = Harness::new();
        harness.add(conversation("c1", "Fix login", &[("you", "Fix login")]));
        harness.add(conversation("c2", "Add search", &[("you", "Add search")]));
        harness.open("c1");
        harness.open("c2");
        let screen = harness.render(120, 30);
        assert!(
            screen.contains("Fix login") && screen.contains("Add search"),
            "{screen}"
        );

        // The close button's hover highlight is centred on its `×`.
        let close = harness
            .app
            .hits
            .borrow()
            .iter()
            .find(|(_, click)| *click == Click::CloseTab(1))
            .map(|(area, _)| *area)
            .expect("a close button");
        let top = screen.lines().next().unwrap();
        let cells: Vec<char> = top.chars().collect();
        let start = usize::from(close.x);
        assert_eq!(close.width, 3, "{top}");
        assert_eq!(&cells[start..start + 3], [' ', '×', ' '], "{top}");

        harness.click(Click::CloseTab(1));
        let screen = harness.render(120, 30);
        assert_eq!(harness.app.tab_order(), ["c2"], "{screen}");

        harness.submit("/close");
        assert!(harness.app.session.is_none());
        assert!(harness.app.tab_order().is_empty());
        // Closing hides tabs; nothing was stopped.
        assert!(!harness.requests().iter().any(|request| matches!(
            request,
            Request::Stop { .. } | Request::SessionAction { .. }
        )));
    }

    #[test]
    fn notes_stay_where_they_were_added_and_hints_do_not_pile_up() {
        let mut harness = Harness::new();
        harness.add(conversation("c1", "Fix login", &[("you", "Fix login")]));
        harness.open("c1");
        harness.submit("/status");
        harness.update("c1", |view| {
            view.messages.push(Message {
                role: "agent".into(),
                text: "Login is fixed.".into(),
                sent: true,
                attempt: None,
                id: None,
            });
        });
        let screen = harness.render(100, 40);
        let note = screen.find("Project  demo-app").expect("status note");
        let reply = screen.find("Login is fixed.").expect("reply");
        assert!(
            note < reply,
            "the note keeps its place before the reply: {screen}"
        );

        let notes = harness.app.feed.len();
        harness.submit("/answer");
        harness.submit("/retryy");
        assert_eq!(harness.app.feed.len(), notes, "hints flash instead");

        harness.add(conversation("c2", "Add search", &[("you", "Add search")]));
        harness.open("c2");
        let screen = harness.render(100, 40);
        assert!(
            !screen.contains("Project  demo-app"),
            "notes stay in their conversation"
        );
    }

    fn finished_login_fix(harness: &mut Harness) {
        let mut view = conversation(
            "c1",
            "Fix login",
            &[
                ("you", "Fix the login redirect loop on expired sessions"),
                (
                    "agent",
                    "Expired sessions now clear the cookie before redirecting, so `/login` \
                     no longer bounces back to `/app`. Added a regression test.",
                ),
            ],
        );
        view.model = Some("opus".into());
        view.run = Some(run_summary(Some(220_000)));
        harness.add(view);
        harness.open("c1");
        harness.app.changes = changes();
    }

    #[test]
    fn a_finished_run_reads_as_one_card_with_its_evidence_and_next_steps() {
        let mut harness = Harness::new();
        finished_login_fix(&mut harness);
        let screen = harness.render(100, 34);
        for expected in [
            "READY",
            "Claude Code · opus",
            "3m 52s",
            "Expired sessions now clear the cookie",
            "prepare 4.1s",
            "work 3m 40s",
            "14 reads",
            "3 files +48 −19",
            "pnpm test passed in 8.2s",
            "src/auth/session.test.ts",
            "/review",
            "/merge",
        ] {
            assert!(screen.contains(expected), "missing {expected}: {screen}");
        }
        assert!(
            screen.contains("check 8.2s"),
            "the last stage keeps its label: {screen}"
        );
        assert_card_whole(&screen);
    }

    /// Every row inside the run card reaches its right edge, so nothing
    /// wrapped past it.
    fn assert_card_whole(screen: &str) {
        for line in screen.lines().filter(|line| line.starts_with(" │ │")) {
            assert!(
                line.ends_with("│ │"),
                "row overflows the card: {line}\n{screen}"
            );
        }
    }

    #[test]
    fn a_result_that_just_arrived_decodes_into_place_once() {
        let mut harness = Harness::new();
        finished_login_fix(&mut harness);
        let settled = harness.render(100, 34);
        let run = harness.app.view.as_ref().unwrap().run_id.clone().unwrap();
        let ago = |ms| std::time::Instant::now() - std::time::Duration::from_millis(ms);
        harness.app.reveal = Some((run.clone(), ago(250)));
        let decoding = harness.render(100, 34);
        assert_ne!(decoding, settled, "{decoding}");
        assert!(super::super::render::card_revealing(&harness.app));
        harness.app.reveal = Some((run, ago(2_000)));
        assert_eq!(harness.render(100, 34), settled);
    }

    #[test]
    fn running_work_shows_its_stages_and_newest_steps_live() {
        let mut harness = Harness::new();
        let mut view = conversation("c1", "Fix login", &[("you", "Fix the login redirect loop")]);
        view.status = Some(RunStatus::Running);
        view.partial = "The redirect check runs before the session is cleared".into();
        view.run = Some(run_summary(None));
        harness.add(view);
        harness.open("c1");
        let settled = std::time::Instant::now() - std::time::Duration::from_secs(1);
        *harness.app.newest_step.borrow_mut() = Some(("Running pnpm".into(), settled));
        let screen = harness.render(100, 34);
        for expected in [
            "WORKING",
            "The redirect check runs before",
            "prepare 4.1s",
            "Reading src/auth/redirect.ts",
            "Running pnpm",
            "Esc Esc stop",
        ] {
            assert!(screen.contains(expected), "missing {expected}: {screen}");
        }
        assert_card_whole(&screen);
    }

    #[test]
    fn narrow_terminals_keep_the_card_whole() {
        let mut harness = Harness::new();
        finished_login_fix(&mut harness);
        let screen = harness.render(62, 30);
        assert!(screen.contains("READY"), "{screen}");
        assert!(screen.contains("pnpm test passed"), "{screen}");
        assert_card_whole(&screen);
    }

    #[test]
    fn the_board_lists_what_needs_you_first_and_opens_the_chosen_conversation() {
        let mut harness = Harness::new();
        let mut done = conversation(
            "c1",
            "Fix login",
            &[("you", "Fix login"), ("agent", "Fixed.")],
        );
        done.run = Some(run_summary(Some(220_000)));
        harness.add(done);
        let mut busy = conversation("c2", "Add search", &[("you", "Add search")]);
        busy.status = Some(RunStatus::Running);
        busy.agent = Some("Codex".into());
        busy.step = Some("Running checks".into());
        harness.add(busy);
        let mut asking = conversation("c3", "Pick a database", &[("you", "Set up reporting")]);
        asking.status = Some(RunStatus::Running);
        asking.questions = vec![question(
            &asking,
            "Postgres or SQLite?",
            &["Postgres", "SQLite"],
        )];
        harness.add(asking);
        harness.open("c1");
        harness.submit("/board");

        let screen = harness.render(100, 24);
        // Board rows, not the tabs above them, which show titles too.
        let row = |title: &str| {
            screen
                .lines()
                .position(|line| line.contains(title) && !line.contains('×'))
                .unwrap_or_else(|| panic!("no {title}: {screen}"))
        };
        assert!(row("Pick a database") < row("Add search"), "{screen}");
        assert!(row("Add search") < row("Fix login"), "{screen}");
        for expected in [
            "NEEDS YOU",
            "asking a question",
            "WORKING",
            "Running checks",
            "READY",
        ] {
            assert!(screen.contains(expected), "missing {expected}: {screen}");
        }
        assert!(screen.contains("1 need you · 1 working"), "{screen}");

        harness.key(KeyCode::Enter);
        assert_eq!(harness.app.session.as_deref(), Some("c3"));
        // The board closes; the conversation's own question docks instead.
        assert!(harness
            .app
            .picker
            .as_ref()
            .is_none_or(|picker| picker.kind != super::super::pickers::PickerKind::Board));
    }

    #[test]
    fn a_tip_sits_under_an_empty_input_and_changes_only_when_something_is_sent() {
        let mut harness = Harness::new();
        finished_login_fix(&mut harness);
        let screen = harness.render(100, 34);
        let tip = screen
            .lines()
            .find(|line| line.contains("Tip:"))
            .unwrap_or_else(|| panic!("no tip: {screen}"))
            .to_string();
        let input = screen.lines().position(|line| line.contains("❯")).unwrap();
        let tip_row = screen
            .lines()
            .position(|line| line.contains("Tip:"))
            .unwrap();
        assert!(tip_row > input, "the tip is under the input: {screen}");
        harness.app.last_tip_change =
            std::time::Instant::now() - std::time::Duration::from_secs(30);
        assert!(
            harness.app.framed.get() && !harness.app.rotate_tip_if_elapsed(),
            "a framed tip does not change on a timer"
        );

        harness.type_text("hel");
        let typing = harness.render(100, 34);
        assert!(!typing.contains("Tip:"), "typing hides the tip: {typing}");

        harness.key(KeyCode::Enter);
        let after = harness.render(100, 34);
        let next = after
            .lines()
            .find(|line| line.contains("Tip:"))
            .unwrap_or("");
        assert_ne!(next, tip, "sending moves to the next tip: {after}");
    }

    #[test]
    fn the_start_screen_wordmark_glitches_now_and_then_and_waits_while_unfocused() {
        let mut harness = Harness::new();
        let settled = harness.render(100, 30);
        let ago =
            |seconds: f32| std::time::Instant::now() - std::time::Duration::from_secs_f32(seconds);
        harness.app.intro.set(Some(ago(3.3)));
        assert!(super::super::render::wordmark_glitch(&harness.app).is_some());
        let glitching = harness.render(100, 30);
        assert_ne!(glitching, settled, "{glitching}");

        harness.app.focused = false;
        assert!(super::super::render::wordmark_glitch(&harness.app).is_none());
        harness.app.focused = true;
        harness.app.intro.set(Some(ago(10.0)));
        assert!(super::super::render::wordmark_glitch(&harness.app).is_none());
    }

    #[test]
    fn the_run_card_s_commands_and_files_are_clickable() {
        let mut harness = Harness::new();
        finished_login_fix(&mut harness);
        harness.render(100, 34);
        harness.click(Click::File(1));
        assert!(harness.app.panel_shown());
        assert_eq!(harness.app.selected_index(), 1);

        harness.app.toggle_panel();
        harness.render(100, 34);
        harness.click(Click::Command("merge"));
        assert!(
            harness
                .requests()
                .iter()
                .any(|request| matches!(request, Request::MergePrepare { .. })),
            "clicking /merge prepares the merge"
        );
    }

    #[test]
    fn menus_pickers_and_the_board_choose_the_clicked_row() {
        let mut harness = Harness::new();
        harness.add(conversation("c1", "Fix login", &[("you", "Fix login")]));
        harness.add(conversation("c2", "Add search", &[("you", "Add search")]));
        harness.open("c1");
        harness.submit("/board");
        harness.render(100, 30);
        let row = harness
            .app
            .picker
            .as_ref()
            .unwrap()
            .shown()
            .iter()
            .position(|index| {
                harness.app.picker.as_ref().unwrap().items[*index].label == "Add search"
            })
            .unwrap();
        harness.click(Click::Row(row));
        assert_eq!(harness.app.session.as_deref(), Some("c2"));

        harness.type_text("/boa");
        harness.render(100, 30);
        harness.click(Click::Menu(0));
        assert!(harness
            .app
            .picker
            .as_ref()
            .is_some_and(|picker| picker.kind == super::super::pickers::PickerKind::Board));
    }

    #[test]
    fn a_tip_that_names_a_command_puts_it_in_the_input() {
        let mut harness = Harness::new();
        harness.app.tip_index = super::super::render::TIPS
            .iter()
            .position(|tip| tip.contains("`/board`"))
            .unwrap();
        harness.render(100, 30);
        harness.click(Click::Type("/board"));
        assert_eq!(harness.app.editor.text(), "/board");
    }

    /// The session actions the host received, in order.
    fn actions(harness: &Harness) -> Vec<String> {
        harness
            .requests()
            .into_iter()
            .filter_map(|request| match request {
                Request::SessionAction { action, .. } => Some(action.to_string()),
                Request::MergePrepare { .. } => Some("prepare".into()),
                Request::MergeApply { .. } => Some("apply".into()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn merge_pauses_before_preparing_and_resumes_when_it_does_not_go_ahead() {
        let mut harness = Harness::new();
        finished_login_fix(&mut harness);
        let plan = |status: &str| {
            serde_json::from_value(serde_json::json!({
                "id": "plan-1", "status": status, "targetBranch": "main",
                "files": ["src/auth/session.ts"], "conflicts": [],
                "commitMessage": "Fix login", "cleanup": false
            }))
            .unwrap()
        };
        harness.host.lock().unwrap().reply = Some(Box::new(move |request| match request {
            Request::MergePrepare { .. } => Some(Response::Merge {
                plan: plan("ready"),
            }),
            Request::MergeApply { .. } => Some(Response::Merge {
                plan: plan("applied"),
            }),
            _ => None,
        }));
        harness.submit("/merge");
        assert_eq!(actions(&harness), ["pause", "prepare"]);
        // "Not now" declines and resumes the conversation.
        harness.key(KeyCode::Down);
        harness.key(KeyCode::Enter);
        assert_eq!(actions(&harness), ["pause", "prepare", "resume"]);

        harness.submit("/merge");
        harness.key(KeyCode::Enter);
        assert_eq!(
            actions(&harness)[3..],
            ["pause", "prepare", "apply"],
            "a confirmed merge keeps the conversation paused"
        );

        // A merge the host refuses to prepare resumes too.
        harness.host.lock().unwrap().reply = Some(Box::new(|request| match request {
            Request::MergePrepare { .. } => Some(Response::Error {
                message: "Nothing to merge".into(),
            }),
            _ => None,
        }));
        harness.submit("/merge");
        assert_eq!(actions(&harness)[6..], ["pause", "prepare", "resume"]);
    }

    #[test]
    fn pr_names_the_change_request_as_its_code_host_does() {
        let mut harness = Harness::new();
        finished_login_fix(&mut harness);
        // A host that does not know the request keeps GitHub's words.
        harness.submit("/pr");
        let screen = harness.render(100, 34);
        assert!(
            screen.contains("open a pull request") && screen.contains("Open a draft pull request"),
            "{screen}"
        );
        harness.key(KeyCode::Esc);

        harness.host.lock().unwrap().reply = Some(Box::new(|request| match request {
            Request::CodeHost { .. } => Some(Response::CodeHost {
                kind: "gitlab".into(),
            }),
            _ => None,
        }));
        harness.submit("/pr");
        let screen = harness.render(100, 34);
        assert!(
            screen.contains("open a merge request")
                && screen.contains("Open a draft merge request"),
            "{screen}"
        );
        assert!(!screen.contains("pull request"), "{screen}");
    }

    #[test]
    fn switching_tabs_never_flashes_the_start_screen() {
        let mut harness = Harness::new();
        harness.add(conversation(
            "c1",
            "Fix login",
            &[("you", "Fix login"), ("agent", "Login is fixed.")],
        ));
        harness.add(conversation("c2", "Add search", &[("you", "Add search")]));
        harness.open("c1");
        harness.open("c2");
        // Before the host answers, the switch shows the conversation as last seen.
        harness.app.show(Some("c1".into()));
        let screen = harness.render(100, 30);
        assert!(!screen.contains("orchestrated"), "{screen}");
        assert!(screen.contains("Login is fixed."), "{screen}");
        // One never read shows nothing until it is, not the start screen.
        harness.add(conversation(
            "c3",
            "Pick a database",
            &[("you", "Set up reporting")],
        ));
        harness.app.show(Some("c3".into()));
        let screen = harness.render(100, 30);
        assert!(!screen.contains("orchestrated"), "{screen}");
    }

    #[test]
    fn a_proposed_swarm_round_shows_in_the_plan_panel_and_approves_with_a_command() {
        let mut harness = Harness::new();
        finished_login_fix(&mut harness);
        let plan = crate::protocol::PlanView {
            id: "plan-1".into(),
            title: "Add CSV export".into(),
            status: "running".into(),
            revision: Some(1),
            progress: Some(
                "swarm (beta) round 1/5 · next round waits for your approval · 2/2 tasks checked"
                    .into(),
            ),
            next_round: vec!["Add the button".into()],
            ..Default::default()
        };
        harness.host.lock().unwrap().reply = Some(Box::new(move |request| match request {
            Request::PlanDetail { .. } | Request::PlanAction { .. } => Some(Response::Plan {
                plan: Box::new(plan.clone()),
            }),
            _ => None,
        }));
        harness.app.open_plan("plan-1".into());
        let screen = harness.render(140, 40);
        assert!(screen.contains("Next round waits for you"), "{screen}");
        assert!(screen.contains("· Add the button"), "{screen}");
        harness.submit("/rounds later");
        harness.submit("/rounds approve");
        let sent: Vec<(String, String)> = harness
            .requests()
            .into_iter()
            .filter_map(|request| match request {
                Request::PlanAction { action, text, .. } => Some((action.to_string(), text)),
                _ => None,
            })
            .collect();
        assert_eq!(sent, [("rounds".to_string(), "approve".to_string())]);
    }

    /// Many short turns, every tenth of them about login.
    fn long_conversation(harness: &mut Harness) {
        let texts: Vec<String> = (0..40)
            .map(|index| {
                if index % 10 == 0 {
                    format!("Check the login flow {index}")
                } else {
                    format!("Filler line {index}")
                }
            })
            .collect();
        let messages: Vec<(&str, &str)> = texts
            .iter()
            .enumerate()
            .map(|(index, text)| (if index % 2 == 0 { "you" } else { "agent" }, text.as_str()))
            .collect();
        harness.add(conversation("c1", "Long", &messages));
        harness.open("c1");
        harness.render(100, 20);
    }

    #[test]
    fn find_steps_through_the_messages_that_match() {
        let mut harness = Harness::new();
        long_conversation(&mut harness);
        harness.submit("/find LOGIN");
        let find = harness.app.find.as_ref().expect("a search");
        assert_eq!(find.matches, [0, 10, 20, 30]);
        assert_eq!(find.current, 3, "the newest match shows first");

        harness.key_with(KeyCode::Char('N'), KeyModifiers::SHIFT);
        assert_eq!(harness.app.find.as_ref().unwrap().current, 2);
        assert!(harness.app.scroll_top.is_some());
        let screen = harness.render(100, 20);
        assert!(screen.contains("Check the login flow 20"), "{screen}");
        assert!(harness.app.editor.is_empty(), "n and N are not typed");

        harness.key(KeyCode::Char('n'));
        assert_eq!(harness.app.find.as_ref().unwrap().current, 3);
        harness.key(KeyCode::Esc);
        assert!(harness.app.find.is_none());
        assert!(harness.app.scroll_top.is_none());

        harness.submit("/find nothing like this");
        assert!(harness.app.find.is_none());
        // Ctrl+F on an empty input starts a search.
        harness.key_with(KeyCode::Char('f'), KeyModifiers::CONTROL);
        assert_eq!(harness.app.editor.text(), "/find ");
    }

    #[test]
    fn alt_arrows_step_between_your_own_messages_and_end_returns() {
        let mut harness = Harness::new();
        long_conversation(&mut harness);
        harness.key_with(KeyCode::Up, KeyModifiers::ALT);
        let first = harness.app.scroll_top.expect("scrolled to a message");
        harness.key_with(KeyCode::Up, KeyModifiers::ALT);
        let second = harness.app.scroll_top.expect("scrolled further");
        assert!(second < first);
        let rows = harness.app.message_rows.borrow().clone();
        assert!(rows.iter().step_by(2).any(|row| *row == second), "{rows:?}");
        harness.key_with(KeyCode::Down, KeyModifiers::ALT);
        assert_eq!(harness.app.scroll_top, Some(first));

        // Messages that arrive while scrolled back are counted, not jumped to.
        harness.update("c1", |view| {
            view.messages.push(Message {
                role: "agent".into(),
                text: "One more reply".into(),
                sent: true,
                attempt: None,
                id: None,
            });
        });
        assert_eq!(harness.app.new_below, 1);
        let screen = harness.render(100, 20);
        assert!(screen.contains("1 new below"), "{screen}");
        harness.key(KeyCode::End);
        assert!(harness.app.scroll_top.is_none());
    }

    #[test]
    fn context_and_rename_ask_the_app() {
        let mut harness = Harness::new();
        harness.add(conversation("c1", "Fix login", &[("you", "Fix login")]));
        harness.open("c1");
        // An app that predates the request says so instead of showing zeros.
        harness.submit("/context");
        let screen = harness.render(100, 30);
        assert!(screen.contains("needs a newer Jackalope app"), "{screen}");

        harness.host.lock().unwrap().reply = Some(Box::new(|request| match request {
            Request::Context { .. } => Some(Response::Context {
                context: crate::protocol::ContextView {
                    used: Some(50_000),
                    window: Some(200_000),
                    input: 1_200,
                    output: 3_400,
                    turns: 1,
                    ..Default::default()
                },
            }),
            _ => None,
        }));
        harness.submit("/context");
        let screen = harness.render(100, 30);
        assert!(
            screen.contains("Context  50.0k of 200.0k tokens (25%)"),
            "{screen}"
        );
        assert!(screen.contains("1.2k in · 3.4k out"), "{screen}");

        harness.submit("/rename Login redirect loop");
        assert!(harness.requests().iter().any(|request| matches!(
            request,
            Request::Rename { session_id, title }
                if session_id == "c1" && title == "Login redirect loop"
        )));
    }

    #[test]
    fn rewind_asks_before_going_back_and_returns_the_message() {
        let mut harness = Harness::new();
        harness.add(conversation(
            "c1",
            "Fix login",
            &[("you", "Fix login"), ("agent", "Done.")],
        ));
        harness.open("c1");
        harness.host.lock().unwrap().reply = Some(Box::new(|request| match request {
            Request::RewindTurns { .. } => Some(Response::RewindTurns {
                turns: vec![crate::protocol::RewindTurn {
                    run_id: "run-1".into(),
                    latest_run_id: "run-2".into(),
                    turn: 1,
                    undone: 2,
                    prompt: "Fix login".into(),
                }],
                undo: None,
            }),
            Request::Rewind { .. } => Some(Response::Rewound {
                prompt: "Fix login".into(),
            }),
            _ => None,
        }));
        harness.submit("/rewind");
        let screen = harness.render(100, 30);
        assert!(screen.contains("1. Fix login"), "{screen}");
        assert!(screen.contains("undoes 2 turns"), "{screen}");
        harness.key(KeyCode::Enter);
        let rewinds = |harness: &Harness| {
            harness
                .requests()
                .iter()
                .filter(|request| matches!(request, Request::Rewind { .. }))
                .count()
        };
        assert_eq!(rewinds(&harness), 0, "choosing a turn only asks");
        let screen = harness.render(100, 30);
        assert!(
            screen.contains("Rewind to before \"Fix login\"?"),
            "{screen}"
        );
        harness.key(KeyCode::Enter);
        assert!(harness.requests().iter().any(|request| matches!(
            request,
            Request::Rewind { run_id, latest_run_id, .. }
                if run_id == "run-1" && latest_run_id == "run-2"
        )));
        assert_eq!(harness.app.editor.text(), "Fix login");
    }

    #[test]
    fn permissions_lists_the_rules_and_where_they_change() {
        let mut harness = Harness::new();
        harness.host.lock().unwrap().reply = Some(Box::new(|request| match request {
            Request::Capabilities { .. } => Some(Response::Capabilities {
                connections: vec![crate::protocol::CapabilityRow {
                    name: "linear".into(),
                    detail: "project · http".into(),
                }],
                skills: Vec::new(),
                rules: vec!["cargo test".into()],
            }),
            _ => None,
        }));
        harness.submit("/permissions");
        let screen = harness.render(110, 30);
        for expected in ["Routine requests", "cargo test", "Review or remove rules"] {
            assert!(screen.contains(expected), "missing {expected}: {screen}");
        }
        harness.key(KeyCode::Esc);
        harness.submit("/mcp");
        let screen = harness.render(110, 30);
        assert!(screen.contains("linear"), "{screen}");
        assert!(screen.contains("Tool connections · 1"), "{screen}");
    }

    #[test]
    fn the_board_peeks_and_answers_without_leaving() {
        let mut harness = Harness::new();
        harness.add(conversation("c1", "Fix login", &[("you", "Fix login")]));
        let mut asking = conversation("c3", "Pick a database", &[("you", "Set up reporting")]);
        asking.status = Some(RunStatus::Running);
        asking.questions = vec![question(
            &asking,
            "Postgres or SQLite?",
            &["Postgres", "SQLite"],
        )];
        harness.add(asking);
        harness.open("c1");
        harness.submit("/board");
        // The conversation that needs you is the first row.
        harness.key(KeyCode::Char(' '));
        let screen = harness.render(110, 30);
        for expected in ["ASKS", "Postgres or SQLite?", "1 Postgres", "2 SQLite"] {
            assert!(screen.contains(expected), "missing {expected}: {screen}");
        }
        harness.key(KeyCode::Char('2'));
        assert!(harness.requests().iter().any(|request| matches!(
            request,
            Request::Answer { text, .. } if text == "SQLite"
        )));
        assert_eq!(
            harness.app.session.as_deref(),
            Some("c1"),
            "still on the board"
        );
        assert!(harness
            .app
            .picker_is(super::super::pickers::PickerKind::Board));

        // A typed reply goes to the peeked conversation as its next message.
        harness.key(KeyCode::Esc);
        harness.key(KeyCode::Down);
        harness.key(KeyCode::Char(' '));
        let peeked = harness.app.peek.as_ref().expect("a peek").id.clone();
        harness.type_text("also add tests");
        harness.key(KeyCode::Enter);
        assert!(harness.requests().iter().any(|request| matches!(
            request,
            Request::Send { session_id, text, .. }
                if *session_id == peeked && text == "also add tests"
        )));
    }

    #[test]
    fn alt_zero_goes_to_the_conversation_that_needs_you() {
        let mut harness = Harness::new();
        harness.add(conversation("c1", "Fix login", &[("you", "Fix login")]));
        let mut asking = conversation("c3", "Pick a database", &[("you", "Set up reporting")]);
        asking.status = Some(RunStatus::Running);
        asking.questions = vec![question(&asking, "Postgres or SQLite?", &[])];
        harness.add(asking);
        harness.open("c1");
        harness.submit("/board");
        harness.key_with(KeyCode::Char('0'), KeyModifiers::ALT);
        assert_eq!(harness.app.session.as_deref(), Some("c3"));
        assert!(!harness
            .app
            .picker_is(super::super::pickers::PickerKind::Board));
    }

    #[test]
    fn ctrl_g_edits_the_draft_and_line_ranges_pass_through() {
        let mut harness = Harness::new();
        harness.type_text("Fix the login page");
        harness.key_with(KeyCode::Char('g'), KeyModifiers::CONTROL);
        assert!(harness.app.prompt_edit);
        assert!(!harness.app.plan_edit);
        harness.app.prompt_edit = false;

        harness.type_text(" @src/main.rs#L10-40");
        assert!(harness.app.mention_matches().is_empty());
        harness.key(KeyCode::Enter);
        assert!(harness.requests().iter().any(|request| matches!(
            request,
            Request::StartSession { text, .. }
                if text == "Fix the login page @src/main.rs#L10-40"
        )));
    }

    #[test]
    fn attach_adds_the_line_the_app_writes() {
        let mut harness = Harness::new();
        harness.submit("/attach /no/such/file.png");
        assert!(harness.app.editor.is_empty());
        let image =
            std::env::temp_dir().join(format!("jackalope-harness-{}.png", std::process::id()));
        std::fs::write(&image, b"png").unwrap();
        harness.type_text("Match this");
        harness.app.attach_path(&image);
        assert_eq!(
            harness.app.editor.text(),
            format!("Match this\nAttached image: {}\n", image.display())
        );
        let _ = std::fs::remove_file(&image);
    }

    #[test]
    fn doctor_checks_the_app_and_this_terminal() {
        let mut harness = Harness::new();
        harness.submit("/doctor");
        let screen = harness.render(120, 50);
        for expected in ["App", "Protocol", "Git", "Notify"] {
            assert!(screen.contains(expected), "missing {expected}: {screen}");
        }
    }
}
