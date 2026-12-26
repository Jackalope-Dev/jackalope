//! Moving around a long conversation: `/find`, stepping between your own
//! messages, and jumping to the next conversation that needs you.
//!
//! Each lands on a message, using the row every message starts on as the last
//! frame measured it.

use super::conversation::needs_you;
use super::feed::Tone;
use super::App;
use crate::protocol::Message;

/// A search through the open conversation.
pub struct Find {
    pub query: String,
    /// The messages holding the text, oldest first.
    pub matches: Vec<usize>,
    /// The match on screen, as an index into `matches`.
    pub current: usize,
}

/// The messages whose text holds `query`, ignoring case.
fn matching(messages: &[Message], query: &str) -> Vec<usize> {
    let wanted = query.to_lowercase();
    messages
        .iter()
        .enumerate()
        .filter(|(_, message)| message.text.to_lowercase().contains(&wanted))
        .map(|(index, _)| index)
        .collect()
}

impl App {
    /// `/find <text>`: shows the newest message holding the text; `n` and `N`
    /// then step to newer and older ones. `/find` alone ends the search.
    pub(super) fn find(&mut self, query: &str) {
        let query = query.trim();
        if query.is_empty() {
            match self.find.take() {
                Some(_) => self.flash("Search ended", Tone::Muted),
                None => self.flash("Add what to find: /find <text>", Tone::Warning),
            }
            return;
        }
        let Some(view) = &self.view else {
            self.flash("Open a conversation to search it", Tone::Muted);
            return;
        };
        let matches = matching(&view.messages, query);
        let Some(current) = matches.len().checked_sub(1) else {
            self.find = None;
            self.flash(
                format!("Nothing in this conversation matches \"{query}\""),
                Tone::Muted,
            );
            return;
        };
        self.scroll_to_message(matches[current]);
        self.find = Some(Find {
            query: query.to_string(),
            matches,
            current,
        });
    }

    /// Steps the search to the next newer (`true`) or older match, wrapping.
    pub(super) fn step_find(&mut self, newer: bool) {
        let Some(find) = self.find.as_mut() else {
            return;
        };
        let count = find.matches.len();
        find.current = if newer {
            (find.current + 1) % count
        } else {
            (find.current + count - 1) % count
        };
        let message = find.matches[find.current];
        self.scroll_to_message(message);
    }

    /// Puts the start of message `index` at the top of the transcript, or
    /// follows the newest output when it is already on the last screen.
    fn scroll_to_message(&mut self, index: usize) {
        let row = self.message_rows.borrow().get(index).copied();
        let bottom = self.max_scroll.get();
        self.selection = None;
        self.scroll_top = row.filter(|row| *row < bottom);
    }

    /// Alt+Up and Alt+Down: scrolls to your previous or next message.
    pub(super) fn step_prompt(&mut self, newer: bool) {
        let bottom = self.max_scroll.get();
        let top = self.scroll_top.unwrap_or(bottom).min(bottom);
        let rows = self.message_rows.borrow().clone();
        let prompts: Vec<usize> = match &self.view {
            Some(view) => view
                .messages
                .iter()
                .enumerate()
                .filter(|(_, message)| message.role == "you")
                .filter_map(|(index, _)| rows.get(index).copied())
                .collect(),
            None => return,
        };
        let target = if newer {
            prompts.iter().copied().find(|row| *row > top)
        } else {
            prompts.iter().rev().copied().find(|row| *row < top)
        };
        self.selection = None;
        match target {
            Some(row) => self.scroll_top = Some(row).filter(|row| *row < bottom),
            None if newer => self.scroll_top = None,
            None => self.flash("No earlier message of yours above this", Tone::Muted),
        }
    }

    /// Alt+0 and `/next`: shows the next conversation that needs you, from
    /// anywhere, in the order the tabs use.
    pub(super) fn next_needing(&mut self) {
        let order = self.session_order();
        let start = self
            .session
            .as_ref()
            .and_then(|id| order.iter().position(|candidate| candidate == id))
            .map_or(0, |index| index + 1);
        let next = (0..order.len())
            .map(|offset| &order[(start + offset) % order.len()])
            .find(|id| {
                Some(*id) != self.session.as_ref()
                    && self
                        .sessions
                        .iter()
                        .find(|session| &session.id == *id)
                        .is_some_and(needs_you)
            })
            .cloned();
        match next {
            Some(id) => {
                self.picker = None;
                self.peek = None;
                self.show(Some(id));
            }
            None => self.flash("No other conversation needs you", Tone::Muted),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_matches_messages_whatever_their_case() {
        let message = |text: &str| Message {
            role: "you".into(),
            text: text.into(),
            sent: true,
            attempt: None,
            id: None,
        };
        let messages = [
            message("Fix the Login page"),
            message("Done."),
            message("now the login API"),
        ];
        assert_eq!(matching(&messages, "LOGIN"), [0, 2]);
        assert!(matching(&messages, "logout").is_empty());
    }
}
