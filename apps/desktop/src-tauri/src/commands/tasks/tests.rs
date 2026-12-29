use super::*;
mod agent_matrix;
mod decision_trail;
mod without_account;
mod workbench;
mod workspace_modes;

pub(super) fn sample(agent: &str) -> TaskRun {
    TaskRun {
        progress: None,
        preparation: None,
        prepared_files: Vec::new(),
        retry_of: None,
        continues: None,
        archived_at: None,
        live_session_id: None,
        effort: None,
        codex_speed: None,
        reasoning_effort: None,
        requested_service_tier: None,
        efficiency: Default::default(),
        dependency_invalidated: false,
        dependency_snapshot: Default::default(),
        stages: vec![],
        checkpoint: None,
        checkpoint_error: None,
        rewind: Default::default(),
        routing: None,
        quota_failure: None,
        failure_kind: None,
        provider_error: None,
        limit_snapshot_reset: None,
        resume_at_reset: None,
        session_refused: None,
        handoff_context: None,
        contract: Default::default(),
        understanding: None,
        problems: Vec::new(),
        monitor_change: None,
        context_receipt: Default::default(),
        id: "test-attempt-123".into(),
        task_id: "task-123".into(),
        project_id: "project-123".into(),
        project_name: "Test".into(),
        project_path: String::new(),
        workspace: String::new(),
        branch: String::new(),
        base_head: String::new(),
        agent: agent.into(),
        account_binding: None,
        target_branch: None,
        process_contained: false,
        remote: None,
        host: None,
        verify_command: None,
        prepare_command: None,
        time_limits: None,
        setup_files: Vec::new(),
        auto_verify: false,
        non_code: false,
        verification: None,
        finishing: false,
        verification_error: None,
        account: "test".into(),
        connection_ids: None,
        model: None,
        requested_model: None,
        fallback_model: None,
        model_mismatch: None,
        model_reported: false,
        prompt: "Example".into(),
        delivery: Vec::new(),
        status: RunStatus::Running,
        started_at: Utc::now().to_rfc3339(),
        ended_at: None,
        session_id: None,
        result: String::new(),
        streaming: String::new(),
        steerable: false,
        pending_tools: Default::default(),
        details_omitted: false,
        result_omitted: false,
        result_chars: None,
        activity: vec![],
        diagnostics: vec![],
        error: None,
        persistence_error: None,
        exit_code: None,
        usage: Usage::default(),
        mcp_usage: None,
        usage_observations: vec![],
        context: None,
        prompts: vec![],
        awaiting_answers: Vec::new(),
        validation_steps: vec![],
        decisions: vec![],
        screenshots: vec![],
        desktop_permissions: Vec::new(),
        desktop_actions: vec![],
        visited_pages: vec![],
        review_captures: None,
        review_capturing: false,
        challenge_of: None,
        advisor: None,
        secrets: None,
    }
}

#[test]
fn opencode_stream_tracks_results_sessions_errors_and_deduplicated_step_usage() {
    let mut run = sample("opencode");
    consume_event(
        &mut run,
        r#"{"type":"text","sessionID":"ses_example","part":{"text":"First thought"}}"#,
    );
    consume_event(
        &mut run,
        r#"{"type":"step_start","sessionID":"ses_example","part":{}}"#,
    );
    consume_event(
        &mut run,
        r#"{"type":"text","sessionID":"ses_example","part":{"text":"Done."}}"#,
    );
    let usage = r#"{"type":"step_finish","part":{"id":"part_1","tokens":{"input":10,"output":4,"cache":{"read":3,"write":2}},"cost":0.01}}"#;
    consume_event(&mut run, usage);
    consume_event(&mut run, usage);
    assert_eq!(run.session_id.as_deref(), Some("ses_example"));
    assert_eq!(run.result, "Done.");
    assert_eq!((run.usage.input, run.usage.output), (15, 4));
    assert_eq!(run.usage.estimated_cost_usd, Some(0.01));
    assert!(run.usage.reported);
    consume_event(
        &mut run,
        r#"{"type":"step_finish","part":{"id":"part_reasoning","tokens":{"input":14823,"output":224,"reasoning":8,"cache":{"read":1664,"write":0}},"cost":0.001}}"#,
    );
    assert_eq!((run.usage.input, run.usage.output), (16502, 236));
    assert_eq!(run.usage_observations.last().unwrap().output, 232);
    consume_event(
        &mut run,
        r#"{"type":"error","error":{"name":"APIError","data":{"message":"Provider unavailable"}}}"#,
    );
    assert_eq!(run.error.as_deref(), Some("Provider unavailable"));
}

#[test]
fn live_tool_activity_is_concrete_bounded_and_provider_independent() {
    for adapter in ["claude", "grok"] {
        let mut run = sample(adapter);
        run.workspace = "C:/work".into();
        consume_event(
            &mut run,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"edit-1","name":"Edit","input":{"file_path":"C:/work/src/lib.rs","new_string":"private code"}}]}}"#,
        );
        assert_eq!(run.activity, ["Editing src/lib.rs"]);
        assert!(run.efficiency.touched_paths.contains("src/lib.rs"));
        consume_event(
            &mut run,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","is_error":true,"content":"private diagnostic"}]}}"#,
        );
        assert_eq!(run.activity.last().unwrap(), "Tool request failed");
        assert!(run.error.is_none());
        assert!(!run.activity.join(" ").contains("private"));
        consume_event(
            &mut run,
            r#"{"type":"assistant","message":{"content":[{"type":"tool_use","id":"bash-1","name":"Bash","input":{"command":"cd /private && TOKEN=private pnpm test"}}]}}"#,
        );
        consume_event(
            &mut run,
            r#"{"type":"user","message":{"content":[{"type":"tool_result","tool_use_id":"bash-1","is_error":true,"content":[{"type":"text","text":"Exit code 1\nprivate output"}]}]}}"#,
        );
        assert_eq!(run.activity.last().unwrap(), "Running pnpm failed: exit 1");
        assert_eq!(
            super::tool_activity::kind(run.activity.last().unwrap()),
            "failure"
        );
        assert!(!run.pending_tools.contains_key("bash-1"));
        assert!(!run.activity.join(" ").contains("private"));
    }
    let mut run = sample("codex");
    consume_event(
        &mut run,
        r#"{"type":"item.started","item":{"type":"command_execution","command":"pnpm secret-argument"}}"#,
    );
    assert_eq!(run.activity, ["Running pnpm"]);
    consume_event(
        &mut run,
        r#"{"type":"item.completed","item":{"type":"command_execution","command":"private command","exit_code":1,"aggregated_output":"private output"}}"#,
    );
    assert_eq!(
        run.summary().activity.last().unwrap(),
        "Command failed (exit 1)"
    );
    assert!(run.activity.last().unwrap().contains("private output"));
    consume_event(
        &mut run,
        r#"{"type":"item.completed","item":{"type":"mcp_tool_call","status":"failed"}}"#,
    );
    assert_eq!(run.activity.last().unwrap(), "Tool request failed");
    consume_event(
        &mut run,
        r#"{"type":"item.completed","item":{"type":"mcp_tool_call","server":"linear","tool":"create_issue","status":"failed","error":{"message":"Request timed out for private-team"}}}"#,
    );
    assert_eq!(
        run.activity.last().unwrap(),
        "Using create_issue failed: timed out"
    );
    consume_event(
        &mut run,
        r#"{"type":"item.completed","item":{"type":"file_change","changes":[{"path":"src/a.rs"}]}}"#,
    );
    assert_eq!(run.activity.last().unwrap(), "Changed src/a.rs");
    consume_event(
        &mut run,
        r#"{"type":"item.completed","item":{"type":"file_change","status":"failed","changes":[{"path":"src/a.rs"}]}}"#,
    );
    assert_eq!(run.activity.last().unwrap(), "File change failed");
    let mut run = sample("opencode");
    consume_event(
        &mut run,
        r#"{"type":"tool_use","part":{"tool":"read","state":{"status":"running","input":{"filePath":"src/a.rs"}}}}"#,
    );
    assert_eq!(run.activity, ["Reading src/a.rs · running"]);
}

#[test]
fn active_summaries_keep_only_three_short_activity_previews() {
    let mut run = sample("claude");
    run.context_receipt.jev_preparation_result =
        Some(serde_json::json!({"answers":{"large":"private advice"}}));
    run.activity = vec![
        "old".into(),
        "Reading src/a.rs\nprivate full output".into(),
        "Editing src/a.rs".into(),
        "x".repeat(500),
    ];
    let summary = run.summary();
    assert!(summary.details_omitted);
    assert!(summary.context_receipt.jev_preparation_result.is_none());
    assert!(run.context_receipt.jev_preparation_result.is_some());
    assert_eq!(summary.activity.len(), 3);
    assert_eq!(summary.activity[0], "Reading src/a.rs");
    assert_eq!(summary.activity[2].len(), 240);
    assert_eq!(run.activity.len(), 4);
    run.status = RunStatus::Review;
    assert!(run.summary().activity.is_empty());
}

#[test]
fn antigravity_stream_keeps_attempt_usage_and_requires_a_terminal_result() {
    let mut run = sample("antigravity");
    let mut stream = antigravity::Stream::new(Some("conversation-1".into()));
    stream.consume(&mut run, r#"{"event":"init","conversation_id":"conversation-1","init":{"permission_mode":"request-review","model":"test-model"}}"#);
    let step = r#"{"event":"step_update","step_update":{"conversation_id":"conversation-1","step_index":8,"step_type":"agent_response","state":"DONE","text_delta":"Hello","usage":{"input_tokens":10,"output_tokens":7,"thinking_tokens":5,"cache_read_tokens":20}}}"#;
    stream.consume(&mut run, step);
    stream.consume(&mut run, step);
    assert_eq!(
        (run.usage.input, run.usage.output, run.usage.cache_read),
        (30, 7, 20)
    );
    assert!(run.result.is_empty());
    let tool = r#"{"event":"step_update","step_update":{"conversation_id":"conversation-1","step_index":9,"step_type":"tool","tool_name":"view_file","state":"ACTIVE"}}"#;
    stream.consume(&mut run, tool);
    stream.consume(&mut run, &tool.replace("ACTIVE", "DONE"));
    assert_eq!(run.efficiency.tool_calls.get("view_file"), Some(&1));
    stream.consume(&mut run, r#"{"event":"result","result":{"conversation_id":"conversation-1","status":"SUCCESS","response":"Done","usage":{"input_tokens":1000,"output_tokens":200}}}"#);
    stream.finish(&mut run);
    assert!(run.error.is_none(), "{:?}", run.error);
    assert_eq!(run.result, "Done");
    assert_eq!(run.model.as_deref(), Some("test-model"));
    assert_eq!((run.usage.input, run.usage.output), (30, 7));
    assert_eq!(run.session_id.as_deref(), Some("conversation-1"));
}

#[test]
fn antigravity_rejects_incomplete_malformed_and_non_success_streams() {
    for tail in [
        "",
        "not-json",
        r#"{"event":"result","result":{"conversation_id":"conversation-1","status":"WAITING","response":"Need an answer"}}"#,
        r#"{"event":"result","result":{"conversation_id":"conversation-1","status":"SUCCESS","response":"  "}}"#,
        r#"{"event":"result","result":{"conversation_id":"another-session","status":"SUCCESS","response":"Done"}}"#,
        r#"{"event":"result","result":{"conversation_id":"conversation-1","response":"Done"}}"#,
    ] {
        let mut run = sample("antigravity");
        let mut stream = antigravity::Stream::default();
        stream.consume(
            &mut run,
            r#"{"event":"init","conversation_id":"conversation-1","init":{}}"#,
        );
        stream.consume(&mut run, tail);
        stream.finish(&mut run);
        assert!(run.error.is_some(), "Accepted {tail}");
    }
    let mut run = sample("antigravity");
    let mut stream = antigravity::Stream::default();
    stream.consume(
        &mut run,
        r#"{"event":"result","result":{"status":"ERROR","error":"authentication required"}}"#,
    );
    stream.finish(&mut run);
    assert!(run.error.unwrap().contains("authentication required"));
}

#[test]
fn antigravity_permissions_and_interactive_questions_cannot_be_successful() {
    for tool in [
        r#"{"tool_name":"run_command","tool_info":{"error":{"message":"Permission denied for command(test)"}}}"#,
        r#"{"tool_name":"ask_question"}"#,
    ] {
        let mut run = sample("antigravity");
        let mut stream = antigravity::Stream::default();
        stream.consume(
            &mut run,
            r#"{"event":"init","conversation_id":"conversation-1","init":{}}"#,
        );
        let mut step: Value = serde_json::from_str(tool).unwrap();
        step["conversation_id"] = "conversation-1".into();
        step["step_index"] = 1.into();
        step["step_type"] = "tool".into();
        step["state"] = "ERROR".into();
        stream.consume(
            &mut run,
            &serde_json::json!({"event":"step_update","step_update":step}).to_string(),
        );
        stream.consume(&mut run, r#"{"event":"result","result":{"conversation_id":"conversation-1","status":"SUCCESS","response":"Done"}}"#);
        assert!(run.error.is_some());
    }
    assert!(antigravity::permission_denied(
        "Tool requires approval in headless mode"
    ));
    assert!(!antigravity::permission_denied(
        "CLI permission mode: request-review"
    ));
}

#[test]
fn grok_approves_every_tool_outside_plan_sessions() {
    assert_eq!(
        super::runtime::grok_permission_mode(false),
        "bypassPermissions"
    );
    assert_eq!(super::runtime::grok_permission_mode(true), "acceptEdits");
}

#[test]
fn antigravity_uses_literal_stdin_and_explicit_workspace() {
    let mut cmd = Command::new("agy");
    antigravity::configure(&mut cmd, "C:/a workspace", Some("conversation-1"), false);
    let args: Vec<_> = cmd
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    assert!(args
        .windows(2)
        .any(|pair| pair == ["--add-dir", "C:/a workspace"]));
    assert!(args
        .windows(2)
        .any(|pair| pair == ["--conversation", "conversation-1"]));
    assert!(!args
        .iter()
        .any(|arg| arg == "--dangerously-skip-permissions"
            || arg == "--mode"
            || arg == "--continue"
            || arg == "--print"));
    let mut cmd = Command::new("agy");
    antigravity::configure(&mut cmd, "C:/a workspace", Some("conversation-1"), true);
    let unattended: Vec<_> = cmd
        .get_args()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    assert_eq!(
        unattended
            .iter()
            .filter(|arg| *arg == "--dangerously-skip-permissions")
            .count(),
        1
    );
    assert_eq!(
        unattended
            .iter()
            .filter(|arg| *arg != "--dangerously-skip-permissions")
            .collect::<Vec<_>>(),
        args.iter().collect::<Vec<_>>()
    );
    let input = antigravity::input("/logout\n\"quoted\" $HOME", "C:/a workspace");
    assert_eq!(input.lines().count(), 1);
    let value: Value = serde_json::from_str(&input).unwrap();
    assert_eq!(value["event"], "user");
    assert!(value["message"]["content"]
        .as_str()
        .unwrap()
        .contains("/logout\n\"quoted\" $HOME"));
}

#[test]
fn antigravity_rejects_missing_accounts_and_does_not_invent_resumed_usage() {
    let root = std::env::temp_dir().join(format!("jackalope-agy-account-{}", uuid::Uuid::new_v4()));
    assert!(
        crate::commands::agent_profiles::bind_account(&root, "antigravity", Some("work")).is_err()
    );
    let mut run = sample("antigravity");
    let mut stream = antigravity::Stream::new(Some("conversation-1".into()));
    stream.consume(
        &mut run,
        r#"{"event":"init","conversation_id":"conversation-1","init":{}}"#,
    );
    stream.consume(&mut run, r#"{"event":"result","result":{"conversation_id":"conversation-1","status":"SUCCESS","response":"Done","usage":{"input_tokens":1000,"output_tokens":200}}}"#);
    assert!(!run.usage.reported);
}

#[test]
#[ignore = "Runs a paid or free installed agent in a disposable repository; set JACKALOPE_AGENT_TRIAL"]
fn installed_agent_lifecycle_trial() {
    let agent = std::env::var("JACKALOPE_AGENT_TRIAL").expect("Choose the agent explicitly");
    if agent == "opencode" {
        if let Some(directory) = std::env::var_os("JACKALOPE_RUNTIME_TRIAL_DIR") {
            let directory = PathBuf::from(directory);
            assert!(directory.is_absolute());
            crate::commands::managed_runtime::initialize(directory.clone());
            assert!(super::executable("opencode")
                .unwrap()
                .starts_with(directory));
        }
    }
    agent_lifecycle_trial(&agent, None);
}

/// A disposable repository with one fixture commit, for trials that run installed agents.
pub(super) fn trial_repository(root: &Path) -> PathBuf {
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let repo_text = repo.to_string_lossy().to_string();
    for args in [
        vec!["init", "-b", "main"],
        vec!["config", "core.autocrlf", "false"],
        vec!["config", "user.name", "Jackalope fixture"],
        vec!["config", "user.email", "fixture@example.invalid"],
    ] {
        git(&repo_text, &args).unwrap();
    }
    std::fs::write(
        repo.join("README.md"),
        "Disposable agent acceptance fixture.\n",
    )
    .unwrap();
    git(&repo_text, &["add", "README.md"]).unwrap();
    git(
        &repo_text,
        &[
            "-c",
            "commit.gpgsign=false",
            "commit",
            "-m",
            "Fixture baseline",
        ],
    )
    .unwrap();
    repo
}

/// A new isolated task for a trial, with no MCP connections.
pub(super) fn trial_request(
    repo: &Path,
    agent: &str,
    model: Option<String>,
    prompt: &str,
) -> RunRequest {
    RunRequest {
        retry_of: None,
        handoff_focus: None,
        reasoning_effort: None,
        continues: None,
        live_session_id: None,
        effort: None,
        codex_speed: None,
        dependency_snapshot: Default::default(),
        id: uuid::Uuid::new_v4().to_string(),
        project_id: uuid::Uuid::new_v4().to_string(),
        project_name: "Agent acceptance fixture".into(),
        project_path: repo.to_string_lossy().into_owned(),
        agent: agent.into(),
        agent_profile_id: None,
        verify_command: None,
        target_branch: Some("main".into()),
        account_binding: None,
        model,
        prompt: prompt.into(),
        isolated: true,
        workspace_mode: None,
        previous_run_id: None,
        connection_ids: Some(vec![]),
        delivery: Vec::new(),
        coordination: None,
        prepare_command: None,
        setup_files: Vec::new(),
        auto_verify: false,
        non_code: false,
        monitor_change: None,
        context_selection: Default::default(),
        context_receipt: Default::default(),
    }
}

/// Waits for an attempt to finish. One still active after `limit` is stopped and `None`.
pub(super) fn trial_settled(runtime: &TaskRuntime, id: &str, limit: Duration) -> Option<TaskRun> {
    let deadline = std::time::Instant::now() + limit;
    loop {
        let run = runtime.inner.lock().unwrap().runs[id].clone();
        if !run.status.is_active() {
            return Some(run);
        }
        if std::time::Instant::now() > deadline {
            let _ = runtime.stop(id);
            return None;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

pub(super) fn agent_lifecycle_trial(agent: &str, executable: Option<&Path>) -> PathBuf {
    assert!(crate::commands::agents::is_builtin(agent));
    let root = std::env::temp_dir().join(format!("jackalope-agent-trial-{}", uuid::Uuid::new_v4()));
    let repo = trial_repository(&root);
    let history = root.join("history");
    let runtime = TaskRuntime::new(history.clone()).unwrap();
    let selected_agent = if let Some(executable) = executable {
        let mut policy = super::super::agent_policy::AgentPolicy::default();
        policy
            .custom_agents
            .push(super::super::agent_policy::CustomAgent {
                id: "lifecycle-fixture".into(),
                name: "Lifecycle fixture".into(),
                command: executable.to_string_lossy().into_owned(),
                adapter: Some(agent.into()),
                args: Vec::new(),
            });
        std::fs::create_dir_all(runtime.policy_path().parent().unwrap()).unwrap();
        std::fs::write(runtime.policy_path(), serde_json::to_vec(&policy).unwrap()).unwrap();
        "lifecycle-fixture"
    } else {
        agent
    };
    let model = executable
        .is_none()
        .then(|| std::env::var("JACKALOPE_AGENT_MODEL").ok())
        .flatten();
    let mut request = trial_request(
        &repo,
        selected_agent,
        model,
        "Create a file named receipt.txt containing exactly JACKALOPE_NATIVE_OK. Do not run shell commands or use network tools. Remember the phrase copper-rabbit-731 for our next turn; do not write that phrase to a file. Finish with a short confirmation.",
    );
    let workflow_trial = std::env::var_os("JACKALOPE_WORKFLOW_TRIAL").is_some();
    if executable.is_some() {
        request.auto_verify = true;
        request.verify_command = Some("node -e \"require('node:assert/strict').equal(require('node:fs').readFileSync('receipt.txt','utf8').trim(),'JACKALOPE_NATIVE_OK')\"".into());
    }
    if workflow_trial {
        let workflow = runtime
            .knowledge
            .save(crate::commands::knowledge::KnowledgeEntry {
                automatic: None,
                dismissed: false,
                id: uuid::Uuid::new_v4().to_string(),
                project_id: request.project_id.clone(),
                project_path: request.project_path.clone(),
                kind: crate::commands::knowledge::KnowledgeKind::Workflow,
                title: "Native acceptance workflow".into(),
                content: "Follow the task's exact instructions. Each step pauses for human review."
                    .into(),
                keywords: vec![],
                enabled: true,
                stale: None,
                enforced: None,
                tool_rule: None,
                source_run_id: None,
                source_head: None,
                revision: 0,
                updated_at: String::new(),
                process: crate::commands::outcomes::ProcessTemplate {
                    inputs: vec!["Receipt name".into()],
                    steps: vec![
                        "Create receipt.txt and remember the phrase, as specified in the task"
                            .into(),
                        "Recall the remembered phrase without using tools".into(),
                    ],
                    outcomes: vec!["receipt.txt retains exactly JACKALOPE_NATIVE_OK".into()],
                },
            })
            .unwrap();
        request.context_selection.workflow_id = Some(workflow.id);
        request
            .context_selection
            .input_values
            .insert("Receipt name".into(), "receipt.txt".into());
    }
    let settled = |runtime: &TaskRuntime, id: &str| {
        trial_settled(runtime, id, Duration::from_secs(180)).unwrap_or_else(|| {
            panic!(
                "Agent trial timed out; retained fixture history at {}",
                runtime.directory.display()
            )
        })
    };
    runtime.start(request.clone()).unwrap();
    let first = settled(&runtime, &request.id);
    assert_eq!(
        first.status,
        RunStatus::Review,
        "{:?}; fixture {}",
        first.error,
        root.display()
    );
    assert_eq!(
        std::fs::read_to_string(Path::new(&first.workspace).join("receipt.txt"))
            .unwrap()
            .trim(),
        "JACKALOPE_NATIVE_OK"
    );
    assert!(!repo.join("receipt.txt").exists());
    assert!(first.session_id.is_some());
    assert!(first.usage.reported);
    if executable.is_some() {
        assert!(first
            .verification
            .as_ref()
            .is_some_and(|check| check.result.success));
    }
    let mut next = request.clone();
    next.id = uuid::Uuid::new_v4().to_string();
    next.previous_run_id = Some(first.id.clone());
    next.prompt = "Reply with only the phrase I asked you to remember in the previous turn. Do not use tools.".into();
    if workflow_trial {
        assert_eq!(first.contract.step, 0);
        assert_eq!(first.contract.requirements.len(), 3);
        next.context_selection.advance_workflow = true;
        assert!(runtime
            .start(next.clone())
            .unwrap_err()
            .contains("Accept current evidence"));
        let directory = runtime.integration_directory();
        std::fs::create_dir_all(&directory).unwrap();
        let tree = crate::commands::integration::workspace_tree(&first, &directory).unwrap();
        crate::commands::outcomes::record(
            &runtime,
            crate::commands::outcomes::OutcomeReview {
                run_id: first.id.clone(),
                requirement_id: first.contract.requirements[0].id.clone(),
                expected_tree: tree,
                accepted: true,
                evidence: "manual".into(),
                note: "Native trial read the receipt and verified its exact contents.".into(),
            },
        )
        .unwrap();
    }
    runtime.start(next.clone()).unwrap();
    let second = settled(&runtime, &next.id);
    assert_eq!(second.status, RunStatus::Review, "{:?}", second.error);
    assert!(
        second.result.contains("copper-rabbit-731"),
        "Continuation did not retain context"
    );
    assert_eq!(first.session_id, second.session_id);
    assert_eq!(
        first.account_binding.as_ref().unwrap().directory,
        second.account_binding.as_ref().unwrap().directory
    );
    if workflow_trial {
        assert_eq!(second.contract.step, 1);
        assert!(
            second.contract.requirements[0]
                .receipt
                .as_ref()
                .unwrap()
                .accepted
        );
        assert!(second.contract.requirements[1].receipt.is_none());
        let directory = runtime.integration_directory();
        let tree = crate::commands::integration::workspace_tree(&second, &directory).unwrap();
        for requirement in second.contract.requirements.iter().skip(1) {
            crate::commands::outcomes::record(
                &runtime,
                crate::commands::outcomes::OutcomeReview {
                    run_id: second.id.clone(),
                    requirement_id: requirement.id.clone(),
                    expected_tree: tree.clone(),
                    accepted: true,
                    evidence: "manual".into(),
                    note: "Native trial verified recalled phrase and preserved receipt contents."
                        .into(),
                },
            )
            .unwrap();
        }
        runtime.inner.lock().unwrap().runs[&second.id]
            .contract
            .require_accepted(&tree)
            .unwrap();
        println!("Workflow acceptance retained at {}", root.display());
    }
    let mut stop = request;
    stop.id = uuid::Uuid::new_v4().to_string();
    stop.isolated = false;
    stop.prompt = "Explain the tradeoffs of breadth-first and depth-first search in detail. Do not use tools.".into();
    runtime.start(stop.clone()).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    while !runtime
        .inner
        .lock()
        .unwrap()
        .processes
        .contains_key(&stop.id)
    {
        assert!(std::time::Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(50));
    }
    runtime.stop(&stop.id).unwrap();
    assert_eq!(settled(&runtime, &stop.id).status, RunStatus::Stopped);
    std::thread::sleep(Duration::from_millis(300));
    drop(runtime);
    let restored = TaskRuntime::new(history).unwrap();
    assert_eq!(
        restored.inner.lock().unwrap().runs[&second.id].result,
        second.result
    );
    let source = if executable.is_some() {
        "fixture protocol for"
    } else {
        "installed"
    };
    println!("Verified {source} {agent}: isolated edit, reported usage, continuation, account binding, cancellation, restart. Fixture: {}", root.display());
    root
}

#[test]
fn a_retry_repeats_the_task_and_reuses_a_clean_or_quota_stopped_worktree() {
    let root = std::env::temp_dir().join(format!("jackalope-retry-{}", uuid::Uuid::new_v4()));
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let repo_path = repo.to_string_lossy().into_owned();
    git(&repo_path, &["init", "--initial-branch=main"]).unwrap();
    git(&repo_path, &["config", "user.email", "fixture@localhost"]).unwrap();
    git(&repo_path, &["config", "user.name", "Fixture"]).unwrap();
    std::fs::write(repo.join("README.md"), "fixture").unwrap();
    git(&repo_path, &["add", "README.md"]).unwrap();
    git(
        &repo_path,
        &["-c", "commit.gpgsign=false", "commit", "-m", "Baseline"],
    )
    .unwrap();
    let worktree = root.join("worktree");
    let worktree_path = worktree.to_string_lossy().into_owned();
    git(
        &repo_path,
        &["worktree", "add", "-b", "attempt", &worktree_path],
    )
    .unwrap();

    let runtime = TaskRuntime::new(root.join("history")).unwrap();
    let mut failed = sample("codex");
    failed.status = RunStatus::Failed;
    failed.project_path = repo_path.clone();
    failed.workspace = worktree_path.clone();
    failed.branch = "attempt".into();
    failed.base_head = git(&repo_path, &["rev-parse", "HEAD"]).unwrap();
    failed.target_branch = Some("main".into());
    failed.prepare_command = Some("pnpm install --frozen-lockfile".into());
    failed.verify_command = Some("pnpm verify".into());
    failed.auto_verify = true;
    failed.error = Some("setup stalled".into());
    let failed_id = failed.id.clone();
    runtime
        .inner
        .lock()
        .unwrap()
        .runs
        .insert(failed_id.clone(), failed.clone());

    let request = runtime.retry_request(&failed_id).unwrap();
    assert_eq!(request.retry_of.as_deref(), Some(failed_id.as_str()));
    assert!(
        request.previous_run_id.is_none(),
        "a retry starts a fresh agent session rather than resuming a dead one"
    );
    assert_ne!(request.id, failed_id);
    assert_eq!(request.prompt, failed.prompt);
    assert_eq!(request.agent, failed.agent);
    assert_eq!(request.prepare_command, failed.prepare_command);
    assert_eq!(request.verify_command, failed.verify_command);
    assert_eq!(request.target_branch.as_deref(), Some("main"));
    assert!(request.auto_verify);
    assert!(
        request.isolated,
        "an attempt that ran in a worktree retries in one"
    );

    // A clean worktree carries its prepared dependencies into the retry.
    let reused = runtime.reusable_workspace(&failed_id).unwrap();
    assert_eq!(reused.0, worktree_path);
    assert_eq!(reused.1, "attempt");
    assert_eq!(reused.2, failed.base_head);

    assert!(!reused.3, "a clean worktree carries no progress");

    // Uncommitted agent work is never inherited, unless a quota stop interrupted it.
    std::fs::write(worktree.join("half-done.txt"), "partial").unwrap();
    assert!(
        runtime.reusable_workspace(&failed_id).is_none(),
        "a dirty worktree must force a fresh one"
    );
    runtime.update(&failed_id, |run| {
        run.quota_failure = Some(super::routing::QuotaFailure {
            model_only: false,
            message: "usage limit reached".into(),
            ..Default::default()
        })
    });
    assert!(runtime.reusable_workspace(&failed_id).unwrap().3);
    runtime.update(&failed_id, |run| run.quota_failure = None);
    std::fs::remove_file(worktree.join("half-done.txt")).unwrap();
    assert!(runtime.reusable_workspace(&failed_id).is_some());

    // A running attempt is neither retryable nor a source of a reusable workspace.
    runtime.update(&failed_id, |run| run.status = RunStatus::Running);
    assert!(runtime.retry_request(&failed_id).is_err());
    assert!(runtime.reusable_workspace(&failed_id).is_none());
    runtime.update(&failed_id, |run| run.status = RunStatus::Failed);

    // Nor is a workspace a later attempt already owns.
    let mut newer = sample("codex");
    newer.id = uuid::Uuid::new_v4().to_string();
    newer.task_id = failed.task_id.clone();
    newer.status = RunStatus::Running;
    newer.workspace = worktree_path.clone();
    runtime
        .inner
        .lock()
        .unwrap()
        .runs
        .insert(newer.id.clone(), newer);
    assert!(runtime.reusable_workspace(&failed_id).is_none());

    // Preparation failures explain the interruption rather than blaming the command.
    let stalled = crate::commands::process_control::CommandResult {
        exit_code: None,
        success: false,
        timed_out: false,
        stalled: true,
        stdout: String::new(),
        stderr: String::new(),
        truncated: false,
        duration_ms: 310_000,
    };
    let message = super::runtime::preparation_failure(&PreparationRecord::from_result(
        "pnpm install --frozen-lockfile",
        2,
        &stalled,
    ));
    assert!(message.contains("pnpm install --frozen-lockfile"));
    assert!(message.contains("no output"));
    assert!(message.contains("Tried 2 times"));

    git(
        &repo_path,
        &["worktree", "remove", "--force", &worktree_path],
    )
    .unwrap();
    drop(runtime);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn saved_user_answers_are_scoped_idempotent_and_not_overwritten_by_a_timeout() {
    let folder = std::env::temp_dir().join(format!("jackalope-answer-{}", uuid::Uuid::new_v4()));
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    let run = sample("codex");
    runtime
        .inner
        .lock()
        .unwrap()
        .runs
        .insert(run.id.clone(), run.clone());
    let prompt = super::super::harness::PendingUserPrompt {
        id: "question-1".into(),
        run_id: run.id.clone(),
        question: "Choose".into(),
        input_type: "choice".into(),
        options: vec!["A".into(), "B".into()],
        default_value: None,
        status: "pending".into(),
        answer: None,
        created_at: Utc::now().to_rfc3339(),
        answered_at: None,
        presentation: Default::default(),
        autonomy: Default::default(),
    };
    runtime.record_prompt(&prompt);
    assert!(runtime
        .respond_prompt("another-attempt", &prompt.id, "A")
        .is_err());
    assert!(runtime.respond_prompt(&run.id, &prompt.id, "A").unwrap());
    assert!(runtime.respond_prompt(&run.id, &prompt.id, "B").is_err());
    runtime.record_prompt(&prompt);
    let stored: TaskRun =
        serde_json::from_slice(&std::fs::read(folder.join(format!("{}.json", run.id))).unwrap())
            .unwrap();
    assert_eq!(stored.prompts[0].answer.as_deref(), Some("A"));
    assert_eq!(stored.prompts[0].status, "answered");
    drop(runtime);
    let _ = std::fs::remove_dir_all(folder);
}

#[test]
fn child_usage_is_deduplicated_without_overwriting_parent_result_or_totals() {
    let mut run = sample("claude");
    run.result = "Parent result".into();
    run.model = Some("parent-model".into());
    let event = r#"{"type":"assistant","parent_tool_use_id":"child-1","message":{"id":"message-1","model":"child-model","usage":{"input_tokens":10,"cache_read_input_tokens":5,"output_tokens":3}}}"#;
    consume_event(&mut run, event);
    consume_event(&mut run, event);
    consume_event(
        &mut run,
        r#"{"type":"result","parent_tool_use_id":"child-1","result":"Child result","usage":{"input_tokens":10,"output_tokens":3}}"#,
    );
    assert_eq!(run.usage_observations.len(), 1);
    assert_eq!(run.usage_observations[0].input, 15);
    assert_eq!(run.result, "Parent result");
    assert_eq!(run.model.as_deref(), Some("parent-model"));
    assert!(!run.usage.reported);
}

#[test]
fn final_usage_replaces_replayed_totals_and_cache_is_counted_once() {
    let mut codex = sample("codex");
    let event = r#"{"type":"turn.completed","usage":{"input_tokens":120,"cached_input_tokens":80,"output_tokens":15}}"#;
    consume_event(&mut codex, event);
    consume_event(&mut codex, event);
    assert_eq!(codex.usage.input + codex.usage.output, 135);
    assert_eq!(codex.usage.cache_read, 80);
    for agent in ["claude", "grok"] {
        let mut run = sample(agent);
        let event = r#"{"type":"result","result":"Done","usage":{"input_tokens":20,"cache_read_input_tokens":80,"cache_creation_input_tokens":20,"output_tokens":15},"total_cost_usd":0.012}"#;
        consume_event(&mut run, event);
        consume_event(&mut run, event);
        assert_eq!(run.usage.input + run.usage.output, 135);
        assert_eq!(run.usage.estimated_cost_usd, Some(0.012));
    }
}

const CLAUDE_CALLS: [&str; 4] = [
    r#"{"type":"assistant","message":{"id":"m1","usage":{"input_tokens":10,"cache_read_input_tokens":100,"cache_creation_input_tokens":20,"output_tokens":1}}}"#,
    // The same call again for its next content block, with its final output count.
    r#"{"type":"assistant","message":{"id":"m1","usage":{"input_tokens":10,"cache_read_input_tokens":100,"cache_creation_input_tokens":20,"output_tokens":7}}}"#,
    r#"{"type":"assistant","message":{"id":"m2","usage":{"input_tokens":5,"cache_read_input_tokens":130,"cache_creation_input_tokens":0,"output_tokens":3}}}"#,
    r#"{"type":"assistant","parent_tool_use_id":"child-1","message":{"id":"m3","usage":{"input_tokens":4,"cache_read_input_tokens":0,"cache_creation_input_tokens":6,"output_tokens":2}}}"#,
];

#[test]
fn an_attempt_ended_without_a_result_keeps_the_usage_it_observed_once() {
    for end in [
        TaskRun::mark_stopped as fn(&mut TaskRun),
        |run: &mut TaskRun| run.mark_failed("Agent exited".into()),
    ] {
        let mut run = sample("claude");
        for event in CLAUDE_CALLS {
            consume_event(&mut run, event);
        }
        assert!(!run.usage.reported);
        end(&mut run);
        end(&mut run);
        assert!(run.usage.reported);
        assert_eq!(run.usage.input, 130 + 135 + 10);
        assert_eq!(run.usage.output, 7 + 3 + 2);
        assert_eq!(run.usage.cache_read, 230);
        assert_eq!(run.usage.cache_write, 26);
        assert_eq!(run.usage.estimated_cost_usd, None);
        let notes = run
            .activity
            .iter()
            .filter(|line| line.contains("3 model calls observed"))
            .count();
        assert_eq!(notes, 1);
    }
}

#[test]
fn a_reported_result_wins_over_observed_calls() {
    let mut run = sample("claude");
    for event in CLAUDE_CALLS {
        consume_event(&mut run, event);
    }
    consume_event(
        &mut run,
        r#"{"type":"result","result":"Done","usage":{"input_tokens":15,"cache_read_input_tokens":230,"cache_creation_input_tokens":20,"output_tokens":10},"total_cost_usd":0.02}"#,
    );
    run.mark_failed("Checks failed".into());
    assert_eq!(run.usage.input, 265);
    assert_eq!(run.usage.output, 10);
    assert_eq!(run.usage.estimated_cost_usd, Some(0.02));
    assert!(!run.activity.iter().any(|line| line.contains("model call")));
}

#[test]
fn context_follows_the_latest_top_level_call_and_the_window_claude_reports() {
    let mut run = sample("claude");
    for event in CLAUDE_CALLS {
        consume_event(&mut run, event);
    }
    // The subagent's call (m3) does not fill the parent's context.
    assert_eq!(
        run.context,
        Some(ContextUsage {
            used: 135,
            window: None
        })
    );
    run.model = Some("claude-opus-5-5".into());
    consume_event(
        &mut run,
        r#"{"type":"result","result":"Done","usage":{"input_tokens":1,"output_tokens":1},"modelUsage":{"claude-haiku-5-5":{"contextWindow":100000},"claude-opus-5-5":{"contextWindow":200000}}}"#,
    );
    assert_eq!(run.context.as_ref().unwrap().window, Some(200_000));
    consume_event(&mut run, CLAUDE_CALLS[0]);
    assert_eq!(
        run.context,
        Some(ContextUsage {
            used: 130,
            window: Some(200_000)
        })
    );

    // Codex's exec stream reports totals only, so it reports no context.
    let mut codex = sample("codex");
    consume_event(
        &mut codex,
        r#"{"type":"turn.completed","usage":{"input_tokens":120,"cached_input_tokens":80,"output_tokens":15}}"#,
    );
    assert_eq!(codex.context, None);
    assert!(!serde_json::to_string(&codex)
        .unwrap()
        .contains("\"context\""));
}

/// Claude Code 2.1.282's result names models by their dated IDs and, on a resumed
/// session, also lists the models earlier turns used.
#[test]
fn the_context_window_comes_from_the_served_model_in_a_real_claude_result() {
    let mut run = sample("claude");
    for event in [
        r#"{"type":"system","subtype":"init","session_id":"s-1","model":"claude-haiku-4-5-20251001","permissionMode":"default"}"#,
        r#"{"type":"assistant","message":{"id":"m1","model":"claude-haiku-4-5-20251001","usage":{"input_tokens":8,"cache_read_input_tokens":26007,"cache_creation_input_tokens":4276,"output_tokens":37}}}"#,
        r#"{"type":"result","subtype":"success","is_error":false,"result":"OK","session_id":"s-1","usage":{"input_tokens":18,"cache_creation_input_tokens":16223,"cache_read_input_tokens":40067,"output_tokens":295},"modelUsage":{"claude-haiku-4-5-20251001":{"inputTokens":18,"outputTokens":295,"cacheReadInputTokens":40067,"cacheCreationInputTokens":16223,"costUSD":0.0379457,"contextWindow":200000,"maxOutputTokens":32000},"claude-sonnet-5":{"inputTokens":8,"outputTokens":1119,"contextWindow":1000000,"maxOutputTokens":64000}}}"#,
    ] {
        consume_event(&mut run, event);
    }
    assert_eq!(
        run.context,
        Some(ContextUsage {
            used: 30_291,
            window: Some(200_000)
        })
    );
}

#[test]
fn an_unattributed_context_window_is_kept_only_when_every_model_agrees() {
    let mut run = sample("claude");
    consume_event(&mut run, CLAUDE_CALLS[2]);
    consume_event(
        &mut run,
        r#"{"type":"result","result":"Done","modelUsage":{"a":{"contextWindow":100000},"b":{"contextWindow":200000}}}"#,
    );
    assert_eq!(run.context.as_ref().unwrap().window, None);
    consume_event(
        &mut run,
        r#"{"type":"result","result":"Done","modelUsage":{"a":{"contextWindow":100000}}}"#,
    );
    assert_eq!(run.context.as_ref().unwrap().window, Some(100_000));
}

#[test]
fn an_attempt_interrupted_by_closing_keeps_its_observed_usage_after_reload() {
    let folder = std::env::temp_dir().join(format!("jackalope-usage-{}", uuid::Uuid::new_v4()));
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    let mut run = sample("claude");
    for event in CLAUDE_CALLS {
        consume_event(&mut run, event);
    }
    runtime.save(&run).unwrap();
    drop(runtime);
    let loaded = TaskRuntime::new(folder.clone()).unwrap();
    let restored = loaded.inner.lock().unwrap().runs[&run.id].clone();
    drop(loaded);
    std::fs::remove_dir_all(folder).unwrap();
    assert_eq!(restored.status, RunStatus::Interrupted);
    assert!(restored.usage.reported);
    assert_eq!(restored.usage.input + restored.usage.output, 287);
    assert_eq!(restored.usage.cache_read, 230);
}

#[test]
fn claude_result_with_error_extracts_message_and_never_serializes_null() {
    let mut run = sample("claude");
    consume_event(
        &mut run,
        r#"{"type":"result","is_error":true,"result":"You've hit your limit · resets 10pm","errors":null}"#,
    );
    assert_eq!(
        run.error.as_deref(),
        Some("You've hit your limit · resets 10pm")
    );
    assert!(run.quota_failure.is_some());

    let mut run_array = sample("claude");
    consume_event(
        &mut run_array,
        r#"{"type":"result","is_error":true,"result":"","errors":["Usage limit reached"]}"#,
    );
    assert_eq!(run_array.error.as_deref(), Some("Usage limit reached"));
    assert!(run_array.quota_failure.is_some());

    let mut run_empty = sample("claude");
    consume_event(
        &mut run_empty,
        r#"{"type":"result","is_error":true,"result":""}"#,
    );
    assert_eq!(
        run_empty.error.as_deref(),
        Some("Claude reported an error.")
    );
}

#[test]
fn custom_adapter_decodes_events_without_losing_agent_identity() {
    let mut run = sample("custom-codex");
    consume_adapter_event(
        &mut run,
        r#"{"type":"item.completed","item":{"type":"agent_message","text":"Completed"}}"#,
        "codex",
    );
    assert_eq!(run.result, "Completed");
    assert_eq!(run.agent, "custom-codex");
}

#[test]
#[cfg(windows)]
fn configured_default_agent_launches_with_allowed_model_and_records_output() {
    use super::super::agent_policy::{AgentPolicy, CustomAgent, RunnerOptions};
    let folder =
        std::env::temp_dir().join(format!("jackalope-policy-run-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&folder).unwrap();
    let root = folder.to_str().unwrap();
    git(root, &["init", "-b", "master"]).unwrap();
    git(
        root,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "Fixture",
        ],
    )
    .unwrap();
    let executable = folder.join("fixture.cmd");
    std::fs::write(
        folder.join("capture.cjs"),
        r#"
const fs = require('node:fs');
let prompt = '';
process.stdin.setEncoding('utf8');
process.stdin.on('data', chunk => prompt += chunk);
process.stdin.on('end', () => {
  fs.writeFileSync('input.txt', prompt);
  fs.writeFileSync('args.txt', process.argv.slice(2).join(' '));
  console.log(JSON.stringify({type: 'thread.started', thread_id: 'fixture-session'}));
  console.log(JSON.stringify({type: 'item.completed', item: {type: 'agent_message', text: 'Fixture complete'}}));
});
"#,
    )
    .unwrap();
    std::fs::write(&executable, "@echo off\r\nnode \"%~dp0capture.cjs\" %*\r\n").unwrap();
    let runtime = TaskRuntime::new(folder.join("history")).unwrap();
    let mut policy = AgentPolicy::default();
    policy.default_meta_agent = "custom-fixture".into();
    policy.custom_agents.push(CustomAgent {
        id: "custom-fixture".into(),
        name: "Fixture".into(),
        command: executable.to_string_lossy().into(),
        adapter: Some("codex".into()),
        args: Vec::new(),
    });
    policy.runner_options.insert(
        "custom-fixture".into(),
        RunnerOptions {
            models: vec!["test-model".into()],
            restrict_models: true,
            ..Default::default()
        },
    );
    std::fs::create_dir_all(runtime.policy_path().parent().unwrap()).unwrap();
    std::fs::write(runtime.policy_path(), serde_json::to_vec(&policy).unwrap()).unwrap();
    let request = RunRequest {
        retry_of: None,
        handoff_focus: None,
        reasoning_effort: None,
        continues: None,
        live_session_id: None,
        effort: None,
        codex_speed: None,
        dependency_snapshot: Default::default(),
        monitor_change: None,
        context_selection: Default::default(),
        context_receipt: Default::default(),
        id: "fixture-run-123".into(),
        project_id: "fixture".into(),
        project_name: "Fixture".into(),
        project_path: root.into(),
        agent: "default".into(),
        agent_profile_id: None,
        verify_command: None,
        prepare_command: None,
        setup_files: Vec::new(),
        auto_verify: false,
        non_code: false,
        target_branch: None,
        account_binding: None,
        model: None,
        prompt: "Fixture only".into(),
        isolated: false,
        workspace_mode: None,
        previous_run_id: None,
        delivery: Vec::new(),
        coordination: None,
        connection_ids: None,
    };
    runtime.start(request.clone()).unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let run = runtime.integration_runs().unwrap().pop().unwrap();
        if !run.status.is_running() {
            assert_eq!(run.status, RunStatus::Review, "{:?}", run.error);
            assert_eq!(run.agent, "custom-fixture");
            assert_eq!(run.model.as_deref(), Some("test-model"));
            assert_eq!(run.result, "Fixture complete");
            break;
        }
        if std::time::Instant::now() > deadline {
            runtime.stop_all();
            panic!("Fixture did not exit");
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(std::fs::read_to_string(folder.join("args.txt"))
        .unwrap()
        .contains("--model test-model"));
    // The invariant contract travels as developer instructions through the .cmd shim, and
    // the delivered prompt ends with the task itself.
    let args = std::fs::read_to_string(folder.join("args.txt")).unwrap();
    assert!(args.contains(&format!(
        "developer_instructions={}",
        serde_json::to_string(super::prompt::lean_preamble().trim_end()).unwrap()
    )));
    let delivered = std::fs::read_to_string(folder.join("input.txt")).unwrap();
    assert!(!delivered.contains("Jackalope task context:"));
    assert!(!delivered.contains("delegate only permitted independent work"));
    assert!(!delivered.contains("Separate required outcomes"));
    assert!(delivered.trim_end().ends_with("Fixture only"));
    policy.enabled_agents.insert("custom-fixture".into(), false);
    std::fs::write(runtime.policy_path(), serde_json::to_vec(&policy).unwrap()).unwrap();
    let mut blocked = request;
    blocked.id = "fixture-run-456".into();
    assert!(runtime.start(blocked).unwrap_err().contains("disabled"));
    drop(runtime);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
#[cfg(windows)]
fn claude_receives_the_contract_as_system_instructions_through_a_cmd_shim() {
    use super::super::agent_policy::{AgentPolicy, CustomAgent};
    let folder =
        std::env::temp_dir().join(format!("jackalope-claude-run-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&folder).unwrap();
    let root = folder.to_str().unwrap();
    git(root, &["init", "-b", "master"]).unwrap();
    git(
        root,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
            "commit",
            "--allow-empty",
            "-m",
            "Fixture",
        ],
    )
    .unwrap();
    std::fs::write(
        folder.join("capture.cjs"),
        r#"
const fs = require('node:fs');
let prompt = '';
process.stdin.setEncoding('utf8');
process.stdin.on('data', chunk => prompt += chunk);
process.stdin.on('end', () => {
  fs.writeFileSync('input.txt', prompt);
  fs.writeFileSync('args.json', JSON.stringify(process.argv.slice(2)));
  console.log(JSON.stringify({type: 'system', subtype: 'init', session_id: 'fixture-session'}));
  console.log(JSON.stringify({type: 'result', result: 'Fixture complete', session_id: 'fixture-session'}));
});
"#,
    )
    .unwrap();
    // npm installs Claude Code behind a .cmd shim, which re-parses arguments through cmd.exe.
    let executable = folder.join("claude-fixture.cmd");
    std::fs::write(&executable, "@echo off\r\nnode \"%~dp0capture.cjs\" %*\r\n").unwrap();
    let runtime = TaskRuntime::new(folder.join("history")).unwrap();
    let mut policy = AgentPolicy::default();
    policy.default_meta_agent = "claude-fixture".into();
    policy.custom_agents.push(CustomAgent {
        id: "claude-fixture".into(),
        name: "Claude fixture".into(),
        command: executable.to_string_lossy().into(),
        adapter: Some("claude".into()),
        args: Vec::new(),
    });
    std::fs::create_dir_all(runtime.policy_path().parent().unwrap()).unwrap();
    std::fs::write(runtime.policy_path(), serde_json::to_vec(&policy).unwrap()).unwrap();
    // The fixture answers one prompt and exits, as a one-shot launch expects.
    super::claude_session::set_test_settings("fixture", Default::default());
    runtime
        .start(RunRequest {
            retry_of: None,
            handoff_focus: None,
            reasoning_effort: None,
            continues: None,
            live_session_id: None,
            effort: None,
            codex_speed: None,
            dependency_snapshot: Default::default(),
            monitor_change: None,
            context_selection: Default::default(),
            context_receipt: Default::default(),
            id: "claude-fixture-run".into(),
            project_id: "fixture".into(),
            project_name: "Fixture".into(),
            project_path: root.into(),
            agent: "default".into(),
            agent_profile_id: None,
            verify_command: None,
            prepare_command: None,
            setup_files: Vec::new(),
            auto_verify: false,
            non_code: false,
            target_branch: None,
            account_binding: None,
            model: None,
            prompt: "Fixture only".into(),
            isolated: false,
            workspace_mode: None,
            previous_run_id: None,
            delivery: Vec::new(),
            coordination: None,
            connection_ids: None,
        })
        .unwrap();
    let deadline = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let run = runtime.integration_runs().unwrap().pop().unwrap();
        if !run.status.is_running() {
            assert_eq!(run.status, RunStatus::Review, "{:?}", run.error);
            assert_eq!(run.result, "Fixture complete");
            break;
        }
        if std::time::Instant::now() > deadline {
            runtime.stop_all();
            panic!("Fixture did not exit");
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    let args: Vec<String> =
        serde_json::from_slice(&std::fs::read(folder.join("args.json")).unwrap()).unwrap();
    let flag = args
        .iter()
        .position(|arg| arg == "--append-system-prompt")
        .expect("system instructions flag");
    assert_eq!(args[flag + 1], super::prompt::lean_preamble().trim_end());
    // Claude Code's own question tool has nobody to answer it here.
    assert!(args
        .windows(2)
        .any(|pair| pair == ["--disallowedTools", "AskUserQuestion"]));
    let delivered = std::fs::read_to_string(folder.join("input.txt")).unwrap();
    assert!(!delivered.contains("Jackalope task context:"));
    assert!(delivered.trim_end().ends_with("Fixture only"));
    drop(runtime);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn missing_measurements_remain_unknown_and_failures_remain_failures() {
    let mut run = sample("claude");
    consume_event(
        &mut run,
        r#"{"type":"result","is_error":true,"errors":["Not signed in"]}"#,
    );
    assert!(!run.usage.reported);
    assert!(run.error.unwrap().contains("Not signed in"));
    assert!(run.result.is_empty());
}

#[test]
fn session_and_unicode_output_survive_journal_reload_without_rerunning() {
    let folder = std::env::temp_dir().join(format!(
        "jackalope-test-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap()
    ));
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    let mut run = sample("codex");
    consume_event(
        &mut run,
        r#"{"type":"thread.started","thread_id":"session-1"}"#,
    );
    consume_event(
        &mut run,
        r#"{"type":"item.completed","item":{"type":"agent_message","text":"🐇 café"}}"#,
    );
    runtime.save(&run).unwrap();
    drop(runtime);
    let loaded = TaskRuntime::new(folder.clone()).unwrap();
    let inner = loaded.inner.lock().unwrap();
    let restored = &inner.runs[&run.id];
    assert_eq!(restored.status, RunStatus::Interrupted);
    assert_eq!(restored.result, "🐇 café");
    assert_eq!(restored.session_id.as_deref(), Some("session-1"));
    assert!(inner.processes.is_empty());
    drop(inner);
    assert!(folder.starts_with(std::env::temp_dir()));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_released_interrupted_attempt_stays_stopped_with_its_session_after_reload() {
    let folder = std::env::temp_dir().join(format!("jackalope-release-{}", uuid::Uuid::new_v4()));
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    let mut run = sample("codex");
    consume_event(
        &mut run,
        r#"{"type":"thread.started","thread_id":"session-1"}"#,
    );
    runtime.save(&run).unwrap();
    drop(runtime);
    let loaded = TaskRuntime::new(folder.clone()).unwrap();
    let mut newer = sample("codex");
    newer.id = "newer-attempt".into();
    newer.task_id = run.task_id.clone();
    newer.status = RunStatus::Failed;
    newer.started_at = "2999-01-01T00:00:00Z".into();
    loaded
        .inner
        .lock()
        .unwrap()
        .runs
        .insert(newer.id.clone(), newer.clone());
    assert!(loaded
        .release_interrupted(&run.id)
        .unwrap_err()
        .contains("latest attempt"));
    loaded.inner.lock().unwrap().runs.remove(&newer.id);

    let released = loaded.release_interrupted(&run.id).unwrap();
    assert_eq!(released.status, RunStatus::Stopped);
    assert!(loaded
        .release_interrupted(&run.id)
        .unwrap_err()
        .contains("Only an interrupted attempt"));
    drop(loaded);
    let reloaded = TaskRuntime::new(folder.clone()).unwrap();
    let restored = reloaded.inner.lock().unwrap().runs[&run.id].clone();
    assert_eq!(restored.status, RunStatus::Stopped);
    assert_eq!(restored.session_id.as_deref(), Some("session-1"));
    assert!(reloaded.retry_request(&run.id).is_ok());
    drop(reloaded);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn journal_identifiers_cannot_escape_the_storage_directory() {
    for id in ["../../other", "a/bbbbbbb", "C:\\test-file", "short"] {
        assert!(!valid_id(id));
    }
    assert!(valid_id("f22457f4-32ca-421c-9782-075f244004a9"));
}

#[test]
fn failed_save_can_be_exported_and_retried_without_losing_the_latest_state() {
    let folder = std::env::temp_dir().join(format!("jackalope-retry-{}", uuid::Uuid::new_v4()));
    let directory = folder.join("history");
    let runtime = TaskRuntime::new(directory.clone()).unwrap();
    let mut run = sample("codex");
    run.status = RunStatus::Review;
    run.result = "last saved output".into();
    runtime.save(&run).unwrap();
    runtime
        .inner
        .lock()
        .unwrap()
        .runs
        .insert(run.id.clone(), run.clone());
    let path = directory.join(format!("{}.json", run.id));
    let prior = folder.join("prior.json");
    std::fs::rename(&path, &prior).unwrap();
    std::fs::create_dir(&path).unwrap();
    assert!(runtime
        .update_checked(&run.id, |r| r.result = "latest unsaved output".into())
        .is_err());
    assert!(runtime.ensure_history_saved().is_err());
    let exported = folder.join("recovery.json");
    runtime.export_recovery(&run.id, &exported).unwrap();
    let recovery: Value = serde_json::from_slice(&std::fs::read(&exported).unwrap()).unwrap();
    assert_eq!(recovery["task"]["result"], "latest unsaved output");
    assert_eq!(recovery["format"], "jackalope-task-recovery");
    assert!(
        runtime.ensure_history_saved().is_err(),
        "export must not claim the main record was saved"
    );
    assert!(runtime
        .export_recovery(&run.id, &directory.join("overwrite.json"))
        .is_err());
    let old: TaskRun = serde_json::from_slice(&std::fs::read(&prior).unwrap()).unwrap();
    assert_eq!(old.result, "last saved output");
    std::fs::remove_dir(&path).unwrap();
    std::fs::rename(&prior, &path).unwrap();
    runtime.update_checked(&run.id, |_| {}).unwrap();
    runtime.ensure_history_saved().unwrap();
    drop(runtime);
    let restarted = TaskRuntime::new(directory).unwrap();
    let saved = restarted.integration_runs().unwrap().pop().unwrap();
    assert_eq!(saved.result, "latest unsaved output");
    assert!(saved.persistence_error.is_none());
    assert_eq!(saved.status, RunStatus::Review);
    drop(restarted);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
#[cfg(windows)]
fn startup_keeps_readable_tasks_available_when_the_recovered_state_cannot_be_written() {
    let folder =
        std::env::temp_dir().join(format!("jackalope-startup-save-{}", uuid::Uuid::new_v4()));
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    let mut run = sample("codex");
    run.process_contained = true;
    runtime.save(&run).unwrap();
    drop(runtime);
    let path = folder.join(format!("{}.json", run.id));
    let original = std::fs::metadata(&path).unwrap().permissions();
    let mut readonly = original.clone();
    readonly.set_readonly(true);
    std::fs::set_permissions(&path, readonly).unwrap();
    let runtime = TaskRuntime::new(folder.clone())
        .expect("a failed checkpoint must not prevent reading other history");
    let recovered = runtime.integration_runs().unwrap().pop().unwrap();
    assert_eq!(recovered.status, RunStatus::Stopped);
    assert!(recovered.persistence_error.is_some());
    assert!(runtime.inner.lock().unwrap().processes.is_empty());
    let saved: TaskRun = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        saved.status,
        RunStatus::Running,
        "failed replacement must keep the checkpoint intact"
    );
    std::fs::set_permissions(&path, original).unwrap();
    runtime.update_checked(&run.id, |_| {}).unwrap();
    assert!(runtime.integration_runs().unwrap()[0]
        .persistence_error
        .is_none());
    drop(runtime);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn mismatched_identifiers_and_unfinished_saves_cannot_replace_another_task() {
    let folder =
        std::env::temp_dir().join(format!("jackalope-history-id-{}", uuid::Uuid::new_v4()));
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    let mut good = sample("codex");
    good.status = RunStatus::Review;
    good.result = "keep this result".into();
    runtime.save(&good).unwrap();
    let mut mismatch = good.clone();
    mismatch.result = "wrong record".into();
    let wrong = folder.join("another-attempt.json");
    std::fs::write(&wrong, serde_json::to_vec(&mismatch).unwrap()).unwrap();
    let unfinished = folder.join(format!("{}.tmp", good.id));
    std::fs::write(&unfinished, b"partial JSON").unwrap();
    drop(runtime);
    let loaded = TaskRuntime::new(folder.clone()).unwrap();
    assert_eq!(loaded.integration_runs().unwrap().len(), 1);
    assert_eq!(
        loaded.integration_runs().unwrap()[0].result,
        "keep this result"
    );
    assert_eq!(loaded.inner.lock().unwrap().recovery.len(), 2);
    assert_eq!(std::fs::read(&unfinished).unwrap(), b"partial JSON");
    assert!(wrong.with_extension("json.corrupt").exists());
    drop(loaded);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn oversized_or_summary_records_do_not_overwrite_complete_history() {
    let folder =
        std::env::temp_dir().join(format!("jackalope-history-limit-{}", uuid::Uuid::new_v4()));
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    let mut run = sample("codex");
    runtime.save(&run).unwrap();
    let path = folder.join(format!("{}.json", run.id));
    let original = std::fs::read(&path).unwrap();
    run.details_omitted = true;
    assert!(runtime.save(&run).is_err());
    run.details_omitted = false;
    run.result = "x".repeat(8_000_001);
    assert!(runtime.save(&run).is_err());
    assert_eq!(std::fs::read(&path).unwrap(), original);
    drop(runtime);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn corrupt_or_invalid_history_entries_are_quarantined_not_fatal() {
    let folder = std::env::temp_dir().join(format!(
        "jackalope-corrupt-test-{}-{}",
        std::process::id(),
        Utc::now().timestamp_nanos_opt().unwrap()
    ));
    std::fs::create_dir_all(&folder).unwrap();

    let good = sample("codex");
    std::fs::write(
        folder.join(format!("{}.json", good.id)),
        serde_json::to_vec(&good).unwrap(),
    )
    .unwrap();
    std::fs::write(folder.join("garbled-not-json.json"), b"{not json").unwrap();
    let mut bad_id_run = sample("codex");
    bad_id_run.id = "bad".into();
    std::fs::write(
        folder.join("bad-id-file.json"),
        serde_json::to_vec(&bad_id_run).unwrap(),
    )
    .unwrap();

    let runtime = TaskRuntime::new(folder.clone())
        .expect("a corrupted or invalid history entry must not prevent app startup");
    let inner = runtime.inner.lock().unwrap();
    assert_eq!(inner.runs.len(), 1, "only the valid entry should load");
    assert!(inner.runs.contains_key(&good.id));
    assert_eq!(inner.recovery.len(), 2);
    assert!(inner.recovery.iter().all(|entry| entry.quarantined));
    assert!(inner
        .recovery
        .iter()
        .any(|entry| entry.reason == "invalid task identifier"));
    drop(inner);
    drop(runtime);

    assert!(folder.join("garbled-not-json.json.corrupt").exists());
    assert!(!folder.join("garbled-not-json.json").exists());
    assert!(folder.join("bad-id-file.json.corrupt").exists());
    assert!(!folder.join("bad-id-file.json").exists());

    let restarted = TaskRuntime::new(folder.clone()).unwrap();
    let inner = restarted.inner.lock().unwrap();
    assert_eq!(inner.runs.len(), 1);
    assert_eq!(
        inner.recovery.len(),
        2,
        "backups remain visible after restart"
    );
    assert!(inner
        .recovery
        .iter()
        .all(|entry| Path::new(&entry.path).exists()));
    drop(inner);
    drop(restarted);

    assert!(folder.starts_with(std::env::temp_dir()));
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn agent_and_automatic_verification_reuse_only_an_unchanged_checked_snapshot_and_honor_stop() {
    let root = std::env::temp_dir().join(format!("jackalope-finish-{}", uuid::Uuid::new_v4()));
    let workspace = root.join("repo");
    std::fs::create_dir_all(&workspace).unwrap();
    let path = workspace.to_str().unwrap();
    git(path, &["init", "-b", "master"]).unwrap();
    git(
        path,
        &[
            "-c",
            "user.name=Trial",
            "-c",
            "user.email=trial@example.test",
            "commit",
            "--allow-empty",
            "-m",
            "fixture",
        ],
    )
    .unwrap();
    let runtime = TaskRuntime::new(root.join("profile")).unwrap();
    let mut run = sample("codex");
    run.project_path = path.into();
    run.workspace = path.into();
    run.base_head = git(path, &["rev-parse", "HEAD"]).unwrap();
    run.verify_command = Some("echo checked >> .git/check-count".into());
    run.auto_verify = true;
    runtime.save(&run).unwrap();
    runtime
        .inner
        .lock()
        .unwrap()
        .runs
        .insert(run.id.clone(), run.clone());
    crate::commands::verification::finish(&runtime, &run.id).unwrap();
    let first = runtime
        .integration_runs()
        .unwrap()
        .remove(0)
        .verification
        .unwrap();
    assert!(first.result.success);
    assert!(first.tree.is_some());
    let verify = || {
        tauri::async_runtime::block_on(crate::commands::verification::agent_verify(
            runtime.clone(),
            run.clone(),
            serde_json::from_value(serde_json::json!({})).unwrap(),
        ))
    };
    let recovered = verify().unwrap();
    assert_eq!(recovered["reused"], true);
    assert_eq!(recovered["check_id"], first.checked_at);
    crate::commands::verification::finish(&runtime, &run.id).unwrap();
    assert_eq!(
        std::fs::read_to_string(workspace.join(".git/check-count"))
            .unwrap()
            .lines()
            .count(),
        1
    );
    std::fs::write(workspace.join("result.txt"), "new output").unwrap();
    assert_eq!(verify().unwrap()["reused"], false);
    crate::commands::verification::finish(&runtime, &run.id).unwrap();
    assert_eq!(
        std::fs::read_to_string(workspace.join(".git/check-count"))
            .unwrap()
            .lines()
            .count(),
        2
    );
    for invalid in ["failed", "unbound", "different command"] {
        runtime.update(&run.id, |current| {
            let check = current.verification.as_mut().unwrap();
            match invalid {
                "failed" => check.result.success = false,
                "unbound" => check.tree = None,
                _ => check.command = "different".into(),
            }
        });
        assert_eq!(verify().unwrap()["reused"], false, "{invalid}");
    }
    assert_eq!(verify().unwrap()["reused"], true);
    runtime.stop(&run.id).unwrap();
    assert!(verify().is_err());
    std::fs::write(workspace.join("result.txt"), "changed again").unwrap();
    crate::commands::verification::finish(&runtime, &run.id).unwrap();
    assert_eq!(
        std::fs::read_to_string(workspace.join(".git/check-count"))
            .unwrap()
            .lines()
            .count(),
        5
    );
    drop(runtime);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn old_task_records_do_not_opt_into_automatic_execution() {
    let mut value = serde_json::to_value(sample("codex")).unwrap();
    for field in ["autoVerify", "finishing", "verificationError"] {
        value.as_object_mut().unwrap().remove(field);
    }
    let saved: TaskRun = serde_json::from_value(value).unwrap();
    assert!(!saved.auto_verify);
    assert!(!saved.finishing);
    assert!(saved.verification_error.is_none());
}

#[test]
fn agent_launch_retries_transient_failures_but_not_a_missing_executable() {
    // A missing executable fails at once, without spending the retry budget.
    let error = super::agent_process::AgentProcess::spawn(
        &mut command("jackalope-nonexistent-agent-binary"),
        "codex",
    )
    .err()
    .unwrap();
    assert!(error.contains("Could not launch codex"));
    assert!(
        !error.contains("attempts"),
        "a missing binary must not back off: {error}"
    );

    // A real command starts on the first attempt.
    let mut ok = command(if cfg!(windows) { "cmd" } else { "true" });
    if cfg!(windows) {
        ok.args(["/c", "exit", "0"]);
    }
    ok.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let spawned = super::agent_process::AgentProcess::spawn(&mut ok, "codex")
        .ok()
        .unwrap();
    assert_eq!(spawned.attempts, 1);
}

#[test]
fn manual_archive_preserves_history_and_restores_after_restart() {
    let folder =
        std::env::temp_dir().join(format!("jackalope-manual-archive-{}", uuid::Uuid::new_v4()));
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    let mut run = sample("codex");
    run.status = RunStatus::Reviewed;
    run.result = "Keep this result".into();
    runtime.save(&run).unwrap();
    runtime
        .inner
        .lock()
        .unwrap()
        .runs
        .insert(run.id.clone(), run.clone());
    runtime.set_archived(&run.id, true).unwrap();
    assert!(runtime.snapshot(None)[0].archived_at.is_some());
    drop(runtime);
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    let saved = runtime.snapshot(Some(&run.id));
    assert!(saved[0].archived_at.is_some());
    assert_eq!(saved[0].result, run.result);
    assert_eq!(saved[0].status, RunStatus::Reviewed);
    runtime.set_archived(&run.id, false).unwrap();
    drop(runtime);
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    assert!(runtime.snapshot(None)[0].archived_at.is_none());
    drop(runtime);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn manual_archive_rejects_unfinished_unsaved_session_and_stale_attempts() {
    let folder =
        std::env::temp_dir().join(format!("jackalope-archive-guards-{}", uuid::Uuid::new_v4()));
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    let mut run = sample("codex");
    for status in ["starting", "running", "stopping", "interrupted"] {
        run.status = status.into();
        runtime
            .inner
            .lock()
            .unwrap()
            .runs
            .insert(run.id.clone(), run.clone());
        assert!(runtime.set_archived(&run.id, true).is_err());
    }
    run.status = RunStatus::Reviewed;
    for blocked in [
        TaskRun {
            persistence_error: Some("disk full".into()),
            ..run.clone()
        },
        TaskRun {
            finishing: true,
            ..run.clone()
        },
        TaskRun {
            live_session_id: Some("session".into()),
            ..run.clone()
        },
    ] {
        runtime
            .inner
            .lock()
            .unwrap()
            .runs
            .insert(run.id.clone(), blocked);
        assert!(runtime.set_archived(&run.id, true).is_err());
    }
    run.started_at = "2026-09-06T23:00:00Z".into();
    let newer = TaskRun {
        id: "newer-attempt".into(),
        started_at: "2026-09-06T18:00:00-06:00".into(),
        ..run.clone()
    };
    {
        let mut inner = runtime.inner.lock().unwrap();
        inner.runs.insert(run.id.clone(), run.clone());
        inner.runs.insert(newer.id.clone(), newer.clone());
    }
    assert!(runtime.set_archived(&run.id, true).is_err());
    runtime.set_archived(&newer.id, true).unwrap();
    assert!(runtime.set_archived("missing", true).is_err());
    drop(runtime);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn manual_archive_failed_save_keeps_task_visible() {
    let folder = std::env::temp_dir().join(format!(
        "jackalope-archive-failure-{}",
        uuid::Uuid::new_v4()
    ));
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    let mut run = sample("codex");
    run.status = RunStatus::Failed;
    runtime
        .inner
        .lock()
        .unwrap()
        .runs
        .insert(run.id.clone(), run.clone());
    std::fs::create_dir(folder.join(format!("{}.json", run.id))).unwrap();
    assert!(runtime.set_archived(&run.id, true).is_err());
    assert!(runtime.snapshot(None)[0].archived_at.is_none());
    assert!(runtime.snapshot(None)[0].persistence_error.is_some());
    std::fs::remove_dir(folder.join(format!("{}.json", run.id))).unwrap();
    runtime.update_checked(&run.id, |_| {}).unwrap();
    runtime.set_archived(&run.id, true).unwrap();
    assert!(runtime.snapshot(None)[0].archived_at.is_some());
    assert!(runtime.snapshot(None)[0].persistence_error.is_none());
    drop(runtime);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn retention_archives_old_reviewed_runs_and_keeps_everything_else_loaded() {
    let folder = std::env::temp_dir().join(format!("jackalope-retention-{}", uuid::Uuid::new_v4()));
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    let mut session_run = sample("codex");
    session_run.id = "keep-live-session".into();
    session_run.live_session_id = Some("live-session".into());
    session_run.status = RunStatus::Reviewed;
    session_run.started_at = "2025-01-01T00:00:00Z".into();
    runtime.save(&session_run).unwrap();
    for status in ["review", "failed", "interrupted"] {
        let mut run = sample("codex");
        run.id = format!("keep-{status}");
        run.status = status.into();
        runtime.save(&run).unwrap();
    }
    for i in 0..205 {
        let mut run = sample("codex");
        run.id = format!("reviewed-{i:04}");
        run.status = RunStatus::Reviewed;
        run.started_at = format!("2026-01-01T00:{:02}:{:02}Z", i / 60, i % 60);
        run.ended_at = Some(run.started_at.clone());
        runtime.save(&run).unwrap();
    }
    drop(runtime);

    let restarted = TaskRuntime::new(folder.clone()).unwrap();
    let loaded = restarted.integration_runs().unwrap();
    assert_eq!(
        loaded
            .iter()
            .filter(|r| r.status == RunStatus::Reviewed)
            .count(),
        201
    );
    assert!(loaded.iter().any(|r| r.id == "keep-live-session"));
    assert!(loaded.iter().any(|r| r.id == "reviewed-0204"));
    assert!(!loaded.iter().any(|r| r.id == "reviewed-0000"));
    for status in [RunStatus::Review, RunStatus::Failed, RunStatus::Interrupted] {
        assert!(
            loaded.iter().any(|r| r.status == status),
            "{status} retained"
        );
    }

    let archived = restarted.archived_runs();
    assert_eq!(archived.len(), 5);
    assert!(archived.iter().any(|r| r.id == "reviewed-0000"));
    assert!(folder.join("archive/reviewed-0000.json").exists());
    assert!(!folder.join("reviewed-0000.json").exists());

    restarted.restore_archived("reviewed-0000").unwrap();
    assert!(restarted
        .integration_runs()
        .unwrap()
        .iter()
        .any(|r| r.id == "reviewed-0000"));
    assert!(!folder.join("archive/reviewed-0000.json").exists());
    assert!(folder.join("reviewed-0000.json").exists());
    assert!(
        restarted.restore_archived("reviewed-0000").is_err(),
        "a loaded task cannot be restored again"
    );
    assert!(restarted.restore_archived("../escape").is_err());

    drop(restarted);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn recovery_exports_import_once_and_never_shadow_a_present_task() {
    let folder = std::env::temp_dir().join(format!("jackalope-import-{}", uuid::Uuid::new_v4()));
    let runtime = TaskRuntime::new(folder.clone()).unwrap();
    let mut run = sample("codex");
    run.id = "imported-attempt-01".into();
    run.status = RunStatus::Review;
    run.result = "recovered output".into();
    let envelope = serde_json::json!({
        "format": "jackalope-task-recovery", "version": 1,
        "exportedAt": Utc::now().to_rfc3339(), "task": run,
    });
    let bytes = serde_json::to_vec(&envelope).unwrap();

    let id = runtime.import_recovery(&bytes).unwrap();
    assert_eq!(id, "imported-attempt-01");
    assert_eq!(
        runtime
            .integration_runs()
            .unwrap()
            .iter()
            .find(|r| r.id == id)
            .unwrap()
            .result,
        "recovered output"
    );
    assert!(
        runtime.import_recovery(&bytes).is_err(),
        "a present task cannot be imported over"
    );
    assert!(runtime.import_recovery(b"{}").is_err());
    assert!(runtime
        .import_recovery(br#"{"format":"other","task":{}}"#)
        .is_err());

    drop(runtime);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn kimi_print_mode_keeps_assistant_answers_and_rejects_tool_calls() {
    let mut run = TaskRun::default();
    consume_adapter_event(
        &mut run,
        r#"{"role":"meta","content":"not an answer"}"#,
        "kimi",
    );
    consume_adapter_event(
        &mut run,
        r#"{"role":"assistant","content":"answer"}"#,
        "kimi",
    );
    assert_eq!(run.result, "answer");
    consume_adapter_event(
        &mut run,
        r#"{"role":"assistant","tool_calls":[{"id":"unexpected"}]}"#,
        "kimi",
    );
    assert!(run.error.is_some());
}

#[test]
fn claude_provider_errors_printed_as_answers_fail_the_turn() {
    for agent in ["claude", "grok"] {
        let mut run = sample(agent);
        consume_event(
            &mut run,
            r#"{"type":"system","subtype":"init","session_id":"s","model":"claude-opus-5"}"#,
        );
        consume_event(
            &mut run,
            r#"{"type":"assistant","message":{"id":"m1","model":"<synthetic>","content":[{"type":"text","text":"API Error: Opus 5's safeguards flagged this message. Try rephrasing the request."}]}}"#,
        );
        consume_event(
            &mut run,
            r#"{"type":"result","subtype":"success","is_error":false,"result":"API Error: Opus 5's safeguards flagged this message. Try rephrasing the request."}"#,
        );
        assert!(run.result.is_empty(), "{agent}");
        assert_eq!(
            run.error.as_deref(),
            Some(
                "API Error: Opus 5's safeguards flagged this message. Try rephrasing the request."
            )
        );
        assert_eq!(
            run.model.as_deref(),
            Some("claude-opus-5"),
            "<synthetic> is not a served model"
        );
    }

    // A mid-turn error the CLI retried past keeps the real answer.
    let mut run = sample("claude");
    consume_event(
        &mut run,
        r#"{"type":"assistant","message":{"id":"m1","model":"<synthetic>","content":[{"type":"text","text":"API Error: 529 {\"type\":\"error\",\"error\":{\"type\":\"overloaded_error\",\"message\":\"Overloaded\"}}"}]}}"#,
    );
    consume_event(
        &mut run,
        r#"{"type":"result","subtype":"success","is_error":false,"result":"Fixed the bug."}"#,
    );
    assert_eq!(run.result, "Fixed the bug.");
    assert!(run.error.is_none());

    // An unanswered turn fails with the error it printed.
    let mut run = sample("claude");
    consume_event(
        &mut run,
        r#"{"type":"assistant","message":{"id":"m1","model":"<synthetic>","content":[{"type":"text","text":"API Error: 400 prompt is too long: 215000 tokens > 200000 maximum"}]}}"#,
    );
    consume_event(
        &mut run,
        r#"{"type":"result","subtype":"success","is_error":false,"result":""}"#,
    );
    assert_eq!(
        run.error.as_deref(),
        Some("API Error: 400 prompt is too long: 215000 tokens > 200000 maximum")
    );

    // A failed result with no message of its own takes the printed provider error.
    let mut run = sample("claude");
    consume_event(
        &mut run,
        r#"{"type":"assistant","message":{"id":"m1","model":"<synthetic>","content":[{"type":"text","text":"API Error: 401 Invalid bearer token · Please run /login"}]}}"#,
    );
    consume_event(
        &mut run,
        r#"{"type":"result","subtype":"error_during_execution","is_error":true,"result":""}"#,
    );
    assert_eq!(
        run.error.as_deref(),
        Some("API Error: 401 Invalid bearer token · Please run /login")
    );
    failure::explain(&mut run, Some(1));
    assert_eq!(run.failure_kind, Some(failure::FailureKind::Authentication));
}

#[test]
fn claude_stream_records_its_overload_fallback_as_a_labeled_model_change() {
    let mut run = sample("claude");
    run.requested_model = Some("opus".into());
    run.fallback_model = Some("sonnet".into());
    consume_event(
        &mut run,
        r#"{"type":"system","subtype":"init","session_id":"s","model":"claude-opus-4-5-20251101"}"#,
    );
    consume_event(
        &mut run,
        r#"{"type":"assistant","message":{"id":"m1","model":"claude-opus-4-5-20251101","content":[{"type":"text","text":"Looking."}]}}"#,
    );
    assert!(run.model_mismatch.is_none());
    // A subagent's model is not the attempt's.
    consume_event(
        &mut run,
        r#"{"type":"assistant","parent_tool_use_id":"t1","message":{"id":"m2","model":"claude-haiku-4-5-20251001","content":[]}}"#,
    );
    assert!(run.model_mismatch.is_none());
    consume_event(
        &mut run,
        r#"{"type":"assistant","message":{"id":"m3","model":"claude-sonnet-4-5-20250929","content":[{"type":"text","text":"Done."}]}}"#,
    );
    let mismatch = run.model_mismatch.clone().unwrap();
    assert_eq!(
        (
            mismatch.requested.as_str(),
            mismatch.served.as_str(),
            mismatch.fallback
        ),
        ("opus", "claude-sonnet-4-5-20250929", true)
    );
    assert_eq!(run.model.as_deref(), Some("claude-sonnet-4-5-20250929"));

    let mut gemini = sample("gemini");
    gemini.requested_model = Some("gemini-3.8-flash".into());
    let mut stream = gemini::Stream::default();
    stream.consume(&mut gemini, r#"{"type":"init","timestamp":"t","session_id":"session-1","model":"gemini-3-flash-preview"}"#);
    assert!(gemini.model_mismatch.as_ref().is_some_and(|m| !m.fallback));
}

/// Every adapter stores `input` as all prompt tokens the provider read, with cache
/// reads and writes as parts of it, so new context is `input - cache_read - cache_write`
/// and nothing cached is counted twice.
#[test]
fn reported_input_includes_cache_once_for_every_adapter() {
    let fresh = |usage: &Usage| usage.input - usage.cache_read - usage.cache_write;

    // Anthropic counts input_tokens without the cache, so Claude adds both cache counters.
    let mut claude = sample("claude");
    consume_event(
        &mut claude,
        r#"{"type":"assistant","message":{"id":"m1","model":"claude-opus-5","usage":{"input_tokens":3,"cache_creation_input_tokens":1200,"cache_read_input_tokens":15000,"output_tokens":40}}}"#,
    );
    assert_eq!(claude.usage_observations[0].input, 16_203);
    consume_event(
        &mut claude,
        r#"{"type":"result","subtype":"success","is_error":false,"result":"Done","usage":{"input_tokens":12,"cache_creation_input_tokens":2400,"cache_read_input_tokens":48000,"output_tokens":900},"total_cost_usd":0.05}"#,
    );
    assert_eq!(
        (
            claude.usage.input,
            claude.usage.cache_read,
            claude.usage.cache_write
        ),
        (50_412, 48_000, 2400)
    );
    assert_eq!(fresh(&claude.usage), 12);

    // Codex's input_tokens already includes cached_input_tokens.
    let mut codex = sample("codex");
    consume_event(
        &mut codex,
        r#"{"type":"turn.completed","usage":{"input_tokens":24763,"cached_input_tokens":24448,"output_tokens":122}}"#,
    );
    assert_eq!(
        (codex.usage.input, codex.usage.cache_read),
        (24_763, 24_448)
    );
    assert_eq!(fresh(&codex.usage), 315);

    // OpenCode subtracts the cache from tokens.input itself and reports reasoning beside output.
    let mut opencode = sample("opencode");
    consume_event(
        &mut opencode,
        r#"{"type":"step_finish","part":{"id":"p1","tokens":{"input":14823,"output":224,"reasoning":8,"cache":{"read":1664,"write":10}},"cost":0.001}}"#,
    );
    assert_eq!(
        (
            opencode.usage.input,
            opencode.usage.cache_read,
            opencode.usage.cache_write
        ),
        (16_497, 1664, 10)
    );
    assert_eq!(
        (fresh(&opencode.usage), opencode.usage.output),
        (14_823, 232)
    );

    // Gemini CLI's input_tokens is the whole prompt and `cached` is part of it (`input` is the rest).
    let mut gemini = sample("gemini");
    let mut stream = gemini::Stream::default();
    stream.consume(
        &mut gemini,
        r#"{"type":"init","timestamp":"t","session_id":"session-1","model":"gemini-2.5-pro"}"#,
    );
    stream.consume(
        &mut gemini,
        r#"{"type":"message","timestamp":"t","role":"assistant","content":"Done."}"#,
    );
    stream.consume(&mut gemini, r#"{"type":"result","timestamp":"t","status":"success","stats":{"total_tokens":130,"input_tokens":100,"output_tokens":30,"cached":40,"input":60,"duration_ms":5,"tool_calls":1}}"#);
    assert_eq!((gemini.usage.input, gemini.usage.cache_read), (100, 40));
    assert_eq!(fresh(&gemini.usage), 60);

    // Antigravity reports uncached input and cache reads separately.
    let mut antigravity = sample("antigravity");
    let mut stream = antigravity::Stream::new(Some("conversation-1".into()));
    stream.consume(&mut antigravity, r#"{"event":"init","conversation_id":"conversation-1","init":{"permission_mode":"request-review","model":"test-model"}}"#);
    stream.consume(&mut antigravity, r#"{"event":"step_update","step_update":{"conversation_id":"conversation-1","step_index":1,"step_type":"agent_response","state":"DONE","text_delta":"Hi","usage":{"input_tokens":10,"output_tokens":7,"thinking_tokens":5,"cache_read_tokens":20}}}"#);
    assert_eq!(
        (antigravity.usage.input, antigravity.usage.cache_read),
        (30, 20)
    );
    assert_eq!(fresh(&antigravity.usage), 10);
}

/// A saved check that names the task Simulator runs against a booted device
/// of its own, kept for the workspace's next check and deleted with it. Run on
/// a Mac with Xcode:
/// `cargo test --lib check_commands_reach_the_task_simulator -- --ignored --nocapture`
#[test]
#[ignore = "boots a real iOS Simulator"]
fn check_commands_reach_the_task_simulator() {
    let root = std::env::temp_dir().join(format!("jackalope-sim-check-{}", uuid::Uuid::new_v4()));
    let workspace = root.join("repo");
    std::fs::create_dir_all(&workspace).unwrap();
    let path = workspace.to_str().unwrap();
    git(path, &["init", "-b", "master"]).unwrap();
    git(
        path,
        &[
            "-c",
            "user.name=Trial",
            "-c",
            "user.email=trial@example.test",
            "commit",
            "--allow-empty",
            "-m",
            "fixture",
        ],
    )
    .unwrap();
    let runtime = TaskRuntime::new(root.join("profile")).unwrap();
    crate::commands::simulators::initialize(root.join("simulators"), runtime.clone());
    let mut run = sample("codex");
    run.id = format!("test{}", uuid::Uuid::new_v4().simple());
    run.project_path = path.into();
    run.workspace = path.into();
    run.base_head = git(path, &["rev-parse", "HEAD"]).unwrap();
    run.verify_command =
        Some("xcrun simctl getenv \"$JACKALOPE_SIMULATOR_UDID\" HOME && echo \"$JACKALOPE_SIMULATOR_NAME\"".into());
    run.auto_verify = true;
    runtime.save(&run).unwrap();
    runtime
        .inner
        .lock()
        .unwrap()
        .runs
        .insert(run.id.clone(), run.clone());
    let _cleanup = crate::commands::simulators::ReleaseOnDrop(
        crate::commands::simulators::workspace_identity(path),
    );
    crate::commands::verification::finish(&runtime, &run.id).unwrap();
    let checked = runtime.run_snapshot(&run.id).unwrap().verification.unwrap();
    println!(
        "check output:\n{}{}",
        checked.result.stdout, checked.result.stderr
    );
    assert!(checked.result.success);
    let device = crate::commands::simulators::assigned(path).unwrap();
    assert_eq!(device.state, "Booted");
    assert!(checked.result.stdout.contains(&device.udid));
    assert!(checked.result.stdout.contains("Jackalope test"));

    std::fs::write(workspace.join("changed.txt"), "again").unwrap();
    crate::commands::verification::finish(&runtime, &run.id).unwrap();
    let again = runtime.run_snapshot(&run.id).unwrap().verification.unwrap();
    assert!(again.result.stdout.contains(&device.udid));

    crate::commands::simulators::release(crate::commands::simulators::workspace_identity(path));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(120);
    while crate::commands::simulators::simctl::devices()
        .unwrap()
        .iter()
        .any(|listed| listed.udid == device.udid)
    {
        assert!(
            std::time::Instant::now() < deadline,
            "device was not deleted"
        );
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_usage_limit_keeps_the_reset_its_first_event_reported() {
    let resets = Utc::now().timestamp() + 3_600;
    let mut run = sample("claude");
    consume_event(
        &mut run,
        &format!(
            r#"{{"type":"rate_limit_event","rate_limit_info":{{"status":"rejected","rateLimitType":"five_hour","resetsAt":{resets}}}}}"#
        ),
    );
    consume_event(
        &mut run,
        r#"{"type":"result","subtype":"success","is_error":true,"result":"You've hit your limit"}"#,
    );
    let failure = run.quota_failure.as_ref().unwrap();
    assert!(failure.message.ends_with("You've hit your limit"));
    assert_eq!(failure.resets_at, Some(resets));

    // Codex reports the used-up window in a snapshot, before or after the error.
    let mut run = sample("codex");
    consume_event(
        &mut run,
        r#"{"type":"turn.failed","error":{"message":"You've hit your usage limit."}}"#,
    );
    assert_eq!(run.quota_failure.as_ref().unwrap().resets_at, None);
    consume_event(
        &mut run,
        &format!(
            r#"{{"id":"0","msg":{{"type":"token_count","rate_limits":{{"primary":{{"used_percent":100.0,"resets_at":{resets}}}}}}}}}"#
        ),
    );
    assert_eq!(run.quota_failure.as_ref().unwrap().resets_at, Some(resets));
}

#[test]
fn resume_at_reset_is_saved_with_the_attempt_and_taken_once() {
    let history =
        std::env::temp_dir().join(format!("jackalope-limit-resume-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&history).unwrap();
    let resets = Utc::now().timestamp() + 600;
    let mut run = sample("claude");
    run.status = RunStatus::Failed;
    run.error = Some("You've hit your limit".into());
    run.failure_kind = Some(super::failure::FailureKind::QuotaExhausted);
    run.quota_failure = Some(super::routing::QuotaFailure {
        message: "You've hit your limit".into(),
        resets_at: Some(resets),
        ..Default::default()
    });
    let mut unreported = sample("codex");
    unreported.id = "unreported-attempt".into();
    unreported.task_id = "unreported-task".into();
    unreported.status = RunStatus::Failed;
    unreported.failure_kind = Some(super::failure::FailureKind::QuotaExhausted);
    for run in [&run, &unreported] {
        std::fs::write(
            history.join(format!("{}.json", run.id)),
            serde_json::to_vec(run).unwrap(),
        )
        .unwrap();
    }
    let runtime = TaskRuntime::new(history.clone()).unwrap();
    assert!(runtime
        .schedule_limit_resume(&unreported.id, true)
        .unwrap_err()
        .contains("did not report"));
    runtime.schedule_limit_resume(&run.id, true).unwrap();
    assert!(runtime.take_due_limit_resumes(resets).is_empty());
    drop(runtime);

    // The schedule survives a restart and is handed out once, after the grace period.
    let runtime = TaskRuntime::new(history.clone()).unwrap();
    let saved = runtime
        .run_snapshot(&run.id)
        .unwrap()
        .resume_at_reset
        .unwrap();
    assert_eq!(saved.at, resets);
    let due = runtime.take_due_limit_resumes(resets + super::usage_limit::RESUME_GRACE_SECONDS);
    assert_eq!(due, vec![(run.id.clone(), resets)]);
    assert!(runtime.take_due_limit_resumes(resets + 3_600).is_empty());

    // Cancelling clears it; a failed start keeps the reason and is not retried.
    runtime.schedule_limit_resume(&run.id, true).unwrap();
    runtime.schedule_limit_resume(&run.id, false).unwrap();
    assert!(runtime
        .run_snapshot(&run.id)
        .unwrap()
        .resume_at_reset
        .is_none());
    runtime.limit_resume_failed(&run.id, resets, "No account".into());
    assert!(runtime.take_due_limit_resumes(resets + 3_600).is_empty());

    // A later attempt, such as a manual retry or a switch, drops the schedule.
    runtime.schedule_limit_resume(&run.id, true).unwrap();
    drop(runtime);
    let mut newer = sample("codex");
    newer.id = "newer-attempt".into();
    newer.status = RunStatus::Failed;
    newer.started_at = (Utc::now() + chrono::Duration::minutes(5)).to_rfc3339();
    std::fs::write(
        history.join(format!("{}.json", newer.id)),
        serde_json::to_vec(&newer).unwrap(),
    )
    .unwrap();
    let runtime = TaskRuntime::new(history.clone()).unwrap();
    assert!(runtime.take_due_limit_resumes(resets + 3_600).is_empty());
    assert!(runtime
        .run_snapshot(&run.id)
        .unwrap()
        .resume_at_reset
        .is_none());
}

#[test]
fn switching_after_a_usage_limit_needs_a_different_agent_or_account() {
    let mut old = sample("claude");
    old.model = Some("claude-opus".into());
    old.account_binding = Some(crate::commands::agent_profiles::AccountBinding {
        adapter: "claude".into(),
        profile_id: Some("work".into()),
        directory: std::env::temp_dir(),
        label: "Work".into(),
    });
    let mut request: RunRequest = serde_json::from_value(serde_json::json!({"id":"retry","projectId":"p","projectName":"P","projectPath":"/tmp/p","agent":"claude","model":"claude-opus","prompt":"Do it","isolated":true,"previousRunId":null,"agentProfileId":"work"})).unwrap();
    let to = |agent: &str, profile: Option<&str>| super::AgentSwitch {
        agent: agent.into(),
        profile_id: profile.map(str::to_string),
    };
    assert!(to("claude", Some("personal"))
        .apply(&old, &mut request.clone())
        .unwrap_err()
        .contains("after a usage limit"));
    old.quota_failure = Some(super::routing::QuotaFailure {
        message: "You've hit your limit".into(),
        ..Default::default()
    });
    assert!(to("claude", Some("work"))
        .apply(&old, &mut request.clone())
        .is_err());
    let mut account = request.clone();
    to("claude", Some("personal"))
        .apply(&old, &mut account)
        .unwrap();
    assert_eq!(account.agent_profile_id.as_deref(), Some("personal"));
    assert_eq!(account.model.as_deref(), Some("claude-opus"));
    to("codex", None).apply(&old, &mut request).unwrap();
    assert_eq!(request.agent, "codex");
    assert_eq!(request.model, None);
    assert_eq!(request.agent_profile_id, None);
}
