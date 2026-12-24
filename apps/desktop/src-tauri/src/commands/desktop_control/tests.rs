use super::*;
use grant::{Choice, Grant, Scope};

fn request(action: &str) -> DesktopRequest {
    serde_json::from_value(json!({"action":action})).unwrap()
}

fn window_of(handle: &str, pid: u32, app: &str) -> Window {
    Window {
        handle: handle.into(),
        pid,
        started: "1".into(),
        title: format!("{app} {handle}"),
        class: "Fixture".into(),
        app: app.into(),
        app_name: app.to_uppercase(),
    }
}

fn window() -> Window {
    window_of("123", 42, "fixture")
}

fn prompt(id: &str, run: &str, status: &str, answer: Option<&str>) -> PendingUserPrompt {
    PendingUserPrompt {
        id: id.into(),
        run_id: run.into(),
        question: "Choose".into(),
        input_type: "choice".into(),
        options: vec![],
        default_value: None,
        status: status.into(),
        answer: answer.map(Into::into),
        created_at: "now".into(),
        answered_at: None,
        presentation: Default::default(),
        autonomy: Default::default(),
    }
}

fn store() -> std::path::PathBuf {
    grant::store_path(
        &std::env::temp_dir().join(format!("jackalope-desktop-grants-{}", uuid::Uuid::new_v4())),
    )
}

#[test]
fn desktop_permission_requires_an_explicit_answer_for_this_attempt() {
    let choices = vec![("1: Fixture".to_owned(), Choice::Window(window()))];
    let mut question = prompt("question", "run", "pending", None);
    assert!(selected_answer("run", &question, "question", &choices)
        .unwrap()
        .is_none());
    question.answer = Some("1: Fixture".into());
    assert!(selected_answer("run", &question, "question", &choices)
        .unwrap()
        .is_none());
    question.status = "answered".into();
    assert!(selected_answer("different-run", &question, "question", &choices).is_err());
    assert!(selected_answer("run", &question, "other", &choices).is_err());
    assert_eq!(
        selected_answer("run", &question, "question", &choices).unwrap(),
        Some(Choice::Window(window()))
    );
    question.answer = Some("Do not allow".into());
    assert!(matches!(
        selected_answer("run", &question, "question", &choices),
        Err(Failure::Ended(message)) if message.contains("declined")
    ));
    question.answer = Some("123".into());
    assert!(selected_answer("run", &question, "question", &choices).is_err());
}

#[test]
fn grant_levels_scope_windows_apps_and_the_desktop() {
    let editor = window_of("1", 10, "notepad");
    let second_editor = window_of("2", 11, "notepad");
    let browser = window_of("3", 12, "chrome");
    let jackalope = window_of("4", std::process::id(), "jackalope");
    let one = Grant::from_choice(Choice::Window(editor.clone()));
    assert_eq!(one.scope, Scope::Window);
    assert!(one.allows(&editor, &[]));
    assert!(!one.allows(&second_editor, &[]));
    let mut replaced = editor.clone();
    replaced.started = "2".into();
    assert!(
        !one.allows(&replaced, &[]),
        "a reused handle in a new process is outside the grant"
    );

    let app = Grant::from_choice(Choice::App {
        key: "notepad".into(),
        label: "Notepad".into(),
        primary: editor.clone(),
        remember: false,
    });
    assert!(app.allows(&editor, &[]) && app.allows(&second_editor, &[]));
    assert!(!app.allows(&browser, &[]));

    let desktop = Grant::from_choice(Choice::Desktop);
    assert!(desktop.window.is_none());
    assert!(desktop.allows(&browser, &[]));
    let denied = [std::process::id()];
    assert!(
        !desktop.allows(&jackalope, &denied),
        "Jackalope's own windows are never granted"
    );
    assert!(!app.allows(&editor, &[10]));

    let windows = vec![editor.clone(), second_editor.clone(), browser.clone()];
    let listed = grant::options(Scope::Window, &windows, "Site", Some("chrome"));
    assert_eq!(listed.len(), 3);
    assert_eq!(
        listed[0].1,
        Choice::Window(browser.clone()),
        "the hinted app is listed first"
    );
    let apps = grant::options(Scope::App, &windows, "Site", None);
    assert_eq!(apps.len(), 4, "each app offers once and always");
    assert!(apps[0].0.contains("2 windows"));
    assert!(apps[1].0.starts_with("1: Always allow") && apps[1].0.ends_with("in Site"));
    assert!(matches!(apps[1].1, Choice::App { remember: true, .. }));
    let full = grant::options(Scope::Desktop, &windows, "Site", None);
    assert_eq!(full.len(), 1);
    assert_eq!(full[0].1, Choice::Desktop);
    assert!(
        full.iter().all(|(label, _)| !label.contains("Always")),
        "full desktop is never offered as remembered"
    );
    assert!(
        grant::question(Scope::Desktop, "Site", Some("to compare two apps"), false)
            .contains("never remembered")
    );
    let portal = grant::question(Scope::App, "Site", None, true);
    assert!(
        portal.contains("approve remote control") && !portal.contains("pauses it"),
        "portal desktops do not promise an input pause they cannot provide"
    );
    let labels: Vec<_> = listed
        .iter()
        .chain(&apps)
        .map(|(label, _)| label.clone())
        .collect();
    let unique: std::collections::HashSet<_> = labels.iter().collect();
    assert_eq!(
        unique.len(),
        labels.len(),
        "answers map to exactly one choice"
    );
}

#[test]
fn remembered_grants_are_per_project_never_full_desktop_and_revocable() {
    let path = store();
    assert!(
        grant::remember(&path, "project", Scope::Desktop, "explorer", "Explorer")
            .unwrap_err()
            .contains("cannot be remembered")
    );
    let saved = grant::remember(&path, "project", Scope::App, "notepad", "Notepad").unwrap();
    let again = grant::remember(&path, "project", Scope::Window, "notepad", "Notepad").unwrap();
    assert_eq!(saved.id, again.id, "remembering twice keeps one entry");
    assert_eq!(
        again.scope,
        Scope::App,
        "a narrower answer does not shrink an app grant"
    );
    assert_eq!(grant::remembered(&path, "project").len(), 1);
    assert!(grant::remembered(&path, "other").is_empty());

    let editor = window_of("1", 10, "notepad");
    let windows = vec![editor.clone(), window_of("3", 12, "chrome")];
    let grants = grant::remembered(&path, "project");
    assert!(
        grant::remembered_choice(&grants, Scope::Window, None, &windows).is_none(),
        "the agent must name the app"
    );
    assert!(grant::remembered_choice(&grants, Scope::Desktop, Some("notepad"), &windows).is_none());
    assert!(grant::remembered_choice(&grants, Scope::Window, Some("chrome"), &windows).is_none());
    let (used, choice) =
        grant::remembered_choice(&grants, Scope::Window, Some("Notepad"), &windows).unwrap();
    assert_eq!(used.id, saved.id);
    assert_eq!(choice, Choice::Window(editor.clone()));
    assert!(matches!(
        grant::remembered_choice(&grants, Scope::App, Some("notepad"), &windows)
            .unwrap()
            .1,
        Choice::App {
            remember: false,
            ..
        }
    ));
    let crowded = vec![editor.clone(), window_of("2", 11, "notepad")];
    assert!(
        grant::remembered_choice(&grants, Scope::Window, Some("notepad"), &crowded).is_none(),
        "several windows still ask which one"
    );

    let window_only = store();
    grant::remember(&window_only, "project", Scope::Window, "notepad", "Notepad").unwrap();
    assert!(grant::remembered_choice(
        &grant::remembered(&window_only, "project"),
        Scope::App,
        Some("notepad"),
        &windows
    )
    .is_none());

    assert!(
        grant::forget(&path, "other", &saved.id).is_err(),
        "another project cannot revoke it"
    );
    grant::forget(&path, "project", &saved.id).unwrap();
    assert!(grant::remembered(&path, "project").is_empty());
    for file in [path, window_only] {
        let _ = std::fs::remove_dir_all(file.parent().unwrap());
    }
}

#[test]
fn remembered_grant_files_stay_readable_across_versions() {
    let path = store();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(
        &path,
        r#"{"grants":[{"id":"a","projectId":"p","scope":"app","app":"notepad","label":"Notepad","createdAt":"t"},{"id":"b","projectId":"p","scope":"screen-region","app":"x","label":"X","createdAt":"t","future":1}],"futureField":true}"#,
    )
    .unwrap();
    let grants = grant::remembered(&path, "p");
    assert_eq!(grants.len(), 2);
    assert_eq!(grants[1].scope, Scope::Unknown);
    assert!(
        grant::remembered_choice(&grants, Scope::Window, Some("x"), &[window_of("1", 1, "x")])
            .is_none()
    );
    assert!(
        grant::sites(&path, "p").is_empty(),
        "files without sites still load"
    );
    grant::decide_site(&path, "p", "example.com", true).unwrap();
    assert_eq!(
        grant::remembered(&path, "p").len(),
        2,
        "writing sites keeps grants"
    );
    std::fs::write(&path, "not json").unwrap();
    assert!(
        grant::remembered(&path, "p").is_empty(),
        "an unreadable file grants nothing"
    );
    let _ = std::fs::remove_dir_all(path.parent().unwrap());

    let record: DesktopActionRecord =
        serde_json::from_value(json!({"at":"t","action":"click","summary":"clicked"})).unwrap();
    assert!(record.capture.is_none() && record.method.is_none());
    let run: TaskRun = serde_json::from_value(json!({
        "id":"r","taskId":"t","projectId":"p","projectName":"P","projectPath":"/p","workspace":"/w","branch":"b","baseHead":"h",
        "agent":"claude","account":"a","model":null,"prompt":"x","status":"done","startedAt":"s","endedAt":null,"sessionId":null,
        "result":"","activity":[],"error":null,"persistenceError":null,"exitCode":null,
        "usage":{"input":0,"output":0,"cacheRead":0,"cacheWrite":0,"reported":false,"estimatedCostUsd":null}
    }))
    .unwrap();
    assert!(
        run.desktop_actions.is_empty(),
        "runs saved before the action log still load"
    );
}

#[test]
fn browser_sites_are_recognized_and_decided_per_host() {
    assert!(
        grant::is_browser("chrome")
            && grant::is_browser("com.apple.Safari")
            && grant::is_browser("zen")
    );
    assert!(!grant::is_browser("notepad"));
    assert_eq!(
        grant::site_host("https://www.GitHub.com/org/repo?x=1").as_deref(),
        Some("github.com")
    );
    assert_eq!(
        grant::site_host("mail.google.com/mail/u/0").as_deref(),
        Some("mail.google.com")
    );
    assert_eq!(
        grant::site_host("http://localhost:3000/").as_deref(),
        Some("localhost")
    );
    assert_eq!(
        grant::site_host("http://user@example.org:8080/a").as_deref(),
        Some("example.org")
    );
    assert!(grant::site_host("about:blank").is_none());
    assert!(grant::site_host("chrome://settings").is_none());
    assert!(grant::site_host("file:///etc/passwd").is_none());

    let path = store();
    grant::decide_site(&path, "p", "google.com", true).unwrap();
    grant::decide_site(&path, "p", "bank.example.com", false).unwrap();
    let sites = grant::sites(&path, "p");
    assert_eq!(
        grant::site_decision(&sites, "mail.google.com"),
        Some(true),
        "a parent domain decision applies"
    );
    assert_eq!(
        grant::site_decision(&sites, "bank.example.com"),
        Some(false)
    );
    assert_eq!(grant::site_decision(&sites, "example.com"), None);
    assert_eq!(grant::site_decision(&sites, "github.com"), None);
    grant::decide_site(&path, "p", "google.com", false).unwrap();
    assert_eq!(
        grant::site_decision(&grant::sites(&path, "p"), "google.com"),
        Some(false),
        "a new decision replaces the old one"
    );
    assert!(grant::sites(&path, "other").is_empty());
    let id = grant::sites(&path, "p")[0].id.clone();
    grant::forget(&path, "p", &id).unwrap();
    assert_eq!(grant::sites(&path, "p").len(), 1);
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn element_refs_resolve_from_the_latest_snapshot_only() {
    let mut windows_style = json!({"bounds":[100,100,800,600],"elements":[
        {"ref":"e7","role":"Button","name":"Save","bounds":[10,20,80,30],"actions":["invoke"]},
        {"ref":"e9","role":"password","name":"[protected]","protected":true,"bounds":[10,60,200,30]},
        {"ref":"e11","role":"Edit","name":"Offscreen","bounds":null},
        {"ref":"e12","role":"Text","name":"Far","bounds":[790,590,40,40]}
    ]});
    let table = elements::normalize(&mut windows_style);
    assert_eq!(table.resolve("e7").unwrap().name, "Save");
    assert_eq!(
        table
            .center("e7", elements::area(&windows_style["bounds"]))
            .unwrap(),
        (50, 35)
    );
    assert!(table.resolve("e9").unwrap_err().contains("protected"));
    assert!(table
        .center("e11", None)
        .unwrap_err()
        .contains("no on-screen bounds"));
    assert!(
        table
            .center("e12", elements::area(&windows_style["bounds"]))
            .is_err(),
        "centers outside the window are refused"
    );
    assert!(table
        .resolve("e8")
        .unwrap_err()
        .contains("Take a new snapshot"));
    for bad in ["7", "e", "e07", "E7", "e7x", "e123456789"] {
        assert!(table.resolve(bad).is_err(), "{bad}");
    }

    let mut legacy = json!({"bounds":{"x":0,"y":0,"width":400,"height":300},"controls":[
        {"depth":0,"role":"AXWindow","name":"Doc","bounds":{"x":0,"y":0,"width":400,"height":300}},
        {"depth":1,"role":"AXTextField","password":true,"name":"secret","value":"hunter2","bounds":{"x":5,"y":5,"width":50,"height":20}},
        {"depth":1,"role":"AXButton","name":"OK","bounds":{"x":300,"y":250,"width":60,"height":30}}
    ]});
    let table = elements::normalize(&mut legacy);
    assert!(legacy.get("controls").is_none());
    let items = legacy["elements"].as_array().unwrap();
    assert_eq!(
        items
            .iter()
            .map(|i| i["ref"].as_str().unwrap())
            .collect::<Vec<_>>(),
        ["e1", "e2", "e3"]
    );
    assert_eq!(items[1]["name"], "[protected]");
    assert!(
        items[1].get("value").is_none(),
        "protected values never leave normalization"
    );
    assert!(!legacy.to_string().contains("hunter2"));
    assert_eq!(items[2]["bounds"], json!([300, 250, 60, 30]));
    assert_eq!(
        table
            .center("e3", elements::area(&legacy["bounds"]))
            .unwrap(),
        (330, 265)
    );
    let found = elements::RefTable::find_text(&legacy, "ok").unwrap();
    assert_eq!(found["ref"], "e3");
    assert!(elements::RefTable::find_text(&legacy, "hunter").is_none());

    let mut duplicates = json!({"elements":[{"ref":"e1","name":"a"},{"ref":"e1","name":"b"}]});
    elements::normalize(&mut duplicates);
    assert_ne!(
        duplicates["elements"][0]["ref"],
        duplicates["elements"][1]["ref"]
    );
}

#[test]
fn desktop_input_consumes_a_fresh_snapshot_even_on_wrong_id() {
    let snapshot = |id: &str, age: u64| Snapshot {
        id: id.into(),
        bounds: json!([0, 0, 800, 600]),
        surface: "window",
        window: Some(window()),
        refs: Default::default(),
        site: None,
        taken: Instant::now() - Duration::from_secs(age),
        epoch: 1,
        lines: Vec::new(),
        page: false,
    };
    let mut access = Access::default();
    assert!(take_snapshot(&mut access, Some("x")).is_err());
    access.snapshot = Some(snapshot("x", 0));
    assert_eq!(
        take_snapshot(&mut access, Some("x")).unwrap().bounds,
        json!([0, 0, 800, 600])
    );
    assert!(take_snapshot(&mut access, Some("x")).is_err());
    access.snapshot = Some(snapshot("x", 0));
    assert!(take_snapshot(&mut access, Some("old")).is_err());
    assert!(access.snapshot.is_none());
    access.snapshot = Some(snapshot("x", 61));
    assert!(take_snapshot(&mut access, Some("x")).is_err());
}

#[test]
fn desktop_input_is_bounded_and_rejects_system_keys_and_extra_fields() {
    use actions::validate;
    assert!(validate(&request("shell")).is_err());
    let mut input = request("press");
    for key in [
        "Alt+Tab",
        "Windows+r",
        "{ENTER}",
        "Control+v",
        "Primary+v",
        "Control+Escape",
        "Control+Shift+Escape",
        "Control+Alt+Delete",
        "Alt+F4",
        "Primary+Tab",
        "Primary+Space",
        "Primary+q",
        "Shift+a",
        "a",
        "Control+Control+a",
        "Meta+a",
        "Control+",
        "F13",
        "Control+A",
    ] {
        input.key = Some(key.into());
        assert!(validate(&input).is_err(), "{key}");
    }
    for key in [
        "Tab",
        "Shift+Tab",
        "Enter",
        "Control+a",
        "Primary+a",
        "Primary+s",
        "Primary+z",
        "Primary+y",
        "F5",
        "Control+Shift+t",
        "Alt+ArrowLeft",
        "Primary+c",
        "Control+/",
        "Shift+F10",
        "Primary+Shift+z",
    ] {
        input.key = Some(key.into());
        assert!(validate(&input).is_ok(), "{key}");
    }
    let chord = actions::chord("Shift+Primary+z").unwrap();
    assert_eq!(chord.modifiers, ["Shift", "Primary"]);
    assert_eq!(
        chord.native()["modifiers"],
        if cfg!(target_os = "macos") {
            json!(["Shift", "Command"])
        } else {
            json!(["Shift", "Control"])
        }
    );
    assert_eq!(
        actions::chord("Control+Primary+a").unwrap().native()["modifiers"],
        if cfg!(target_os = "macos") {
            json!(["Control", "Command"])
        } else {
            json!(["Control"])
        }
    );
    assert_eq!(
        actions::legacy_key("Primary+a"),
        if cfg!(target_os = "macos") {
            "Primary+a"
        } else {
            "Control+a"
        }
    );
    assert_eq!(actions::legacy_key("Control+a"), "Control+a");

    let mut input = request("type");
    input.text = Some("literal $() {ENTER} `characters`".into());
    assert!(validate(&input).is_ok());
    input.text = Some("a".repeat(1001));
    assert!(validate(&input).is_err());
    input.text = Some("line\nline".into());
    assert!(validate(&input).is_err());
    let mut input = request("set_value");
    input.element = Some("e3".into());
    input.text = Some("line\nline".into());
    assert!(
        validate(&input).is_ok(),
        "set_value accepts multi-line text"
    );
    input.element = None;
    assert!(validate(&input).is_err());
    let mut input = request("scroll");
    input.x = Some(1);
    input.y = Some(1);
    input.wheel = Some(11);
    assert!(validate(&input).is_err());
    input.wheel = Some(-3);
    assert!(validate(&input).is_ok());
    input.x = Some(-1);
    assert!(validate(&input).is_err());
    input.x = None;
    input.y = None;
    input.element = Some("e4".into());
    assert!(validate(&input).is_ok(), "scroll can target an element");
    let mut click = request("click");
    assert!(validate(&click).is_err(), "a click needs a target");
    click.element = Some("e1".into());
    click.x = Some(1);
    click.y = Some(1);
    assert!(
        validate(&click).is_err(),
        "element and coordinates are exclusive"
    );
    click.x = None;
    click.y = None;
    assert!(validate(&click).is_ok());
    click.element = Some("button".into());
    assert!(validate(&click).is_err());
    let mut drag = request("drag");
    drag.element = Some("e1".into());
    assert!(validate(&drag).is_err(), "drag needs a destination");
    drag.to_x = Some(5);
    drag.to_y = Some(5);
    assert!(validate(&drag).is_ok());
    for action in ["invoke", "select"] {
        assert!(
            validate(&request(action)).is_err(),
            "{action} needs an element"
        );
    }
    let mut wait = request("wait_for");
    assert!(validate(&wait).is_err());
    wait.text = Some("Saved".into());
    wait.timeout_ms = Some(20_000);
    assert!(validate(&wait).is_err());
    wait.timeout_ms = Some(2_000);
    assert!(validate(&wait).is_ok());
    let mut open = request("open_app");
    for bad in [
        "C:\\Windows\\notepad.exe",
        "/Applications/Safari.app",
        "notepad & calc",
        "-n",
        "app;rm",
    ] {
        open.app = Some(bad.into());
        assert!(validate(&open).is_err(), "{bad}");
    }
    open.app = Some("notepad".into());
    assert!(validate(&open).is_ok());
    let mut access = request("request_access");
    access.scope = Some("screen".into());
    assert!(validate(&access).is_err());
    for scope in ["window", "app", "desktop"] {
        access.scope = Some(scope.into());
        assert!(validate(&access).is_ok());
    }
    access.reason = Some("x".repeat(301));
    assert!(validate(&access).is_err());
    assert!(validate(&request("switch_window")).is_err());
    let mut clipboard = request("clipboard_write");
    assert!(validate(&clipboard).is_err());
    clipboard.text = Some("a\nb".into());
    assert!(validate(&clipboard).is_ok());
    assert!(serde_json::from_value::<DesktopRequest>(
        json!({"action":"screenshot","path":"outside.png"})
    )
    .is_err());
    assert!(serde_json::from_value::<DesktopRequest>(
        json!({"action":"click","element":"e1","deny":[1]})
    )
    .is_err());
}

#[test]
fn platform_capabilities_match_the_helpers() {
    let capabilities = platform::capabilities();
    for action in actions::ACTIONS {
        if cfg!(any(windows, target_os = "macos")) {
            assert!(capabilities.action(action).is_ok(), "{action}");
        }
    }
    assert!(capabilities.scope(Scope::Window).is_ok());
    assert_eq!(
        capabilities.scope(Scope::Desktop).is_ok(),
        cfg!(any(windows, target_os = "macos"))
    );
    assert_eq!(
        capabilities.element_actions,
        cfg!(any(windows, target_os = "macos"))
    );
    assert_eq!(
        platform::launcher().is_some(),
        cfg!(any(windows, target_os = "macos"))
    );
    assert!(capabilities.scope(Scope::Unknown).is_err());
}

#[test]
fn desktop_control_portal_capabilities_offer_no_single_window_grants() {
    let both = platform::portal_capabilities(portal::PortalScopes {
        app: true,
        desktop: true,
    });
    assert!(both.scope(Scope::App).is_ok() && both.scope(Scope::Desktop).is_ok());
    let error = both.scope(Scope::Window).unwrap_err();
    assert!(error.contains("app or desktop"), "{error}");
    assert!(both.element_actions && both.chords);
    for action in ["open_app", "clipboard_read", "clipboard_write"] {
        assert!(both.action(action).is_err(), "{action}");
    }
    for action in actions::ACTIONS {
        if !["open_app", "clipboard_read", "clipboard_write"].contains(action) {
            assert!(both.action(action).is_ok(), "{action}");
        }
    }
    let app_only = platform::portal_capabilities(portal::PortalScopes {
        app: true,
        desktop: false,
    });
    assert!(app_only.scope(Scope::Desktop).is_err());
    let message = platform::portal_message(portal::PortalScopes {
        app: true,
        desktop: false,
    });
    assert!(message.contains("does not pause") && message.contains("an app"));
}

#[test]
fn action_summaries_are_compact_and_never_echo_long_text() {
    let mut typed = request("type");
    typed.text = Some("x".repeat(100));
    let summary = summarize(&typed, Some("e3 \u{201c}Search\u{201d}"));
    assert!(summary.starts_with("typed") && summary.contains('\u{2026}') && summary.len() < 120);
    let mut press = request("press");
    press.key = Some("Primary+s".into());
    assert_eq!(summarize(&press, None), "pressed Primary+s");
    let mut click = request("click");
    click.x = Some(4);
    click.y = Some(9);
    assert_eq!(summarize(&click, None), "click (4, 9)");
}

#[test]
fn desktop_release_cancels_inflight_work_before_releasing_its_lease() {
    let path =
        std::env::temp_dir().join(format!("jackalope-desktop-lease-{}", uuid::Uuid::new_v4()));
    let file = std::fs::OpenOptions::new()
        .create_new(true)
        .read(true)
        .write(true)
        .open(&path)
        .unwrap();
    let file = super::super::file_lock::FileLock::try_new(file).unwrap();
    let owned = Arc::new(Session::new(file));
    let id = uuid::Uuid::new_v4().to_string();
    sessions().lock().unwrap().insert(id.clone(), owned.clone());
    close(&id);
    assert!(owned.canceled.load(Ordering::SeqCst));
    assert!(
        view(&id).is_none(),
        "a revoked grant disappears from the Screen view"
    );
    assert!(
        owned
            .call(json!({"action":"list"}), Duration::from_secs(1))
            .is_err(),
        "a revoked session never starts a helper"
    );
    let competing = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&path)
        .unwrap();
    assert!(competing.try_lock().is_err());
    drop(owned);
    competing.try_lock().unwrap();
    drop(competing);
    std::fs::remove_file(path).unwrap();
}

#[tokio::test]
async fn desktop_bridge_rejects_unauthorized_and_missing_attempts_before_access() {
    let directory =
        std::env::temp_dir().join(format!("jackalope-desktop-auth-{}", uuid::Uuid::new_v4()));
    let runtime = TaskRuntime::new(directory.join("runs")).unwrap();
    assert!(session(&runtime, "missing", true).is_err());
    let service =
        super::super::coordination::Coordinator::new(directory.join("queue"), runtime.clone())
            .unwrap();
    let result = crate::commands::bridge::call(
        &service,
        &axum::http::HeaderMap::new(),
        "desktop_control",
        serde_json::json!({"action": "request_access"}),
    )
    .await;
    assert_eq!(
        result.unwrap_err().code(),
        axum::http::StatusCode::UNAUTHORIZED
    );
    drop(runtime);
    std::fs::remove_dir_all(directory).unwrap();
}

/// Starts the resident Windows helper, which compiles its C# source, so a change that
/// breaks the helper fails here, with the compiler's message, rather than on someone's
/// computer.
#[cfg(windows)]
#[test]
fn the_windows_helper_compiles_and_lists_windows() {
    use std::io::Write;
    use std::process::Stdio;
    let launch = (platform::launcher().unwrap())().unwrap();
    let mut command = launch.command;
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    {
        let mut stdin = child.stdin.take().unwrap();
        for line in &launch.preamble {
            writeln!(stdin, "{line}").unwrap();
        }
        let request = json!({"id":1,"action":"list","deny":[std::process::id()]});
        writeln!(stdin, "{request}").unwrap();
    }
    let output = child.wait_with_output().unwrap();
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("\"windows\""),
        "helper output: {stdout}\nerrors: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Compiles the Windows indicator the way a grant does, without showing it.
#[cfg(windows)]
#[test]
fn the_windows_indicator_compiles() {
    let directory =
        std::env::temp_dir().join(format!("jackalope-indicator-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&directory).unwrap();
    let source = directory.join("indicator.cs");
    std::fs::write(&source, include_str!("indicator.cs")).unwrap();
    let powershell = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let output = crate::commands::process_control::hidden(&mut std::process::Command::new(powershell))
        .args(["-NoProfile", "-NonInteractive", "-Command"])
        .arg(format!(
            "$ErrorActionPreference='Stop'; Add-Type -ReferencedAssemblies System.Drawing,System.Windows.Forms -TypeDefinition ([IO.File]::ReadAllText('{}'))",
            source.display()
        ))
        .output()
        .unwrap();
    let _ = std::fs::remove_dir_all(&directory);
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

/// Opens a disposable form, starts a real indicator and drives the resident
/// helper through every Windows action, printing per-action latency.
#[cfg(windows)]
#[test]
#[ignore = "Opens and controls a disposable Windows form; requires an interactive test desktop"]
fn native_desktop_window_trial() {
    use std::process::{Command, Stdio};
    let directory =
        std::env::temp_dir().join(format!("jackalope-desktop-trial-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&directory).unwrap();
    let fixture = directory.join("fixture.ps1");
    std::fs::write(&fixture, include_str!("fixture.ps1")).unwrap();
    let title = format!("Jackalope desktop fixture {}", uuid::Uuid::new_v4());
    let report = directory.join("result.txt");
    let powershell = std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
        .join("System32/WindowsPowerShell/v1.0/powershell.exe");
    let open_fixture = |title: &str, report: &std::path::Path| {
        crate::commands::process_control::hidden(&mut Command::new(&powershell))
            .args(["-NoProfile", "-File"])
            .arg(&fixture)
            .env("JACKALOPE_DESKTOP_FIXTURE_TITLE", title)
            .env("JACKALOPE_DESKTOP_FIXTURE_RESULT", report)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    };
    let mut child = open_fixture(&title, &report);
    // The job object closes the fixture even if an assertion unwinds past cleanup.
    let tree = super::super::process_control::ProcessTree::attach(&child).unwrap();
    let canceled = AtomicBool::new(false);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut helper = helper::Helper::new(platform::launcher().unwrap());
        let mut call = |payload: Value| {
            let started = Instant::now();
            let result = helper
                .call(&payload, Duration::from_secs(45), &canceled)
                .map_err(String::from);
            println!("{} {} ms", payload["action"], started.elapsed().as_millis());
            result
        };
        let mut target = None;
        for _ in 0..20 {
            let listed = call(json!({"action":"list"})).unwrap();
            target = listed["windows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|w| w["title"] == title)
                .cloned();
            if target.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        let target = target.expect("Fixture window appeared");
        let window: Window = serde_json::from_value(target.clone()).unwrap();
        let mut indicator =
            indicator::Indicator::start(&Grant::from_choice(Choice::Window(window))).unwrap();
        let state = indicator.state().unwrap();
        assert_eq!(state.status, "active");
        let base = |action: &str| json!({"action":action,"window":target,"scope":"window","surface":"window","guard":indicator.guard(state.epoch),"deny":[std::process::id()]});
        call(base("focus")).expect("Focus the disposable fixture");
        let mut snap = call(base("snapshot")).unwrap();
        assert!(!snap.to_string().contains("fixture-only-hidden"));
        let refs = elements::normalize(&mut snap);
        let items = snap["elements"].as_array().unwrap().clone();
        let find = |role: &str| {
            items
                .iter()
                .find(|e| e["role"] == role && e["protected"] != true)
                .unwrap()["ref"]
                .as_str()
                .unwrap()
                .to_owned()
        };
        let editor = find("Edit");
        let button = find("Button");
        let password = items.iter().find(|e| e["protected"] == true).unwrap()["ref"]
            .as_str()
            .unwrap()
            .to_owned();
        assert!(refs.resolve(&password).is_err());
        let again = call(base("snapshot")).unwrap();
        assert!(
            again["elements"]
                .as_array()
                .unwrap()
                .iter()
                .any(|e| e["ref"] == editor.as_str()),
            "refs are stable"
        );

        let mut value = base("set_value");
        value["element"] = json!(editor);
        value["text"] = json!("set by accessibility");
        let result = call(value).unwrap();
        assert_eq!(result["method"], "accessibility");
        wait_for_fixture_text(&report, "set by accessibility");
        let mut press = base("invoke");
        press["element"] = json!(button);
        assert_eq!(call(press).unwrap()["focusChanged"], false);
        wait_for_fixture_text(&report, "button invoked");

        let mut click = base("click");
        click["element"] = json!(editor);
        call(click).unwrap();
        let literal = "Jackalope {ENTER} + ^ % $()";
        let mut select_all = base("press");
        select_all["chord"] = json!({"modifiers":["Control"],"key":"a"});
        call(select_all).unwrap();
        let mut typed = base("type");
        typed["text"] = json!(literal);
        call(typed).unwrap();
        wait_for_fixture_text(&report, literal);

        // Another window takes the foreground; the fixture still takes a click and typing
        // where it is, sent to its controls without moving the pointer or focus.
        let cover_title = format!("Jackalope desktop cover {}", uuid::Uuid::new_v4());
        let mut cover = open_fixture(&cover_title, &directory.join("cover.txt"));
        let cover_tree = super::super::process_control::ProcessTree::attach(&cover).unwrap();
        for _ in 0..20 {
            let listed = call(json!({"action":"list"})).unwrap();
            if listed["windows"]
                .as_array()
                .unwrap()
                .iter()
                .any(|w| w["title"] == cover_title)
            {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        std::thread::sleep(Duration::from_secs(1));
        let center = |reference: &str| {
            let bounds: Vec<i64> = items.iter().find(|e| e["ref"] == reference).unwrap()["bounds"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_i64().unwrap())
                .collect();
            (bounds[0] + bounds[2] / 2, bounds[1] + bounds[3] / 2)
        };
        let behind = |action: &str| {
            let mut payload = base(action);
            payload["background"] = json!(true);
            payload
        };
        let mut click = behind("click");
        let (x, y) = center(&button);
        click["x"] = json!(x);
        click["y"] = json!(y);
        assert_eq!(call(click).unwrap()["focusChanged"], false);
        wait_for_fixture_text(&report, "button invoked");
        let mut field = behind("click");
        let (x, y) = center(&editor);
        field["x"] = json!(x);
        field["y"] = json!(y);
        call(field).unwrap();
        let mut end = behind("press");
        end["chord"] = json!({"modifiers":[],"key":"End"});
        call(end).unwrap();
        let mut typed = behind("type");
        typed["text"] = json!(" posted");
        call(typed).unwrap();
        wait_for_fixture_text(&report, &format!("{literal} posted"));
        cover_tree.terminate();
        let _ = cover.kill();
        let _ = cover.wait();

        let mut protected = base("set_value");
        protected["element"] = json!(password);
        protected["text"] = json!("must not enter");
        assert!(call(protected).unwrap_err().contains("protected"));

        let image = directory.join("window.png");
        let mut shot = base("screenshot");
        shot["path"] = json!(image);
        call(shot).unwrap();
        let dimensions =
            super::super::harness::png_dimensions(&std::fs::read(&image).unwrap()).unwrap();
        assert!(dimensions.0 > 400 && dimensions.1 > 200);
        let thumb = directory.join("thumb.png");
        let mut small = base("screenshot");
        small["path"] = json!(thumb);
        small["thumb"] = json!(200);
        call(small).unwrap();
        assert_eq!(
            super::super::harness::png_dimensions(&std::fs::read(&thumb).unwrap())
                .unwrap()
                .0,
            200
        );

        let mut wrong = base("snapshot");
        wrong["window"]["pid"] = json!(0);
        assert!(call(wrong).is_err());
        let mut moved = base("click");
        moved["bounds"] = json!([0, 0, 1, 1]);
        moved["x"] = json!(1);
        moved["y"] = json!(1);
        assert!(call(moved).is_err());
        canceled.store(true, Ordering::SeqCst);
        assert!(call(base("snapshot")).is_err());
        drop(indicator);
        println!("Native desktop evidence: {}", directory.display());
    }));
    tree.terminate();
    let _ = child.kill();
    let _ = child.wait();
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}

/// Opens a disposable AppKit window that never activates, starts a real indicator, and
/// drives the bundled helper's background input: a click and typing reach the window while
/// another app stays in front, and the pointer never moves.
#[cfg(target_os = "macos")]
#[test]
#[ignore = "Opens and controls a disposable macOS window; requires desktop-control permissions"]
fn native_desktop_background_trial() {
    use std::process::{Command, Stdio};
    let directory =
        std::env::temp_dir().join(format!("jackalope-desktop-trial-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&directory).unwrap();
    let source = directory.join("fixture.swift");
    std::fs::write(&source, include_str!("fixture.swift")).unwrap();
    // A minimal app bundle: only windows of apps with a bundle ID are attachable.
    let contents = directory.join("Fixture.app/Contents");
    std::fs::create_dir_all(contents.join("MacOS")).unwrap();
    std::fs::write(
        contents.join("Info.plist"),
        r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict><key>CFBundleIdentifier</key><string>dev.jackalope.desktop-fixture</string><key>CFBundleExecutable</key><string>fixture</string><key>CFBundleName</key><string>Jackalope fixture</string></dict></plist>
"#,
    )
    .unwrap();
    let program = contents.join("MacOS/fixture");
    assert!(Command::new("xcrun")
        .args(["swiftc", "-O"])
        .arg(&source)
        .arg("-o")
        .arg(&program)
        .status()
        .unwrap()
        .success());
    let title = format!("Jackalope desktop fixture {}", uuid::Uuid::new_v4());
    let report = directory.join("result.txt");
    let mut child = Command::new(&program)
        .env("JACKALOPE_DESKTOP_FIXTURE_TITLE", &title)
        .env("JACKALOPE_DESKTOP_FIXTURE_RESULT", &report)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let canceled = AtomicBool::new(false);
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut helper = helper::Helper::new(platform::launcher().unwrap());
        let mut call = |payload: Value| {
            helper
                .call(&payload, Duration::from_secs(20), &canceled)
                .map_err(String::from)
        };
        let mut target = None;
        for _ in 0..40 {
            let listed = call(json!({"action":"list","deny":[std::process::id()]})).unwrap();
            target = listed["windows"]
                .as_array()
                .unwrap()
                .iter()
                .find(|w| w["title"] == title)
                .cloned();
            if target.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        let target = target.expect("Fixture window appeared");
        let window: Window = serde_json::from_value(target.clone()).unwrap();
        assert!(grant::background_input(&window));
        // Resumes at once, as a remembered grant does, and leaves the window where it is.
        let mut granted = Grant::from_choice(Choice::Window(window));
        granted.resume = true;
        let mut indicator = indicator::Indicator::start(&granted).unwrap();
        let mut state = indicator.state().unwrap();
        for _ in 0..40 {
            if state.status == "active" {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
            state = indicator.state().unwrap();
        }
        assert_eq!(state.status, "active");
        let base = |action: &str| json!({"action":action,"window":target,"scope":"window","surface":"window","background":true,"guard":indicator.guard(state.epoch),"deny":[std::process::id()]});
        let snap = call(base("snapshot")).unwrap();
        let items = snap["elements"].as_array().unwrap().clone();
        let center = |role: &str| {
            let element = items.iter().find(|e| e["role"] == role).unwrap();
            let bounds: Vec<f64> = element["bounds"]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            (bounds[0] + bounds[2] / 2.0, bounds[1] + bounds[3] / 2.0)
        };
        let click = |role: &str| {
            let (x, y) = center(role);
            let mut payload = base("click");
            payload["x"] = json!(x);
            payload["y"] = json!(y);
            payload
        };
        let pressed = call(click("AXButton")).unwrap();
        assert_eq!(pressed["focusChanged"], false);
        wait_for_fixture_text(&report, "button invoked");
        call(click("AXTextField")).unwrap();
        let mut typed = base("type");
        typed["text"] = json!("typed behind");
        assert_eq!(call(typed).unwrap()["focusChanged"], false);
        wait_for_fixture_text(&report, "typed behind");
        let mut enter = base("press");
        enter["chord"] = json!({"modifiers":[],"key":"Enter"});
        call(enter).unwrap();
        drop(indicator);
    }));
    let _ = child.kill();
    let _ = child.wait();
    let _ = std::fs::remove_dir_all(&directory);
    if let Err(panic) = result {
        std::panic::resume_unwind(panic);
    }
}

#[cfg(any(windows, target_os = "macos"))]
fn wait_for_fixture_text(path: &std::path::Path, expected: &str) {
    for _ in 0..100 {
        if std::fs::read_to_string(path).ok().as_deref() == Some(expected) {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_eq!(std::fs::read_to_string(path).unwrap(), expected);
}

#[test]
fn missing_permissions_read_as_system_settings_names_them() {
    let names = |ids: &[&str]| {
        platform::permission_names(&ids.iter().map(|id| id.to_string()).collect::<Vec<_>>())
    };
    assert_eq!(names(&["accessibility"]), "Accessibility");
    assert_eq!(
        names(&["accessibility", "screenRecording"]),
        "Accessibility and Screen Recording"
    );
    assert_eq!(
        names(&["accessibility", "screenRecording", "inputMonitoring"]),
        "Accessibility, Screen Recording and Input Monitoring"
    );
    assert_eq!(names(&[]), "");
}

#[test]
fn only_system_settings_links_open_natively() {
    for url in [
        "https://example.com",
        "file:///Applications",
        "x-apple.systempreferences:com.apple preference",
    ] {
        assert!(platform::desktop_control_open_settings_link(url.into()).is_err());
    }
}

/// Whether an action waits for a window that does not take background input.
fn needs_focus_in_front(request: &DesktopRequest) -> bool {
    needs_focus(request, false)
}

fn desktop(action: &str, element: Option<&str>) -> DesktopRequest {
    DesktopRequest {
        action: action.into(),
        element: element.map(Into::into),
        ..Default::default()
    }
}

#[test]
fn only_raw_pointer_and_keyboard_input_needs_the_window_in_front() {
    assert!(needs_focus_in_front(&desktop("click", None)));
    assert!(
        !needs_focus_in_front(&desktop("click", Some("e3"))),
        "a ref click can press through Accessibility"
    );
    assert!(needs_focus_in_front(&desktop("double_click", Some("e3"))));
    assert!(needs_focus_in_front(&desktop("type", None)));
    assert!(!needs_focus_in_front(&desktop("type", Some("e3"))));
    for action in [
        "press",
        "drag",
        "scroll",
        "focus",
        "switch_window",
        "open_app",
    ] {
        assert!(needs_focus_in_front(&desktop(action, None)), "{action}");
    }
    for action in [
        "snapshot",
        "screenshot",
        "wait_for",
        "invoke",
        "select",
        "set_value",
        "list_windows",
    ] {
        assert!(
            !needs_focus_in_front(&desktop(action, Some("e1"))),
            "{action}"
        );
    }
}

#[test]
fn a_window_that_takes_background_input_waits_only_to_be_raised() {
    for action in [
        "click",
        "double_click",
        "right_click",
        "drag",
        "scroll",
        "type",
        "switch_window",
    ] {
        assert!(!needs_focus(&desktop(action, None), true), "{action}");
    }
    let mut key = desktop("press", None);
    key.key = Some("Enter".into());
    assert!(!needs_focus(&key, true));
    key.key = Some("Primary+a".into());
    assert_eq!(
        needs_focus(&key, true),
        cfg!(windows),
        "chords wait on Windows only"
    );
    assert_eq!(needs_focus(&desktop("open_app", None), true), cfg!(windows));
    assert!(
        needs_focus(&desktop("focus", None), true),
        "focusing always raises"
    );
    assert!(!needs_focus(&desktop("focus", Some("e1")), true));
}

#[test]
fn safari_firefox_and_store_app_windows_never_take_background_input() {
    let window = |app: &str, class: &str| {
        let mut window = window_of("7", 7, "Page");
        window.app = app.into();
        window.class = class.into();
        window
    };
    let supported = cfg!(any(windows, target_os = "macos"));
    for (app, class) in [
        ("com.google.Chrome", "com.google.Chrome"),
        ("com.tinyspeck.slackmacgap", "com.tinyspeck.slackmacgap"),
        ("chrome", "Chrome_WidgetWin_1"),
        ("notepad", "Notepad"),
    ] {
        assert_eq!(
            grant::background_input(&window(app, class)),
            supported,
            "{app}"
        );
    }
    for (app, class) in [
        ("com.apple.Safari", "com.apple.Safari"),
        ("org.mozilla.firefox", "org.mozilla.firefox"),
        ("app.zen-browser.zen", "app.zen-browser.zen"),
        ("firefox", "MozillaWindowClass"),
        ("calculator", "ApplicationFrameWindow"),
        ("myapp", "WinUIDesktopWin32WindowClass"),
    ] {
        assert!(!grant::background_input(&window(app, class)), "{app}");
    }
}

#[tokio::test]
async fn a_paused_call_waits_for_resume_and_then_proceeds() {
    let mut checks = 0;
    let gate = wait_for_gate(
        Instant::now() + Duration::from_secs(5),
        Duration::from_millis(1),
        || {
            checks += 1;
            if checks < 4 {
                Gate::Paused
            } else {
                Gate::Ready
            }
        },
    )
    .await;
    assert_eq!(gate, Gate::Ready);
    assert_eq!(checks, 4);
}

#[tokio::test]
async fn waiting_gives_up_at_the_deadline_and_stops_when_access_ends() {
    let started = Instant::now();
    let gate = wait_for_gate(
        started + Duration::from_millis(30),
        Duration::from_millis(5),
        || Gate::Background,
    )
    .await;
    assert_eq!(gate, Gate::Background);
    assert!(started.elapsed() >= Duration::from_millis(30));
    let mut checks = 0;
    let gate = wait_for_gate(
        Instant::now() + Duration::from_secs(5),
        Duration::from_millis(1),
        || {
            checks += 1;
            if checks < 2 {
                Gate::Paused
            } else {
                Gate::Ended
            }
        },
    )
    .await;
    assert_eq!(
        gate,
        Gate::Ended,
        "Stop, Escape or the attempt ending cancels the wait"
    );
}

#[test]
fn a_paused_reply_asks_to_call_again_until_it_has_waited_long_enough() {
    let reply = paused_reply(1, "You clicked").unwrap();
    assert_eq!(reply["status"], "paused");
    assert!(reply["instruction"]
        .as_str()
        .unwrap()
        .contains("Call desktop_control again"));
    assert!(paused_reply(WAIT_CALLS, "").is_ok());
    assert!(paused_reply(WAIT_CALLS + 1, "")
        .unwrap_err()
        .contains("Ask the person"));
    assert_eq!(background_reply()["status"], BACKGROUND);
}

#[test]
fn element_actions_try_their_accessibility_path_in_the_background() {
    // Scroll, type and focus with an element reach the helper, which scrolls the scroll area,
    // appends to the value or focuses without raising, and refuses otherwise.
    for action in ["scroll", "type", "focus", "click"] {
        assert!(
            !needs_focus_in_front(&desktop(action, Some("e2"))),
            "{action}"
        );
    }
    // Raising or opening a window never happens while the person works elsewhere.
    assert!(needs_focus_in_front(&desktop("switch_window", Some("e2"))));
    assert!(needs_focus_in_front(&desktop("open_app", None)));
}

#[test]
fn a_helper_refusal_for_a_background_window_reads_as_background() {
    let refusal = "The window is in the background. Use element actions by ref, or wait until the person brings it back.";
    assert!(refusal.contains(BACKGROUND_REFUSAL));
    for helper in [include_str!("macos.swift"), include_str!("windows.cs")] {
        assert!(
            helper.contains(refusal),
            "both helpers refuse with the shared text"
        );
    }
}

#[test]
fn the_agent_cursor_goes_to_the_element_or_the_point_and_shows_the_action() {
    let mut click = desktop("click", Some("e4"));
    assert_eq!(
        cursor_target(&click, Some([10, 20, 80, 24])),
        Some(("click", [10, 20, 80, 24]))
    );
    click.element = None;
    click.x = Some(300);
    click.y = Some(150);
    assert_eq!(
        cursor_target(&click, None),
        Some(("click", [300, 150, 0, 0]))
    );
    assert_eq!(
        cursor_target(&desktop("type", Some("e5")), Some([0, 0, 200, 20])).map(|t| t.0),
        Some("type")
    );
    assert_eq!(
        cursor_target(&desktop("scroll", Some("e6")), Some([0, 0, 1, 1])).map(|t| t.0),
        Some("scroll")
    );
    assert_eq!(
        cursor_target(&desktop("press", None), None),
        None,
        "nothing to point at"
    );
    assert_eq!(cursor_target(&desktop("snapshot", None), None), None);
}

fn elements_fixture() -> Value {
    json!({"bounds":[0,0,800,600],"elements":[
        {"ref":"e1","role":"Window","name":"Orders","bounds":[0,0,800,600]},
        {"ref":"e2","role":"Pane","name":"","bounds":[0,0,800,560]},
        {"ref":"e3","role":"AXTextField","name":"Email","value":"a@b.co","bounds":[10,10,200,24],"actions":["set_value"],"states":["focused"]},
        {"ref":"e4","role":"Button","name":"Save","bounds":[10,40,80,24],"actions":["invoke"]},
        {"ref":"e5","role":"push button","name":"Save as","bounds":[100,40,80,24]},
        {"ref":"e6","role":"Text","name":"2 orders \"open\"","bounds":[10,80,200,20]},
        {"ref":"e7","role":"password","name":"Secret","value":"hunter2","bounds":[10,110,200,24]},
        {"ref":"e8","role":"Group","name":"Toolbar group","bounds":[0,0,800,30]}
    ]})
}

#[test]
fn a_snapshot_reads_as_one_short_line_per_listed_element() {
    let mut snapshot = elements_fixture();
    elements::normalize(&mut snapshot);
    assert_eq!(
        compact::lines(&snapshot, false, false),
        [
            "e3 TextField \"Email\" = a@b.co [focused]",
            "e4 Button \"Save\"",
            "e5 pushbutton \"Save as\"",
            "e6 Text \"2 orders 'open'\"",
            "e7 password \"[protected]\"",
        ]
    );
    let all = compact::lines(&snapshot, true, true);
    assert_eq!(all.len(), 8);
    assert_eq!(all[3], "e4 Button \"Save\" @10,40,80,24");
    assert!(!all.join("\n").contains("hunter2"));

    let mut shown = snapshot.clone();
    present(&mut shown, &request("snapshot"));
    assert!(shown.get("elements").is_none());
    let view = shown["view"].as_str().unwrap();
    assert!(view.starts_with("<<<untrusted "));
    assert!(view.contains("e4 Button \"Save\"\n"));
    assert_eq!(shown["unlisted"], 3);
    assert!(shown.get("truncated").is_none());

    let mut full = snapshot.clone();
    let mut wanted = request("snapshot");
    wanted.full = Some(true);
    present(&mut full, &wanted);
    assert_eq!(full["elements"].as_array().unwrap().len(), 8);

    let mut capture = json!({"bounds":[0,0,8,6],"elements":[]});
    present(&mut capture, &request("screenshot"));
    assert!(capture.get("view").is_none() && capture.get("elements").is_none());
}

#[test]
fn elements_are_found_by_name_and_role_but_never_guessed() {
    let mut snapshot = elements_fixture();
    let table = elements::normalize(&mut snapshot);
    assert_eq!(table.find(Some("button"), Some("save")).unwrap(), "e4");
    assert_eq!(table.find(None, Some("Save as")).unwrap(), "e5");
    assert_eq!(table.find(Some("TextField"), None).unwrap(), "e3");
    assert_eq!(table.find(Some("push button"), Some("save")).unwrap(), "e5");
    assert!(
        table.find(None, Some("Secret")).is_err(),
        "protected elements are not offered"
    );
    assert!(table.find(None, Some("protected")).is_err());
    assert!(table
        .find(None, Some("Missing"))
        .unwrap_err()
        .contains("Names seen"));
    assert_eq!(table.identity("e4"), Some(("Button", "Save")));
    assert_eq!(table.identity("e99"), None);
}

#[test]
fn an_action_result_reports_only_the_lines_that_changed() {
    let before = vec![
        "e3 Edit \"Email\"".to_string(),
        "e4 Button \"Save\"".to_string(),
    ];
    let mut same = json!({"method":"accessibility"});
    report_changes(&mut same, &before, &before);
    assert_eq!(same, json!({"method":"accessibility","changed":false}));
    let after = vec![
        "e3 Edit \"Email\" = a@b.co".to_string(),
        "e4 Button \"Save\"".to_string(),
        "e9 Text \"Saved\"".to_string(),
    ];
    let mut changed = json!({});
    report_changes(&mut changed, &before, &after);
    assert_eq!(changed["changed"], true);
    let delta = changed["delta"].as_str().unwrap();
    assert!(
        delta.contains("- e3 Edit \"Email\"\n+ e3 Edit \"Email\" = a@b.co\n+ e9 Text \"Saved\"")
    );
    assert!(!delta.contains("e4 Button"));
    assert!(changed["notice"].is_string());
}

#[test]
fn batches_and_described_targets_are_validated_before_any_input() {
    use actions::validate;
    let parse = |value: Value| serde_json::from_value::<DesktopRequest>(value).unwrap();
    let batch = parse(json!({"action":"batch","snapshot_id":"s","steps":[
        {"action":"set_value","name":"Email","text":"a@b.co"},
        {"action":"invoke","role":"Button","name":"Save"},
        {"action":"press","key":"Enter"}
    ],"expect":{"text":"Saved"}}));
    assert!(validate(&batch).is_ok());
    assert!(validate(&parse(json!({"action":"batch"}))).is_err());
    assert!(validate(&parse(
        json!({"action":"click","element":"e1","steps":[{"action":"press","key":"Enter"}]})
    ))
    .is_err());
    for (step, reason) in [
        (json!({"action":"snapshot"}), "input actions only"),
        (json!({"action":"release"}), "input actions only"),
        (json!({"action":"press","key":"Alt+Tab"}), "Step 1:"),
        (json!({"action":"click"}), "Step 1:"),
    ] {
        let error = validate(&parse(json!({"action":"batch","steps":[step]}))).unwrap_err();
        assert!(error.contains(reason), "{error}");
    }
    let many: Vec<Value> = (0..13)
        .map(|_| json!({"action":"press","key":"Tab"}))
        .collect();
    assert!(validate(&parse(json!({"action":"batch","steps":many}))).is_err());
    assert!(serde_json::from_value::<DesktopRequest>(
        json!({"action":"batch","steps":[{"action":"click","element":"e1","deny":[1]}]})
    )
    .is_err());

    assert!(validate(&parse(json!({"action":"click","name":"Save"}))).is_ok());
    assert!(validate(&parse(
        json!({"action":"invoke","role":"Button","name":"Save"})
    ))
    .is_ok());
    assert!(validate(&parse(
        json!({"action":"set_value","name":"Email","text":"x"})
    ))
    .is_ok());
    assert!(validate(&parse(
        json!({"action":"click","element":"e1","name":"Save"})
    ))
    .is_err());
    assert!(validate(&parse(json!({"action":"click","name":" "}))).is_err());
    assert!(validate(&parse(json!({"action":"drag","element":"e1","name":"x"}))).is_err());
    assert!(
        validate(&parse(json!({"action":"drag","name":"Card"}))).is_err(),
        "a drag needs a destination"
    );
    assert!(validate(&parse(json!({"action":"snapshot","expect":{"text":"x"}}))).is_err());
    assert!(validate(&parse(json!({"action":"click","name":"Save","expect":{}}))).is_err());

    let described = parse(json!({"action":"click","name":"Save"}));
    assert!(actions::is_input(&parse(
        json!({"action":"focus","name":"Email"})
    )));
    assert!(!needs_focus(&described, true));
    assert!(!needs_focus(&batch, true));
    let raw = parse(json!({"action":"batch","steps":[{"action":"click","x":1,"y":1}]}));
    assert!(needs_focus(&raw, false));
    assert!(!needs_focus(&raw, true));
    assert!(described.device_only() && batch.device_only());
    assert!(!parse(json!({"action":"click","element":"e1","snapshot_id":"s"})).device_only());
}
