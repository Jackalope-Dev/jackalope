//! Desktop notifications through the terminal, for work that finishes or needs
//! the person while the terminal is in the background. Terminals disagree on
//! the escape sequence, so one is sent only to a terminal known to show it;
//! everywhere else the bell alone says to come back. `JACKALOPE_NOTIFY=0`
//! turns notifications off.

use crate::prefs;
use std::io::Write;

/// The notification sequence a terminal understands.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    /// iTerm2's `OSC 9`, which Ghostty and WezTerm also show.
    Osc9,
    /// rxvt's `OSC 777;notify`, which foot shows.
    Osc777,
    /// kitty's `OSC 99`.
    Osc99,
}

impl Kind {
    pub fn label(self) -> &'static str {
        match self {
            Kind::Osc9 => "OSC 9",
            Kind::Osc777 => "OSC 777",
            Kind::Osc99 => "OSC 99",
        }
    }
}

/// The sequence for the terminal `variable` describes, or `None` for one not
/// known to show notifications. A multiplexer would need each sequence wrapped
/// for the terminal outside it, so none is sent inside one.
fn detect(variable: impl Fn(&str) -> Option<String>) -> Option<Kind> {
    if variable("TMUX").is_some() || variable("STY").is_some() {
        return None;
    }
    if variable("KITTY_WINDOW_ID").is_some() {
        return Some(Kind::Osc99);
    }
    let program = variable("TERM_PROGRAM").unwrap_or_default();
    if ["iTerm.app", "ghostty", "WezTerm"].contains(&program.as_str())
        || variable("WEZTERM_PANE").is_some()
    {
        return Some(Kind::Osc9);
    }
    let term = variable("TERM").unwrap_or_default();
    if term.starts_with("foot") || term.starts_with("rxvt") {
        return Some(Kind::Osc777);
    }
    None
}

/// Whether `JACKALOPE_NOTIFY=0` turned notifications off.
pub fn off() -> bool {
    prefs::env_flag("JACKALOPE_NOTIFY") == Some(false)
}

/// The sequence this terminal gets, unless notifications are turned off.
pub fn kind() -> Option<Kind> {
    if off() {
        return None;
    }
    detect(|name| std::env::var(name).ok())
}

/// Text safe inside a sequence: one line, no control characters, and no `;`,
/// which separates the fields of `OSC 777`.
fn plain(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_control() || character == ';' {
                ' '
            } else {
                character
            }
        })
        .take(200)
        .collect::<String>()
        .trim()
        .to_string()
}

fn sequence(kind: Kind, title: &str, body: &str) -> String {
    let (title, body) = (plain(title), plain(body));
    match kind {
        // The leading word keeps a title that starts with a digit from reading
        // as one of the numbered `OSC 9` subcommands some terminals take.
        Kind::Osc9 => format!("\u{1b}]9;Jackalope: {title} · {body}\u{7}"),
        Kind::Osc777 => format!("\u{1b}]777;notify;{title};{body}\u{7}"),
        Kind::Osc99 => format!("\u{1b}]99;;{title} · {body}\u{1b}\\"),
    }
}

/// Shows a notification where the terminal is known to, and nothing elsewhere.
pub fn send(title: &str, body: &str) {
    let Some(kind) = kind() else {
        return;
    };
    let mut stdout = std::io::stdout();
    let _ = stdout.write_all(sequence(kind, title, body).as_bytes());
    let _ = stdout.flush();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn terminal(variables: &[(&str, &str)]) -> Option<Kind> {
        detect(|name| {
            variables
                .iter()
                .find(|(known, _)| *known == name)
                .map(|(_, value)| (*value).to_string())
        })
    }

    #[test]
    fn each_terminal_gets_the_sequence_it_shows() {
        assert_eq!(terminal(&[("KITTY_WINDOW_ID", "1")]), Some(Kind::Osc99));
        assert_eq!(terminal(&[("TERM_PROGRAM", "iTerm.app")]), Some(Kind::Osc9));
        assert_eq!(terminal(&[("TERM_PROGRAM", "ghostty")]), Some(Kind::Osc9));
        assert_eq!(terminal(&[("TERM", "foot")]), Some(Kind::Osc777));
        assert_eq!(terminal(&[("TERM", "xterm-256color")]), None);
        assert_eq!(
            terminal(&[("TERM_PROGRAM", "iTerm.app"), ("TMUX", "/tmp/tmux")]),
            None,
            "a multiplexer would swallow the sequence"
        );
    }

    #[test]
    fn sequences_carry_one_clean_line() {
        assert_eq!(
            sequence(Kind::Osc9, "Fix login", "done"),
            "\u{1b}]9;Jackalope: Fix login · done\u{7}"
        );
        assert_eq!(
            sequence(Kind::Osc777, "a;b\nc", "needs you\u{7}"),
            "\u{1b}]777;notify;a b c;needs you\u{7}"
        );
        assert_eq!(
            sequence(Kind::Osc99, "Fix login", "done"),
            "\u{1b}]99;;Fix login · done\u{1b}\\"
        );
    }
}
