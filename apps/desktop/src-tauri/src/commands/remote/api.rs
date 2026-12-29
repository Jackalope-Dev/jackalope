use super::super::{
    agent_context::ATTACHMENTS,
    change_stats::{self, ChangeStats},
    live_sessions::{FirstMessage, LiveSession, SessionLimits},
    project_registry::same_path,
    redaction::outbound_clipped,
    tasks::{review_run, TaskRun},
};
use super::pairing::{ATTACH_ROUTE, PAIR_ROUTE, REQUEST_ROUTE};
use super::*;
use axum::{
    body::Body,
    extract::{DefaultBodyLimit, Request, State},
    http::{header, HeaderMap, StatusCode},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::{get, post},
    Json, Router,
};
use base64::Engine as _;
use tauri::Manager;

pub(super) fn router(service: RemoteAccess) -> Router {
    Router::new()
        .route(PAIR_ROUTE, post(pair))
        .route(REQUEST_ROUTE, post(request))
        .route(
            ATTACH_ROUTE,
            post(attach).layer(DefaultBodyLimit::max(ATTACH_BODY_LIMIT)),
        )
        .fallback(get(asset))
        .layer(DefaultBodyLimit::max(REQUEST_BODY_LIMIT))
        .layer(middleware::from_fn_with_state(service.clone(), boundary))
        .with_state(service)
}
fn failure(status: StatusCode, message: &str) -> Response {
    (status, Json(json!({"error":message}))).into_response()
}
fn valid_headers(headers: &HeaderMap, config: &Config) -> bool {
    let Some(host) = headers.get(header::HOST).and_then(|h| h.to_str().ok()) else {
        return false;
    };
    let local = [
        format!("127.0.0.1:{}", config.port),
        format!("localhost:{}", config.port),
    ];
    let public = config.public_origin.strip_prefix("https://").unwrap_or("");
    if !local.iter().any(|h| h == host) && (public.is_empty() || host != public) {
        return false;
    }
    if let Some(origin) = headers.get(header::ORIGIN) {
        let Ok(origin) = origin.to_str() else {
            return false;
        };
        if origin != config.public_origin && !local.iter().any(|h| origin == format!("http://{h}"))
        {
            return false;
        }
    }
    !headers
        .get("sec-fetch-site")
        .is_some_and(|s| s == "cross-site")
}
async fn boundary(State(service): State<RemoteAccess>, req: Request, next: Next) -> Response {
    {
        let inner = service.inner.lock().unwrap();
        if !inner.config.enabled || !valid_headers(req.headers(), &inner.config) {
            return failure(
                StatusCode::FORBIDDEN,
                "This host is not available from that address.",
            );
        }
    }
    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    headers.insert(header::CACHE_CONTROL, "no-store".parse().unwrap());
    headers.insert("x-content-type-options", "nosniff".parse().unwrap());
    headers.insert("referrer-policy", "no-referrer".parse().unwrap());
    headers.insert("content-security-policy", "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self' data:; connect-src 'self'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'; form-action 'self'".parse().unwrap());
    response
}
#[derive(Deserialize)]
struct Pair {
    code: String,
    name: String,
    /// "computer" from a desktop client; phones send none.
    #[serde(default)]
    kind: Option<String>,
}
/// Phones can only report a generic model name, so the host names them after the person
/// who owns this computer. A name the person typed is kept as typed.
fn device_label(name: &str, owner: Option<&str>) -> String {
    let generic = matches!(
        name.to_lowercase().as_str(),
        "iphone" | "ipad" | "android phone" | "android tablet" | "my phone" | "phone"
    );
    match owner
        .map(str::trim)
        .filter(|owner| generic && !owner.is_empty())
    {
        Some(owner) => format!("{owner}'s {name}").chars().take(80).collect(),
        None => name.to_owned(),
    }
}
async fn pair(State(service): State<RemoteAccess>, Json(pair): Json<Pair>) -> Response {
    let owner = crate::commands::system::owner_first_name();
    let mut inner = service.inner.lock().unwrap();
    let Some(pending) = inner.pairing.as_mut() else {
        return failure(
            StatusCode::FORBIDDEN,
            "Create a new pairing link on the host.",
        );
    };
    if !pending.admit(&pair.code, Instant::now()) {
        return failure(
            StatusCode::FORBIDDEN,
            "Pairing expired or was declined. Create a new link on the host.",
        );
    }
    let invited_by = pending.invited_by.clone();
    let name = pair.name.trim();
    if name.is_empty() || name.chars().count() > 80 || inner.config.devices.len() >= 20 {
        return failure(
            StatusCode::BAD_REQUEST,
            "Use a device name up to 80 characters. At most 20 devices may be paired.",
        );
    }
    let name = device_label(name, owner.as_deref());
    let token = secret();
    let id = Uuid::new_v4().to_string();
    // An invited code is for a phone, so it never pairs another computer that could invite.
    let kind = pair
        .kind
        .filter(|kind| kind == "computer" && invited_by.is_none());
    let mut config = inner.config.clone();
    config.devices.push(Device {
        id: id.clone(),
        name,
        token_hash: hash(&token),
        paired_at: chrono::Utc::now().to_rfc3339(),
        kind,
        invited_by,
    });
    if let Err(error) = service.save(&config) {
        return failure(StatusCode::INTERNAL_SERVER_ERROR, &error);
    }
    inner.config = config;
    inner.pairing = None;
    // The computer's name lets the phone label this host better than its address does.
    Json(json!({"id":id,"token":token,"computer":crate::commands::system::device_name()}))
        .into_response()
}
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Action {
    pub action: String,
    pub id: Option<String>,
    pub project_id: Option<String>,
    pub run_id: Option<String>,
    pub session_id: Option<String>,
    pub prompt_id: Option<String>,
    pub text: Option<String>,
    // Fields added with `API` 2. A host before them refuses a request that carries one,
    // so they are left out when unset and clients send them only to a host that reports it.
    /// The revision the client holds; an unchanged host answers without the data.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<String>,
    /// The oldest turn the client holds, to page further back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    /// Names `attach` returned, for a message that shows those photos to the agent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub attachments: Option<Vec<String>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub plan_id: Option<String>,
    /// One image, base64. Accepted on the attach route only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub data: Option<String>,
}
/// What this host's companion API offers; a snapshot reports it. 2 added change-aware
/// polling, conversation turns, agents and models, photos, retry, merging and pull requests.
const API: u32 = 2;
/// Actions that go through the running app's services and wait on them.
const APP_ACTIONS: [&str; 5] = [
    "mergePrepare",
    "mergeApply",
    "pullRequest",
    "models",
    "usage",
];
const REQUEST_BODY_LIMIT: usize = 32_000;
const ATTACH_BODY_LIMIT: usize = 6_000_000;
const ATTACH_BYTES: usize = 4 * 1024 * 1024;
const MESSAGE_ATTACHMENTS: usize = 4;
const IMAGE_TYPES: [&str; 4] = ["png", "jpg", "gif", "webp"];
const TURN_PAGE: usize = 30;
const TURN_CHARS: usize = 20_000;
/// A page stops early once its turns add up to this many bytes, so one detail stays
/// well inside the response limit however long the replies are.
const TURN_BUDGET: usize = 300_000;
fn allowed(config: &Config, project: &str, path: &str) -> bool {
    config
        .projects
        .iter()
        .any(|p| p.project_id == project && p.project_path == path)
}
fn run<'a>(runs: &'a [TaskRun], config: &Config, id: Option<&str>) -> Result<&'a TaskRun, String> {
    runs.iter()
        .find(|r| Some(r.id.as_str()) == id && allowed(config, &r.project_id, &r.project_path))
        .ok_or_else(|| "Task is unavailable or access was removed.".into())
}
const LISTED_PROMPTS: usize = 5;
/// List rows waiting for review whose changes are counted.
const COUNTED_ROWS: usize = 50;
/// Lists carry a short title and only unanswered questions, so a companion can show work
/// waiting on the person without loading each task's detail; detail carries the request.
/// A few questions are enough to mark a list row, which is polled every few seconds.
fn task(run: &TaskRun, detail: bool) -> Value {
    let prompts: Vec<_> = run
        .prompts
        .iter()
        .filter(|prompt| detail || prompt.status == "pending")
        .take(if detail { usize::MAX } else { LISTED_PROMPTS })
        .collect();
    let mut view = json!({"id":run.id,"taskId":run.task_id,"sessionId":run.live_session_id,"projectId":run.project_id,"projectName":run.project_name,"agent":run.agent,"title":outbound_clipped(&run.prompt, if detail { 12_000 } else { 160 }),"status":run.status,"startedAt":run.started_at,"result":if detail { outbound_clipped(&run.result, 100_000) } else { String::new() },"error":run.error,"host":if detail { run.host.as_ref().map(|host| host.name.clone()) } else { None },"prompts":prompts,"activity":if detail { json!(run.activity.iter().rev().take(30).rev().collect::<Vec<_>>()) } else { json!(current_step(run)) }});
    if let Some(failure) = &run.quota_failure {
        view["limit"] = json!({"resetsAt":failure.resets_at});
    }
    if detail {
        view["endedAt"] = json!(run.ended_at);
        if !run.streaming.is_empty() {
            let skip = run.streaming.chars().count().saturating_sub(1_500);
            view["streaming"] = json!(run.streaming.chars().skip(skip).collect::<String>());
        }
    }
    view
}
/// What a running attempt is doing now, for its list row: its latest step, shortened.
fn current_step(run: &TaskRun) -> Vec<String> {
    if !run.status.is_active() {
        return Vec::new();
    }
    run.activity
        .last()
        .and_then(|step| step.lines().map(str::trim).find(|line| !line.is_empty()))
        .map(|line| outbound_clipped(line, 120))
        .into_iter()
        .collect()
}
/// A new conversation's title: the first line of what was asked.
fn start_title(text: &str) -> String {
    let title: String = text
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
        .chars()
        .filter(|character| !character.is_control())
        .take(72)
        .collect();
    if title.trim().is_empty() {
        "Remote task".into()
    } else {
        title.trim().to_string()
    }
}
/// A list row or detail with what its ended attempt changed, once that is counted. A
/// companion reads a missing `changes` as unknown, as from a host before the field.
fn with_changes(mut view: Value, counts: Option<ChangeStats>) -> Value {
    if let Some(counts) = counts {
        view["changes"] = json!(counts);
    }
    view
}
/// Counts come from the full record: a summary carries no prepared files, which are
/// left out of what an attempt changed.
fn changes(service: &RemoteAccess, run: &TaskRun) -> Option<ChangeStats> {
    let (runtime, id) = (service.runtime.clone(), run.id.clone());
    service.changes.of(run, move || {
        change_stats::for_run(&runtime.run_snapshot(&id)?)
    })
}
/// Changes whenever a snapshot or detail a companion holds could differ: any task or
/// conversation change, a newly counted change, a change to the shared projects, or a
/// restart of this host, whose counters start over.
fn revision(service: &RemoteAccess, config: &Config) -> String {
    static BOOT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    let boot = BOOT.get_or_init(|| Uuid::new_v4().simple().to_string());
    let projects = json!(super::projects::entries(
        &config.projects,
        &config.project_icons
    ))
    .to_string();
    format!(
        "{}.{}.{}.{}.{}",
        &boot[..8],
        service.runtime.revision(),
        service.sessions.revision(),
        service.changes.generation(),
        &hash(&projects)[..8]
    )
}
/// The agents this host can start work with. Finding each executable reads the disk, so
/// the answer is kept for a minute.
fn ready_agents() -> Value {
    static CACHE: Mutex<Option<(Instant, Value)>> = Mutex::new(None);
    let mut cache = CACHE
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    if let Some((_, agents)) = cache
        .as_ref()
        .filter(|(checked, _)| checked.elapsed() < Duration::from_secs(60))
    {
        return agents.clone();
    }
    let agents = json!(crate::commands::agents::builtin()
        .map(|agent| json!({"id":agent.id,"name":agent.name,"ready":crate::commands::tasks::executable(&agent.id).is_ok(),"models":agent.model_catalog}))
        .collect::<Vec<_>>());
    *cache = Some((Instant::now(), agents.clone()));
    agents
}
/// A turn of a conversation as a companion shows it. `order` sorts turns and is dropped
/// before they are sent.
fn turn(id: String, kind: &str, text: &str, at: &str, order: (String, u8, String)) -> Value {
    json!({"id":id,"kind":kind,"text":text,"at":at,"order":[order.0,order.1,order.2]})
}
/// An attempt's reply, once it has said something or ended.
fn reply(run: &TaskRun) -> Option<Value> {
    if run.result.trim().is_empty() && !run.status.is_terminal() {
        return None;
    }
    let mut reply = turn(
        format!("{}:reply", run.id),
        "reply",
        &run.result,
        run.ended_at.as_deref().unwrap_or(&run.started_at),
        (run.started_at.clone(), 1, String::new()),
    );
    reply["runId"] = json!(run.id);
    reply["agent"] = json!(run.agent);
    reply["status"] = json!(run.status);
    reply["error"] = json!(run.error);
    Some(reply)
}
fn ordered(mut turns: Vec<Value>) -> Vec<Value> {
    let key = |turn: &Value| turn["order"].to_string();
    turns.sort_by_cached_key(key);
    for turn in &mut turns {
        if let Some(fields) = turn.as_object_mut() {
            fields.remove("order");
        }
    }
    turns
}
/// A conversation in order: each attempt's messages, then its reply; messages still
/// waiting for an attempt come last.
fn session_turns(session: &LiveSession, runs: &[TaskRun]) -> Vec<Value> {
    let runs: Vec<&TaskRun> = runs
        .iter()
        .filter(|run| run.live_session_id.as_deref() == Some(session.id.as_str()))
        .collect();
    let mut turns: Vec<Value> = runs.iter().filter_map(|run| reply(run)).collect();
    for message in session.messages.iter().filter(|message| !message.canceled) {
        let run = message
            .run_id
            .as_deref()
            .and_then(|id| runs.iter().find(|run| run.id == id));
        let order = match (run, &message.run_id) {
            (Some(run), _) => (run.started_at.clone(), 0, message.created_at.clone()),
            (None, Some(_)) => (message.created_at.clone(), 0, String::new()),
            // "~" sorts after every timestamp.
            (None, None) => ("~".into(), 0, message.created_at.clone()),
        };
        let mut sent = turn(
            message.id.clone(),
            "you",
            &message.text,
            &message.created_at,
            order,
        );
        if message.run_id.is_none() {
            sent["queued"] = json!(true);
        }
        if let Some(origin) = &message.origin {
            sent["from"] = json!(origin.label);
        }
        turns.push(sent);
    }
    ordered(turns)
}
/// A task's attempts in order: what was asked, then the reply. A retry repeats the
/// request, so it is marked instead of shown again.
fn task_turns(service: &RemoteAccess, selected: &TaskRun, runs: &[TaskRun]) -> Vec<Value> {
    let mut attempts: Vec<&TaskRun> = runs
        .iter()
        .filter(|run| run.task_id == selected.task_id)
        .collect();
    attempts.sort_by(|a, b| a.started_at.cmp(&b.started_at));
    let skip = attempts.len().saturating_sub(TURN_PAGE);
    let mut turns = Vec::new();
    for listed in attempts.into_iter().skip(skip) {
        // Lists carry attempts without their replies.
        let loaded = (listed.id != selected.id)
            .then(|| service.runtime.run_snapshot(&listed.id))
            .flatten();
        let run = loaded.as_ref().unwrap_or(if listed.id == selected.id {
            selected
        } else {
            listed
        });
        let order = (run.started_at.clone(), 0, String::new());
        turns.push(if run.retry_of.is_some() {
            turn(
                format!("{}:retry", run.id),
                "note",
                "Retried",
                &run.started_at,
                order,
            )
        } else {
            turn(
                format!("{}:ask", run.id),
                "you",
                &run.prompt,
                &run.started_at,
                order,
            )
        });
        turns.extend(reply(run));
    }
    ordered(turns)
}
/// The newest turns before `before` (or the newest of all), within the page and size
/// limits, and the cursor for the page before them when there is one.
fn turn_page(mut turns: Vec<Value>, before: Option<&str>) -> (Vec<Value>, Option<String>) {
    if let Some(index) = before.and_then(|id| turns.iter().position(|turn| turn["id"] == id)) {
        turns.truncate(index);
    }
    let size = |turn: &Value| {
        turn["text"]
            .as_str()
            .map_or(0, str::len)
            .min(TURN_CHARS * 4)
    };
    let mut start = turns.len();
    let mut budget = TURN_BUDGET;
    while start > 0 && turns.len() - start < TURN_PAGE {
        let next = size(&turns[start - 1]);
        if start < turns.len() && next > budget {
            break;
        }
        budget = budget.saturating_sub(next);
        start -= 1;
    }
    let mut page = turns.split_off(start);
    for turn in &mut page {
        let clipped = turn["text"]
            .as_str()
            .map(|text| outbound_clipped(text, TURN_CHARS));
        if let Some(text) = clipped {
            turn["text"] = json!(text);
        }
    }
    let older = (start > 0)
        .then(|| page.first().and_then(|turn| turn["id"].as_str()))
        .flatten()
        .map(String::from);
    (page, older)
}
/// The conversation or task `run` belongs to, as turns.
fn turns(service: &RemoteAccess, run: &TaskRun, runs: &[TaskRun]) -> Option<Vec<Value>> {
    let Some(session_id) = &run.live_session_id else {
        return Some(task_turns(service, run, runs));
    };
    // Turns are extra detail: a failed conversation read leaves them out.
    let snapshot = service.sessions.snapshot(Some(session_id)).ok()?;
    let session = snapshot.sessions.iter().find(|s| &s.id == session_id)?;
    Some(session_turns(session, &snapshot.runs))
}
/// PNG, JPEG, GIF or WebP by its leading bytes; a phone's stated type is not trusted.
fn image_type(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Some("png")
    } else if bytes.starts_with(&[0xff, 0xd8, 0xff]) {
        Some("jpg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("gif")
    } else if bytes.len() > 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}
/// A name `attach` gave out: a hyphenated UUID and an image extension, so it can never
/// name anything outside the attachments folder.
fn attachment_name(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(stem, extension)| {
        stem.len() == 36 && Uuid::parse_str(stem).is_ok() && IMAGE_TYPES.contains(&extension)
    })
}
/// `text` with a line naming each attached photo, as the desktop composer writes them,
/// so the agent's workspace receives its copy.
fn with_attachments(
    mut text: String,
    project_path: &str,
    names: Option<Vec<String>>,
) -> Result<String, String> {
    let names = names.unwrap_or_default();
    if names.len() > MESSAGE_ATTACHMENTS {
        return Err(format!(
            "Attach up to {MESSAGE_ATTACHMENTS} photos to a message."
        ));
    }
    for name in names {
        if !attachment_name(&name)
            || !std::path::Path::new(project_path)
                .join(ATTACHMENTS)
                .join(&name)
                .is_file()
        {
            return Err("An attached photo is no longer on this computer. Attach it again.".into());
        }
        text.push_str(&format!("\n\nAttached image: {ATTACHMENTS}/{name}"));
    }
    Ok(text)
}
/// The paired device a request's bearer token belongs to.
fn device(inner: &Inner, headers: &HeaderMap) -> Option<Device> {
    let token = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .filter(|v| v.len() == super::pairing::TOKEN_LENGTH)?;
    let wanted = hash(token);
    inner
        .config
        .devices
        .iter()
        .find(|d| d.token_hash == wanted)
        .cloned()
}
fn unpaired() -> Response {
    failure(
        StatusCode::UNAUTHORIZED,
        "Pair this device again on the host.",
    )
}
/// Saves one photo from a paired phone under a shared project's attachments folder, the
/// way a pasted image is saved, and returns only its name.
async fn attach(
    State(service): State<RemoteAccess>,
    headers: HeaderMap,
    Json(action): Json<Action>,
) -> Response {
    let config = {
        let inner = service.inner.lock().unwrap();
        if device(&inner, &headers).is_none() {
            return unpaired();
        }
        inner.config.clone()
    };
    match save_attachment(&config, action).await {
        Ok(value) => Json(value).into_response(),
        Err(error) => failure(StatusCode::BAD_REQUEST, &error),
    }
}
async fn save_attachment(config: &Config, action: Action) -> Result<Value, String> {
    if action.action != "attach" {
        return Err("This action is not available remotely.".into());
    }
    let project = config
        .projects
        .iter()
        .find(|p| Some(p.project_id.as_str()) == action.project_id.as_deref())
        .ok_or("Project access was removed.")?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(action.data.ok_or("Choose a photo.")?)
        .map_err(|_| "The photo could not be read. Choose it again.")?;
    if bytes.len() > ATTACH_BYTES {
        return Err("Photos can be up to 4 MB.".into());
    }
    let extension =
        image_type(&bytes).ok_or("Only PNG, JPEG, GIF and WebP images can be attached.")?;
    let path = crate::commands::attachments::prompt_attachment_save(
        project.project_path.clone(),
        extension.into(),
        bytes,
    )
    .await?;
    let name = std::path::Path::new(&path)
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or("The photo could not be saved.")?;
    Ok(json!({"attachment":name}))
}
async fn request(
    State(service): State<RemoteAccess>,
    headers: HeaderMap,
    Json(action): Json<Action>,
) -> Response {
    let config = {
        let mut inner = service.inner.lock().unwrap();
        let Some(device) = device(&inner, &headers) else {
            return unpaired();
        };
        if action.action == "invitePhone" {
            return match invite_phone(&mut inner, &device) {
                Ok(value) => Json(value).into_response(),
                Err(error) => failure(StatusCode::FORBIDDEN, &error),
            };
        }
        inner.config.clone()
    };
    let name = action.action.clone();
    if APP_ACTIONS.contains(&name.as_str()) {
        return match app_action(&service, &config, action).await {
            Ok(value) => Json(shared(&name, value)).into_response(),
            Err(error) => failure(StatusCode::BAD_REQUEST, &error),
        };
    }
    // Masking a large response is CPU work, so it runs off the async thread too.
    match tauri::async_runtime::spawn_blocking(move || {
        dispatch(&service, &config, action).map(|value| shared(&name, value))
    })
    .await
    {
        Ok(Ok(value)) => Json(value).into_response(),
        Ok(Err(error)) => failure(StatusCode::BAD_REQUEST, &error),
        Err(_) => failure(
            StatusCode::INTERNAL_SERVER_ERROR,
            "The host could not complete this request. Refresh task status before retrying.",
        ),
    }
}
/// A one-time phone pairing code for a paired computer to show its person, so their phone
/// pairs with this host directly. Allowed only when this host's owner turned invitations on,
/// only for a device that paired as a computer (not one that was itself invited), and only
/// while a phone can reach this host: through the relay or at an HTTPS address. The phone gets the same projects
/// every paired device gets, and is revoked with the computer that invited it.
pub(super) fn invite_phone(inner: &mut Inner, device: &Device) -> Result<Value, String> {
    let host = crate::commands::system::device_name();
    if !inner.config.allow_phone_invites {
        return Err(format!(
            "{host} doesn't let paired computers invite phones. On {host}, open Devices → Let devices use this one and turn on \"Let paired computers invite phones\"."
        ));
    }
    if device.kind.as_deref() != Some("computer") || device.invited_by.is_some() {
        return Err(format!(
            "Only a computer paired with {host} can invite a phone. Remove {host} here and pair it again to update this computer's pairing."
        ));
    }
    if inner.config.public_origin.is_empty() && !inner.relay.ready() {
        return Ok(json!({"needsHttps":true,"computer":host}));
    }
    let mut reply = new_pairing(
        inner,
        Some(Invitation {
            device_id: device.id.clone(),
            name: device.name.clone(),
        }),
    )?;
    reply["computer"] = json!(host);
    Ok(reply)
}
/// One request from a relay client, answered by the HTTP routes' own handlers so both
/// transports share one authorization: the same pairing attempts, device tokens, project
/// scopes and body limits. The session rules around it (deadlines, concurrency, repeated
/// refusals) come from what each answer proved about the client.
pub(super) async fn relay_request(
    service: RemoteAccess,
    incoming: jackalope_relay::HostRequest,
) -> jackalope_relay::HostReply {
    use jackalope_relay::{HostReply, Outcome};
    let refuse = |status: StatusCode, message: &str| HostReply {
        status: status.as_u16(),
        body: json!({"error": message}),
        outcome: Outcome::Neutral,
    };
    if !service.inner.lock().unwrap().config.enabled {
        return refuse(
            StatusCode::FORBIDDEN,
            "This host is not available from that address.",
        );
    }
    let path = incoming.path.as_str();
    let limit = match path {
        ATTACH_ROUTE => ATTACH_BODY_LIMIT,
        PAIR_ROUTE | REQUEST_ROUTE => REQUEST_BODY_LIMIT,
        _ => return refuse(StatusCode::NOT_FOUND, "Not found."),
    };
    if serde_json::to_vec(&incoming.body).map_or(true, |body| body.len() > limit) {
        return refuse(StatusCode::PAYLOAD_TOO_LARGE, "The request is too large.");
    }
    let mut headers = HeaderMap::new();
    if let Some(value) = incoming
        .token
        .as_deref()
        .and_then(|token| format!("Bearer {token}").parse().ok())
    {
        headers.insert(header::AUTHORIZATION, value);
    }
    let malformed = || {
        refuse(
            StatusCode::UNPROCESSABLE_ENTITY,
            "The request is not one this host understands.",
        )
    };
    let pairing = path == PAIR_ROUTE;
    let response = if pairing {
        match serde_json::from_value(incoming.body) {
            Ok(body) => pair(State(service.clone()), Json(body)).await,
            Err(_) => return malformed(),
        }
    } else {
        let Ok(action) = serde_json::from_value::<Action>(incoming.body) else {
            return malformed();
        };
        if path == ATTACH_ROUTE {
            attach(State(service.clone()), headers, Json(action)).await
        } else {
            request(State(service.clone()), headers, Json(action)).await
        }
    };
    let status = response.status();
    let body = axum::body::to_bytes(response.into_body(), super::pairing::RESPONSE_LIMIT)
        .await
        .ok()
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .unwrap_or(Value::Null);
    // Pairing proves itself with the code; the other routes answer 401 exactly when the
    // device token is not a paired device's.
    let outcome = match (pairing, status) {
        (true, status) if status.is_success() => Outcome::Authenticated,
        (true, StatusCode::FORBIDDEN) | (false, StatusCode::UNAUTHORIZED) => Outcome::Rejected,
        (true, _) => Outcome::Neutral,
        (false, _) => Outcome::Authenticated,
    };
    if pairing && status.is_success() {
        if let Some(id) = body["id"].as_str() {
            super::relay::paired(&service, id, &incoming.short_code);
        }
    }
    HostReply {
        status: status.as_u16(),
        body,
        outcome,
    }
}
/// A response as it leaves this host, with credentials masked. Project icons
/// are images; every other response may carry what an agent wrote.
fn shared(action: &str, mut value: Value) -> Value {
    if action != "projectIcons" {
        crate::commands::redaction::outbound_value(&mut value);
    }
    value
}
/// The attempt a companion may merge or open a pull request for, and whether its
/// conversation is still taking messages: the newest attempt of a task or conversation in
/// a project this device may use, finished, in its own worktree and not merged yet.
fn deliverable(
    service: &RemoteAccess,
    config: &Config,
    id: Option<&str>,
) -> Result<(TaskRun, bool), String> {
    let run = id
        .and_then(|id| service.runtime.run_snapshot(id))
        .filter(|run| allowed(config, &run.project_id, &run.project_path))
        .ok_or("Task is unavailable or access was removed.")?;
    if run.status.is_active() {
        return Err("Wait for the agent to finish first.".into());
    }
    if !run.status.is_done() {
        return Err("The latest attempt did not finish, so there is nothing to deliver.".into());
    }
    if run.workspace.is_empty() || same_path(&run.workspace, &run.project_path) {
        return Err(
            "This work edited the project folder directly, so its changes are already there."
                .into(),
        );
    }
    let superseded = "Newer work replaced this attempt. Open the latest result first.";
    let Some(session_id) = &run.live_session_id else {
        if service
            .runtime
            .task_attempts(&run.task_id)
            .iter()
            .any(|attempt| attempt.started_at > run.started_at)
        {
            return Err(superseded.into());
        }
        return Ok((run, false));
    };
    let snapshot = service.sessions.snapshot(Some(session_id))?;
    let session = snapshot
        .sessions
        .iter()
        .find(|session| &session.id == session_id)
        .filter(|session| {
            allowed(
                config,
                &session.request.project_id,
                &session.request.project_path,
            )
        })
        .ok_or("That conversation is no longer open.")?;
    if snapshot.runs.iter().any(|other| {
        other.live_session_id.as_ref() == Some(session_id) && other.started_at > run.started_at
    }) {
        return Err(superseded.into());
    }
    if session.integrated_run_id.as_deref() == Some(run.id.as_str()) {
        return Err("This work is already merged.".into());
    }
    let running = !session.paused;
    Ok((run, running))
}
/// Companion actions that wait on the running app: merging and pull requests through the
/// same guarded paths the desktop and `jackalope merge`/`pr` use, and the model and
/// usage readings its status bar shows. None of them returns file contents.
async fn app_action(
    service: &RemoteAccess,
    config: &Config,
    action: Action,
) -> Result<Value, String> {
    use crate::commands::{agent_models, capacity, commit_review, delivery, integration};
    let app = service
        .app
        .clone()
        .ok_or("This computer cannot do that right now.")?;
    match action.action.as_str() {
        "mergePrepare" => {
            let (run, running) = deliverable(service, config, action.run_id.as_deref())?;
            // A conversation is merged paused, as it is reviewed; a merge that does not
            // go ahead resumes what this paused.
            let session = run.live_session_id.as_deref().filter(|_| running);
            if let Some(id) = session {
                service.sessions.action(id, "pause", None)?;
            }
            let release = || {
                if let Some(id) = session {
                    let _ = service.sessions.action(id, "resume", None);
                }
            };
            let plan = match integration::integration_prepare(
                app.state(),
                app.state(),
                app.state(),
                vec![run.id.clone()],
                None,
            )
            .await
            {
                Ok(plan) => plan,
                Err(error) => {
                    release();
                    return Err(error.into());
                }
            };
            if plan.files.is_empty() && plan.conflicts.is_empty() {
                release();
                return Err(
                    "The latest attempt changes nothing, so there is nothing to merge.".into(),
                );
            }
            if !plan.conflicts.is_empty() {
                release();
            }
            Ok(
                json!({"planId":plan.id,"targetBranch":plan.target_branch,"files":plan.files,"conflicts":plan.conflicts,"commitMessage":plan.commit_message.lines().next().unwrap_or_default(),"cleanup":plan.commit_policy.as_ref().is_some_and(|policy| policy.cleanup_after_merge),"pausedHere":session.is_some() && plan.conflicts.is_empty()}),
            )
        }
        "mergeApply" => {
            let run = action
                .run_id
                .as_deref()
                .and_then(|id| service.runtime.run_snapshot(id))
                .filter(|run| allowed(config, &run.project_id, &run.project_path))
                .ok_or("Task is unavailable or access was removed.")?;
            let plan_id = action.plan_id.ok_or("Prepare the merge again.")?;
            let saved = integration::load(&service.runtime.integration_directory(), &plan_id)
                .map_err(|_| "Prepare the merge again.")?;
            if saved.run_ids.len() != 1 || saved.run_ids[0] != run.id {
                return Err("This merge was prepared for other work. Prepare it again.".into());
            }
            let cleanup = saved
                .commit_policy
                .as_ref()
                .is_some_and(|policy| policy.cleanup_after_merge);
            // Applying a plan that was already applied returns it, so a repeated request
            // after a lost response does not merge twice.
            let plan = integration::integration_apply(
                app.state(),
                app.state(),
                app.state(),
                plan_id,
                Some(cleanup),
            )
            .await?;
            Ok(
                json!({"merged":true,"targetBranch":plan.target_branch,"files":plan.files.len(),"cleanupErrors":plan.cleanup_results.iter().filter_map(|result| result.error.clone()).collect::<Vec<_>>()}),
            )
        }
        "pullRequest" => {
            let (run, _) = deliverable(service, config, action.run_id.as_deref())?;
            let title = action
                .title
                .map(|title| title.trim().to_string())
                .filter(|title| {
                    !title.is_empty() && title.chars().count() <= 200 && !title.contains('\n')
                })
                .ok_or("Give the pull request a one-line title up to 200 characters.")?;
            let body = outbound_clipped(run.result.trim(), 4_000);
            let changes =
                commit_review::working_changes(run.project_path.clone(), run.workspace.clone())
                    .await?;
            if !changes.files.is_empty() {
                commit_review::git_commit_changes(
                    run.project_path.clone(),
                    run.workspace.clone(),
                    changes.files.into_iter().map(|file| file.path).collect(),
                    title.clone(),
                    String::new(),
                    vec![run.agent.clone()],
                )
                .await
                .map_err(|failure| failure.message().to_string())?;
            }
            commit_review::git_push_changes(run.project_path.clone(), run.workspace.clone())
                .await?;
            let url = delivery::task_pull_request_create(
                run.id,
                title,
                body,
                action.draft.unwrap_or(true),
                None,
                app.state(),
            )
            .await?;
            Ok(json!({"url":url}))
        }
        "models" => {
            let agent = action
                .agent
                .filter(|agent| crate::commands::agents::is_builtin(agent))
                .ok_or("Choose an agent this computer has.")?;
            let catalog = serde_json::to_value(
                agent_models::agent_models(app.state(), app.state(), agent, None, None).await?,
            )
            .map_err(|e| e.to_string())?;
            let models: Vec<Value> = catalog["models"]
                .as_array()
                .into_iter()
                .flatten()
                .take(100)
                .map(|model| json!({"id":model["id"],"name":model["name"],"isDefault":model["isDefault"]}))
                .collect();
            Ok(json!({"models":models}))
        }
        "usage" => {
            let records = capacity::capacity_snapshot(app.state(), app.state(), None).await?;
            let usage: Vec<Value> = records
                .iter()
                .filter(|record| !record.windows.is_empty())
                .map(|record| json!({"agent":record.agent,"name":crate::commands::agents::name(&record.agent),"status":record.status,"windows":record.windows.iter().map(|window| json!({"name":window.pool_name,"window":window.window,"usedPercent":window.used_percent,"resetsAt":window.resets_at})).collect::<Vec<_>>()}))
                .collect();
            Ok(json!({"usage":usage}))
        }
        _ => Err("This action is not available remotely.".into()),
    }
}
/// The model a companion chose, as the agent's command line may receive it.
fn chosen_model(model: Option<String>) -> Result<Option<String>, String> {
    let model = model
        .map(|model| model.trim().to_string())
        .filter(|model| !model.is_empty());
    if model.as_ref().is_some_and(|model| {
        model.len() > 160 || model.starts_with('-') || model.chars().any(char::is_control)
    }) {
        return Err("Choose a model from this computer's list.".into());
    }
    Ok(model)
}
fn dispatch(service: &RemoteAccess, config: &Config, action: Action) -> Result<Value, String> {
    let revision = revision(service, config);
    if matches!(action.action.as_str(), "snapshot" | "detail")
        && action.since.as_deref() == Some(revision.as_str())
    {
        return Ok(json!({"unchanged":true,"revision":revision}));
    }
    let runs = service
        .runtime
        .snapshot(if matches!(action.action.as_str(), "detail" | "turns") {
            action.run_id.as_deref()
        } else {
            None
        });
    match action.action.as_str() {
        "snapshot" => {
            let mut tasks: Vec<_> = runs
                .iter()
                .filter(|r| {
                    r.archived_at.is_none() && allowed(config, &r.project_id, &r.project_path)
                })
                .collect();
            tasks.sort_by(|a, b| b.started_at.cmp(&a.started_at));
            let mut seen = std::collections::HashSet::new();
            tasks.retain(|run| seen.insert(run.live_session_id.as_ref().unwrap_or(&run.task_id)));
            // Only rows waiting for review show counts, and only the newest of those are
            // counted, so a long history starts no Git work.
            let mut reviewable = 0;
            let tasks: Vec<_> = tasks
                .into_iter()
                .take(200)
                .map(|run| {
                    let counted = run.status == crate::cli_protocol::RunStatus::Review && {
                        reviewable += 1;
                        reviewable <= COUNTED_ROWS
                    };
                    let counts = if counted { changes(service, run) } else { None };
                    with_changes(task(run, false), counts)
                })
                .collect();
            let sessions = service.sessions.snapshot(None)?;
            let sessions: Vec<_> = sessions.sessions.iter().filter(|s| !s.closed && allowed(config, &s.request.project_id, &s.request.project_path)).map(|s| json!({"id":s.id,"title":s.title,"projectId":s.request.project_id,"paused":s.paused,"error":s.error,"pending":s.messages.iter().filter(|m| !m.canceled && m.run_id.is_none()).count()})).collect();
            Ok(
                json!({"api":API,"revision":revision,"projects":super::projects::entries(&config.projects, &config.project_icons),"tasks":tasks,"sessions":sessions,"agents":ready_agents()}),
            )
        }
        "detail" => {
            let run = run(&runs, config, action.run_id.as_deref())?;
            let mut view = with_changes(task(run, true), changes(service, run));
            view["revision"] = json!(revision);
            if let Some(turns) = turns(service, run, &runs) {
                let (page, older) = turn_page(turns, None);
                view["turns"] = json!(page);
                view["olderTurns"] = json!(older);
            }
            if let Some(session_id) = &run.live_session_id {
                // The messages are extra detail: a failed session read leaves them out.
                let snapshot = service.sessions.snapshot(Some(session_id)).ok();
                if let Some(session) = snapshot
                    .iter()
                    .flat_map(|snapshot| &snapshot.sessions)
                    .find(|s| &s.id == session_id)
                {
                    view["messages"] = json!(session
                        .messages
                        .iter()
                        .filter(|m| m.run_id.as_deref() == Some(run.id.as_str()))
                        .map(|m| m.text.as_str())
                        .collect::<Vec<_>>());
                }
            }
            Ok(view)
        }
        "turns" => {
            let run = run(&runs, config, action.run_id.as_deref())?;
            let turns = turns(service, run, &runs).ok_or("This conversation could not be read.")?;
            let (page, older) = turn_page(turns, action.before.as_deref());
            Ok(json!({"turns":page,"olderTurns":older}))
        }
        "review" => {
            let run = run(&runs, config, action.run_id.as_deref())?;
            if let Some(session_id) = &run.live_session_id {
                service.sessions.action(session_id, "pause", None)?;
                let review = serde_json::to_value(service.sessions.review(session_id)?)
                    .map_err(|e| e.to_string())?;
                Ok(json!({"files":review["files"],"diff":review["diff"],"note":review["note"]}))
            } else {
                serde_json::to_value(review_run(run)?).map_err(|e| e.to_string())
            }
        }
        "start" => {
            let id = action.id.ok_or("Missing request identifier.")?;
            Uuid::parse_str(&id).map_err(|_| "Invalid request identifier.")?;
            let mut template = config
                .projects
                .iter()
                .find(|p| Some(p.project_id.as_str()) == action.project_id.as_deref())
                .cloned()
                .ok_or("Project access was removed.")?;
            if let Some(agent) = action.agent.filter(|agent| !agent.is_empty()) {
                if !crate::commands::agents::is_builtin(&agent) {
                    return Err("Choose an agent this computer has.".into());
                }
                if template.agent != agent {
                    // The saved model and account belong to the project's own agent.
                    template.model = None;
                    template.agent_profile_id = None;
                    template.agent = agent;
                }
            }
            if let Some(model) = chosen_model(action.model)? {
                template.model = Some(model);
            }
            let asked = action.text.ok_or("Enter a task.")?;
            let title = start_title(&asked);
            let text = with_attachments(asked, &template.project_path, action.attachments)?;
            let instructions = template.prompt.trim().to_string();
            let text = if instructions.is_empty() {
                text
            } else {
                format!(
                    "{text}{}{instructions}",
                    crate::commands::live_sessions::PROJECT_INSTRUCTIONS
                )
            };
            template.id = id.clone();
            let session = service.sessions.create_with_limits(
                id.clone(),
                title,
                template,
                Some(FirstMessage {
                    id,
                    text,
                    origin: None,
                    reasoning_effort: None,
                }),
                SessionLimits::default(),
            )?;
            Ok(json!({"sessionId":session}))
        }
        "followup" | "resume" | "pause" => {
            if let Some(session_id) = action.session_id {
                let snapshot = service.sessions.snapshot(Some(&session_id))?;
                let Some(session) = snapshot.sessions.iter().find(|s| {
                    s.id == session_id
                        && allowed(config, &s.request.project_id, &s.request.project_path)
                }) else {
                    return Err("Session access was removed.".into());
                };
                if action.action == "followup" {
                    service.sessions.send(
                        &session_id,
                        action.id.ok_or("Missing request identifier.")?,
                        with_attachments(
                            action.text.ok_or("Enter a message.")?,
                            &session.request.project_path,
                            action.attachments,
                        )?,
                        None,
                    )?;
                } else {
                    service.sessions.action(&session_id, &action.action, None)?;
                }
            } else {
                if action.action != "followup" {
                    return Err("Choose a session.".into());
                }
                let run = run(&runs, config, action.run_id.as_deref())?;
                service.coordinator.enqueue_followup(
                    action.id.ok_or("Missing request identifier.")?,
                    &run.id,
                    with_attachments(
                        action.text.ok_or("Enter a message.")?,
                        &run.project_path,
                        action.attachments,
                    )?,
                    None,
                    false,
                )?;
            }
            Ok(json!({"accepted":true}))
        }
        "answer" => {
            let run = run(&runs, config, action.run_id.as_deref())?;
            if !service.runtime.respond_prompt(
                &run.id,
                &action.prompt_id.ok_or("Choose a question.")?,
                &action.text.ok_or("Enter an answer.")?,
            )? {
                return Err(
                    "This question is no longer waiting. Refresh the task before continuing."
                        .into(),
                );
            }
            Ok(json!({"accepted":true}))
        }
        "retry" => {
            let run = run(&runs, config, action.run_id.as_deref())?;
            if let Some(session_id) = &run.live_session_id {
                // A conversation continues with a message; its id makes a repeat harmless.
                let snapshot = service.sessions.snapshot(Some(session_id))?;
                if !snapshot.sessions.iter().any(|s| {
                    &s.id == session_id
                        && allowed(config, &s.request.project_id, &s.request.project_path)
                }) {
                    return Err("Session access was removed.".into());
                }
                service.sessions.send(
                    session_id,
                    action.id.ok_or("Missing request identifier.")?,
                    "Continue where you left off. The last reply stopped before it finished."
                        .into(),
                    None,
                )?;
                service.sessions.action(session_id, "resume", None)?;
                return Ok(json!({"accepted":true}));
            }
            // A newer attempt means this one was retried already, by this request or another.
            if service
                .runtime
                .task_attempts(&run.task_id)
                .iter()
                .any(|attempt| attempt.started_at > run.started_at)
            {
                return Ok(json!({"accepted":true}));
            }
            let request = service.runtime.retry_request(&run.id)?;
            service.coordinator.start_manual(request)?;
            Ok(json!({"accepted":true}))
        }
        "projectIcons" => Ok(super::projects::images(
            &config.projects,
            &config.project_icons,
        )),
        "stop" => {
            let run = run(&runs, config, action.run_id.as_deref())?;
            if let Some(id) = &run.live_session_id {
                service.sessions.action(id, "pause", None)?;
            }
            service.runtime.stop(&run.id)?;
            Ok(json!({"accepted":true}))
        }
        _ => Err("This action is not available remotely.".into()),
    }
}
async fn asset(State(service): State<RemoteAccess>, req: Request) -> Response {
    let path = req.uri().path().trim_start_matches('/');
    let path = if path.is_empty() {
        "companion.html"
    } else {
        path
    };
    if path != "companion.html" && path != "app-icon.png" && !path.starts_with("assets/") {
        return StatusCode::NOT_FOUND.into_response();
    }
    if path.contains("..") || path.contains('%') || path.contains('\\') {
        return StatusCode::NOT_FOUND.into_response();
    }
    if let Some(asset) = (service.assets)(path) {
        return Response::builder()
            .header(header::CONTENT_TYPE, asset.mime_type)
            .body(Body::from(asset.bytes))
            .unwrap();
    }
    failure(
        StatusCode::NOT_FOUND,
        "Build the desktop companion before opening remote access.",
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn generic_phone_names_take_the_owner_name_and_typed_names_stay() {
        assert_eq!(device_label("iPhone", Some("Caden")), "Caden's iPhone");
        assert_eq!(device_label("iPad", Some(" Ada ")), "Ada's iPad");
        assert_eq!(
            device_label("Android phone", Some("Ada")),
            "Ada's Android phone"
        );
        assert_eq!(device_label("Work phone", Some("Ada")), "Work phone");
        assert_eq!(device_label("iPhone", None), "iPhone");
        assert_eq!(device_label("iPhone", Some("  ")), "iPhone");
        assert!(
            device_label("iPhone", Some(&"x".repeat(200)))
                .chars()
                .count()
                <= 80
        );
    }
    #[test]
    fn remote_start_and_followup_are_durable_idempotent_and_project_scoped() {
        let directory =
            std::env::temp_dir().join(format!("jackalope-remote-test-{}", Uuid::new_v4()));
        let repo = directory.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        for args in [
            vec!["init", "-b", "main"],
            vec![
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "commit",
                "--allow-empty",
                "-m",
                "Fixture",
            ],
        ] {
            assert!(std::process::Command::new("git")
                .current_dir(&repo)
                .args(args)
                .output()
                .unwrap()
                .status
                .success());
        }
        let runtime = TaskRuntime::new(directory.join("history")).unwrap();
        let coordinator =
            Coordinator::new(directory.join("coordination"), runtime.clone()).unwrap();
        let session_path = directory.join("sessions.json");
        let sessions =
            LiveSessions::new(session_path.clone(), runtime.clone(), coordinator.clone());
        let template: RunRequest = serde_json::from_value(json!({"id":"template","projectId":"allowed","projectName":"Fixture","projectPath":repo.to_string_lossy(),"agent":"codex","prompt":"Preserve keyboard focus.","isolated":true})).unwrap();
        let config = Config {
            enabled: true,
            projects: vec![template],
            ..Default::default()
        };
        let service = RemoteAccess {
            inner: Arc::new(Mutex::new(Inner {
                config: config.clone(),
                pairing: None,
                error: None,
                stop: None,
                listener: None,
                relay: Default::default(),
            })),
            gate: Arc::new(tokio::sync::Mutex::new(())),
            changes: Default::default(),
            path: directory.join("remote.bin"),
            runtime,
            coordinator,
            sessions,
            assets: Arc::new(|_| None),
            app: None,
        };
        let id = Uuid::new_v4().to_string();
        let start: Action = serde_json::from_value(
            json!({"action":"start","id":id,"projectId":"allowed","text":"Fix settings"}),
        )
        .unwrap();
        for _ in 0..2 {
            assert_eq!(
                dispatch(&service, &config, start.clone()).unwrap()["sessionId"],
                id
            );
        }
        let followup: Action = serde_json::from_value(json!({"action":"followup","id":Uuid::new_v4().to_string(),"sessionId":id,"text":"Also preserve Escape."})).unwrap();
        for _ in 0..2 {
            dispatch(&service, &config, followup.clone()).unwrap();
        }
        let snapshot: Action = serde_json::from_value(json!({"action":"snapshot"})).unwrap();
        let first = dispatch(&service, &config, snapshot.clone()).unwrap();
        assert_eq!(first["api"], API);
        let seen: Action =
            serde_json::from_value(json!({"action":"snapshot","since":first["revision"]})).unwrap();
        assert_eq!(
            dispatch(&service, &config, seen.clone()).unwrap(),
            json!({"unchanged":true,"revision":first["revision"]})
        );
        let another: Action = serde_json::from_value(json!({"action":"followup","id":Uuid::new_v4().to_string(),"sessionId":id,"text":"One more."})).unwrap();
        dispatch(&service, &config, another).unwrap();
        assert!(dispatch(&service, &config, seen)
            .unwrap()
            .get("tasks")
            .is_some());
        let unknown: Action = serde_json::from_value(json!({"action":"start","id":Uuid::new_v4().to_string(),"projectId":"allowed","text":"x","agent":"rm -rf"})).unwrap();
        assert!(dispatch(&service, &config, unknown).is_err());
        let mut denied = config.clone();
        denied.projects.clear();
        assert!(dispatch(&service, &denied, start).is_err());
        assert!(dispatch(&service, &denied, followup).is_err());
        let restored = LiveSessions::new(
            session_path,
            service.runtime.clone(),
            service.coordinator.clone(),
        );
        let snapshot = restored.snapshot(Some(&id)).unwrap();
        assert_eq!(snapshot.sessions.len(), 1);
        let session = &snapshot.sessions[0];
        assert_eq!(session.messages.len(), 3);
        assert!(session.messages[0]
            .text
            .contains("Preserve keyboard focus."));
        assert_eq!(session.messages[1].text, "Also preserve Escape.");
        assert_eq!(session.request.project_path, repo.to_string_lossy());
        assert!(session.request.isolated);
        drop(restored);
        drop(service);
        assert!(directory.starts_with(std::env::temp_dir()));
        assert!(directory
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("jackalope-remote-test-"));
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[cfg(windows)]
    #[tokio::test]
    async fn relay_requests_get_the_http_routes_authorization_and_limits() {
        use jackalope_relay::{HostRequest, Outcome};
        let directory =
            std::env::temp_dir().join(format!("jackalope-remote-test-{}", Uuid::new_v4()));
        let runtime = TaskRuntime::new(directory.join("history")).unwrap();
        let coordinator =
            Coordinator::new(directory.join("coordination"), runtime.clone()).unwrap();
        let sessions = LiveSessions::new(
            directory.join("sessions.json"),
            runtime.clone(),
            coordinator.clone(),
        );
        let template: RunRequest = serde_json::from_value(json!({"id":"template","projectId":"allowed","projectName":"Visible project","projectPath":"C:/fixture","agent":"codex","prompt":"","isolated":true})).unwrap();
        let code = secret();
        let pending = |attempts| Pairing {
            hash: hash(&code),
            short: String::new(),
            expires: Instant::now() + Duration::from_secs(300),
            attempts,
            invited_by: None,
        };
        let service = RemoteAccess {
            inner: Arc::new(Mutex::new(Inner {
                config: Config {
                    enabled: true,
                    port: 9472,
                    projects: vec![template],
                    ..Default::default()
                },
                pairing: Some(pending(0)),
                error: None,
                stop: None,
                listener: None,
                relay: Default::default(),
            })),
            gate: Arc::new(tokio::sync::Mutex::new(())),
            changes: Default::default(),
            path: directory.join("remote.bin"),
            runtime,
            coordinator,
            sessions,
            assets: Arc::new(|_| None),
            app: None,
        };
        let send = |path: &str, token: Option<&str>, body: Value| {
            relay_request(
                service.clone(),
                HostRequest {
                    client_id: 1,
                    short_code: "123456".into(),
                    path: path.into(),
                    token: token.map(Into::into),
                    body,
                },
            )
        };
        let unpaired = send(REQUEST_ROUTE, None, json!({"action":"snapshot"})).await;
        assert_eq!(
            (unpaired.status, unpaired.outcome),
            (401, Outcome::Rejected)
        );
        let guessed = send(
            PAIR_ROUTE,
            None,
            json!({"code":"00000-00000","name":"Phone"}),
        )
        .await;
        assert_eq!((guessed.status, guessed.outcome), (403, Outcome::Rejected));
        assert_eq!(
            service
                .inner
                .lock()
                .unwrap()
                .pairing
                .as_ref()
                .unwrap()
                .attempts,
            1,
            "a relay guess counts against the pairing like an HTTP one"
        );
        let paired = send(PAIR_ROUTE, None, json!({"code":code,"name":"Phone"})).await;
        assert_eq!(
            (paired.status, paired.outcome),
            (200, Outcome::Authenticated)
        );
        let token = paired.body["token"].as_str().unwrap().to_owned();
        let status = service.status().unwrap();
        assert!(status["relay"].is_null(), "no relay is configured here");
        let again = send(PAIR_ROUTE, None, json!({"code":code,"name":"Phone"})).await;
        assert_eq!(again.status, 403, "the code pairs once");
        let snapshot = send(REQUEST_ROUTE, Some(&token), json!({"action":"snapshot"})).await;
        assert_eq!(
            (snapshot.status, snapshot.outcome),
            (200, Outcome::Authenticated)
        );
        assert_eq!(snapshot.body["projects"].as_array().unwrap().len(), 1);
        assert!(!snapshot.body.to_string().contains("projectPath"));
        let shell = send(
            REQUEST_ROUTE,
            Some(&token),
            json!({"action":"shell","text":"echo no"}),
        )
        .await;
        assert_eq!((shell.status, shell.outcome), (400, Outcome::Authenticated));
        let large = send(
            REQUEST_ROUTE,
            Some(&token),
            json!({"action":"start","text":"x".repeat(33_000)}),
        )
        .await;
        assert_eq!((large.status, large.outcome), (413, Outcome::Neutral));
        let unknown = send(
            REQUEST_ROUTE,
            Some(&token),
            json!({"action":"snapshot","extra":1}),
        )
        .await;
        assert_eq!(unknown.status, 422);
        let stranger = send(
            ATTACH_ROUTE,
            Some("not-a-token"),
            json!({"action":"attach"}),
        )
        .await;
        assert_eq!(
            (stranger.status, stranger.outcome),
            (401, Outcome::Rejected)
        );
        let photo = send(
            ATTACH_ROUTE,
            Some(&token),
            json!({"action":"attach","projectId":"allowed","data":"bm90IGFuIGltYWdl"}),
        )
        .await;
        assert_eq!((photo.status, photo.outcome), (400, Outcome::Authenticated));
        let asset = send("/index.html", Some(&token), Value::Null).await;
        assert_eq!(
            asset.status, 404,
            "only the three API routes exist on the relay"
        );
        service.inner.lock().unwrap().config.devices.clear();
        let revoked = send(REQUEST_ROUTE, Some(&token), json!({"action":"snapshot"})).await;
        assert_eq!((revoked.status, revoked.outcome), (401, Outcome::Rejected));
        service.inner.lock().unwrap().config.enabled = false;
        let off = send(PAIR_ROUTE, None, json!({"code":code,"name":"Phone"})).await;
        assert_eq!(off.status, 403);
        drop(service);
        assert!(directory
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("jackalope-remote-test-"));
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[cfg(windows)]
    #[tokio::test]
    async fn pairing_authorization_revocation_and_body_limits_use_the_real_http_boundary() {
        let directory =
            std::env::temp_dir().join(format!("jackalope-remote-test-{}", Uuid::new_v4()));
        let runtime = TaskRuntime::new(directory.join("history")).unwrap();
        let coordinator =
            Coordinator::new(directory.join("coordination"), runtime.clone()).unwrap();
        let sessions = LiveSessions::new(
            directory.join("sessions.json"),
            runtime.clone(),
            coordinator.clone(),
        );
        let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
            .await
            .unwrap();
        let port = listener.local_addr().unwrap().port();
        let code = secret();
        let template: RunRequest = serde_json::from_value(json!({"id":"template","projectId":"allowed","projectName":"Visible project","projectPath":"C:/fixture","agent":"codex","prompt":"","isolated":true})).unwrap();
        let config = Config {
            enabled: true,
            port,
            projects: vec![template],
            ..Default::default()
        };
        let service = RemoteAccess {
            inner: Arc::new(Mutex::new(Inner {
                config,
                pairing: Some(Pairing {
                    hash: hash(&code),
                    short: String::new(),
                    expires: Instant::now() + Duration::from_secs(300),
                    attempts: 0,
                    invited_by: None,
                }),
                error: None,
                stop: None,
                listener: None,
                relay: Default::default(),
            })),
            gate: Arc::new(tokio::sync::Mutex::new(())),
            changes: Default::default(),
            path: directory.join("remote.bin"),
            runtime,
            coordinator,
            sessions,
            assets: Arc::new(|path| {
                (path == "companion.html").then(|| CompanionAsset {
                    bytes: b"<html>Companion fixture</html>".to_vec(),
                    mime_type: "text/html".into(),
                })
            }),
            app: None,
        };
        let app = router(service.clone());
        let server = tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        let base = format!("http://127.0.0.1:{port}");
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let pair_url = format!("{base}/api/pair");
        let request_url = format!("{base}/api/request");
        let page = client.get(&base).send().await.unwrap();
        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(page.headers()[header::CACHE_CONTROL], "no-store");
        assert!(page.headers()["content-security-policy"]
            .to_str()
            .unwrap()
            .contains("frame-ancestors 'none'"));
        assert!(page.text().await.unwrap().contains("Companion fixture"));
        assert_eq!(
            client
                .get(format!("{base}/index.html"))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::NOT_FOUND
        );
        assert_eq!(
            client
                .post(&request_url)
                .json(&json!({"action":"snapshot"}))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            client
                .post(&pair_url)
                .header("Origin", "https://evil.example")
                .json(&json!({"code":code,"name":"Phone"}))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        let paired: Value = client
            .post(&pair_url)
            .json(&json!({"code":code,"name":"Phone"}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        let token = paired["token"].as_str().unwrap();
        assert_eq!(
            client
                .post(&pair_url)
                .json(&json!({"code":code,"name":"Phone"}))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        let snapshot: Value = client
            .post(&request_url)
            .bearer_auth(token)
            .json(&json!({"action":"snapshot"}))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(snapshot["projects"].as_array().unwrap().len(), 1);
        assert!(!snapshot.to_string().contains("projectPath"));
        assert!(!snapshot.to_string().contains("token"));
        assert_eq!(client.post(&request_url).bearer_auth(token).json(&json!({"action":"start","id":Uuid::new_v4().to_string(),"projectId":"allowed","text":"Do not run"})).send().await.unwrap().status(),StatusCode::BAD_REQUEST);
        assert_eq!(
            client
                .post(&request_url)
                .bearer_auth(token)
                .json(&json!({"action":"shell","text":"echo do-not-run"}))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::BAD_REQUEST
        );
        assert_eq!(
            client
                .post(&request_url)
                .bearer_auth(token)
                .json(&json!({"action":"start","text":"x".repeat(33000)}))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::PAYLOAD_TOO_LARGE
        );
        let saved: Config =
            serde_json::from_slice(&account_storage::read(&service.path).unwrap().unwrap())
                .unwrap();
        assert_eq!(saved.devices[0].token_hash, hash(token));
        assert!(!String::from_utf8_lossy(&std::fs::read(&service.path).unwrap()).contains(token));
        service.inner.lock().unwrap().config.devices.clear();
        assert_eq!(
            client
                .post(&request_url)
                .bearer_auth(token)
                .json(&json!({"action":"snapshot"}))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::UNAUTHORIZED
        );
        let private = TaskRun {
            id: "private".into(),
            project_id: "hidden".into(),
            project_path: "C:/fixture".into(),
            ..Default::default()
        };
        assert!(run(&[private], &saved, Some("private")).is_err());
        service.inner.lock().unwrap().pairing = Some(Pairing {
            hash: hash(&code),
            short: String::new(),
            expires: Instant::now() - Duration::from_secs(1),
            attempts: 0,
            invited_by: None,
        });
        assert_eq!(
            client
                .post(&pair_url)
                .json(&json!({"code":code,"name":"Phone"}))
                .send()
                .await
                .unwrap()
                .status(),
            StatusCode::FORBIDDEN
        );
        server.abort();
        let _ = server.await;
        drop(service);
        assert!(directory.starts_with(std::env::temp_dir()));
        assert!(directory
            .file_name()
            .unwrap()
            .to_string_lossy()
            .starts_with("jackalope-remote-test-"));
        std::fs::remove_dir_all(directory).unwrap();
    }
    #[test]
    fn turns_page_from_the_newest_with_a_cursor_and_bounded_text() {
        let turns: Vec<Value> = (0..TURN_PAGE + 5)
            .map(|index| {
                turn(
                    format!("t{index}"),
                    "you",
                    "hello",
                    "",
                    (String::new(), 0, String::new()),
                )
            })
            .collect();
        let (page, older) = turn_page(turns.clone(), None);
        assert_eq!(page.len(), TURN_PAGE);
        assert_eq!(page[0]["id"], "t5");
        assert_eq!(older.as_deref(), Some("t5"));
        let (page, older) = turn_page(turns.clone(), older.as_deref());
        assert_eq!(page.len(), 5);
        assert_eq!(page[4]["id"], "t4");
        assert_eq!(older, None);
        let long = "x".repeat(TURN_BUDGET);
        let heavy: Vec<Value> = (0..3)
            .map(|index| {
                turn(
                    format!("h{index}"),
                    "reply",
                    &long,
                    "",
                    (String::new(), 0, String::new()),
                )
            })
            .collect();
        let (page, older) = turn_page(heavy, None);
        assert!(!page.is_empty() && page.len() < 3 + 1);
        assert!(page
            .iter()
            .all(|turn| turn["text"].as_str().unwrap().len() == TURN_CHARS));
        assert_eq!(page.last().unwrap()["id"], "h2");
        assert_eq!(older.is_some(), page.len() < 3);
    }
    #[test]
    fn conversation_turns_follow_attempts_and_queued_messages_come_last() {
        let session: LiveSession = serde_json::from_value(json!({"id":"s","title":"Fix","request":{"id":"s","projectId":"p","projectName":"P","projectPath":"C:/p","agent":"codex","prompt":"","isolated":true,"model":null,"previousRunId":null},"createdAt":"2026-01-01T00:00:00Z","updatedAt":"2026-01-01T00:00:00Z","paused":false,"closed":false,"batches":[],"draft":{"text":"","revision":0},"error":null,"messages":[
            {"id":"m1","text":"First","createdAt":"2026-01-01T00:00:01Z","runId":"r1","canceled":false},
            {"id":"m2","text":"Queued","createdAt":"2026-01-01T00:00:03Z","runId":null,"canceled":false},
            {"id":"m3","text":"Dropped","createdAt":"2026-01-01T00:00:04Z","runId":null,"canceled":true},
            {"id":"m4","text":"Second","createdAt":"2026-01-01T00:00:05Z","runId":"r2","canceled":false}
        ]})).unwrap();
        use crate::cli_protocol::RunStatus;
        let attempt = |id: &str, started: &str, result: &str, status: RunStatus| TaskRun {
            id: id.into(),
            live_session_id: Some("s".into()),
            started_at: started.into(),
            result: result.into(),
            status,
            ..Default::default()
        };
        let runs = [
            attempt("r2", "2026-01-01T00:00:06Z", "", RunStatus::Running),
            attempt("r1", "2026-01-01T00:00:02Z", "Done", RunStatus::Review),
        ];
        let ids: Vec<String> = session_turns(&session, &runs)
            .iter()
            .map(|turn| turn["id"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(ids, ["m1", "r1:reply", "m4", "m2"]);
        assert!(session_turns(&session, &runs)
            .iter()
            .all(|turn| turn.get("order").is_none()));
    }
    #[test]
    fn photos_are_typed_by_content_and_named_only_as_attach_named_them() {
        assert_eq!(image_type(b"\x89PNG\r\n\x1a\nrest"), Some("png"));
        assert_eq!(image_type(&[0xff, 0xd8, 0xff, 0xe0]), Some("jpg"));
        assert_eq!(image_type(b"GIF89a..."), Some("gif"));
        assert_eq!(image_type(b"RIFF\0\0\0\0WEBPVP8 "), Some("webp"));
        assert_eq!(image_type(b"<svg onload=alert(1)>"), None);
        assert_eq!(image_type(b"MZ"), None);
        let name = format!("{}.png", Uuid::new_v4());
        assert!(attachment_name(&name));
        for bad in [
            "../secret.png",
            "a.png",
            format!("{}.exe", Uuid::new_v4()).as_str(),
            format!("{}.png", Uuid::new_v4().simple()).as_str(),
            format!("x/{name}").as_str(),
        ] {
            assert!(!attachment_name(bad), "{bad}");
        }
        let project =
            std::env::temp_dir().join(format!("jackalope-remote-test-{}", Uuid::new_v4()));
        std::fs::create_dir_all(project.join(ATTACHMENTS)).unwrap();
        let path = project.to_string_lossy().into_owned();
        assert!(with_attachments("Look".into(), &path, Some(vec![name.clone()])).is_err());
        std::fs::write(project.join(ATTACHMENTS).join(&name), b"x").unwrap();
        assert_eq!(
            with_attachments("Look".into(), &path, Some(vec![name.clone()])).unwrap(),
            format!("Look\n\nAttached image: {ATTACHMENTS}/{name}")
        );
        assert!(with_attachments(
            "Look".into(),
            &path,
            Some(vec![name.clone(); MESSAGE_ATTACHMENTS + 1])
        )
        .is_err());
        assert_eq!(
            with_attachments("Look".into(), &path, None).unwrap(),
            "Look"
        );
        std::fs::remove_dir_all(project).unwrap();
    }
    #[test]
    fn older_hosts_never_see_fields_they_would_refuse() {
        let action: Action = serde_json::from_value(json!({"action":"snapshot"})).unwrap();
        assert_eq!(
            serde_json::to_value(&action)
                .unwrap()
                .as_object()
                .unwrap()
                .len(),
            7
        );
        assert!(
            serde_json::from_value::<Action>(json!({"action":"snapshot","shell":"x"})).is_err()
        );
        assert!(chosen_model(Some("--dangerously-skip".into())).is_err());
        assert_eq!(
            chosen_model(Some(" gpt-5 ".into())).unwrap().as_deref(),
            Some("gpt-5")
        );
        assert_eq!(chosen_model(Some(" ".into())).unwrap(), None);
    }
    #[test]
    fn rows_carry_change_counts_only_once_they_are_known() {
        let run = TaskRun {
            id: "run".into(),
            ..Default::default()
        };
        assert!(with_changes(task(&run, false), None)
            .get("changes")
            .is_none());
        let counted = with_changes(
            task(&run, false),
            Some(ChangeStats {
                files: 3,
                added: 120,
                removed: 14,
            }),
        );
        assert_eq!(
            counted["changes"],
            json!({"files":3,"added":120,"removed":14})
        );
        // Nothing changed is an answer too: a companion then offers no review.
        let empty = with_changes(task(&run, true), Some(ChangeStats::default()));
        assert_eq!(empty["changes"]["files"], 0);
    }
    #[test]
    fn task_lists_carry_short_titles_and_only_unanswered_questions() {
        let prompt = |id: &str, status: &str| {
            serde_json::from_value(json!({"id":id,"runId":"run","question":"Which?","status":status,"answer":null,"createdAt":"2026-01-01T00:00:00Z","answeredAt":null})).unwrap()
        };
        let run = TaskRun {
            id: "run".into(),
            prompts: vec![prompt("asked", "pending"), prompt("done", "answered")],
            result: "Finished".into(),
            ..Default::default()
        };
        let listed = task(&run, false);
        // Ended work lists no step; running work lists only its latest one, shortened.
        assert_eq!(listed["activity"], json!([]));
        let working = TaskRun {
            status: crate::cli_protocol::RunStatus::Running,
            activity: vec![
                "Reading files".into(),
                format!("\n{}\nmore", "y".repeat(300)),
            ],
            ..Default::default()
        };
        let steps = task(&working, false)["activity"].clone();
        assert_eq!(steps.as_array().unwrap().len(), 1);
        assert!(steps[0].as_str().unwrap().starts_with('y'));
        assert!(steps[0].as_str().unwrap().chars().count() <= 121);
        assert_eq!(
            start_title("\n  Fix the footer  \nand more"),
            "Fix the footer"
        );
        assert_eq!(start_title(&"z".repeat(200)).chars().count(), 72);
        assert_eq!(start_title(" \n"), "Remote task");
        assert_eq!(listed["prompts"].as_array().unwrap().len(), 1);
        assert_eq!(listed["prompts"][0]["id"], "asked");
        assert_eq!(listed["result"], "");
        let long = TaskRun {
            prompt: "x".repeat(500),
            ..Default::default()
        };
        assert_eq!(task(&long, false)["title"].as_str().unwrap().len(), 160);
        assert_eq!(task(&long, true)["title"].as_str().unwrap().len(), 500);
        assert_eq!(task(&run, true)["prompts"].as_array().unwrap().len(), 2);
        let crowded = TaskRun {
            prompts: (0..LISTED_PROMPTS + 3)
                .map(|index| prompt(&format!("q{index}"), "pending"))
                .collect(),
            ..Default::default()
        };
        assert_eq!(
            task(&crowded, false)["prompts"].as_array().unwrap().len(),
            LISTED_PROMPTS
        );
        assert_eq!(
            task(&crowded, true)["prompts"].as_array().unwrap().len(),
            LISTED_PROMPTS + 3
        );
    }
    #[test]
    fn responses_mask_credentials_but_not_icons_or_identifiers() {
        let token = format!("ghp_{}", "a1B2c3D4e5".repeat(4));
        let run = TaskRun {
            id: token.clone(),
            result: format!("Pushed with {token}"),
            activity: vec![format!(
                "git remote set-url https://x:{token}@github.com/o/r"
            )],
            ..Default::default()
        };
        let detail = shared("detail", task(&run, true));
        assert_eq!(detail["id"], token);
        assert_eq!(detail["result"], "Pushed with [redacted GitHub token]");
        assert_eq!(
            detail["activity"][0],
            "git remote set-url https://x:[redacted GitHub token]@github.com/o/r"
        );
        let icons = json!({"icons":{"allowed":token}});
        assert_eq!(shared("projectIcons", icons.clone()), icons);
        let straddling = TaskRun {
            prompt: format!("{} {token}", "x".repeat(150)),
            ..Default::default()
        };
        let listed = shared("snapshot", task(&straddling, false));
        let title = listed["title"].as_str().unwrap();
        assert_eq!(title.chars().count(), 160);
        assert!(title.ends_with(" [redacted"), "{title}");
        assert!(!title.contains("ghp_"));
    }
    #[test]
    fn rejects_rebinding_and_cross_origin_requests() {
        let config = Config {
            port: 9472,
            public_origin: "https://host.example".into(),
            ..Default::default()
        };
        let mut headers = HeaderMap::new();
        headers.insert(header::HOST, "evil.example:9472".parse().unwrap());
        assert!(!valid_headers(&headers, &config));
        headers.insert(header::HOST, "127.0.0.1:9472".parse().unwrap());
        assert!(valid_headers(&headers, &config));
        headers.insert(header::ORIGIN, "https://evil.example".parse().unwrap());
        assert!(!valid_headers(&headers, &config));
        headers.insert(header::ORIGIN, "null".parse().unwrap());
        assert!(!valid_headers(&headers, &config));
        headers.insert(header::ORIGIN, "https://host.example".parse().unwrap());
        assert!(valid_headers(&headers, &config));
    }
    #[test]
    fn remote_addresses_require_https_origins() {
        for address in [
            "http://host.example",
            "https://user@host.example",
            "https://host.example/path",
            "https://host.example#key",
        ] {
            assert!(origin(address).is_err());
        }
        assert_eq!(
            origin("https://host.example:8443/").unwrap(),
            "https://host.example:8443"
        );
    }
}
