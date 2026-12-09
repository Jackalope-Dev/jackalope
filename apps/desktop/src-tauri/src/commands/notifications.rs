use super::tasks::TaskRuntime;
use crate::commands::tasks::RunStatus;
use serde::{Deserialize, Serialize};
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
};
use tauri::{Emitter, Manager, State};

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(unix, test))]
mod responses;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Preferences {
    pub enabled: bool,
    pub level: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationStatus {
    supported: bool,
    enabled: bool,
    error: Option<String>,
}

pub struct Notifications {
    path: PathBuf,
    preferences: Mutex<Preferences>,
    error: Mutex<Option<String>>,
    pending_open: Mutex<Option<String>>,
    alive: AtomicBool,
    #[cfg(unix)]
    responses: responses::Responses,
}

#[derive(Clone)]
pub struct Snapshot {
    pub id: String,
    pub task_id: String,
    pub project_id: String,
    pub started_at: String,
    pub status: RunStatus,
    pub questions: Vec<String>,
    /// The attempt an agent reviewer reviewed; its notice opens that attempt.
    pub review_of: Option<String>,
    /// How a provider limit that stopped the attempt reads, such as "Usage limit — resets 3:40 PM".
    pub limit: Option<String>,
    /// Distinct problems the agent reported with its task or environment.
    pub problems: usize,
}

#[derive(Clone)]
struct Notice {
    key: String,
    run_id: String,
    title: String,
    attention: bool,
}

fn notices(runs: &[Snapshot]) -> Vec<Notice> {
    let mut latest = HashMap::<(&str, &str), &Snapshot>::new();
    let mut reviews = Vec::new();
    for run in runs {
        if let Some(author) = &run.review_of {
            if run.status == RunStatus::Review {
                reviews.push(Notice {
                    key: format!("{}:review", run.id),
                    run_id: author.clone(),
                    title: "An agent review is ready".into(),
                    attention: false,
                });
            }
            continue;
        }
        let value = latest.entry((&run.project_id, &run.task_id)).or_insert(run);
        if run.started_at > value.started_at {
            *value = run;
        }
    }
    latest
        .values()
        .flat_map(|run| {
            // Each new distinct report raises one notice, whatever the attempt's state.
            let problems = (1..=run.problems).map(|n| Notice {
                key: format!("{}:problem:{n}", run.id),
                run_id: run.id.clone(),
                title: "An agent reported a problem".into(),
                attention: true,
            });
            if run.status.is_active() {
                return run
                    .questions
                    .iter()
                    .map(|id| Notice {
                        key: format!("{}:question:{id}", run.id),
                        run_id: run.id.clone(),
                        title: "Your answer is needed".into(),
                        attention: true,
                    })
                    .chain(problems)
                    .collect::<Vec<_>>();
            }
            let title = match (&run.status, &run.limit) {
                (RunStatus::Failed, Some(limit)) => limit.clone(),
                (RunStatus::Failed, None) => "A task needs attention".into(),
                (RunStatus::Interrupted, _) => "A task was interrupted".into(),
                (RunStatus::Review, _) => "A task is ready for review".into(),
                _ => return problems.collect(),
            };
            problems
                .chain([Notice {
                    key: format!("{}:{}", run.id, run.status),
                    run_id: run.id.clone(),
                    title,
                    attention: run.status != RunStatus::Review,
                }])
                .collect()
        })
        .chain(reviews)
        .collect()
}

/// Plan deviations recorded since the loop last looked. Planning pushes them as
/// they are recorded so the loop never has to read every plan record.
static PLAN_DECISIONS: Mutex<Vec<(String, String)>> = Mutex::new(Vec::new());

/// Raises "a plan needs your decision" for a deviation waiting on the person.
/// Activation opens the plan, not a task.
pub fn plan_decision_needed(plan_id: &str, deviation_id: &str) {
    if let Ok(mut pending) = PLAN_DECISIONS.lock() {
        if pending.len() < 200 {
            pending.push((plan_id.into(), deviation_id.into()));
        }
    }
}

fn plan_notices() -> Vec<Notice> {
    PLAN_DECISIONS
        .lock()
        .map(|mut pending| std::mem::take(&mut *pending))
        .unwrap_or_default()
        .into_iter()
        .map(|(plan, deviation)| Notice {
            key: format!("plan:{plan}:{deviation}"),
            run_id: format!("plan:{plan}"),
            title: "A plan needs your decision".into(),
            attention: true,
        })
        .collect()
}

/// Bot cards and suggestions waiting on the person. Activation opens the bot, not a task.
fn bot_notices() -> Vec<Notice> {
    super::bot_hub::installed()
        .map(|hub| hub.waiting())
        .unwrap_or_default()
        .into_iter()
        .map(|waiting| Notice {
            key: waiting.key,
            run_id: format!("bot:{}", waiting.bot_id),
            title: if waiting.suggestion {
                "A bot suggested a new bot"
            } else {
                "A bot needs your decision"
            }
            .into(),
            attention: !waiting.suggestion,
        })
        .collect()
}

fn permitted(preferences: &Preferences, notice: &Notice, focused: bool) -> bool {
    preferences.enabled
        && !focused
        && (preferences.level == "all"
            || (preferences.level == "failures-only" && notice.attention))
}

impl crate::services::Service for Notifications {
    fn shutdown(&self) {
        Notifications::shutdown(self)
    }
}

impl Notifications {
    pub fn load(path: PathBuf) -> Self {
        let (preferences, error) = if path.exists() {
            match super::history::read_bounded(&path, 8192).and_then(|bytes| {
                serde_json::from_slice(&bytes).map_err(|_| {
                    "Notification preferences could not be read; notifications are paused."
                        .to_string()
                })
            }) {
                Ok(preferences) => (preferences, None),
                Err(error) => (Preferences::default(), Some(error)),
            }
        } else {
            (Preferences::default(), None)
        };
        Self {
            path,
            preferences: Mutex::new(preferences),
            error: Mutex::new(error),
            pending_open: Mutex::new(None),
            alive: AtomicBool::new(true),
            #[cfg(unix)]
            responses: responses::Responses::default(),
        }
    }

    pub fn shutdown(&self) {
        self.alive.store(false, Ordering::Relaxed);
        #[cfg(unix)]
        self.responses.close();
    }

    fn status(&self) -> NotificationStatus {
        NotificationStatus {
            supported: cfg!(any(windows, target_os = "macos", target_os = "linux")),
            enabled: self.preferences.lock().unwrap().enabled,
            error: self.error.lock().unwrap().clone(),
        }
    }
}

pub fn launch(app: tauri::AppHandle) {
    let initial = app.state::<TaskRuntime>().notification_snapshot();
    tauri::async_runtime::spawn(async move {
        // Everything already waiting at launch counts as announced, plans included, so only
        // later transitions notify.
        let mut seen: HashSet<String> = notices(&initial)
            .into_iter()
            .chain(bot_notices())
            .chain(plan_notices())
            .map(|notice| notice.key)
            .collect();
        loop {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            let service = app.state::<Notifications>();
            if !service.alive.load(Ordering::Relaxed) {
                break;
            }
            let mut current = notices(&app.state::<TaskRuntime>().notification_snapshot());
            current.extend(bot_notices());
            current.extend(plan_notices());
            let focused = app.get_webview_window("main").is_some_and(|window| {
                window.is_focused().unwrap_or(false) && window.is_visible().unwrap_or(false)
            });
            let preferences = service.preferences.lock().unwrap().clone();
            for notice in &current {
                if seen.insert(notice.key.clone()) && permitted(&preferences, notice, focused) {
                    let _ = show(&app, &notice.title, Some(notice.run_id.clone())).await;
                }
            }
            // Resolved questions cannot become pending again; retired attempts never replay.
            if seen.len() > 4000 {
                seen = current.into_iter().map(|notice| notice.key).collect();
            }
        }
    });
}

#[cfg(windows)]
fn notification_icon(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let directory = app.path().app_cache_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&directory).map_err(|e| e.to_string())?;
    let path = directory.join("notification-logo.png");
    let bytes = include_bytes!("../../icons/128x128.png");
    if std::fs::read(&path).ok().as_deref() != Some(bytes.as_slice()) {
        std::fs::write(&path, bytes).map_err(|e| e.to_string())?;
    }
    Ok(dunce::simplified(&path).to_path_buf())
}

#[cfg(windows)]
fn show_windows(app: &tauri::AppHandle, title: &str, run_id: Option<String>) -> Result<(), String> {
    use tauri_winrt_notification::{IconCrop, Toast};
    let packaged_id = application_id();
    let id = if let Some(id) = packaged_id.as_deref() {
        id
    } else if cfg!(debug_assertions) {
        Toast::POWERSHELL_APP_ID
    } else {
        &app.config().identifier
    };
    let handle = app.clone();
    let mut toast = Toast::new(id);
    if let Ok(icon) = notification_icon(app) {
        toast = toast.icon(&icon, IconCrop::Square, "Jackalope");
    }
    toast.title("Jackalope").text1(title)
        .text2("Open Jackalope to view this task. Prompts and project names stay private.")
        .sound(None)
        .on_activated(move |_| {
            activate(&handle, run_id.clone());
            Ok(())
        }).show().map_err(|_| "Windows could not deliver the notification. Check system notification settings and the installed app identity. In-app notices remain available.".into())
}

#[cfg(windows)]
fn application_id() -> Option<String> {
    use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentApplicationUserModelId;
    let mut length = 0;
    // Packaged builds use their registered AUMID, not the unpackaged Tauri identifier.
    unsafe {
        GetCurrentApplicationUserModelId(&mut length, std::ptr::null_mut());
        if length == 0 || length > 4096 {
            return None;
        }
        let mut buffer = vec![0u16; length as usize];
        if GetCurrentApplicationUserModelId(&mut length, buffer.as_mut_ptr()) != 0 {
            return None;
        }
        String::from_utf16(&buffer[..length.saturating_sub(1) as usize]).ok()
    }
}

fn activate(app: &tauri::AppHandle, run_id: Option<String>) {
    let service = app.state::<Notifications>();
    if !service.alive.load(Ordering::Relaxed) {
        return;
    }
    *service.pending_open.lock().unwrap() = run_id;
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
    let _ = app.emit("jackalope-notification-open", ());
}

async fn show(app: &tauri::AppHandle, title: &str, run_id: Option<String>) -> Result<(), String> {
    #[cfg(windows)]
    let result = {
        let app = app.clone();
        let title = title.to_owned();
        tauri::async_runtime::spawn_blocking(move || show_windows(&app, &title, run_id))
            .await
            .map_err(|e| e.to_string())?
    };
    #[cfg(target_os = "linux")]
    let result = linux::show(app, title, run_id).await;
    #[cfg(target_os = "macos")]
    let result = macos::show(app, title, run_id).await;
    *app.state::<Notifications>().error.lock().unwrap() = result.as_ref().err().cloned();
    let _ = app.emit("jackalope-notification-status", ());
    result
}

macro_rules! tauri_commands {
    ($next:ident $finish:ident [$($done:tt)*] $($rest:tt)*) => {
        $next!($finish [$($done)*
            commands::notifications::notification_status,
            commands::notifications::notification_configure,
            commands::notifications::notification_test,
            commands::notifications::notification_pull_request,
            commands::notifications::notification_take_open,
        ] $($rest)*)
    };
}
pub(crate) use tauri_commands;

#[tauri::command]
pub fn notification_status(service: State<'_, Notifications>) -> NotificationStatus {
    service.status()
}

#[tauri::command]
pub fn notification_configure(
    preferences: Preferences,
    service: State<'_, Notifications>,
) -> Result<NotificationStatus, String> {
    if !["all", "failures-only", "none"].contains(&preferences.level.as_str()) {
        return Err("Choose a valid notification preference.".into());
    }
    let mut saved = service.preferences.lock().map_err(|e| e.to_string())?;
    let bytes = serde_json::to_vec(&preferences).map_err(|e| e.to_string())?;
    super::history::write_atomic(&service.path, &bytes)?;
    *saved = preferences;
    drop(saved);
    *service.error.lock().unwrap() = None;
    Ok(service.status())
}

#[tauri::command]
pub async fn notification_test(app: tauri::AppHandle) -> Result<(), String> {
    show(&app, "Task notifications are ready", None).await
}

/// Announces that a task's pull request moved to a state worth knowing about, under the
/// same preferences as task notices. Activation opens the task. GitLab names its
/// pull requests merge requests and its checks a pipeline.
#[tauri::command]
pub async fn notification_pull_request(
    phase: String,
    run_id: String,
    provider: Option<String>,
    app: tauri::AppHandle,
) -> Result<(), String> {
    let gitlab = provider.as_deref() == Some("gitlab");
    let (title, attention) = match (phase.as_str(), gitlab) {
        ("failing", false) => ("A pull request's checks failed", true),
        ("changes", false) => ("A pull request has changes requested", true),
        ("conflict", false) => ("A pull request has conflicts", true),
        ("ready", false) => ("A pull request is ready to merge", false),
        ("merged", false) => ("A pull request was merged", false),
        ("failing", true) => ("A merge request's pipeline failed", true),
        ("changes", true) => ("A merge request has changes requested", true),
        ("conflict", true) => ("A merge request has conflicts", true),
        ("ready", true) => ("A merge request is ready to merge", false),
        ("merged", true) => ("A merge request was merged", false),
        _ => return Err("Unknown pull request state.".into()),
    };
    let notice = Notice {
        key: String::new(),
        run_id,
        title: title.into(),
        attention,
    };
    let focused = app.get_webview_window("main").is_some_and(|window| {
        window.is_focused().unwrap_or(false) && window.is_visible().unwrap_or(false)
    });
    let preferences = app
        .state::<Notifications>()
        .preferences
        .lock()
        .unwrap()
        .clone();
    if permitted(&preferences, &notice, focused) {
        show(&app, &notice.title, Some(notice.run_id)).await?;
    }
    Ok(())
}

#[tauri::command]
pub fn notification_take_open(service: State<'_, Notifications>) -> Option<String> {
    service.pending_open.lock().unwrap().take()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn run(id: &str, status: &str) -> Snapshot {
        Snapshot {
            id: id.into(),
            task_id: "task".into(),
            project_id: "project".into(),
            started_at: id.into(),
            status: status.into(),
            questions: vec![],
            review_of: None,
            limit: None,
            problems: 0,
        }
    }
    #[test]
    fn each_reported_problem_notifies_once_while_running_and_after() {
        let mut active = run("1", "running");
        active.problems = 2;
        let current = notices(&[active.clone()]);
        assert_eq!(current.len(), 2);
        assert!(current
            .iter()
            .all(|n| n.attention && n.title == "An agent reported a problem"));
        assert_ne!(current[0].key, current[1].key);
        let mut finished = run("1", "review");
        finished.problems = 2;
        let after = notices(&[finished]);
        assert_eq!(after.len(), 3);
        assert_eq!(
            after[..2].iter().map(|n| &n.key).collect::<Vec<_>>(),
            current.iter().map(|n| &n.key).collect::<Vec<_>>()
        );
        let mut stopped = run("1", "stopped");
        stopped.problems = 1;
        assert_eq!(notices(&[stopped]).len(), 1);
    }
    #[test]
    fn agent_reviews_notify_on_the_reviewed_attempt() {
        let reviewer = Snapshot {
            task_id: "reviewer".into(),
            review_of: Some("1".into()),
            ..run("2", "review")
        };
        let current = notices(&[run("1", "reviewed"), reviewer]);
        assert_eq!(current.len(), 1);
        assert_eq!(current[0].run_id, "1");
        assert_eq!(current[0].title, "An agent review is ready");
        assert!(!current[0].attention);
    }
    #[test]
    fn latest_attempt_and_question_identity_drive_attention() {
        let mut active = run("2", "running");
        active.questions = vec!["a".into(), "b".into()];
        let current = notices(&[run("1", "failed"), active]);
        assert_eq!(current.len(), 2);
        assert!(current.iter().all(|n| n.run_id == "2"));
        assert_ne!(current[0].key, current[1].key);
        assert!(notices(&[run("2", "running")]).is_empty());
    }
    #[test]
    fn quiet_focus_and_attention_preferences_are_respected() {
        let review = notices(&[run("1", "review")]).remove(0);
        let failure = notices(&[run("1", "failed")]).remove(0);
        let mut preferences = Preferences {
            enabled: true,
            level: "failures-only".into(),
        };
        assert!(!permitted(&preferences, &review, false));
        assert!(permitted(&preferences, &failure, false));
        assert!(!permitted(&preferences, &failure, true));
        let mut limited = run("2", "failed");
        limited.limit = Some("Usage limit — resets 3:40 PM".into());
        let limited = notices(&[limited]).remove(0);
        assert_eq!(limited.title, "Usage limit — resets 3:40 PM");
        assert!(permitted(&preferences, &limited, false));
        preferences.level = "none".into();
        assert!(!permitted(&preferences, &failure, false));
        preferences.level = "all".into();
        preferences.enabled = false;
        assert!(!permitted(&preferences, &review, false));
    }
}
