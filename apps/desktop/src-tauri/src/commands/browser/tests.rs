use super::*;

#[test]
fn input_validation_preserves_legacy_actions_and_rejects_arbitrary_execution() {
    for action in [
        "click", "type", "scroll", "select", "fill", "check", "press",
    ] {
        assert!(interaction(&BrowserInteractRequest {
            action: action.into(),
            selector: "#name".into(),
            text: Some("value".into())
        })
        .is_ok());
    }
    for action in ["evaluate", "upload", "auth", "launch", "state_save"] {
        assert!(interaction(&BrowserInteractRequest {
            action: action.into(),
            selector: "#name".into(),
            text: None
        })
        .is_err());
    }
    let request: BrowserSnapshotRequest = serde_json::from_value(json!({"url":null})).unwrap();
    assert_eq!(request.mode, "accessibility");
    let (text, truncated) = bounded(&"🦀".repeat(40_001));
    assert_eq!(text.chars().count(), 40_000);
    assert!(truncated);
}

#[tokio::test]
async fn closed_attempt_cannot_recreate_a_browser() {
    let id = uuid::Uuid::new_v4().to_string();
    register(&id);
    close(&id);
    assert!(browser_navigate(&id, "http://127.0.0.1")
        .await
        .unwrap_err()
        .contains("no active browser permission"));
}

#[tokio::test]
#[ignore = "Launches the bundled engine and installed browser in disposable profiles"]
async fn real_agent_browser_workflow() {
    let directory = std::env::temp_dir().join(format!("jl-browser-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&directory).unwrap();
    let html = format!(
        r#"<!doctype html><html><head><style>{}</style></head><body><h1>Profile settings</h1><form onsubmit="event.preventDefault();document.querySelector('output').textContent='Saved '+document.querySelector('#name').value"><label>Name<input id="name" value="Old"></label><label>Plan<select id="plan"><option>Free</option><option>Pro</option></select></label><label><input id="updates" type="checkbox">Updates</label><button>Save profile</button></form><output role="status"></output><button id="async" onclick="setTimeout(()=>this.textContent='Finished',100)">Run check</button></body></html>"#,
        "/* application styles */".repeat(2400)
    );
    let file = directory.join("index.html");
    std::fs::write(&file, html).unwrap();
    let url = format!("file:///{}", file.to_string_lossy().replace('\\', "/"));
    let id = uuid::Uuid::new_v4().to_string();
    let other = uuid::Uuid::new_v4().to_string();
    register(&id);
    register(&other);
    struct Cleanup(Vec<String>);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            for id in &self.0 {
                close(id);
            }
        }
    }
    let _cleanup = Cleanup(vec![id.clone(), other.clone()]);
    browser_navigate(&id, &url).await.unwrap();
    let audit = browser_inspect(
        &id,
        BrowserInspectRequest {
            kind: "accessibility".into(),
            selector: None,
        },
    )
    .await
    .unwrap();
    assert_eq!(audit["audit"]["engine"], "4.12.1");
    assert!(audit["audit"]["counts"]["violations"].as_u64().unwrap() > 0);
    assert_eq!(accessibility_checkpoint(&audit).unwrap().status, "failed");
    assert!(audit["content"].as_str().unwrap().contains("html-has-lang"));
    assert!(browser_inspect(
        &id,
        BrowserInspectRequest {
            kind: "accessibility".into(),
            selector: Some("#missing-audit-scope".into())
        }
    )
    .await
    .is_err());
    let snapshot = browser_snapshot(&id, serde_json::from_value(json!({})).unwrap())
        .await
        .unwrap();
    let text = snapshot["snapshot"].as_str().unwrap();
    assert!(text.contains("Save profile"));
    let name_line = text
        .lines()
        .find(|l| l.contains("textbox") && l.contains("Name"))
        .unwrap();
    let reference = name_line
        .split("ref=")
        .nth(1)
        .unwrap()
        .split([']', ','])
        .next()
        .unwrap();
    browser_interact(
        &id,
        BrowserInteractRequest {
            action: "fill".into(),
            selector: format!("@{reference}"),
            text: Some("Jackalope".into()),
        },
    )
    .await
    .unwrap();
    for (action, selector, value) in [
        ("select", "#plan", Some("Pro")),
        ("check", "#updates", None),
        ("press", "button", Some("Enter")),
    ] {
        browser_interact(
            &id,
            BrowserInteractRequest {
                action: action.into(),
                selector: selector.into(),
                text: value.map(str::to_owned),
            },
        )
        .await
        .unwrap();
    }
    browser_interact(
        &id,
        BrowserInteractRequest {
            action: "wait".into(),
            selector: String::new(),
            text: Some("Saved Jackalope".into()),
        },
    )
    .await
    .unwrap();
    let after = browser_snapshot(&id, serde_json::from_value(json!({})).unwrap())
        .await
        .unwrap();
    assert!(after["snapshot"]
        .as_str()
        .unwrap()
        .contains("Saved Jackalope"));
    let legacy = browser_snapshot(&id, serde_json::from_value(json!({"mode":"html"})).unwrap())
        .await
        .unwrap();
    assert!(!legacy["dom_snippet"]
        .as_str()
        .unwrap()
        .contains("Save profile"));
    assert_eq!(legacy["truncated"], true);
    println!("Snapshot comparison: HTML {} chars; accessibility {} chars; accessibility includes form omitted by HTML truncation", legacy["dom_snippet"].as_str().unwrap().len(), text.len());
    browser_configure(
        &id,
        BrowserConfigureRequest {
            width: Some(960),
            height: Some(640),
            color_scheme: Some("dark".into()),
            reduced_motion: Some(true),
        },
    )
    .await
    .unwrap();
    let screenshot = browser_screenshot(&id, &directory, None, None)
        .await
        .unwrap();
    assert_eq!((screenshot.width, screenshot.height), (960, 640));
    assert!(Path::new(&screenshot.file_path).is_file());
    browser_navigate(&other, &url).await.unwrap();
    let second = browser_snapshot(&other, serde_json::from_value(json!({})).unwrap())
        .await
        .unwrap();
    assert!(!second["snapshot"]
        .as_str()
        .unwrap()
        .contains("Saved Jackalope"));
    let dir = sessions()
        .lock()
        .unwrap()
        .get(&id)
        .unwrap()
        .engine
        .lock()
        .unwrap()
        .as_ref()
        .unwrap()
        .directory
        .clone();
    close(&id);
    assert!(
        !dir.exists(),
        "Temporary browser profile remains: {}",
        dir.display()
    );
    browser_snapshot(&other, serde_json::from_value(json!({})).unwrap())
        .await
        .unwrap();
    close(&other);
    println!("Real browser evidence retained at {}", directory.display());
}

#[tokio::test]
#[ignore = "Opens a disposable preview window and captures a selected element with the bundled browser"]
async fn real_preview_picker_preserves_current_state_and_crops_the_selection() {
    let listener = tokio::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, 0))
        .await
        .unwrap();
    let port = listener.local_addr().unwrap().port();
    let app = axum::Router::new().route("/", axum::routing::get(|| async {
        axum::response::Html(r#"<!doctype html><html lang="en"><title>Jackalope preview trial</title><button id="target" style="width:200px;height:60px" onclick="this.textContent='Saved current state'">Save</button></html>"#)
    }));
    let server = tokio::spawn(async move {
        axum::serve(listener, app).await.unwrap();
    });
    let id = format!("design-test-{}", uuid::Uuid::new_v4());
    struct Cleanup {
        id: String,
        server: tokio::task::JoinHandle<()>,
    }
    impl Drop for Cleanup {
        fn drop(&mut self) {
            close(&self.id);
            self.server.abort();
        }
    }
    let _cleanup = Cleanup {
        id: id.clone(),
        server,
    };
    register_preview(&id);
    browser_navigate(&id, &format!("http://127.0.0.1:{port}/"))
        .await
        .unwrap();
    let click = || BrowserInteractRequest {
        action: "click".into(),
        selector: "#target".into(),
        text: None,
    };
    browser_interact(&id, click()).await.unwrap();
    assert!(preview_selection(&id, port, Some(json!({})))
        .await
        .unwrap()
        .is_null());
    browser_interact(&id, click()).await.unwrap();
    let selection = preview_selection(&id, port, None).await.unwrap();
    assert!(selection["html"]
        .as_str()
        .unwrap()
        .contains("Saved current state"));
    assert!(!selection["html"].as_str().unwrap().contains("onclick"));
    assert_eq!(selection["styles"]["width"], "200px");
    let directory = std::env::temp_dir().join(format!("jl-picker-test-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&directory).unwrap();
    let capture = preview_screenshot(&id, &directory, selection["id"].as_str().unwrap())
        .await
        .unwrap();
    assert_eq!((capture.width, capture.height), (200, 60));
    assert!(std::fs::read(&capture.file_path)
        .unwrap()
        .starts_with(b"\x89PNG"));
    preview_selection(&id, port, Some(json!({}))).await.unwrap();
    browser_interact(&id, click()).await.unwrap();
    let next = preview_selection(&id, port, None).await.unwrap();
    assert_ne!(next["id"], selection["id"]);
    assert!(next["html"]
        .as_str()
        .unwrap()
        .contains("Saved current state"));
    assert!(preview_selection(
        &id,
        if port == u16::MAX { port - 1 } else { port + 1 },
        None
    )
    .await
    .unwrap()
    .is_null());
    close(&id);
    assert!(preview_selection(&id, port, None).await.is_err());
    println!(
        "Real selected-element screenshot retained at {}",
        capture.file_path
    );
}

#[test]
fn accessibility_checkpoint_preserves_findings_and_manual_review() {
    for (violations, incomplete, status) in
        [(1, 0, "failed"), (0, 1, "in_progress"), (0, 0, "passed")]
    {
        let value = json!({"audit":{"engine":"4.12.1","counts":{"violations":violations,"incomplete":incomplete},"scope":"main"},"content":"fixture report","truncated":true});
        let checkpoint = accessibility_checkpoint(&value).unwrap();
        assert_eq!(checkpoint.status, status);
        assert_eq!(checkpoint.evidence, vec!["fixture report"]);
        assert!(checkpoint
            .notes
            .unwrap()
            .contains("Findings were truncated"));
    }
    assert!(accessibility_checkpoint(&json!({"content":"ordinary inspection"})).is_none());
    assert!(accessibility_checkpoint(&json!({"audit":{}})).is_none());
}

#[tokio::test]
#[ignore = "Exercises real browser cancellation and concurrent session limits"]
async fn real_agent_browser_stop_and_capacity() {
    let ids: Vec<String> = (0..5).map(|_| uuid::Uuid::new_v4().to_string()).collect();
    struct Cleanup(Vec<String>);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            for id in &self.0 {
                close(id);
            }
        }
    }
    let _cleanup = Cleanup(ids.clone());
    let directory =
        std::env::temp_dir().join(format!("jl-browser-cancel-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&directory).unwrap();
    let file = directory.join("index.html");
    std::fs::write(&file, "<!doctype html><h1>Cancellation test</h1>").unwrap();
    let url = format!("file:///{}", file.to_string_lossy().replace('\\', "/"));
    for id in &ids {
        register(id);
    }
    for id in &ids[..4] {
        browser_navigate(id, &url).await.unwrap();
    }
    #[cfg(unix)]
    let mut browser_pids = Vec::new();
    #[cfg(unix)]
    for id in &ids[..4] {
        browser_pids.push(
            with_session(id, |engine| Ok(engine.browser_pid()))
                .await
                .unwrap(),
        );
    }
    assert!(browser_navigate(&ids[4], &url)
        .await
        .unwrap_err()
        .contains("Four tasks"));
    let waiting = ids[0].clone();
    let (tx, rx) = tokio::sync::oneshot::channel();
    let task = tokio::spawn(async move {
        with_session(&waiting, move |engine| {
            let _ = tx.send(());
            engine.call(json!({"action":"wait","text":"Never arrives","timeout":15000}))
        })
        .await
    });
    rx.await.unwrap();
    let started = std::time::Instant::now();
    close(&ids[0]);
    assert!(
        tokio::time::timeout(std::time::Duration::from_secs(5), task)
            .await
            .unwrap()
            .unwrap()
            .is_err()
    );
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    browser_snapshot(&ids[1], serde_json::from_value(json!({})).unwrap())
        .await
        .unwrap();
    browser_navigate(&ids[4], &url).await.unwrap();
    assert!(browser_navigate(&ids[0], &url).await.is_err());
    #[cfg(unix)]
    {
        browser_pids.push(
            with_session(&ids[4], |engine| Ok(engine.browser_pid()))
                .await
                .unwrap(),
        );
        for id in &ids {
            close(id);
        }
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        loop {
            let output = std::process::Command::new("/bin/ps")
                .args(["-eo", "pgid=,stat="])
                .output()
                .unwrap();
            assert!(output.status.success());
            let remaining = String::from_utf8_lossy(&output.stdout).lines().any(|line| {
                let mut fields = line.split_whitespace();
                fields
                    .next()
                    .and_then(|group| group.parse::<u32>().ok())
                    .is_some_and(|group| browser_pids.contains(&group))
                    && fields.next().is_some_and(|state| !state.starts_with('Z'))
            });
            if !remaining {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "Chromium processes survived browser cancellation"
            );
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
    }
}

#[tokio::test]
#[ignore = "Exercises real tab, diagnostic, theme and accessibility behavior"]
async fn real_agent_browser_tabs_and_diagnostics() {
    let id = uuid::Uuid::new_v4().to_string();
    register(&id);
    struct Cleanup(String);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            close(&self.0);
        }
    }
    let _cleanup = Cleanup(id.clone());
    let dir = std::env::temp_dir().join(format!("jl-browser-tabs-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&dir).unwrap();
    let file = dir.join("index.html");
    std::fs::write(&file,r#"<!doctype html><h1>Tabs test</h1><input value="hello"><button onclick="console.log('browser diagnostic');throw new Error('fixture page error')">Emit diagnostics</button>"#).unwrap();
    let url = format!("file:///{}", file.to_string_lossy().replace('\\', "/"));
    browser_navigate(&id, &url).await.unwrap();
    let tabs = browser_tabs(
        &id,
        serde_json::from_value(json!({"action":"list"})).unwrap(),
    )
    .await
    .unwrap();
    let first = tabs["tabs"][0]["tabId"].as_str().unwrap().to_string();
    browser_tabs(
        &id,
        serde_json::from_value(json!({"action":"new","url":url})).unwrap(),
    )
    .await
    .unwrap();
    let tabs = browser_tabs(
        &id,
        serde_json::from_value(json!({"action":"list"})).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(tabs["tabs"].as_array().unwrap().len(), 2);
    let second = tabs["tabs"][1]["tabId"].as_str().unwrap().to_string();
    browser_tabs(
        &id,
        serde_json::from_value(json!({"action":"switch","tab":first})).unwrap(),
    )
    .await
    .unwrap();
    browser_tabs(
        &id,
        serde_json::from_value(json!({"action":"close","tab":second})).unwrap(),
    )
    .await
    .unwrap();
    for (kind, expected) in [("value", "hello"), ("visible", "true"), ("enabled", "true")] {
        let result = browser_inspect(
            &id,
            BrowserInspectRequest {
                kind: kind.into(),
                selector: Some("input".into()),
            },
        )
        .await
        .unwrap();
        assert!(result["content"].as_str().unwrap().contains(expected));
    }
    browser_interact(
        &id,
        BrowserInteractRequest {
            action: "click".into(),
            selector: "button".into(),
            text: None,
        },
    )
    .await
    .unwrap();
    for (kind, expected) in [
        ("console", "browser diagnostic"),
        ("errors", "fixture page error"),
    ] {
        let started = std::time::Instant::now();
        loop {
            let result = browser_inspect(
                &id,
                BrowserInspectRequest {
                    kind: kind.into(),
                    selector: None,
                },
            )
            .await
            .unwrap();
            if result["content"].as_str().unwrap().contains(expected) {
                break;
            }
            assert!(
                started.elapsed() < std::time::Duration::from_secs(2),
                "{result}"
            );
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
    }
    browser_configure(
        &id,
        serde_json::from_value(json!({"color_scheme":"dark","reduced_motion":true})).unwrap(),
    )
    .await
    .unwrap();
    browser_configure(
        &id,
        serde_json::from_value(json!({"color_scheme":"light"})).unwrap(),
    )
    .await
    .unwrap();
    let media=with_session(&id,|engine|engine.call(json!({"action":"evaluate","script":"[matchMedia('(prefers-color-scheme:light)').matches,matchMedia('(prefers-reduced-motion:reduce)').matches]"}))).await.unwrap();
    assert_eq!(media["result"], json!([true, true]));
    let scoped = browser_snapshot(
        &id,
        serde_json::from_value(json!({"selector":"h1","mode":"html"})).unwrap(),
    )
    .await
    .unwrap();
    assert_eq!(scoped["dom_snippet"], "<h1>Tabs test</h1>");
}

fn step(value: Value) -> agent::Step {
    serde_json::from_value(value).unwrap()
}

#[test]
fn steps_become_engine_commands_without_arbitrary_execution() {
    let command = |value: Value| agent::plan(&step(value));
    assert_eq!(
        command(json!({"action":"fill","selector":"@e2","text":"Ada"})).unwrap(),
        json!({"action":"fill","value":"Ada"})
    );
    assert_eq!(
        command(json!({"action":"click","role":"button","name":"Save"})).unwrap(),
        json!({"action":"click"})
    );
    assert_eq!(
        command(json!({"action":"scroll","selector":"main"})).unwrap()["action"],
        "scrollintoview"
    );
    assert_eq!(
        command(json!({"action":"wait","text":"Saved"})).unwrap(),
        json!({"action":"wait","text":"Saved","timeout":15_000})
    );
    assert_eq!(
        command(json!({"action":"wait_url","text":"**/done"})).unwrap()["action"],
        "waitforurl"
    );
    assert_eq!(
        command(json!({"action":"wait_load"})).unwrap()["state"],
        "networkidle"
    );
    assert_eq!(
        command(json!({"action":"press","text":"Enter"})).unwrap()["key"],
        "Enter"
    );
    assert_eq!(
        command(json!({"action":"back"})).unwrap(),
        json!({"action":"back"})
    );
    for refused in [
        json!({"action":"click"}),
        json!({"action":"fill","selector":"#name"}),
        json!({"action":"wait"}),
        json!({"action":"wait_load","text":"idle"}),
        json!({"action":"upload","selector":"#file"}),
        json!({"action":"evaluate","selector":"body","text":"1"}),
        json!({"action":"waitforfunction","text":"1"}),
        json!({"action":"auth","selector":"body"}),
        json!({"action":"state_save","selector":"body"}),
        json!({"action":"click","selector":"x".repeat(2001)}),
    ] {
        assert!(command(refused.clone()).is_err(), "{refused}");
    }
}

#[test]
fn a_batch_is_validated_whole_before_any_step_runs() {
    let input = |value: Value| serde_json::from_value::<InteractInput>(value).unwrap();
    let single = input(json!({"action":"click","selector":"@e1"}));
    assert_eq!(single.steps().unwrap().len(), 1);
    assert_eq!(single.summary(), "click on @e1");
    let batch = input(json!({"steps":[
        {"action":"fill","name":"Email","text":"a@b.co"},
        {"action":"click","role":"button","name":"Save"}
    ],"expect":{"text":"Saved"}}));
    assert_eq!(batch.steps().unwrap().len(), 2);
    assert_eq!(batch.summary(), "2 steps");
    let broken = input(json!({"steps":[
        {"action":"click","selector":"@e1"},
        {"action":"fill","selector":"@e2"}
    ]}));
    assert!(broken.steps().unwrap_err().starts_with("Step 2:"));
    assert!(input(json!({})).steps().is_err());
    assert!(
        input(json!({"action":"click","selector":"@e1","steps":[{"action":"back"}]}))
            .steps()
            .is_err()
    );
    let long: Vec<Value> = (0..21).map(|_| json!({"action":"back"})).collect();
    assert!(input(json!({"steps":long})).steps().is_err());
    assert!(input(json!({"action":"back","expect":{}})).steps().is_err());
    assert_eq!(
        input(json!({"action":"click","role":"button","name":"Save"})).summary(),
        "click on button Save"
    );
}

#[test]
fn uploads_stay_inside_the_task_workspace() {
    let root = std::env::temp_dir().join(format!("jl-upload-{}", uuid::Uuid::new_v4()));
    let workspace = root.join("workspace");
    std::fs::create_dir_all(workspace.join("docs")).unwrap();
    std::fs::write(workspace.join("docs/report.pdf"), b"pdf").unwrap();
    std::fs::write(root.join("outside.txt"), b"secret").unwrap();
    let inside = agent::workspace_file(&workspace, "docs/report.pdf").unwrap();
    assert!(Path::new(&inside).is_file());
    for refused in ["../outside.txt", "docs", "missing.txt"] {
        assert!(
            agent::workspace_file(&workspace, refused).is_err(),
            "{refused}"
        );
    }
    let absolute = root.join("outside.txt");
    assert!(agent::workspace_file(&workspace, &absolute.to_string_lossy()).is_err());
    let _ = std::fs::remove_dir_all(root);
}
