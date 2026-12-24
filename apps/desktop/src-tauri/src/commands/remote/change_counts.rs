//! Change counts for a companion's work list. Counting runs Git, so it happens off the
//! request path, one attempt at a time, and the answer is kept until the attempt changes.

use crate::commands::{change_stats::ChangeStats, tasks::TaskRun};
use std::{
    collections::{BTreeMap, VecDeque},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, MutexGuard,
    },
    time::{Duration, Instant},
};

/// A finished attempt's worktree can still be edited by hand, so counts a companion
/// keeps asking for are read again this often.
const REFRESH: Duration = Duration::from_secs(120);
const MAX_ENTRIES: usize = 500;

type Count = Box<dyn FnOnce() -> Option<ChangeStats> + Send>;

struct Entry {
    key: String,
    counts: Option<ChangeStats>,
    counted: Option<Instant>,
    pending: bool,
}

#[derive(Default)]
struct State {
    entries: BTreeMap<String, Entry>,
    queue: VecDeque<(String, String, Count)>,
    draining: bool,
}

#[derive(Default)]
pub(super) struct ChangeCounts {
    state: Mutex<State>,
    generation: AtomicU64,
}

/// Differs whenever what the attempt changed could: it ended again or moved elsewhere.
fn key(run: &TaskRun) -> String {
    format!(
        "{}|{}|{}|{}",
        serde_json::json!(run.status),
        run.ended_at.as_deref().unwrap_or_default(),
        run.base_head,
        run.workspace
    )
}

impl ChangeCounts {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Advances when a count a companion may hold has changed.
    pub(super) fn generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    /// What an ended attempt changed, if that has been counted. An attempt not counted
    /// yet, or counted too long ago, is queued for `count`, and `generation` advances
    /// once a different answer is in. `None` means unknown, never "no changes".
    pub(super) fn of(
        self: &Arc<Self>,
        run: &TaskRun,
        count: impl FnOnce() -> Option<ChangeStats> + Send + 'static,
    ) -> Option<ChangeStats> {
        if !run.status.is_terminal() {
            return None;
        }
        let key = key(run);
        let mut state = self.state();
        let known = state
            .entries
            .get(&run.id)
            .filter(|entry| entry.key == key)
            .map(|entry| {
                let current =
                    entry.pending || entry.counted.is_some_and(|at| at.elapsed() < REFRESH);
                (entry.counts.clone(), current)
            });
        let counts = match known {
            Some((counts, true)) => return counts,
            Some((counts, false)) => counts,
            None => None,
        };
        if state.entries.len() >= MAX_ENTRIES {
            state.entries.retain(|_, entry| entry.pending);
        }
        state.entries.insert(
            run.id.clone(),
            Entry {
                key: key.clone(),
                counts: counts.clone(),
                counted: None,
                pending: true,
            },
        );
        state
            .queue
            .push_back((run.id.clone(), key, Box::new(count)));
        if !state.draining {
            state.draining = true;
            let service = Arc::clone(self);
            std::thread::spawn(move || service.drain());
        }
        counts
    }

    fn drain(&self) {
        loop {
            let next = {
                let mut state = self.state();
                let next = state.queue.pop_front();
                state.draining = next.is_some();
                next
            };
            let Some((id, key, count)) = next else {
                return;
            };
            let counts = count();
            let mut state = self.state();
            // An attempt that changed while this ran has a newer request in the queue.
            let Some(entry) = state.entries.get_mut(&id).filter(|entry| entry.key == key) else {
                continue;
            };
            let changed = entry.counts != counts;
            entry.counts = counts;
            entry.counted = Some(Instant::now());
            entry.pending = false;
            drop(state);
            if changed {
                self.generation.fetch_add(1, Ordering::SeqCst);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli_protocol::RunStatus;

    fn run(id: &str, status: RunStatus, ended: &str) -> TaskRun {
        TaskRun {
            id: id.into(),
            status,
            ended_at: Some(ended.into()),
            ..Default::default()
        }
    }

    fn settled(counts: &Arc<ChangeCounts>, generation: u64) {
        for _ in 0..500 {
            if counts.generation() > generation {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("the count never arrived");
    }

    #[test]
    fn counts_arrive_once_per_attempt_and_again_only_when_it_changes() {
        let counts = Arc::new(ChangeCounts::default());
        let calls = Arc::new(AtomicU64::new(0));
        let count = |files: usize| {
            let calls = calls.clone();
            move || {
                calls.fetch_add(1, Ordering::SeqCst);
                Some(ChangeStats {
                    files,
                    added: 120,
                    removed: 14,
                })
            }
        };
        let working = run("r1", RunStatus::Running, "");
        assert_eq!(counts.of(&working, count(9)), None);
        assert_eq!(calls.load(Ordering::SeqCst), 0);

        let ready = run("r1", RunStatus::Review, "2026-01-01T00:00:00Z");
        assert_eq!(counts.of(&ready, count(3)), None);
        settled(&counts, 0);
        for _ in 0..3 {
            assert_eq!(
                counts.of(&ready, count(9)).map(|stats| stats.files),
                Some(3)
            );
        }
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert_eq!(counts.generation(), 1);

        // A new end to the attempt is counted again; the old answer is not carried over.
        let again = run("r1", RunStatus::Review, "2026-01-02T00:00:00Z");
        assert_eq!(counts.of(&again, count(0)), None);
        settled(&counts, 1);
        assert_eq!(
            counts.of(&again, count(9)),
            Some(ChangeStats {
                files: 0,
                added: 120,
                removed: 14
            })
        );
        assert_eq!(calls.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn an_unreadable_workspace_stays_unknown_without_a_new_generation() {
        let counts = Arc::new(ChangeCounts::default());
        let ready = run("r1", RunStatus::Review, "2026-01-01T00:00:00Z");
        assert_eq!(counts.of(&ready, || None), None);
        for _ in 0..500 {
            if !counts.state().entries["r1"].pending {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert_eq!(counts.of(&ready, || panic!("counted twice")), None);
        assert_eq!(counts.generation(), 0);
    }
}
