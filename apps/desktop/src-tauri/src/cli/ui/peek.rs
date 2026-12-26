//! Peeking from the board: Space shows the selected conversation's question
//! or latest reply under the rows, and a reply can be typed there, so several
//! conversations can be answered without opening each one.

use super::feed::Tone;
use super::pickers::Action;
use super::App;
use crate::protocol::{self, Question, Request, SessionView};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

pub struct Peek {
    /// The conversation peeked at.
    pub id: String,
    /// `None` when it could not be read.
    pub view: Option<SessionView>,
    /// What has been typed to send to it.
    pub reply: String,
}

impl Peek {
    pub fn question(&self) -> Option<&Question> {
        self.view.as_ref().and_then(|view| view.questions.first())
    }

    /// What the conversation last said: what it is asking, else what it is
    /// writing now, else its latest reply.
    pub fn latest(&self) -> Option<String> {
        let view = self.view.as_ref()?;
        if let Some(question) = view.questions.first() {
            return Some(question.question.clone());
        }
        if let Some(error) = protocol::present(view.error.as_deref()) {
            return Some(error.to_string());
        }
        if !view.partial.trim().is_empty() {
            return Some(view.partial.clone());
        }
        view.messages
            .iter()
            .rev()
            .find(|message| message.role == "agent")
            .map(|message| message.text.clone())
    }
}

impl App {
    /// Space on a board row: reads that conversation and shows it in place.
    pub(super) fn open_peek(&mut self, id: String) {
        let view = self
            .connection
            .session(&id)
            .ok()
            .or_else(|| self.seen_views.get(&id).cloned());
        self.peek = Some(Peek {
            id,
            view,
            reply: String::new(),
        });
    }

    /// The conversation the board's highlighted row is.
    fn board_selection(&self) -> Option<String> {
        let picker = self.picker.as_ref()?;
        match &picker.chosen()?.action {
            Action::Session(id) => Some(id.clone()),
            _ => None,
        }
    }

    pub(super) fn peek_key(&mut self, key: KeyEvent) {
        let control = key.modifiers.contains(KeyModifiers::CONTROL);
        let Some(peek) = self.peek.as_mut() else {
            return;
        };
        match key.code {
            KeyCode::Esc if !peek.reply.is_empty() => peek.reply.clear(),
            KeyCode::Esc => self.peek = None,
            // Space again closes the peek; within a reply it is a space.
            KeyCode::Char(' ') if peek.reply.is_empty() => self.peek = None,
            KeyCode::Up | KeyCode::Down if peek.reply.is_empty() => {
                self.peek = None;
                self.picker_key(key);
                if let Some(id) = self.board_selection() {
                    self.open_peek(id);
                }
            }
            KeyCode::Enter if peek.reply.trim().is_empty() => {
                let id = peek.id.clone();
                self.peek = None;
                self.picker = None;
                self.show(Some(id));
            }
            KeyCode::Enter => self.send_peek_reply(),
            // A digit answers with that option, when nothing is typed yet.
            KeyCode::Char(digit @ '1'..='9') if !control && peek.reply.is_empty() => {
                let option = peek
                    .question()
                    .filter(|question| !question.multi_select)
                    .and_then(|question| question.options.get(digit as usize - '1' as usize))
                    .cloned();
                match option {
                    Some(option) => {
                        peek.reply = option;
                        self.send_peek_reply();
                    }
                    None => peek.reply.push(digit),
                }
            }
            KeyCode::Backspace => {
                peek.reply.pop();
            }
            KeyCode::Char('u') if control => peek.reply.clear(),
            KeyCode::Char(character) if !control => peek.reply.push(character),
            _ => {}
        }
    }

    /// Sends what was typed: as the answer when the conversation is asking,
    /// and otherwise as its next message.
    fn send_peek_reply(&mut self) {
        let Some(peek) = self.peek.take() else {
            return;
        };
        let text = peek.reply.trim().to_string();
        let asked = peek.question().cloned();
        let ended = peek
            .view
            .as_ref()
            .is_some_and(|view| !protocol::working(view.status.as_ref()));
        let (request, done) = match asked {
            Some(question) if !ended => (
                Request::Answer {
                    run_id: question.run_id,
                    prompt_id: question.id,
                    text,
                },
                "Answered",
            ),
            // The attempt ended before the answer, so the conversation
            // continues with it, as answering in the conversation does.
            Some(question) => (
                Request::Send {
                    session_id: peek.id.clone(),
                    text: format!("You asked: {}\nMy answer: {text}", question.question),
                    draft_revision: None,
                },
                "Answered · continuing the conversation",
            ),
            None => (
                Request::Send {
                    session_id: peek.id.clone(),
                    text,
                    draft_revision: None,
                },
                "Sent",
            ),
        };
        if self.request(request).is_some() {
            self.flash(done, Tone::Success);
        }
        self.refresh_now();
        self.open_peek(peek.id);
    }
}
