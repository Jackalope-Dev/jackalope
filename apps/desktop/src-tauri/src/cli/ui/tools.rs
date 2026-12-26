//! Commands about the conversation and its surroundings rather than the work:
//! `/context`, `/rename`, `/doctor`, `/login`, `/upgrade`, `/feedback`,
//! `/mcp`, `/skills`, `/permissions`, `/expand`, `/attach`, `/rewind` and
//! `/undo`.
//!
//! Each asks the app with a request an older app does not know. Such an app
//! answers with an error, which is shown as a prompt to update.

use super::feed::Tone;
use super::pickers::{Action, Item, Picker, PickerKind};
use super::App;
use crate::clipboard;
use crate::doctor;
use crate::protocol::{CapabilityRow, ContextView, Request, Response, RewindTurn};
use std::path::{Path, PathBuf};

const OLDER_APP: &str = "This needs a newer Jackalope app. Update it, then try again.";

/// A token count as people say it: `812`, `45.2k`, `1.3M`.
pub(super) fn tokens(count: u64) -> String {
    match count {
        0..=999 => count.to_string(),
        1_000..=999_999 => format!("{:.1}k", count as f64 / 1_000.0),
        _ => format!("{:.1}M", count as f64 / 1_000_000.0),
    }
}

/// Context use on one line: `45.2k of 200.0k tokens (23%)`.
fn context_use(context: &ContextView) -> Option<String> {
    let used = context.used?;
    Some(match context.window.filter(|window| *window > 0) {
        Some(window) => format!(
            "{} of {} tokens ({}%)",
            tokens(used),
            tokens(window),
            (used.saturating_mul(100) / window).min(100)
        ),
        None => format!("{} tokens", tokens(used)),
    })
}

/// What `/context` shows.
fn context_lines(context: &ContextView) -> Vec<String> {
    let mut lines = vec![format!(
        "Context  {}",
        context_use(context).unwrap_or_else(|| "not reported by this agent".into())
    )];
    if context.turns == 0 {
        lines.push("Tokens   no turn has finished yet".into());
        return lines;
    }
    lines.push(format!(
        "Tokens   {} in · {} out · {} cached · {} cache writes",
        tokens(context.input),
        tokens(context.output),
        tokens(context.cache_read),
        tokens(context.cache_write)
    ));
    let turns = if context.turns == 1 {
        "1 turn".to_string()
    } else {
        format!("{} turns", context.turns)
    };
    lines.push(match context.cost_usd {
        Some(cost) => format!("Cost     ${cost:.2} estimated over {turns}"),
        None => format!("Cost     not reported · {turns}"),
    });
    if context.unreported {
        lines.push("         Some turns reported no usage, so the totals are a floor.".into());
    }
    lines
}

/// The line that attaches `path` to a message, as the app's composer writes it.
fn attachment_line(path: &Path) -> String {
    let kind = if is_image(path) { "image" } else { "file" };
    format!("Attached {kind}: {}", path.display())
}

fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            matches!(
                extension.to_ascii_lowercase().as_str(),
                "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp"
            )
        })
}

/// `text` without the quotes a terminal or shell puts around a dropped path.
fn unquoted(text: &str) -> &str {
    let text = text.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = text
            .strip_prefix(quote)
            .and_then(|rest| rest.strip_suffix(quote))
        {
            return inner;
        }
    }
    text
}

/// The image file a paste names, when the paste is nothing but its path.
pub(super) fn pasted_image(text: &str) -> Option<PathBuf> {
    let text = unquoted(text);
    if text.is_empty() || text.contains('\n') {
        return None;
    }
    let path = PathBuf::from(text);
    (path.is_absolute() && is_image(&path) && path.is_file()).then_some(path)
}

/// The turn a `/rewind` row names, shortened to fit one line.
fn turn_label(turn: &RewindTurn) -> String {
    let prompt = turn.prompt.split_whitespace().collect::<Vec<_>>().join(" ");
    let short: String = prompt.chars().take(72).collect();
    if short.len() < prompt.len() {
        format!("{short}…")
    } else {
        short
    }
}

impl App {
    /// Sends a request only newer apps know, noting failures. `None` when it
    /// failed or the app is too old to know it.
    fn ask(&mut self, request: Request) -> Option<Response> {
        match self.connection.send(&request) {
            Ok(Response::Error { message }) => {
                let message = if message.starts_with("Unrecognized request") {
                    OLDER_APP.to_string()
                } else {
                    message
                };
                self.note_tone(message, Tone::Warning);
                None
            }
            Ok(response) => Some(response),
            Err(error) => {
                self.note_tone(
                    format!("Lost contact with Jackalope: {error}"),
                    Tone::Danger,
                );
                None
            }
        }
    }

    /// `/context`: how full the context is, tokens and cost so far.
    pub(super) fn context(&mut self) {
        let Some(session_id) = self.session.clone() else {
            self.flash("Open a conversation to see its context", Tone::Muted);
            return;
        };
        match self.ask(Request::Context { session_id }) {
            Some(Response::Context { context }) => self.note_lines(context_lines(&context)),
            Some(_) => self.note_tone(OLDER_APP, Tone::Warning),
            None => {}
        }
    }

    /// The context line `/status` adds, when the app can tell.
    pub(super) fn context_summary(&mut self) -> Option<String> {
        let session_id = self.session.clone()?;
        match self.connection.send(&Request::Context { session_id }) {
            Ok(Response::Context { context }) => {
                let spent = format!(
                    "{} in · {} out",
                    tokens(context.input),
                    tokens(context.output)
                );
                Some(match context_use(&context) {
                    Some(used) => format!("{used} · {spent}"),
                    None => spent,
                })
            }
            _ => None,
        }
    }

    /// `/rename <title>`: retitles the open conversation.
    pub(super) fn rename(&mut self, title: &str) {
        let title = title.trim();
        let Some(session_id) = self.session.clone() else {
            self.flash("Open a conversation to rename it", Tone::Muted);
            return;
        };
        if title.is_empty() {
            self.flash("Add the new title: /rename <title>", Tone::Warning);
            return;
        }
        let request = Request::Rename {
            session_id,
            title: title.to_string(),
        };
        if self.ask(request).is_some() {
            self.flash(format!("Renamed to {title}"), Tone::Success);
            self.refresh_now();
        }
    }

    /// `/doctor`: what the terminal command depends on, with a fix per problem.
    pub(super) fn doctor(&mut self) {
        let agents = self
            .overview
            .as_ref()
            .map(|overview| overview.as_ref().map(|overview| overview.agents.clone()))
            .map(|agents| agents.map_err(Clone::clone));
        let checks = doctor::checks(Some(&self.handshake), agents, Some(self.enhanced));
        for check in checks {
            let tone = match check.state {
                doctor::State::Ok => Tone::Muted,
                doctor::State::Warn => Tone::Warning,
                doctor::State::Fail => Tone::Danger,
            };
            for line in check.lines() {
                self.note_tone(line, tone);
            }
        }
    }

    /// Adds each line as its own note: a note is drawn as one line.
    fn note_lines(&mut self, lines: impl IntoIterator<Item = String>) {
        for line in lines {
            self.note(line);
        }
    }

    /// `/login`: who each agent is signed in as, and how to connect one.
    pub(super) fn login(&mut self) {
        let Some(Ok(overview)) = &self.overview else {
            self.flash("Agents are still being read; try again", Tone::Muted);
            return;
        };
        let mut lines: Vec<String> = overview
            .agents
            .iter()
            .map(|agent| {
                format!(
                    "{:<14}{}",
                    agent.name,
                    super::pickers::agent_state_label(agent)
                )
            })
            .collect();
        lines.push(String::new());
        lines.push(
            "Agents sign in with their own accounts. To connect or switch one, open the app's \
             Agents page (/open), or run that agent's own command once and sign in there."
                .into(),
        );
        lines.push(
            "A Jackalope account, for sync and phone access, is in the app's Settings.".into(),
        );
        self.note_lines(lines);
    }

    /// `/upgrade`: the version in use and where updates come from.
    pub(super) fn upgrade(&mut self) {
        self.note(format!(
            "jackalope {} · the app installs updates itself and this command updates with it.",
            env!("CARGO_PKG_VERSION")
        ));
        self.note("Check for one in the app: Settings, then About.");
    }

    /// `/feedback`: opens the app's feedback form.
    pub(super) fn feedback(&mut self) {
        self.open_page("feedback", "Opened feedback in the app");
    }

    /// Shows a page of the app, or just the app when it is too old to be told
    /// which page.
    pub(super) fn open_page(&mut self, page: &str, done: &str) {
        let request = Request::OpenPage {
            page: page.to_string(),
        };
        match self.connection.send(&request) {
            Ok(Response::Error { .. }) => self.open_app(),
            Ok(_) => {
                self.handshake.windowed = true;
                self.flash(done, Tone::Muted);
            }
            Err(error) => self.note_tone(
                format!("Lost contact with Jackalope: {error}"),
                Tone::Danger,
            ),
        }
    }

    /// `/mcp`, `/skills` and `/permissions`: what this project's agents can
    /// use, read-only, each list ending with where it is changed.
    pub(super) fn capabilities(&mut self, which: &str) {
        let request = Request::Capabilities {
            project_id: self.project.id.clone(),
        };
        let (connections, skills, rules) = match self.ask(request) {
            Some(Response::Capabilities {
                connections,
                skills,
                rules,
            }) => (connections, skills, rules),
            Some(_) => {
                self.note_tone(OLDER_APP, Tone::Warning);
                return;
            }
            None => return,
        };
        let rows = |rows: Vec<CapabilityRow>| -> Vec<Item> {
            rows.into_iter()
                .map(|row| Item {
                    label: row.name,
                    detail: row.detail,
                    action: Action::Dismiss,
                })
                .collect()
        };
        let page = |label: &str, detail: &str, page: &'static str| Item {
            label: label.into(),
            detail: detail.into(),
            action: Action::OpenPage(page),
        };
        let (title, mut items, last) = match which {
            "mcp" => (
                format!("Tool connections · {}", connections.len()),
                rows(connections),
                page(
                    "Add or change connections in the app",
                    "Settings, then Connections",
                    "connections",
                ),
            ),
            "skills" => (
                format!("Skills · {}", skills.len()),
                rows(skills),
                page(
                    "Add or change skills in the app",
                    "Settings, then Skills",
                    "skills",
                ),
            ),
            _ => {
                let auto = self.project.settings.resolve().auto_approve;
                let mut items = vec![Item {
                    label: "Routine requests".into(),
                    detail: if auto {
                        "approved without asking; high-risk ones still ask · /settings changes this"
                            .into()
                    } else {
                        "every request asks first · /settings changes this".into()
                    },
                    action: Action::Tell("settings"),
                }];
                items.extend(rules.iter().map(|rule| Item {
                    label: rule.clone(),
                    detail: "always allowed in this project".into(),
                    action: Action::Dismiss,
                }));
                (
                    format!("Permissions · {} standing rules", rules.len()),
                    items,
                    page(
                        "Review or remove rules in the app",
                        "Project settings, then Permissions",
                        "permissions",
                    ),
                )
            }
        };
        items.push(last);
        self.picker = Some(Picker {
            kind: PickerKind::Choices,
            title,
            items,
            filter: String::new(),
            selected: 0,
            subject: None,
            checked: Vec::new(),
        });
    }

    /// `/expand [n]`: shows a step of the current turn in full; the newest
    /// when no number is given.
    pub(super) fn expand(&mut self, argument: &str) {
        let Some(steps) = self.view.as_ref().map(|view| view.activity.clone()) else {
            self.flash("Open a conversation to see its steps", Tone::Muted);
            return;
        };
        if steps.is_empty() {
            self.flash("This turn has no steps to show", Tone::Muted);
            return;
        }
        let argument = argument.trim();
        let index = if argument.is_empty() {
            steps.len() - 1
        } else {
            match argument.parse::<usize>() {
                Ok(number) if (1..=steps.len()).contains(&number) => number - 1,
                _ => {
                    self.flash(
                        format!("Steps are numbered 1 to {}: /expand <n>", steps.len()),
                        Tone::Warning,
                    );
                    return;
                }
            }
        };
        self.note(format!("Step {} of {}", index + 1, steps.len()));
        self.note_lines(steps[index].lines().map(str::to_string).collect::<Vec<_>>());
    }

    /// `/attach <path>`: attaches a file to the message being written.
    pub(super) fn attach(&mut self, argument: &str) {
        let argument = unquoted(argument);
        if argument.is_empty() {
            self.flash(
                "Add the file: /attach <path>. Alt+V attaches a copied image.",
                Tone::Warning,
            );
            return;
        }
        let mut path = PathBuf::from(argument);
        if path.is_relative() {
            if let Ok(directory) = std::env::current_dir() {
                path = directory.join(path);
            }
        }
        if !path.is_file() {
            self.flash(format!("No file at {}", path.display()), Tone::Warning);
            return;
        }
        self.attach_path(&path);
    }

    /// Adds the line that attaches `path` to the draft.
    pub(super) fn attach_path(&mut self, path: &Path) {
        let line = attachment_line(path);
        let text = self.editor.text();
        let lead = if text.is_empty() || text.ends_with('\n') {
            ""
        } else {
            "\n"
        };
        let draft = format!("{text}{lead}{line}\n");
        self.editor.set(draft);
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        self.flash(format!("Attached {name}"), Tone::Success);
    }

    /// Alt+V: attaches the image on the clipboard. The app keeps a copy in the
    /// project so the agent can still read it after the temporary file goes.
    pub(super) fn attach_clipboard(&mut self) {
        let Some(copied) = clipboard::image() else {
            self.flash("No image on the clipboard", Tone::Muted);
            return;
        };
        let request = Request::Attach {
            project_path: self.project.path.clone(),
            path: copied.display().to_string(),
        };
        match self.connection.send(&request) {
            Ok(Response::Attached { path }) => {
                let _ = std::fs::remove_file(&copied);
                self.attach_path(Path::new(&path));
            }
            // An older app cannot keep a copy; the temporary file still works.
            _ => self.attach_path(&copied),
        }
    }

    /// `/rewind`: lists earlier turns; choosing one asks before going back.
    pub(super) fn rewind(&mut self) {
        let Some(session_id) = self.session.clone() else {
            self.flash("Open a conversation to rewind it", Tone::Muted);
            return;
        };
        if self.working() {
            self.flash("Stop the agent before rewinding (/stop)", Tone::Warning);
            return;
        }
        let (turns, undo) = match self.ask(Request::RewindTurns { session_id }) {
            Some(Response::RewindTurns { turns, undo }) => (turns, undo),
            Some(_) => {
                self.note_tone(OLDER_APP, Tone::Warning);
                return;
            }
            None => return,
        };
        if turns.is_empty() && undo.is_none() {
            self.flash("No earlier turn can be rewound to", Tone::Muted);
            return;
        }
        // Newest first, as the turns nearest the mistake are wanted most.
        let mut items: Vec<Item> = turns
            .iter()
            .rev()
            .map(|turn| Item {
                label: format!("{}. {}", turn.turn, turn_label(turn)),
                detail: if turn.undone == 1 {
                    "undoes this turn".into()
                } else {
                    format!("undoes {} turns", turn.undone)
                },
                action: Action::ConfirmRewind(turn.clone()),
            })
            .collect();
        if let Some(run_id) = undo {
            items.push(Item {
                label: "Undo the last rewind".into(),
                detail: "puts back the turns and file changes it removed".into(),
                action: Action::UndoRewind(run_id),
            });
        }
        self.picker = Some(Picker {
            kind: PickerKind::Choices,
            title: "Rewind to before a turn · its message returns to the input".into(),
            items,
            filter: String::new(),
            selected: 0,
            subject: None,
            checked: Vec::new(),
        });
    }

    /// Asks before a rewind, saying what it undoes.
    pub(super) fn confirm_rewind(&mut self, turn: RewindTurn) {
        let undone = if turn.undone == 1 {
            "this turn".to_string()
        } else {
            format!("{} turns", turn.undone)
        };
        let items = vec![
            Item {
                label: "Rewind".into(),
                detail: format!("undoes {undone} and their file changes; /undo reverses it"),
                action: Action::Rewind(turn.clone()),
            },
            Item {
                label: "Cancel".into(),
                detail: "leave the conversation as it is".into(),
                action: Action::Dismiss,
            },
        ];
        self.picker = Some(Picker {
            kind: PickerKind::Choices,
            title: format!("Rewind to before \"{}\"?", turn_label(&turn)),
            items,
            filter: String::new(),
            selected: 0,
            subject: None,
            checked: Vec::new(),
        });
    }

    /// Rewinds, and puts the turn's message back in the input to edit.
    pub(super) fn apply_rewind(&mut self, turn: RewindTurn) {
        let Some(session_id) = self.session.clone() else {
            return;
        };
        let request = Request::Rewind {
            session_id,
            run_id: turn.run_id,
            latest_run_id: turn.latest_run_id,
        };
        match self.ask(request) {
            Some(Response::Rewound { prompt }) => {
                if self.editor.is_empty() {
                    self.editor.set(prompt);
                }
                self.flash(
                    "Rewound · edit the message and send, or /undo",
                    Tone::Success,
                );
                self.refresh_now();
            }
            Some(_) => self.note_tone(OLDER_APP, Tone::Warning),
            None => {}
        }
    }

    /// `/undo`: reverses the last rewind, when one can still be undone.
    pub(super) fn undo(&mut self) {
        let Some(session_id) = self.session.clone() else {
            self.flash("Open a conversation first", Tone::Muted);
            return;
        };
        let request = Request::RewindTurns { session_id };
        match self.ask(request) {
            Some(Response::RewindTurns {
                undo: Some(run_id), ..
            }) => self.undo_rewind(run_id),
            Some(Response::RewindTurns { .. }) => {
                self.flash("There is no rewind to undo", Tone::Muted)
            }
            Some(_) => self.note_tone(OLDER_APP, Tone::Warning),
            None => {}
        }
    }

    pub(super) fn undo_rewind(&mut self, run_id: String) {
        let Some(session_id) = self.session.clone() else {
            return;
        };
        if self
            .ask(Request::UndoRewind { session_id, run_id })
            .is_some()
        {
            self.flash("Rewind undone", Tone::Success);
            self.refresh_now();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_counts_read_as_people_say_them() {
        assert_eq!(tokens(812), "812");
        assert_eq!(tokens(45_200), "45.2k");
        assert_eq!(tokens(1_300_000), "1.3M");
    }

    #[test]
    fn context_shows_use_totals_and_cost() {
        let context = ContextView {
            used: Some(50_000),
            window: Some(200_000),
            input: 1_200,
            output: 3_400,
            cache_read: 90_000,
            cache_write: 0,
            cost_usd: Some(0.4),
            turns: 2,
            unreported: false,
        };
        assert_eq!(
            context_lines(&context),
            [
                "Context  50.0k of 200.0k tokens (25%)",
                "Tokens   1.2k in · 3.4k out · 90.0k cached · 0 cache writes",
                "Cost     $0.40 estimated over 2 turns",
            ]
        );
        let unknown = ContextView::default();
        assert_eq!(
            context_lines(&unknown),
            [
                "Context  not reported by this agent",
                "Tokens   no turn has finished yet",
            ]
        );
    }

    #[test]
    fn attachments_are_written_as_the_app_writes_them() {
        assert_eq!(
            attachment_line(Path::new("/tmp/shot.PNG")),
            "Attached image: /tmp/shot.PNG"
        );
        assert_eq!(
            attachment_line(Path::new("/tmp/notes.txt")),
            "Attached file: /tmp/notes.txt"
        );
        assert_eq!(unquoted(" \"/a b/c.png\" "), "/a b/c.png");
        assert_eq!(unquoted("'/a/c.png'"), "/a/c.png");
        assert_eq!(pasted_image("fix the\nlogin page"), None);
        assert_eq!(pasted_image("/no/such/file.png"), None);
        assert_eq!(pasted_image("notes.png"), None);
    }

    #[test]
    fn a_long_turn_is_shortened_for_its_row() {
        let turn = RewindTurn {
            prompt: "fix\n the   login".into(),
            ..RewindTurn::default()
        };
        assert_eq!(turn_label(&turn), "fix the login");
        let long = RewindTurn {
            prompt: "x".repeat(100),
            ..RewindTurn::default()
        };
        assert_eq!(turn_label(&long).chars().count(), 73);
    }
}
