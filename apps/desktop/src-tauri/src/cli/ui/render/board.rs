//! The board: every open conversation as one row, in place of the transcript,
//! so several agents can be watched and the one that needs you opened.
//!
//! Rows come from the host's session list; the order (needs you, then
//! working, then the rest) is set where the picker is built, and the picker
//! owns selection, filtering and Enter.

use super::super::conversation::needs_you;
use super::super::pickers::{Action, Picker};
use super::super::{App, Click};
use super::hit;
use crate::brand::{self, Surface};
use crate::protocol::{self, RunStatus, SessionSummary};
use ratatui::layout::Rect;
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Clear, Paragraph};
use ratatui::Frame;

/// Columns for the state, agent and (on wide boards) the project.
const STATE_WIDTH: usize = 13;
const AGENT_WIDTH: usize = 14;

/// A conversation's state as a glyph, a label and its colour.
fn state(app: &App, session: &SessionSummary) -> (&'static str, &'static str, Color) {
    if needs_you(session) {
        (
            brand::mark_glyph(brand::Mark::Question),
            "NEEDS YOU",
            brand::warning(),
        )
    } else if protocol::working(session.status.as_ref()) {
        (brand::spinner(app.tick), "WORKING", brand::accent())
    } else if session.paused {
        (
            brand::mark_glyph(brand::Mark::Paused),
            "PAUSED",
            brand::muted(),
        )
    } else {
        match &session.status {
            Some(RunStatus::Review) => (
                brand::mark_glyph(brand::Mark::Done),
                "READY",
                brand::success(),
            ),
            Some(RunStatus::Reviewed) => (
                brand::mark_glyph(brand::Mark::Done),
                "REVIEWED",
                brand::muted(),
            ),
            Some(RunStatus::Failed) => (
                brand::mark_glyph(brand::Mark::Failed),
                "FAILED",
                brand::danger(),
            ),
            Some(status) if status.is_stopped() => (
                brand::mark_glyph(brand::Mark::Stopped),
                "STOPPED",
                brand::muted(),
            ),
            _ => (brand::mark_glyph(brand::Mark::Idle), "IDLE", brand::muted()),
        }
    }
}

/// What a row says the conversation is doing or waiting on.
fn doing(app: &App, session: &SessionSummary) -> String {
    let mut text = if session.asking {
        "asking a question".to_string()
    } else if let Some(error) = protocol::present(session.error.as_deref()) {
        error.lines().next().unwrap_or_default().to_string()
    } else if protocol::working(session.status.as_ref()) {
        session.step.clone().unwrap_or_else(|| "working".into())
    } else {
        match session.status {
            Some(RunStatus::Review) => "ready to review".into(),
            _ => String::new(),
        }
    };
    if session.pending > 0 {
        let queued = format!("{} queued", session.pending);
        text = if text.is_empty() {
            queued
        } else {
            format!("{text} · {queued}")
        };
    }
    if let Some(branch) = session
        .branch
        .as_deref()
        .filter(|branch| !branch.is_empty())
    {
        let branch = brand::short_branch(branch);
        text = if text.is_empty() {
            branch
        } else {
            format!("{text} · {branch}")
        };
    }
    if session.project_id != app.project.id {
        let project = app.project_name(&session.project_id);
        text = if text.is_empty() {
            project
        } else {
            format!("{project} · {text}")
        };
    }
    text
}

pub fn draw(frame: &mut Frame, app: &App, picker: &Picker, area: Rect) {
    frame.render_widget(Clear, area);
    frame.render_widget(
        Block::default().style(brand::painted_style(Surface::Ground)),
        area,
    );
    let width = usize::from(area.width);
    let muted = Style::default().fg(brand::muted());
    let shown = picker.shown();
    let rows: Vec<&SessionSummary> = shown
        .iter()
        .filter_map(|index| match &picker.items[*index].action {
            Action::Session(id) => app.sessions.iter().find(|session| &session.id == id),
            _ => None,
        })
        .collect();

    let waiting = app
        .sessions
        .iter()
        .filter(|session| needs_you(session))
        .count();
    let working = app
        .sessions
        .iter()
        .filter(|session| !needs_you(session) && protocol::working(session.status.as_ref()))
        .count();
    let mut header = vec![
        Span::styled(
            "BOARD",
            Style::default()
                .fg(brand::accent())
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!("   {} open", app.sessions.len()), muted),
    ];
    if waiting > 0 {
        header.push(Span::styled(" · ", muted));
        header.push(Span::styled(
            format!("{waiting} need you"),
            Style::default().fg(brand::warning()),
        ));
    }
    if working > 0 {
        header.push(Span::styled(" · ", muted));
        header.push(Span::styled(
            format!("{working} working"),
            Style::default().fg(brand::accent()),
        ));
    }
    if !picker.filter.is_empty() {
        header.push(Span::styled("   filter ", muted));
        header.push(Span::styled(
            picker.filter.clone(),
            Style::default().add_modifier(Modifier::BOLD),
        ));
    }
    let mut lines = vec![
        Line::raw(""),
        Line::from(header),
        brand::divider(area.width),
    ];

    let title_width = width.saturating_sub(STATE_WIDTH + AGENT_WIDTH + 6) * 3 / 5;
    let doing_width = width.saturating_sub(STATE_WIDTH + AGENT_WIDTH + title_width + 6);
    let peek = peek_lines(app, width);
    // The peek takes the lower part of the board, never more than half of it.
    let peek_height = peek.len().min(usize::from(area.height) / 2);
    let room = usize::from(area.height).saturating_sub(lines.len() + 2 + peek_height);
    let first = picker.selected.saturating_sub(room.saturating_sub(1));
    for (position, session) in rows.iter().enumerate().skip(first).take(room) {
        let (glyph, label, color) = state(app, session);
        let chosen = position == picker.selected;
        let showing = app.session.as_deref() == Some(session.id.as_str());
        let title = brand::ellipsize(&session.title, title_width);
        let agent = session
            .agent
            .as_deref()
            .map(|agent| app.agent_name(agent))
            .unwrap_or_default();
        let agent = brand::ellipsize(&agent, AGENT_WIDTH);
        let doing = brand::ellipsize(&doing(app, session), doing_width);
        let mut spans = vec![
            Span::styled(
                if chosen {
                    format!("{} ", brand::mark_glyph(brand::Mark::Cursor))
                } else {
                    "  ".into()
                },
                Style::default().fg(brand::accent()),
            ),
            Span::styled(format!("{glyph} "), Style::default().fg(color)),
            Span::styled(
                format!("{label:<width$}", width = STATE_WIDTH - 2),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("{title:<title_width$}  "),
                if chosen || showing {
                    Style::default()
                        .fg(brand::text())
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(brand::text())
                },
            ),
            Span::styled(format!("{agent:<AGENT_WIDTH$}  "), muted),
            Span::styled(doing, muted),
        ];
        let used: usize = spans.iter().map(Span::width).sum();
        spans.push(Span::raw(" ".repeat(width.saturating_sub(used))));
        let line = Line::from(spans);
        let y = area.y + lines.len() as u16;
        hit(
            app,
            Rect::new(area.x, y, area.width, 1),
            Click::Row(position),
        );
        lines.push(if chosen {
            line.patch_style(brand::selection())
        } else {
            line
        });
    }
    if rows.is_empty() {
        lines.push(Line::raw(""));
        lines.push(Line::styled(
            if picker.filter.is_empty() {
                "  No open conversations · /new starts one"
            } else {
                "  Nothing matches the filter"
            },
            muted,
        ));
    }
    frame.render_widget(Paragraph::new(lines), area);

    let bottom = Rect {
        y: area.y + area.height.saturating_sub(1),
        height: 1,
        ..area
    };
    if peek_height > 0 {
        let panel = Rect {
            y: bottom.y.saturating_sub(peek_height as u16),
            height: peek_height as u16,
            ..area
        };
        frame.render_widget(Clear, panel);
        // The newest lines matter most when the peek is cut to fit.
        let skipped = peek.len() - peek_height;
        let mut shown: Vec<Line> = peek.into_iter().skip(skipped).collect();
        if skipped > 0 {
            shown[0] = brand::divider(area.width);
        }
        frame.render_widget(
            Paragraph::new(shown).style(brand::painted_style(Surface::Ground)),
            panel,
        );
    }
    let hint = if app.peek.is_some() {
        " type a reply · Enter send, or open when empty · 1-9 choose an option · ↑↓ peek another · Esc back"
    } else {
        " ↑↓ choose · Enter open · Space peek and reply · Alt+0 next that needs you · type to filter · Esc back"
    };
    frame.render_widget(Paragraph::new(Line::styled(hint, muted)), bottom);
}

/// How many lines of a conversation's latest words a peek shows.
const PEEK_LINES: usize = 8;

/// The peek under the rows: what the conversation asks or last said, then the
/// reply being typed. Empty when nothing is peeked at.
fn peek_lines(app: &App, width: usize) -> Vec<Line<'static>> {
    let Some(peek) = &app.peek else {
        return Vec::new();
    };
    let muted = Style::default().fg(brand::muted());
    let text = Style::default().fg(brand::text());
    let accent = Style::default().fg(brand::accent());
    let room = width.saturating_sub(4).max(1);
    let title = peek
        .view
        .as_ref()
        .map(|view| view.title.clone())
        .unwrap_or_else(|| "This conversation could not be read".into());
    let mut lines = vec![
        brand::divider(width as u16),
        Line::from(vec![
            Span::styled(
                if peek.question().is_some() {
                    "  ASKS  "
                } else {
                    "  LATEST  "
                },
                accent.add_modifier(Modifier::BOLD),
            ),
            Span::styled(brand::ellipsize(&title, room.saturating_sub(10)), muted),
        ]),
    ];
    let said = peek
        .latest()
        .unwrap_or_else(|| "Nothing from the agent yet.".into());
    let wrapped: Vec<String> = said
        .lines()
        .filter(|line| !line.trim().is_empty())
        .flat_map(|line| wrap(line, room))
        .collect();
    // A question is read from its start; a reply's end says where it landed.
    let skip = if peek.question().is_some() {
        0
    } else {
        wrapped.len().saturating_sub(PEEK_LINES)
    };
    lines.extend(
        wrapped
            .into_iter()
            .skip(skip)
            .take(PEEK_LINES)
            .map(|line| Line::styled(format!("  {line}"), text)),
    );
    if let Some(question) = peek.question() {
        for (index, option) in question.options.iter().enumerate().take(9) {
            lines.push(Line::from(vec![
                Span::styled(format!("  {} ", index + 1), accent),
                Span::styled(brand::ellipsize(option, room.saturating_sub(2)), text),
            ]));
        }
    }
    lines.push(Line::from(vec![
        Span::styled("  › ", accent),
        Span::styled(tail(&peek.reply, room.saturating_sub(3)), text),
        Span::styled("▏", accent),
    ]));
    lines
}

/// The last `width` characters of `text`, so the end being typed stays in view.
fn tail(text: &str, width: usize) -> String {
    let count = text.chars().count();
    text.chars().skip(count.saturating_sub(width)).collect()
}

/// `line` cut into pieces of at most `width` characters.
fn wrap(line: &str, width: usize) -> Vec<String> {
    let characters: Vec<char> = line.chars().collect();
    characters
        .chunks(width.max(1))
        .map(|piece| piece.iter().collect())
        .collect()
}
