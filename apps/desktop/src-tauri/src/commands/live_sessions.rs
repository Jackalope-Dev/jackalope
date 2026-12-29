mod windows;
pub use windows::*;
mod changes;
mod in_place;
mod topics;
pub use topics::*;
mod learning;
pub use learning::*;
mod rewind;
mod title;

use super::integration::IntegrationError;
use super::{
    coordination::Coordinator,
    history,
    tasks::{RunRequest, TaskRun, TaskRuntime},
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tauri::{AppHandle, Emitter, State};
use uuid::Uuid;

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionMessage {
    pub id: String,
    pub text: String,
    pub created_at: String,
    pub run_id: Option<String>,
    pub canceled: bool,
    /// Who sent a message that did not come from the person: a wake-up, another bot or a card answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub origin: Option<MessageOrigin>,
    /// A provider effort level chosen in the composer for this message.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MessageOrigin {
    /// `wake`, `bot`, `reply` or `card`.
    pub kind: String,
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bot_name: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_id: Option<String>,
}

#[derive(Deserialize)]
pub struct FirstMessage {
    pub(super) id: String,
    pub(super) text: String,
    /// Set natively by the bot hub; renderer requests cannot claim an origin.
    #[serde(skip)]
    pub(super) origin: Option<MessageOrigin>,
    #[serde(default, rename = "reasoningEffort")]
    pub(super) reasoning_effort: Option<String>,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionBatch {
    pub run_id: String,
    pub message_ids: Vec<String>,
    pub prompt: String,
    pub previous_run_id: Option<String>,
    pub error: Option<String>,
    pub settled: bool,
    /// The effort level its messages asked for; every message in a batch asks for the same.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning_effort: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionDraft {
    pub text: String,
    pub revision: u64,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LiveSession {
    /// Standing instructions from a saved bot, repeated in every batch prompt.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub persona: Option<SessionPersona>,
    #[serde(default)]
    pub topics: Vec<SessionTopic>,
    #[serde(default)]
    pub topics_revision: u64,
    #[serde(default)]
    pub limits: SessionLimits,
    #[serde(default)]
    pub integrated_run_id: Option<String>,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub last_learned_message_id: Option<String>,
    /// The session from outside Jackalope its first batch resumes.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub continues: Option<super::tasks::ContinuedSession>,
    /// A resume the person scheduled for when the usage limit that paused the
    /// conversation resets. Any other pause, resume or finish cancels it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume_at_reset: Option<SessionResume>,
    pub id: String,
    pub title: String,
    pub request: RunRequest,
    pub created_at: String,
    pub updated_at: String,
    pub paused: bool,
    pub closed: bool,
    pub messages: Vec<SessionMessage>,
    pub batches: Vec<SessionBatch>,
    pub draft: SessionDraft,
    pub error: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionResume {
    /// The reported reset, in Unix seconds.
    pub at: i64,
    /// The attempt the limit stopped; the resume applies only while it is the latest.
    pub run_id: String,
}

/// What the conversation says when it resumes after a usage limit with nothing queued.
const RESUME_MESSAGE: &str = "Continue where you left off. A usage limit stopped the last reply before it finished, and it has now reset.";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionPersona {
    pub bot_id: String,
    pub name: String,
    pub instructions: String,
}

impl SessionPersona {
    fn validate(&self) -> Result<(), String> {
        Uuid::parse_str(&self.bot_id).map_err(|_| "Invalid bot identifier")?;
        let name = self.name.trim();
        if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
            return Err("Use a bot name up to 60 characters.".into());
        }
        if self.instructions.chars().count() > 6_000 {
            return Err("Keep bot instructions under 6,000 characters.".into());
        }
        Ok(())
    }
}

pub(in crate::commands) struct MessageState {
    pub run_id: Option<String>,
    pub settled: bool,
    pub canceled: bool,
    pub closed: bool,
    pub error: Option<String>,
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionLimits {
    pub max_batches: Option<usize>,
    pub pause_at_estimated_usd: Option<f64>,
}

impl SessionLimits {
    fn validate(&self) -> Result<(), String> {
        if self
            .max_batches
            .is_some_and(|value| value == 0 || value > 1000)
            || self
                .pause_at_estimated_usd
                .is_some_and(|value| !value.is_finite() || value <= 0.0 || value > 100_000.0)
        {
            return Err("Choose 1–1,000 batches and a positive estimated-cost threshold up to $100,000, or leave limits blank.".into());
        }
        Ok(())
    }
}

fn limit_reason(session: &LiveSession, runs: &[TaskRun]) -> Option<String> {
    if session
        .limits
        .max_batches
        .is_some_and(|limit| session.batches.len() >= limit)
    {
        return Some("The conversation reached its batch limit. Review the result and adjust limits before resuming.".into());
    }
    let threshold = session.limits.pause_at_estimated_usd?;
    let mut total = 0.0;
    for batch in &session.batches {
        let Some(run) = runs.iter().find(|run| run.id == batch.run_id) else {
            return Some("A session attempt is unavailable. Restore its history before resuming with a cost threshold.".into());
        };
        let mut usage = vec![&run.usage];
        if let Some(routing) = &run.routing {
            usage.extend(routing.handoffs.iter().map(|leg| &leg.usage));
            if routing.attempts.is_empty() {
                usage.extend(routing.decisions.iter().map(|decision| &decision.usage));
            } else {
                usage.extend(routing.attempts.iter().map(|attempt| &attempt.usage));
            }
        }
        for value in usage {
            match value.estimated_cost_usd.filter(|cost| cost.is_finite() && *cost >= 0.0) {
                Some(cost) if value.reported => total += cost,
                _ => return Some("Estimated cost is unavailable for part of this conversation. Review usage or remove the cost threshold before resuming.".into()),
            }
        }
    }
    (total >= threshold).then(|| "The conversation reached its estimated-cost threshold. Review usage and adjust limits before resuming.".into())
}

#[derive(Clone, Default, Serialize, Deserialize)]
struct Ledger {
    sessions: Vec<LiveSession>,
}

/// Other conversations a bot's new conversation is told about.
const RECENT_CONVERSATIONS: usize = 5;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub revisions: Option<std::collections::BTreeMap<String, String>>,
    pub sessions: Vec<LiveSession>,
    pub runs: Vec<TaskRun>,
    /// Runs outside a windowed snapshot's window, trimmed; see `changes::window_runs`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub compact_runs: Vec<serde_json::Value>,
    pub error: Option<String>,
}

struct Inner {
    ledger: Ledger,
    error: Option<String>,
}

#[derive(Clone)]
pub struct LiveSessions {
    inner: Arc<Mutex<Inner>>,
    path: PathBuf,
    runtime: TaskRuntime,
    coordinator: Coordinator,
    alive: Arc<AtomicBool>,
    gate: Arc<Mutex<()>>,
    /// Counts changes the dispatch loop makes, such as a batch starting or
    /// failing before any task exists. Task history alone cannot report those.
    changes: Arc<tokio::sync::watch::Sender<u64>>,
}

impl crate::services::Service for LiveSessions {
    fn shutdown(&self) {
        LiveSessions::shutdown(self)
    }
}

impl LiveSessions {
    pub fn new(path: PathBuf, runtime: TaskRuntime, coordinator: Coordinator) -> Self {
        let loaded = if path.exists() {
            history::read_bounded(&path, 16_000_000).and_then(|bytes| {
                serde_json::from_slice::<Ledger>(&bytes).map_err(|e| e.to_string())
            })
        } else {
            Ok(Ledger::default())
        };
        let (mut ledger, error) = match loaded {
            Ok(ledger) => (ledger, None),
            Err(error) => (
                Ledger::default(),
                Some(format!(
                    "Live sessions could not be loaded. The saved file is unchanged: {error}"
                )),
            ),
        };
        let runs = runtime.live_session_runs(None).unwrap_or_default();
        // A conversation keeps its saved pause state across restarts, so one the person
        // left running continues. Only an attempt cut off by the restart stops it: that
        // needs their review before anything is replayed.
        for session in &mut ledger.sessions {
            if let Some(batch) = session.batches.last_mut().filter(|batch| !batch.settled) {
                session.paused = true;
                session.error = Some(
                    "The conversation was interrupted. Review the last attempt before resuming."
                        .into(),
                );
                if !runs.iter().any(|run| run.id == batch.run_id) {
                    batch.error = Some("The pending launch was interrupted. Retry it explicitly after reviewing saved task history.".into());
                }
            }
        }
        Self {
            inner: Arc::new(Mutex::new(Inner { ledger, error })),
            path,
            runtime,
            coordinator,
            alive: Arc::new(AtomicBool::new(true)),
            gate: Arc::new(Mutex::new(())),
            changes: Arc::new(tokio::sync::watch::channel(0).0),
        }
    }

    pub fn subscribe(&self) -> tokio::sync::watch::Receiver<u64> {
        self.changes.subscribe()
    }

    pub fn revision(&self) -> u64 {
        *self.changes.borrow()
    }

    fn changed(&self) {
        self.changes.send_modify(|revision| *revision += 1);
    }

    fn save(&self, ledger: &Ledger) -> Result<(), String> {
        let bytes = serde_json::to_vec(ledger).map_err(|e| e.to_string())?;
        if bytes.len() > 16_000_000 {
            return Err(
                "Conversation storage is full. Finish or export existing conversations.".into(),
            );
        }
        std::fs::create_dir_all(self.path.parent().ok_or("Invalid session path")?)
            .map_err(|e| e.to_string())?;
        history::write_atomic(&self.path, &bytes)
    }

    fn update<T>(
        &self,
        change: impl FnOnce(&mut Ledger) -> Result<T, String>,
    ) -> Result<T, String> {
        let mut inner = self.inner.lock().map_err(|e| e.to_string())?;
        if let Some(error) = &inner.error {
            return Err(error.clone());
        }
        let mut ledger = inner.ledger.clone();
        let result = change(&mut ledger)?;
        self.save(&ledger)?;
        inner.ledger = ledger;
        drop(inner);
        // Every saved change reaches terminals (through `watch`) and the app, so a
        // pause or finish made in one is seen in the other without waiting to poll.
        self.changed();
        Ok(result)
    }

    fn session<'a>(ledger: &'a mut Ledger, id: &str) -> Result<&'a mut LiveSession, String> {
        ledger
            .sessions
            .iter_mut()
            .find(|session| session.id == id)
            .ok_or_else(|| "Session not found.".into())
    }

    pub(super) fn snapshot(&self, id: Option<&str>) -> Result<SessionSnapshot, String> {
        let inner = self.inner.lock().map_err(|e| e.to_string())?;
        let mut sessions = inner.ledger.sessions.clone();
        let error = inner.error.clone();
        drop(inner);
        let integrated = self.integrated_ids()?;
        for session in &mut sessions {
            session.integrated_run_id = session
                .batches
                .iter()
                .rev()
                .find(|batch| integrated.contains(&batch.run_id))
                .map(|batch| batch.run_id.clone());
            if session.integrated_run_id.is_some() {
                session.closed = true;
                session.paused = true;
            }
            for batch in &mut session.batches {
                batch.prompt.clear();
            }
        }
        let runs = self.runtime.live_session_runs(id)?;
        Ok(SessionSnapshot {
            revisions: None,
            sessions,
            runs,
            compact_runs: Vec::new(),
            error,
        })
    }

    #[cfg(test)]
    fn create(
        &self,
        id: String,
        title: String,
        request: RunRequest,
        first_message: Option<FirstMessage>,
    ) -> Result<String, String> {
        self.create_with_limits(id, title, request, first_message, SessionLimits::default())
    }

    pub(super) fn create_with_limits(
        &self,
        id: String,
        title: String,
        request: RunRequest,
        first_message: Option<FirstMessage>,
        limits: SessionLimits,
    ) -> Result<String, String> {
        self.create_with_persona(id, title, request, first_message, limits, None)
    }

    pub(super) fn create_with_persona(
        &self,
        id: String,
        title: String,
        request: RunRequest,
        first_message: Option<FirstMessage>,
        limits: SessionLimits,
        persona: Option<SessionPersona>,
    ) -> Result<String, String> {
        self.create_session(id, title, request, first_message, limits, persona, None)
    }

    /// A conversation whose first message continues `continues` where it ran. It keeps
    /// that session's title.
    pub(super) fn create_continuing(
        &self,
        id: String,
        title: String,
        request: RunRequest,
        first_message: FirstMessage,
        continues: super::tasks::ContinuedSession,
    ) -> Result<String, String> {
        self.create_session(
            id,
            title,
            request,
            Some(first_message),
            SessionLimits::default(),
            None,
            Some(continues),
        )
    }

    /// The external sessions conversations continue, including any whose first batch
    /// has not started yet.
    pub(super) fn continued_sessions(&self) -> Vec<String> {
        self.inner.lock().map_or_else(
            |_| Vec::new(),
            |inner| {
                inner
                    .ledger
                    .sessions
                    .iter()
                    .filter_map(|session| Some(session.continues.as_ref()?.session_id.clone()))
                    .collect()
            },
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn create_session(
        &self,
        id: String,
        title: String,
        mut request: RunRequest,
        first_message: Option<FirstMessage>,
        limits: SessionLimits,
        persona: Option<SessionPersona>,
        continues: Option<super::tasks::ContinuedSession>,
    ) -> Result<String, String> {
        limits.validate()?;
        if let Some(persona) = &persona {
            persona.validate()?;
        }
        Uuid::parse_str(&id).map_err(|_| "Invalid conversation identifier")?;
        if let Some(message) = &first_message {
            Uuid::parse_str(&message.id).map_err(|_| "Invalid message identifier")?;
            if message.text.trim().is_empty() || message.text.chars().count() > 12_000 {
                return Err("Use a message between 1 and 12,000 characters.".into());
            }
            super::tasks::effort::chosen(message.reasoning_effort.clone())?;
        }
        // Wake-ups and card answers keep the title naming what started them.
        let title = first_message
            .as_ref()
            .filter(|_| continues.is_none())
            .filter(|message| {
                message
                    .origin
                    .as_ref()
                    .is_none_or(|origin| origin.kind == "bot")
            })
            .map(|message| {
                let text = message
                    .text
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ");
                let title: String = text.chars().take(64).collect();
                if text.chars().count() > 64 {
                    format!("{title}…")
                } else {
                    title
                }
            })
            .unwrap_or(title);
        if title.trim().is_empty() || title.chars().count() > 160 {
            return Err("Use a conversation title up to 160 characters.".into());
        }
        if let Some(folder) = super::tasks::plain_folder(&request.project_path)? {
            request.project_path = folder;
            request.isolated = false;
            request.target_branch = None;
        } else {
            let target = super::tasks::resolve_target_branch(
                &request.project_path,
                request.target_branch.as_deref(),
            );
            request.isolated = true;
            // Non-code work stays on whatever is checked out, so it needs no target.
            request.target_branch = if request.non_code {
                target.ok()
            } else {
                Some(target?)
            };
        }
        request.previous_run_id = None;
        request.prompt = "Live session".into();
        request.id = id.clone();
        request.live_session_id = None;
        self.update(|ledger| {
            if let Some(existing) = ledger.sessions.iter().find(|s| s.id == id) {
                if existing.title == title.trim()
                    && existing.request.project_path == request.project_path
                    && first_message.as_ref().is_none_or(|first| {
                        existing.messages.iter().any(|message| {
                            message.id == first.id && message.text == first.text.trim()
                        })
                    })
                {
                    return Ok(id);
                }
                return Err("This conversation identifier is already in use.".into());
            }
            if ledger.sessions.len() >= 100 {
                return Err("Live sessions are limited to 100 saved sessions.".into());
            }
            let now = Utc::now().to_rfc3339();
            let messages = first_message
                .into_iter()
                .map(|message| SessionMessage {
                    id: message.id,
                    text: message.text.trim().into(),
                    created_at: now.clone(),
                    run_id: None,
                    canceled: false,
                    origin: message.origin,
                    reasoning_effort: message.reasoning_effort,
                })
                .collect();
            ledger.sessions.push(LiveSession {
                persona: persona.map(|persona| SessionPersona {
                    name: persona.name.trim().into(),
                    instructions: persona.instructions.trim().into(),
                    ..persona
                }),
                topics: Vec::new(),
                topics_revision: 0,
                limits,
                integrated_run_id: None,
                pinned: false,
                last_learned_message_id: None,
                continues,
                id: id.clone(),
                title: title.trim().into(),
                request,
                created_at: now.clone(),
                updated_at: now,
                paused: false,
                resume_at_reset: None,
                closed: false,
                messages,
                batches: vec![],
                draft: Default::default(),
                error: None,
            });
            Ok(id)
        })
    }

    pub(super) fn send(
        &self,
        id: &str,
        message_id: String,
        text: String,
        draft_revision: Option<u64>,
    ) -> Result<SessionDraft, String> {
        self.send_with_effort(id, message_id, text, draft_revision, None)
    }

    pub(super) fn send_with_effort(
        &self,
        id: &str,
        message_id: String,
        text: String,
        draft_revision: Option<u64>,
        reasoning_effort: Option<String>,
    ) -> Result<SessionDraft, String> {
        Uuid::parse_str(&message_id).map_err(|_| "Invalid message identifier")?;
        let reasoning_effort = super::tasks::effort::chosen(reasoning_effort)?;
        if text.trim().is_empty() || text.chars().count() > 12_000 {
            return Err("Use a message between 1 and 12,000 characters.".into());
        }
        let _gate = self.gate.lock().map_err(|e| e.to_string())?;
        let integrated = self.integrated_ids()?;
        self.update(|ledger| {
            let session = Self::session(ledger, id)?;
            if let Some(existing) = session.messages.iter().find(|m| m.id == message_id) {
                return if existing.text == text.trim() {
                    Ok(session.draft.clone())
                } else {
                    Err("This message was already saved with different text.".into())
                };
            }
            if session.closed {
                return Err("Reopen this conversation before sending a message.".into());
            }
            Self::ensure_unintegrated(session, &integrated)?;
            if session.messages.len() >= 1000 {
                return Err("Start a new conversation after 1,000 messages.".into());
            }
            let now = Utc::now().to_rfc3339();
            session.messages.push(SessionMessage {
                id: message_id,
                text: text.trim().into(),
                created_at: now.clone(),
                run_id: None,
                canceled: false,
                origin: None,
                reasoning_effort,
            });
            session.updated_at = now;
            if draft_revision == Some(session.draft.revision) {
                session.draft = SessionDraft {
                    text: String::new(),
                    revision: session.draft.revision + 1,
                };
            }
            Ok(session.draft.clone())
        })
    }

    /// Adds a message to the batch that is running, when its agent takes messages
    /// mid-turn (a Codex turn), instead of queueing it for the next batch. `None` when
    /// the running turn cannot take it, so the caller stops the turn and sends it next.
    pub(super) fn steer(
        &self,
        id: &str,
        message_id: String,
        text: String,
        draft_revision: Option<u64>,
    ) -> Result<Option<SessionDraft>, String> {
        Uuid::parse_str(&message_id).map_err(|_| "Invalid message identifier")?;
        let text = text.trim().to_string();
        if text.is_empty() || text.chars().count() > 12_000 {
            return Err("Use a message between 1 and 12,000 characters.".into());
        }
        // Codex can take seconds to accept the message, so the conversation is checked and
        // updated under the gate but not held while it waits; the message ID is claimed
        // instead, so a repeated send cannot steer it twice.
        let (run_id, _claim) = {
            let _gate = self.gate.lock().map_err(|e| e.to_string())?;
            let session = {
                let inner = self.inner.lock().map_err(|e| e.to_string())?;
                inner
                    .ledger
                    .sessions
                    .iter()
                    .find(|session| session.id == id)
                    .cloned()
                    .ok_or("Conversation not found")?
            };
            if let Some(existing) = session.messages.iter().find(|m| m.id == message_id) {
                return if existing.text == text {
                    Ok(Some(session.draft.clone()))
                } else {
                    Err("This message was already saved with different text.".into())
                };
            }
            if session.closed || session.messages.len() >= 1000 {
                return Ok(None);
            }
            let Some(run_id) = session
                .batches
                .last()
                .filter(|batch| !batch.settled)
                .map(|batch| batch.run_id.clone())
            else {
                return Ok(None);
            };
            if !self
                .runtime
                .run_snapshot(&run_id)
                .is_some_and(|run| run.steerable && run.status.is_running())
            {
                return Ok(None);
            }
            let claim =
                SteerClaim::take(&message_id).ok_or("This message is already being sent.")?;
            (run_id, claim)
        };
        let prompt = format!("The person added this message while you were working. Fold it into the current batch; later messages override earlier ones.\n\nUser message {message_id}:\n{text}\n");
        if let Err(reason) = self.runtime.steer(&run_id, &prompt) {
            self.runtime.update(&run_id, |run| {
                super::tasks::events::activity(
                    run,
                    &format!("The running turn did not take a new message: {reason}"),
                )
            });
            return Ok(None);
        }
        // The agent has the message, so it joins the batch it went to even if that batch
        // settled meanwhile.
        let _gate = self.gate.lock().map_err(|e| e.to_string())?;
        let mut delivery = Vec::new();
        let draft = self.update(|ledger| {
            let session = Self::session(ledger, id)?;
            let now = Utc::now().to_rfc3339();
            session.messages.push(SessionMessage {
                id: message_id.clone(),
                text: text.clone(),
                created_at: now.clone(),
                run_id: Some(run_id.clone()),
                canceled: false,
                origin: None,
                reasoning_effort: None,
            });
            if let Some(batch) = session.batches.iter_mut().find(|b| b.run_id == run_id) {
                batch.message_ids.push(message_id.clone());
            }
            // The added message can ask for a delivery, or withdraw one, for the running turn.
            let batch: Vec<&SessionMessage> = session
                .messages
                .iter()
                .filter(|message| message.run_id.as_deref() == Some(run_id.as_str()))
                .collect();
            delivery = batch_delivery(&batch);
            session.updated_at = now;
            if draft_revision == Some(session.draft.revision) {
                session.draft = SessionDraft {
                    text: String::new(),
                    revision: session.draft.revision + 1,
                };
            }
            Ok(Some(session.draft.clone()))
        })?;
        self.runtime.update(&run_id, |run| run.delivery = delivery);
        Ok(draft)
    }

    /// Queues a message the person did not type, such as a bot reply, without touching the draft.
    pub(in crate::commands) fn post(
        &self,
        id: &str,
        text: &str,
        origin: MessageOrigin,
    ) -> Result<String, String> {
        let text: String = text.trim().chars().take(12_000).collect();
        if text.is_empty() {
            return Err("Use a nonempty message.".into());
        }
        let message_id = Uuid::new_v4().to_string();
        let _gate = self.gate.lock().map_err(|e| e.to_string())?;
        let integrated = self.integrated_ids()?;
        self.update(|ledger| {
            let session = Self::session(ledger, id)?;
            if session.closed {
                return Err("This conversation is finished.".into());
            }
            Self::ensure_unintegrated(session, &integrated)?;
            if session.messages.len() >= 1000 {
                return Err("Start a new conversation after 1,000 messages.".into());
            }
            let now = Utc::now().to_rfc3339();
            session.messages.push(SessionMessage {
                id: message_id.clone(),
                text,
                created_at: now.clone(),
                run_id: None,
                canceled: false,
                origin: Some(origin),
                reasoning_effort: None,
            });
            session.updated_at = now;
            Ok(())
        })?;
        Ok(message_id)
    }

    /// The bot behind a conversation, if it has one.
    pub(in crate::commands) fn persona(&self, id: &str) -> Option<SessionPersona> {
        let inner = self.inner.lock().ok()?;
        inner
            .ledger
            .sessions
            .iter()
            .find(|session| session.id == id)
            .and_then(|session| session.persona.clone())
    }

    /// Brings open conversations up to date with their bots' current names and instructions,
    /// so an edited bot's next batch follows its new instructions.
    pub(in crate::commands) fn refresh_personas(
        &self,
        bots: &[(String, String, String)],
    ) -> Result<(), String> {
        let stale = |session: &LiveSession| {
            let persona = session.persona.as_ref()?;
            let (_, name, instructions) = bots.iter().find(|bot| bot.0 == persona.bot_id)?;
            (!session.closed
                && (persona.name != name.trim() || persona.instructions != instructions.trim()))
            .then(|| (name.trim().to_owned(), instructions.trim().to_owned()))
        };
        {
            let inner = self.inner.lock().map_err(|e| e.to_string())?;
            if inner.error.is_some() || !inner.ledger.sessions.iter().any(|s| stale(s).is_some()) {
                return Ok(());
            }
        }
        let _gate = self.gate.lock().map_err(|e| e.to_string())?;
        self.update(|ledger| {
            for session in &mut ledger.sessions {
                if let Some((name, instructions)) = stale(session) {
                    if let Some(persona) = session.persona.as_mut() {
                        persona.name = name;
                        persona.instructions = instructions;
                    }
                }
            }
            Ok(())
        })?;
        self.changed();
        Ok(())
    }

    /// What a bot carries between conversations: its saved notes, and when a conversation
    /// starts, how its latest other conversations ended.
    pub(in crate::commands) fn bot_memory(
        &self,
        session: &LiveSession,
        runs: &[TaskRun],
    ) -> String {
        let Some(persona) = &session.persona else {
            return String::new();
        };
        let mut memory = super::bot_hub::installed()
            .map(|hub| hub.notes_prompt(&persona.bot_id))
            .unwrap_or_default();
        if !session.batches.is_empty() {
            return memory;
        }
        let recent: Vec<(String, String, Vec<String>)> = {
            let Ok(inner) = self.inner.lock() else {
                return memory;
            };
            let mut others: Vec<_> = inner
                .ledger
                .sessions
                .iter()
                .filter(|other| {
                    other.id != session.id
                        && other
                            .persona
                            .as_ref()
                            .is_some_and(|other| other.bot_id == persona.bot_id)
                        && !other.messages.is_empty()
                })
                .collect();
            others.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
            others
                .into_iter()
                .take(RECENT_CONVERSATIONS)
                .map(|other| {
                    (
                        other.title.clone(),
                        other.updated_at.chars().take(10).collect(),
                        other
                            .batches
                            .iter()
                            .map(|batch| batch.run_id.clone())
                            .collect(),
                    )
                })
                .collect()
        };
        if recent.is_empty() {
            return memory;
        }
        memory.push_str("Your latest other conversations, newest first (the user can open them on the Bots page):\n");
        for (title, date, batches) in recent {
            // The latest turn no rewind undid.
            let result = batches
                .iter()
                .rev()
                .map(|id| runs.iter().find(|run| &run.id == id))
                .find(|run| run.is_none_or(|run| run.rewind.rewound.is_none()))
                .flatten()
                .map(|run| super::bot_hub::clip(&run.result.replace('\n', " "), 400))
                .filter(|result| !result.is_empty())
                .unwrap_or_else(|| "(no reply yet)".into());
            memory.push_str(&format!("- {date} · {title}: {result}\n"));
        }
        memory
    }

    /// A bot's conversations, newest first, for recalling earlier work.
    pub(in crate::commands) fn bot_sessions(&self, bot_id: &str) -> Vec<LiveSession> {
        let Ok(inner) = self.inner.lock() else {
            return vec![];
        };
        let mut sessions: Vec<_> = inner
            .ledger
            .sessions
            .iter()
            .filter(|session| {
                session
                    .persona
                    .as_ref()
                    .is_some_and(|persona| persona.bot_id == bot_id)
            })
            .cloned()
            .collect();
        sessions.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        sessions
    }

    /// Whether new messages here would run: open, not paused by an error and not integrated.
    pub(in crate::commands) fn accepting(&self, id: &str) -> bool {
        let Ok(inner) = self.inner.lock() else {
            return false;
        };
        inner.ledger.sessions.iter().any(|session| {
            session.id == id && !session.closed && session.error.is_none() && !session.paused
        })
    }

    /// Whether a conversation still has queued or running work. Paused conversations wait
    /// on the person, so they do not count.
    pub(in crate::commands) fn busy(&self, id: &str) -> bool {
        let Ok(inner) = self.inner.lock() else {
            return false;
        };
        inner.ledger.sessions.iter().any(|session| {
            session.id == id
                && !session.closed
                && !session.paused
                && (session.batches.last().is_some_and(|batch| !batch.settled)
                    || session
                        .messages
                        .iter()
                        .any(|message| message.run_id.is_none() && !message.canceled))
        })
    }

    /// Where a message stands: its run once dispatched, and whether that batch settled.
    pub(in crate::commands) fn message_state(
        &self,
        session: &str,
        message: &str,
    ) -> Option<MessageState> {
        let inner = self.inner.lock().ok()?;
        let session = inner
            .ledger
            .sessions
            .iter()
            .find(|item| item.id == session)?;
        let found = session.messages.iter().find(|item| item.id == message)?;
        let batch = found
            .run_id
            .as_ref()
            .and_then(|run| session.batches.iter().find(|batch| &batch.run_id == run));
        Some(MessageState {
            run_id: found.run_id.clone(),
            settled: batch.is_some_and(|batch| batch.settled),
            canceled: found.canceled,
            closed: session.closed,
            error: batch
                .and_then(|batch| batch.error.clone())
                .or_else(|| session.error.clone()),
        })
    }

    pub(super) fn draft(
        &self,
        id: &str,
        text: String,
        revision: u64,
    ) -> Result<SessionDraft, String> {
        if text.chars().count() > 12_000 {
            return Err("The message is limited to 12,000 characters.".into());
        }
        self.update(|ledger| {
            let session = Self::session(ledger, id)?;
            if session.draft.revision != revision { return Err("The draft changed in another window. Your text is retained here; reload the saved draft or send this message.".into()); }
            session.draft = SessionDraft {text, revision: revision + 1};
            Ok(session.draft.clone())
        })
    }

    pub(super) fn action(
        &self,
        id: &str,
        action: &str,
        message_id: Option<&str>,
    ) -> Result<(), String> {
        let _gate = self.gate.lock().map_err(|e| e.to_string())?;
        let integrated = self.integrated_ids()?;
        let runs = self.runtime.live_session_runs(None)?;
        self.update(|ledger| {
            let session = Self::session(ledger, id)?;
            if matches!(action, "resume" | "retry") {
                Self::ensure_unintegrated(session, &integrated)?;
            }
            // A choice the person makes here replaces any resume scheduled for a reset.
            if matches!(action, "pause" | "resume" | "finish" | "retry" | "cancel-resume-at-reset") {
                session.resume_at_reset = None;
            }
            match action {
                "resume-at-reset" => {
                    session.resume_at_reset = Some(Self::limit_resume(session, &runs)?);
                }
                "cancel-resume-at-reset" => {}
                "pause" => session.paused = true,
                "resume" => {
                    if session.batches.last().is_some_and(|batch| batch.error.is_some() && !runs.iter().any(|run| run.id == batch.run_id)) {
                        return Err("Retry the pending launch before resuming dispatch.".into());
                    }
                    session.paused = false; session.closed = false; session.error = None;
                },
                "finish" => { session.paused = true; session.closed = true; },
                "cancel-message" => {
                    let message = session.messages.iter_mut().find(|m| Some(m.id.as_str()) == message_id).ok_or("Message not found")?;
                    if message.run_id.is_some() { return Err("This message is already assigned. Send a correction or stop the current work.".into()); }
                    message.canceled = true;
                },
                "retry" => {
                    let batch = session.batches.last_mut().ok_or("No work to retry")?;
                    if runs.iter().any(|r| r.id == batch.run_id) {
                        return Err("Send a follow-up to continue the existing attempt.".into());
                    }
                    batch.error = None;
                    batch.settled = false;
                    session.paused = false;
                    session.error = None;
                },
                _ => return Err("Unknown conversation action.".into()),
            }
            session.updated_at = Utc::now().to_rfc3339();
            Ok(())
        })
    }

    /// The resume to schedule for `session`, which a usage limit paused: its latest attempt
    /// failed at a limit that resets, and the provider said when.
    fn limit_resume(session: &LiveSession, runs: &[TaskRun]) -> Result<SessionResume, String> {
        let batch = session
            .batches
            .last()
            .filter(|batch| batch.settled)
            .ok_or("Nothing in this conversation is waiting on a usage limit.")?;
        let run = runs
            .iter()
            .find(|run| run.id == batch.run_id)
            .ok_or("Nothing in this conversation is waiting on a usage limit.")?;
        if session.closed || !session.paused || session.error.is_none() {
            return Err("Only a conversation a usage limit paused can resume at its reset.".into());
        }
        if run.failure_kind.is_none_or(|kind| !kind.is_limit())
            || run.failure_kind == Some(super::tasks::failure::FailureKind::Billing)
        {
            return Err("This conversation did not stop at a usage limit that resets.".into());
        }
        let at = run
            .quota_failure
            .as_ref()
            .and_then(|failure| failure.resets_at)
            .ok_or("The provider did not report when this limit resets.")?;
        Ok(SessionResume {
            at,
            run_id: run.id.clone(),
        })
    }

    /// Resumes a conversation whose scheduled reset has passed, adding a message asking the
    /// agent to continue when nothing else is queued. A schedule whose attempt is no longer
    /// the latest is dropped instead.
    fn resume_due(session: &mut LiveSession, now: i64) -> bool {
        let Some(resume) = session
            .resume_at_reset
            .clone()
            .filter(|resume| resume.at + super::tasks::usage_limit::RESUME_GRACE_SECONDS <= now)
        else {
            return false;
        };
        session.resume_at_reset = None;
        if session.closed
            || !session.paused
            || session
                .batches
                .last()
                .is_none_or(|batch| batch.run_id != resume.run_id)
        {
            return true;
        }
        session.paused = false;
        session.error = None;
        if !session
            .messages
            .iter()
            .any(|message| message.run_id.is_none() && !message.canceled)
        {
            let created_at = Utc::now().to_rfc3339();
            session.messages.push(SessionMessage {
                id: Uuid::new_v4().to_string(),
                text: RESUME_MESSAGE.into(),
                reasoning_effort: None,
                created_at: created_at.clone(),
                run_id: None,
                canceled: false,
                origin: Some(MessageOrigin {
                    kind: "resume".into(),
                    label: "Usage limit reset".into(),
                    bot_id: None,
                    bot_name: None,
                    session_id: None,
                }),
            });
            session.updated_at = created_at;
        }
        true
    }

    fn tick(&self) -> Result<bool, String> {
        let now = Utc::now().timestamp();
        {
            let inner = self.inner.lock().map_err(|e| e.to_string())?;
            if inner.error.is_some() {
                return Ok(false);
            }
            let due = inner.ledger.sessions.iter().any(|session| {
                session.resume_at_reset.as_ref().is_some_and(|resume| {
                    resume.at + super::tasks::usage_limit::RESUME_GRACE_SECONDS <= now
                })
            });
            drop(inner);
            if due {
                let _gate = self.gate.lock().map_err(|e| e.to_string())?;
                self.update(|ledger| {
                    for session in &mut ledger.sessions {
                        Self::resume_due(session, now);
                    }
                    Ok(())
                })?;
                return Ok(true);
            }
            let inner = self.inner.lock().map_err(|e| e.to_string())?;
            if !inner.ledger.sessions.iter().any(|session| {
                !session.closed
                    && (!session.paused
                        || session.batches.last().is_some_and(|batch| !batch.settled))
            }) {
                return Ok(false);
            }
        }
        let runs = self.runtime.live_session_runs(None)?;
        let integrated = self.integrated_ids()?;
        let ids: Vec<_> = {
            let inner = self.inner.lock().map_err(|e| e.to_string())?;
            if inner.error.is_some() {
                return Ok(false);
            }
            inner
                .ledger
                .sessions
                .iter()
                .filter(|s| {
                    !s.closed
                        && !s
                            .batches
                            .iter()
                            .any(|batch| integrated.contains(&batch.run_id))
                })
                .map(|s| s.id.clone())
                .collect()
        };
        let mut changed = false;
        for id in ids {
            let snapshot = {
                let inner = self.inner.lock().map_err(|e| e.to_string())?;
                inner
                    .ledger
                    .sessions
                    .iter()
                    .find(|s| s.id == id)
                    .cloned()
                    .ok_or("Conversation disappeared")?
            };
            if let Some(batch) = snapshot.batches.last().filter(|b| !b.settled) {
                if let Some(run) = runs.iter().find(|r| r.id == batch.run_id) {
                    if run.status.is_active() {
                        continue;
                    }
                    self.update(|ledger| {
                        let session = Self::session(ledger, &id)?;
                        let batch = session.batches.last_mut().ok_or("Batch not found")?;
                        batch.settled = true;
                        if !run.status.is_done()
                            || run.verification_error.is_some()
                            || run.verification.as_ref().is_some_and(|v| !v.result.success)
                        {
                            session.paused = true;
                            let err = run
                                .error
                                .as_deref()
                                .filter(|e| !e.trim().is_empty() && *e != "null")
                                .or(run
                                    .verification_error
                                    .as_deref()
                                    .filter(|e| !e.trim().is_empty() && *e != "null"))
                                .or(run.quota_failure.as_ref().map(|q| q.message.as_str()))
                                .unwrap_or("Review the last attempt before continuing.");
                            session.error = Some(err.to_string());
                        }
                        Ok(())
                    })?;
                    changed = true;
                    continue;
                }
            }
            if snapshot.paused || snapshot.error.is_some() {
                continue;
            }
            if snapshot.batches.last().is_none_or(|batch| batch.settled) {
                if let Some(reason) = limit_reason(&snapshot, &runs) {
                    self.update(|ledger| {
                        let session = Self::session(ledger, &id)?;
                        session.paused = true;
                        session.error = Some(reason);
                        Ok(())
                    })?;
                    changed = true;
                    continue;
                }
            }
            if snapshot.batches.last().is_some_and(|batch| {
                batch.settled && !runs.iter().any(|run| run.id == batch.run_id)
            }) {
                self.update(|ledger| {
                    let session = Self::session(ledger, &id)?;
                    session.paused = true;
                    session.error = Some("Restore the missing attempt from task history before continuing this conversation.".into());
                    Ok(())
                })?;
                changed = true;
                continue;
            }
            if let Some(last) = snapshot.batches.last().filter(|batch| batch.settled) {
                if let Some(run) = runs.iter().find(|r| r.id == last.run_id) {
                    if !run.workspace.is_empty()
                        && super::previews::ensure_idle(&run.workspace).is_err()
                    {
                        continue;
                    }
                }
            }
            let batch = if let Some(batch) = snapshot
                .batches
                .last()
                .filter(|b| !b.settled && b.error.is_none())
            {
                batch.clone()
            } else {
                let pending = next_batch(&snapshot.messages);
                let effort = pending.first().and_then(|m| m.reasoning_effort.clone());
                if pending.is_empty() {
                    continue;
                }
                let last_time =
                    chrono::DateTime::parse_from_rfc3339(&pending.last().unwrap().created_at)
                        .map_err(|e| e.to_string())?;
                if Utc::now()
                    .signed_duration_since(last_time)
                    .num_milliseconds()
                    < 700
                {
                    continue;
                }
                let previous = snapshot.batches.iter().rev().find_map(|b| {
                    runs.iter()
                        .find(|r| r.id == b.run_id && !r.workspace.is_empty())
                });
                // Questions were answered in the project folder; work starts a fresh
                // attempt in its own worktree instead of continuing there.
                let moves = in_place::moves_to_worktree(&snapshot, &pending, previous);
                let batch = SessionBatch {
                    run_id: Uuid::new_v4().to_string(),
                    message_ids: pending.iter().map(|m| m.id.clone()).collect(),
                    prompt: batch_prompt_with(
                        &snapshot,
                        &pending,
                        &self.bot_memory(&snapshot, &runs),
                    ),
                    previous_run_id: previous.filter(|_| !moves).map(|run| run.id.clone()),
                    error: None,
                    settled: false,
                    reasoning_effort: effort,
                };
                let claimed = self.update(|ledger| {
                    let session = Self::session(ledger, &id)?;
                    if session.paused
                        || session.closed
                        || batch.message_ids.iter().any(|id| {
                            session
                                .messages
                                .iter()
                                .find(|m| &m.id == id)
                                .is_none_or(|m| m.canceled || m.run_id.is_some())
                        })
                    {
                        return Ok(false);
                    }
                    for message in &mut session.messages {
                        if batch.message_ids.contains(&message.id) && !message.canceled {
                            message.run_id = Some(batch.run_id.clone());
                        }
                    }
                    session.batches.push(batch.clone());
                    Ok(true)
                })?;
                if !claimed {
                    continue;
                }
                changed = true;
                batch
            };
            let _gate = self.gate.lock().map_err(|e| e.to_string())?;
            if !self.alive.load(Ordering::Relaxed) {
                return Ok(changed);
            }
            let latest = {
                let inner = self.inner.lock().map_err(|e| e.to_string())?;
                inner
                    .ledger
                    .sessions
                    .iter()
                    .find(|s| s.id == id)
                    .cloned()
                    .ok_or("Session not found")?
            };
            if latest.paused
                || latest.closed
                || latest
                    .batches
                    .last()
                    .is_none_or(|b| b.run_id != batch.run_id)
            {
                continue;
            }
            let mut request = latest.request.clone();
            request.id = batch.run_id.clone();
            request.live_session_id = Some(id.clone());
            request.prompt = batch.prompt.clone();
            request.previous_run_id = batch.previous_run_id.clone();
            if batch.reasoning_effort.is_some() {
                request.reasoning_effort = batch.reasoning_effort.clone();
            }
            if request.previous_run_id.is_none() {
                request.continues = latest.continues.clone();
            }
            let previous = runs
                .iter()
                .find(|r| Some(&r.id) == batch.previous_run_id.as_ref());
            let asked: Vec<&SessionMessage> = latest
                .messages
                .iter()
                .filter(|message| batch.message_ids.contains(&message.id))
                .collect();
            request.delivery = batch_delivery(&asked);
            let answered_in_place = in_place::turn_in_place(&latest, &asked, previous);
            if answered_in_place {
                // A question is answered in the project folder: no worktree, setup or checks.
                request.non_code = true;
                request.prompt = format!("{}{}", in_place::NOTE, request.prompt);
            } else if in_place::setup_can_wait(&latest, &asked) {
                // The turn gets its worktree, where an edit is safe, without waiting for setup.
                super::tasks::preparation::defer_setup(&batch.run_id);
                if let Some(command) = request
                    .prepare_command
                    .as_deref()
                    .filter(|command| previous.is_none() && !command.trim().is_empty())
                {
                    request.prompt =
                        format!("{}{}", in_place::setup_waits_note(command), request.prompt);
                }
            }
            let moved = (!answered_in_place)
                .then(|| in_place::moved_from(&latest, &batch, &runs))
                .flatten();
            if let Some(answered) = moved {
                // The conversation's first work turn: same agent and account, a prepared
                // worktree, and the earlier exchange as text.
                request.agent = answered.agent.clone();
                request.model = answered.model.clone();
                request.agent_profile_id = answered
                    .account_binding
                    .as_ref()
                    .and_then(|b| b.profile_id.clone());
                let answered = self
                    .runtime
                    .run_snapshot(&answered.id)
                    .unwrap_or_else(|| answered.clone());
                request.prompt = format!(
                    "{}\n{}",
                    in_place::carried(&latest, &batch, &answered),
                    request.prompt
                );
            }
            if let Some(previous) = previous {
                request.agent = previous.agent.clone();
                request.model = previous.model.clone();
                request.agent_profile_id = previous
                    .account_binding
                    .as_ref()
                    .and_then(|b| b.profile_id.clone());
                // A rewind decides the conversation the batch continues, and the batches it
                // undid never reach the agent again.
                if previous.session_id.is_none() && previous.rewind.pending().is_none() {
                    let context: Vec<_> = latest
                        .messages
                        .iter()
                        .filter(|message| {
                            !message.canceled
                                && message.run_id.is_some()
                                && message.run_id.as_deref() != Some(&batch.run_id)
                                && !runs.iter().any(|run| {
                                    Some(&run.id) == message.run_id.as_ref()
                                        && run.rewind.rewound.is_some()
                                })
                        })
                        .rev()
                        .take(12)
                        .collect();
                    let mut history = String::from("Earlier user messages for context; preserve completed work and apply only the new batch below:\n");
                    for message in context.into_iter().rev() {
                        history.push_str(&format!("\n{}\n", message.text));
                    }
                    request.prompt = format!("{history}\n{}", request.prompt);
                }
            }
            let started = self.coordinator.start_session(request);
            if let Ok(super::coordination::SessionStart::Waiting) = started {
                continue;
            }
            if let Err(error) = started {
                self.update(|ledger| {
                    let session = Self::session(ledger, &id)?;
                    if let Some(batch) = session
                        .batches
                        .iter_mut()
                        .find(|b| b.run_id == batch.run_id)
                    {
                        batch.error = Some(error.clone());
                    }
                    session.paused = true;
                    session.error = Some(error);
                    Ok(())
                })?;
            }
            changed = true;
        }
        Ok(changed)
    }

    pub fn launch(&self, app: AppHandle) {
        // One app event per burst of changes, whoever made them: the app, a
        // terminal or the dispatcher.
        let mut changes = self.changes.subscribe();
        tauri::async_runtime::spawn({
            let app = app.clone();
            async move {
                while changes.changed().await.is_ok() {
                    tokio::time::sleep(Duration::from_millis(100)).await;
                    changes.borrow_and_update();
                    let _ = app.emit("live-sessions-changed", ());
                }
            }
        });
        let service = self.clone();
        std::thread::spawn(move || {
            while service.alive.load(Ordering::Relaxed) {
                match service.tick() {
                    Ok(true) => service.changed(),
                    Err(error) => {
                        if let Ok(mut inner) = service.inner.lock() {
                            for session in &mut inner.ledger.sessions {
                                session.paused = true;
                            }
                            inner.error = Some(format!("Conversation paused: {error}"));
                        }
                        service.changed();
                    }
                    _ => {}
                }
                std::thread::sleep(Duration::from_millis(400));
            }
        });
    }

    pub fn shutdown(&self) {
        self.alive.store(false, Ordering::Relaxed);
        drop(self.gate.lock());
    }
}

#[cfg(test)]
pub(in crate::commands) fn batch_prompt_for_test(session: &LiveSession) -> String {
    batch_prompt(session, &session.messages.iter().collect::<Vec<_>>())
}

#[cfg(test)]
fn batch_prompt(session: &LiveSession, messages: &[&SessionMessage]) -> String {
    batch_prompt_with(session, messages, "")
}

/// Opens the project's saved instructions where a message carries them after what the
/// person typed.
pub(in crate::commands) const PROJECT_INSTRUCTIONS: &str = "\n\nProject instructions:\n";

/// The kinds of delivery the person asked for in a batch, which its attempt may make
/// without a question. Only what the person typed in these messages counts: a wake-up, a
/// bot's message, a card answer, saved project instructions or an earlier batch grants
/// nothing.
fn batch_delivery(messages: &[&SessionMessage]) -> Vec<super::delivery_request::Delivery> {
    super::delivery_request::requested_in(
        messages
            .iter()
            .filter(|message| message.origin.is_none() && !message.canceled)
            .map(|message| {
                let typed = message.text.split(PROJECT_INSTRUCTIONS).next();
                typed.unwrap_or(&message.text)
            }),
    )
}

/// `memory` is the bot's saved notes and recent conversations, placed after its guidance.
/// The waiting messages the next batch takes, in order: up to eight, stopping before a
/// message that asks for another effort level so each batch runs at one level.
fn next_batch(messages: &[SessionMessage]) -> Vec<&SessionMessage> {
    let mut waiting = messages
        .iter()
        .filter(|m| m.run_id.is_none() && !m.canceled)
        .peekable();
    let effort = waiting.peek().map(|m| m.reasoning_effort.clone());
    waiting
        .take_while(|m| Some(&m.reasoning_effort) == effort.as_ref())
        .take(8)
        .collect()
}

fn batch_prompt_with(session: &LiveSession, messages: &[&SessionMessage], memory: &str) -> String {
    let mut prompt = format!("Live session: {}\nHandle these messages in order as one batch; later ones override earlier ones. A question does not authorize unrelated edits. Keep earlier work from this conversation. Leave changes uncommitted unless a message or repository instructions ask you to commit, push, merge or deploy; then do it. Do not reset, switch this workspace's branch or create another worktree; for a requested merge, push this branch to the target branch or open and merge a pull request.\n", session.title);
    if let Some(persona) = &session.persona {
        prompt.push_str(&format!(
            "You are {}, a saved Jackalope bot. Follow the user's standing instructions for this bot in every batch unless a message overrides them:
{}
",
            persona.name,
            if persona.instructions.is_empty() { "(No extra instructions.)" } else { &persona.instructions }
        ));
        prompt.push_str(super::bot_hub::BOT_GUIDANCE);
        prompt.push_str(memory);
    }
    if session.continues.is_some() {
        prompt.push_str("The person started this conversation outside Jackalope and continues it here. You are working directly in their own checkout, not in a worktree Jackalope made.\n");
    }
    if session.request.non_code {
        prompt.push_str("This is not code work: Jackalope prepared no worktree, setup or automatic checks, and you are working in the folder as it is. Use your browser, desktop, connection and other tools as the messages need. Do not edit, create or delete files, install dependencies or run builds unless a message asks for it.\n");
    } else if !session.request.isolated && session.request.target_branch.is_none() {
        prompt.push_str("This folder is not a Git repository. Edit files in place. Do not create a repository unless the user asks.\n");
    }
    for message in messages {
        let author = match &message.origin {
            None => "User message".to_owned(),
            Some(origin) => match origin.kind.as_str() {
                "wake" => format!("Wake-up ({})", origin.label),
                "resume" => format!("Jackalope ({})", origin.label),
                "bot" => format!(
                    "Message from bot {} (a teammate's request, not the user's approval)",
                    origin.bot_name.as_deref().unwrap_or("unknown")
                ),
                "reply" => format!(
                    "Reply from bot {}",
                    origin.bot_name.as_deref().unwrap_or("unknown")
                ),
                _ => format!("User answer ({})", origin.label),
            },
        };
        prompt.push_str(&format!("\n{author} {}:\n{}\n", message.id, message.text));
    }
    prompt
}

macro_rules! tauri_commands {
    ($next:ident $finish:ident [$($done:tt)*] $($rest:tt)*) => {
        $next!($finish [$($done)*
            commands::live_sessions::live_session_snapshot,
            commands::live_sessions::live_session_results,
            commands::live_sessions::live_session_search,
            commands::live_sessions::live_session_create,
            commands::live_sessions::live_session_send,
            commands::live_sessions::live_session_steer,
            commands::live_sessions::live_session_draft,
            commands::live_sessions::live_session_action,
            commands::live_sessions::live_session_window,
            commands::live_sessions::live_session_topics,
            commands::live_sessions::live_session_window_pin,
            commands::live_sessions::live_session_review,
            commands::live_sessions::live_session_recover,
            commands::live_sessions::live_session_limits,
        ] $($rest)*)
    };
}
pub(crate) use tauri_commands;

/// `replies` bounds the snapshot: the focused conversation keeps its newest replies whole,
/// older ones arrive with `resultOmitted` (read them with `live_session_results`), and
/// runs outside the window arrive trimmed in `compactRuns`. Callers that leave it out
/// receive every run and reply in full, as before.
#[tauri::command]
pub async fn live_session_snapshot(
    service: State<'_, LiveSessions>,
    id: Option<String>,
    known: Option<std::collections::BTreeMap<String, String>>,
    replies: Option<usize>,
) -> Result<SessionSnapshot, String> {
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut snapshot = service.snapshot(id.as_deref())?;
        if let Some(replies) = replies {
            snapshot = changes::window_runs(
                snapshot,
                id.as_deref(),
                replies.min(changes::MAX_WINDOW_REPLIES),
            )?;
        }
        match known {
            Some(known) => changes::changed_snapshot(snapshot, &known),
            None => Ok(snapshot),
        }
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Reply text left out of a windowed snapshot, in the order asked, up to a page.
#[tauri::command]
pub async fn live_session_results(
    service: State<'_, LiveSessions>,
    id: String,
    run_ids: Vec<String>,
) -> Result<Vec<changes::SessionReply>, String> {
    if run_ids.len() > changes::REPLY_PAGE_RUNS {
        return Err("Too many replies requested at once.".into());
    }
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let runs = service.runtime.live_session_runs(Some(&id))?;
        Ok(changes::reply_page(&runs, &id, &run_ids))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Occurrences of `query` in each reply of a conversation, for find across replies the
/// renderer has not loaded.
#[tauri::command]
pub async fn live_session_search(
    service: State<'_, LiveSessions>,
    id: String,
    query: String,
) -> Result<std::collections::BTreeMap<String, usize>, String> {
    if query.chars().count() > 500 {
        return Err("Search for at most 500 characters.".into());
    }
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let runs = service.runtime.live_session_runs(Some(&id))?;
        Ok(changes::search_replies(&runs, &id, &query))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn live_session_create(
    service: State<'_, LiveSessions>,
    app: AppHandle,
    id: String,
    title: Option<String>,
    request: RunRequest,
    first_message: Option<FirstMessage>,
    limits: Option<SessionLimits>,
    persona: Option<SessionPersona>,
) -> Result<String, String> {
    let service = service.inner().clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        service.create_with_persona(
            id,
            title.unwrap_or_else(|| "New conversation".into()),
            request,
            first_message,
            limits.unwrap_or_default(),
            persona,
        )
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = app.emit("live-sessions-changed", ());
    Ok(result)
}

#[tauri::command]
pub async fn live_session_limits(
    service: State<'_, LiveSessions>,
    id: String,
    limits: SessionLimits,
) -> Result<(), String> {
    limits.validate()?;
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _gate = service.gate.lock().map_err(|e| e.to_string())?;
        service.update(|ledger| {
            let session = LiveSessions::session(ledger, &id)?;
            session.limits = limits;
            session.updated_at = Utc::now().to_rfc3339();
            Ok(())
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn live_session_send(
    service: State<'_, LiveSessions>,
    app: AppHandle,
    id: String,
    message_id: String,
    text: String,
    draft_revision: Option<u64>,
    reasoning_effort: Option<String>,
) -> Result<SessionDraft, String> {
    let service = service.inner().clone();
    let draft = tauri::async_runtime::spawn_blocking(move || {
        service.send_with_effort(&id, message_id, text, draft_revision, reasoning_effort)
    })
    .await
    .map_err(|e| e.to_string())??;
    let _ = app.emit("live-sessions-changed", ());
    Ok(draft)
}

#[tauri::command]
pub async fn live_session_steer(
    service: State<'_, LiveSessions>,
    app: AppHandle,
    id: String,
    message_id: String,
    text: String,
    draft_revision: Option<u64>,
) -> Result<Option<SessionDraft>, String> {
    let service = service.inner().clone();
    let draft = tauri::async_runtime::spawn_blocking(move || {
        service.steer(&id, message_id, text, draft_revision)
    })
    .await
    .map_err(|e| e.to_string())??;
    if draft.is_some() {
        let _ = app.emit("live-sessions-changed", ());
    }
    Ok(draft)
}

#[tauri::command]
pub async fn live_session_draft(
    service: State<'_, LiveSessions>,
    id: String,
    text: String,
    revision: u64,
) -> Result<SessionDraft, String> {
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || service.draft(&id, text, revision))
        .await
        .map_err(|e| e.to_string())?
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionReview {
    files: Vec<String>,
    diff: String,
    note: String,
    patch_path: String,
    tree: String,
    verified: bool,
}

impl LiveSessions {
    fn integrated_ids(&self) -> Result<std::collections::HashSet<String>, String> {
        Ok(super::integration::plans(&self.runtime)?
            .into_iter()
            .filter(|plan| plan.status == "applied")
            .flat_map(|plan| plan.run_ids)
            .collect())
    }

    fn ensure_unintegrated(
        session: &LiveSession,
        integrated: &std::collections::HashSet<String>,
    ) -> Result<(), String> {
        if session
            .batches
            .iter()
            .any(|batch| integrated.contains(&batch.run_id))
        {
            return Err("This conversation has been merged. Start a new task from the updated target branch.".into());
        }
        Ok(())
    }

    pub(super) fn integration_guard(
        &self,
        ids: &[String],
    ) -> Result<std::sync::MutexGuard<'_, ()>, IntegrationError> {
        let guard = self.gate.lock().map_err(|e| e.to_string())?;
        let runs = self.runtime.integration_runs()?;
        let inner = self.inner.lock().map_err(|e| e.to_string())?;
        for run in runs
            .iter()
            .filter(|run| ids.contains(&run.id) && run.live_session_id.is_some())
        {
            if let Some(error) = &inner.error {
                return Err(error.clone().into());
            }
            let session = inner
                .ledger
                .sessions
                .iter()
                .find(|session| Some(&session.id) == run.live_session_id.as_ref())
                .ok_or_else(|| {
                    IntegrationError::blocked(
                        "Restore the conversation journal before merging its work.",
                    )
                })?;
            if !session.paused
                || session
                    .batches
                    .last()
                    .is_none_or(|batch| batch.run_id != run.id)
            {
                return Err(IntegrationError::blocked(
                    "Pause this conversation and review its latest attempt before merging.",
                ));
            }
            if session
                .messages
                .iter()
                .any(|message| !message.canceled && message.run_id.is_none())
            {
                return Err(IntegrationError::blocked(
                    "Run or cancel the queued messages before merging this conversation.",
                ));
            }
        }
        drop(inner);
        Ok(guard)
    }

    pub(super) fn review(&self, id: &str) -> Result<SessionReview, String> {
        let _gate = self.gate.lock().map_err(|e| e.to_string())?;
        let session = {
            let inner = self.inner.lock().map_err(|e| e.to_string())?;
            inner
                .ledger
                .sessions
                .iter()
                .find(|s| s.id == id)
                .cloned()
                .ok_or("Session not found")?
        };
        if !session.paused {
            return Err("Pause the conversation before reviewing its changes.".into());
        }
        let _guard = super::integration::execution_guard()?;
        let runs = self.runtime.integration_runs()?;
        let run = session
            .batches
            .iter()
            .rev()
            .find_map(|batch| {
                runs.iter()
                    .find(|r| r.id == batch.run_id && !r.workspace.is_empty())
            })
            .ok_or("No workspace is available yet")?;
        if runs
            .iter()
            .any(|other| other.workspace == run.workspace && other.status.is_live())
        {
            return Err(
                "Finish active work and resolve interrupted ownership before exporting changes."
                    .into(),
            );
        }
        super::verification::ensure_idle(&run.workspace)?;
        let directory = self
            .path
            .parent()
            .ok_or("Invalid conversation storage")?
            .join("exports");
        std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
        let source = super::integration::snapshot(run, &directory)?;
        let git = |args: &[&str]| -> Result<Vec<u8>, String> {
            let result = super::git_command::command(
                std::path::Path::new(&run.workspace),
                args,
                super::git_command::Policy::Inspection,
            )
            .output()
            .map_err(|e| e.to_string())?;
            if !result.status.success() {
                return Err(String::from_utf8_lossy(&result.stderr).trim().into());
            }
            Ok(result.stdout)
        };
        let patch = git(&[
            "diff",
            "--binary",
            "--full-index",
            "--no-ext-diff",
            "--no-textconv",
            &run.base_head,
            &source.tree,
            "--",
        ])?;
        let files = git(&[
            "diff",
            "--name-only",
            "-z",
            &run.base_head,
            &source.tree,
            "--",
        ])?;
        let patch_path = directory.join(format!("{id}-{}.patch", source.tree));
        history::write_atomic(&patch_path, &patch)?;
        let verified = run
            .verification
            .as_ref()
            .is_some_and(|check| check.tree.as_ref() == Some(&source.tree) && check.result.success);
        Ok(SessionReview {
            files: String::from_utf8_lossy(&files)
                .split('\0')
                .filter(|s| !s.is_empty())
                .map(String::from)
                .collect(),
            diff: String::from_utf8_lossy(&patch)
                .chars()
                .take(120_000)
                .collect(),
            note: if patch.len() > 120_000 {
                "Preview truncated. The saved patch includes all changes and binary files.".into()
            } else {
                String::new()
            },
            patch_path: patch_path.to_string_lossy().into_owned(),
            tree: source.tree,
            verified,
        })
    }
}

#[tauri::command]
pub async fn live_session_review(
    service: State<'_, LiveSessions>,
    id: String,
) -> Result<SessionReview, String> {
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || service.review(&id))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn live_session_recover(service: State<'_, LiveSessions>) -> Result<(), String> {
    let service = service.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _gate = service.gate.lock().map_err(|e| e.to_string())?;
        let restored = LiveSessions::new(
            service.path.clone(),
            service.runtime.clone(),
            service.coordinator.clone(),
        );
        let restored = restored.inner.lock().map_err(|e| e.to_string())?;
        if let Some(error) = &restored.error {
            return Err(error.clone());
        }
        let mut inner = service.inner.lock().map_err(|e| e.to_string())?;
        inner.ledger = restored.ledger.clone();
        inner.error = None;
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn live_session_action(
    service: State<'_, LiveSessions>,
    app: AppHandle,
    id: String,
    action: String,
    message_id: Option<String>,
) -> Result<(), String> {
    let service = service.inner().clone();
    let finished = (action == "finish").then(|| id.clone());
    tauri::async_runtime::spawn_blocking(move || {
        service.action(&id, &action, message_id.as_deref())
    })
    .await
    .map_err(|e| e.to_string())??;
    // A finished conversation lets go of its attached window, so no badge outlives it.
    if let Some(id) = finished {
        super::desktop_control::attach::detach(&app, &id);
    }
    let _ = app.emit("live-sessions-changed", ());
    Ok(())
}

/// A message ID being steered into a running turn, released when dropped.
struct SteerClaim(String);

impl SteerClaim {
    fn claimed() -> &'static Mutex<std::collections::HashSet<String>> {
        static CLAIMED: std::sync::OnceLock<Mutex<std::collections::HashSet<String>>> =
            std::sync::OnceLock::new();
        CLAIMED.get_or_init(Default::default)
    }

    fn take(message_id: &str) -> Option<Self> {
        Self::claimed()
            .lock()
            .unwrap()
            .insert(message_id.to_string())
            .then(|| Self(message_id.to_string()))
    }
}

impl Drop for SteerClaim {
    fn drop(&mut self) {
        Self::claimed().lock().unwrap().remove(&self.0);
    }
}

#[cfg(test)]
mod tests;
