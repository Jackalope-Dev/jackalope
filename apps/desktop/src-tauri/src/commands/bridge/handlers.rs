//! Handlers of the tools whose work lives outside the coordinator.

use super::{json, tools, Call, Reply, ToolError};
use crate::commands::{
    bot_hub::BotHub,
    click_approval,
    harness::{
        self, AskUserInput, BrowserConfigureRequest, BrowserInspectRequest, BrowserTabsRequest,
        ComputerVerifyInput, HumanActionInput, RecordValidationInput,
    },
    integration,
    mcp_broker::{self, ExecuteInput, SearchInput},
    simulator,
    tasks::{
        runner::record::{record, ToolEvent},
        TaskRun,
    },
};
use axum::http::StatusCode;
use rmcp::{model::CallToolResult, schemars};
use serde::Deserialize;
use serde_json::Value;

fn joined(error: impl std::fmt::Display) -> ToolError {
    ToolError::failed(error.to_string())
}

pub(super) async fn ask_jev(
    call: Call,
    input: crate::commands::decisions::agent_questions::Input,
) -> Result<Value, ToolError> {
    crate::commands::decisions::agent_questions::ask(call.runtime(), call.run(), input)
        .await
        .map_err(ToolError::refused)
}

pub(super) async fn read_context(
    call: Call,
    input: crate::commands::codebase::context_read::Input,
) -> Result<Value, ToolError> {
    let workspace = call.run().workspace.clone();
    let query = input.query.clone();
    let started = std::time::Instant::now();
    let value = tauri::async_runtime::spawn_blocking(move || {
        crate::commands::codebase::context_read::read(std::path::Path::new(&workspace), input)
    })
    .await
    .map_err(joined)?
    .map_err(ToolError::invalid)?;
    if !call.runtime().is_running(&call.run().id) {
        return Err(ToolError::refused("This attempt has ended."));
    }
    if let Some(query) = query {
        crate::commands::decisions::assistance::shadow_candidates(
            call.runtime(),
            call.run(),
            &query,
            &value["candidates"]["items"],
        )
        .await;
    }
    call.runtime().update(&call.run().id, |run| {
        run.efficiency.timing("contextRead", started.elapsed());
        *run.efficiency.context_blocks_unchanged.get_or_insert(0) += value["blocks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|block| block["unchanged"] == true)
            .count() as u64;
    });
    Ok(value)
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ConflictsInput {
    #[schemars(
        description = "A workspace-relative file to read; omit to list every conflicted file."
    )]
    #[serde(default)]
    path: Option<String>,
}

pub(super) async fn conflicts(call: Call, input: ConflictsInput) -> Result<Value, ToolError> {
    let workspace = call.run().workspace.clone();
    let listing = tauri::async_runtime::spawn_blocking(move || {
        integration::conflicts::list(std::path::Path::new(&workspace), input.path.as_deref())
    })
    .await
    .map_err(joined)?
    .map_err(ToolError::invalid)?;
    json(listing)
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct ResolveConflictsInput {
    #[schemars(description = "The workspace-relative file.")]
    path: String,
    #[schemars(description = "The file's hash from conflicts.")]
    hash: String,
    #[schemars(description = "One resolution for every block of the file.")]
    resolutions: Vec<integration::conflicts::Resolution>,
}

pub(super) async fn resolve_conflicts(
    call: Call,
    input: ResolveConflictsInput,
) -> Result<Value, ToolError> {
    if !call.runtime().is_running(&call.run().id) {
        return Err(ToolError::refused("This attempt has ended."));
    }
    let workspace = call.run().workspace.clone();
    let resolved = tauri::async_runtime::spawn_blocking(move || {
        integration::conflicts::resolve_file(
            std::path::Path::new(&workspace),
            &input.path,
            &input.hash,
            &input.resolutions,
        )
    })
    .await
    .map_err(joined)?
    .map_err(ToolError::invalid)?;
    json(resolved)
}

#[derive(Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub(super) struct DiscoveryInput {
    #[schemars(
        description = "Tool names or groups: browser, desktop, simulator, coordination. Empty loads all optional tools."
    )]
    #[serde(default)]
    names: Vec<String>,
}

/// Loads optional tools into a deferred surface's tool list. Elsewhere every
/// optional tool is listed already, so it only returns their schemas.
pub(super) async fn discover_harness_tools(
    call: Call,
    input: DiscoveryInput,
) -> Result<Reply, ToolError> {
    let names = super::requested(&input.names).map_err(ToolError::invalid)?;
    let mut loaded: Vec<rmcp::model::Tool> = tools()
        .iter()
        .filter(|tool| tool.supported() && names.contains(tool.name))
        .map(super::Tool::mcp)
        .collect();
    loaded.sort_by(|a, b| a.name.cmp(&b.name));
    if super::Surface::of(call.run()) != super::Surface::Deferred {
        return Ok(serde_json::json!({"tools":loaded}).into());
    }
    call.runtime()
        .update_checked(&call.run().id, |run| {
            run.efficiency
                .discovered_harness_tools
                .extend(names.iter().cloned());
        })
        .map_err(ToolError::failed)?;
    Ok(Reply::ListChanged(
        serde_json::json!({"tools":loaded,"hint":"These tools are now included in tools/list. Use their normal named calls and permissions. Discovery grants no approval and does not execute an operation."}),
    ))
}

pub(super) async fn desktop_control(
    call: Call,
    input: crate::commands::desktop_control::DesktopRequest,
) -> Result<Value, ToolError> {
    // An MCP call can wait within its tool timeout; an HTTP agent's shell command can't,
    // so it gets the status at once and calls again.
    let wait = match call.transport {
        super::Transport::Mcp => crate::commands::desktop_control::MCP_WAIT,
        super::Transport::Http => std::time::Duration::ZERO,
    };
    let (runtime, run) = (call.runtime(), call.run());
    let execute = |input| {
        crate::commands::desktop_control::execute(runtime.clone(), run.clone(), input, wait)
    };
    // A batch reports the click that stopped it; a single action is tried again once allowed.
    let again = (input.action != "batch").then(|| input.clone());
    click_approval::begin(&run.id);
    let result = execute(input).await;
    after_click_approval(
        runtime,
        run,
        call.transport.question_wait(),
        result,
        again,
        execute,
    )
    .await
    .map_err(ToolError::refused)
}

/// Asks the person about a click the tool call refused because its control pays, sends or
/// deletes. Once they allow it, `again` (a single action) runs; a batch reports the answer
/// for the step that stopped it.
async fn after_click_approval<I, F>(
    runtime: &crate::commands::tasks::TaskRuntime,
    run: &TaskRun,
    wait: std::time::Duration,
    result: Result<Value, String>,
    again: Option<I>,
    repeat: impl FnOnce(I) -> F,
) -> Result<Value, String>
where
    F: std::future::Future<Output = Result<Value, String>>,
{
    match click_approval::settle(runtime, run, wait).await {
        click_approval::Outcome::None => result,
        click_approval::Outcome::Allowed(note) => match again {
            Some(input) => repeat(input).await,
            None => click_approval::report(result, note),
        },
        click_approval::Outcome::Refused(message) => click_approval::report(result, message),
    }
}

pub(super) async fn device_app(
    call: Call,
    input: crate::commands::devices::AppInput,
) -> Result<Value, ToolError> {
    crate::commands::devices::app_tool(call.runtime().clone(), call.caller.run, input).await
}

pub(super) async fn device_logs(
    call: Call,
    input: crate::commands::devices::LogsInput,
) -> Result<Value, ToolError> {
    crate::commands::devices::logs_tool(call.runtime().clone(), call.caller.run, input).await
}

pub(super) async fn computer_request(
    call: Call,
    input: crate::commands::computers::ComputerRequestInput,
) -> Result<Value, ToolError> {
    crate::commands::computers::request_for_run(call.runtime().clone(), call.caller.run, input)
        .await
        .map_err(ToolError::refused)
}

pub(super) async fn computer_exec(
    call: Call,
    input: crate::commands::computers::ComputerExecInput,
) -> Result<Value, ToolError> {
    crate::commands::computers::exec_for_run(call.runtime().clone(), call.caller.run, input)
        .await
        .map_err(ToolError::refused)
}

pub(super) async fn search_tools(call: Call, input: SearchInput) -> Result<Value, ToolError> {
    let (result, usage) = call
        .runtime()
        .mcp_broker
        .search_context(&call.run().id, input, Some((call.runtime(), call.run())))
        .await
        .map_err(ToolError::refused)?;
    mcp_broker::record_usage(call.runtime(), call.run(), usage);
    Ok(result)
}

pub(super) async fn read_tool(
    call: Call,
    input: ExecuteInput,
) -> Result<CallToolResult, ToolError> {
    let (result, usage) = call
        .runtime()
        .mcp_broker
        .read(&call.run().id, input)
        .await
        .map_err(ToolError::refused)?;
    mcp_broker::record_usage(call.runtime(), call.run(), usage);
    Ok(result)
}

pub(super) async fn read_tool_result(
    call: Call,
    input: mcp_broker::results::ReadInput,
) -> Result<CallToolResult, ToolError> {
    let (result, usage) = call
        .runtime()
        .mcp_broker
        .read_result(&call.run().id, input)
        .await
        .map_err(ToolError::refused)?;
    mcp_broker::record_usage(call.runtime(), call.run(), usage);
    Ok(result)
}

pub(super) async fn execute_tool(
    call: Call,
    input: ExecuteInput,
) -> Result<CallToolResult, ToolError> {
    super::approve_remote_execute(&call.service, call.run(), &input)
        .await
        .map_err(ToolError::denied)?;
    let (result, usage) = call
        .runtime()
        .mcp_broker
        .execute(&call.run().id, input)
        .await
        .map_err(ToolError::refused)?;
    mcp_broker::record_usage(call.runtime(), call.run(), usage);
    Ok(result)
}

/// Runs a bot tool for the bot whose conversation called it.
pub(super) async fn bot<I: Send + 'static>(
    call: Call,
    input: I,
    work: fn(&BotHub, &TaskRun, I) -> Result<Value, String>,
) -> Result<Value, ToolError> {
    let hub = crate::commands::bot_hub::installed()
        .ok_or_else(|| ToolError::refused("Bots are unavailable."))?;
    let run = call.caller.run;
    tauri::async_runtime::spawn_blocking(move || work(hub, &run, input))
        .await
        .map_err(joined)?
        .map_err(ToolError::refused)
}

/// Lets the task browser drive the attempt's computer's own browser, when it
/// has one, before the browser first starts.
pub(super) async fn route_browser(call: &Call) -> Result<(), ToolError> {
    let runtime = call.runtime().clone();
    let run_id = call.run().id.clone();
    tauri::async_runtime::spawn_blocking(move || {
        crate::commands::browser::route(&run_id, || {
            crate::commands::computers::browser_guard(&runtime, &run_id)
        })
    })
    .await
    .map_err(joined)?
    .map_err(ToolError::refused)
}

pub(super) async fn browser_navigate(
    call: Call,
    input: crate::commands::browser::NavigateInput,
) -> Result<Value, ToolError> {
    let url = input.url.clone();
    let result = crate::commands::browser::navigate_to(&call.run().id, input)
        .await
        .map_err(ToolError::refused)?;
    record(
        call.runtime(),
        &call.run().id,
        None,
        ToolEvent::Visited(url),
    );
    Ok(result)
}

pub(super) async fn browser_screenshot(
    call: Call,
    input: crate::commands::browser::ScreenshotInput,
) -> Result<Value, ToolError> {
    let workspace = std::path::PathBuf::from(&call.run().workspace);
    let (artifact, marks) =
        crate::commands::browser::capture_page(&call.run().id, &workspace, input)
            .await
            .map_err(ToolError::refused)?;
    record(
        call.runtime(),
        &call.run().id,
        None,
        ToolEvent::Screenshot(artifact.clone()),
    );
    let mut result = json(artifact)?;
    if let Some(marks) = marks {
        result["marks"] = Value::String(marks);
    }
    Ok(result)
}

pub(super) async fn browser_snapshot(
    call: Call,
    input: crate::commands::browser::SnapshotInput,
) -> Result<Value, ToolError> {
    crate::commands::browser::snapshot(&call.run().id, input)
        .await
        .map_err(ToolError::refused)
}

pub(super) async fn browser_interact(
    call: Call,
    input: crate::commands::browser::InteractInput,
) -> Result<Value, ToolError> {
    let summary = input.summary();
    let workspace = std::path::PathBuf::from(&call.run().workspace);
    let (runtime, run) = (call.runtime(), call.run());
    let interact = |input| crate::commands::browser::interact(&run.id, &workspace, input);
    let again = input.action.is_some().then(|| input.clone());
    click_approval::begin(&run.id);
    let result = interact(input).await;
    let result = after_click_approval(
        runtime,
        run,
        call.transport.question_wait(),
        result,
        again,
        interact,
    )
    .await
    .map_err(ToolError::refused)?;
    record(
        call.runtime(),
        &call.run().id,
        None,
        ToolEvent::Interaction {
            label: "Browser interaction",
            summary,
        },
    );
    Ok(result)
}

pub(super) async fn browser_configure(
    call: Call,
    input: BrowserConfigureRequest,
) -> Result<Value, ToolError> {
    crate::commands::browser::browser_configure(&call.run().id, input)
        .await
        .map_err(ToolError::refused)
}

pub(super) async fn browser_inspect(
    call: Call,
    input: BrowserInspectRequest,
) -> Result<Value, ToolError> {
    let value = if input.kind == "network" {
        crate::commands::browser::network(&call.run().id, input.selector).await
    } else {
        crate::commands::browser::browser_inspect(&call.run().id, input).await
    }
    .map_err(ToolError::refused)?;
    record(
        call.runtime(),
        &call.run().id,
        None,
        ToolEvent::Inspected(value.clone()),
    );
    Ok(value)
}

pub(super) async fn browser_tabs(
    call: Call,
    input: BrowserTabsRequest,
) -> Result<Value, ToolError> {
    let value = crate::commands::browser::browser_tabs(&call.run().id, input)
        .await
        .map_err(ToolError::refused)?;
    record(call.runtime(), &call.run().id, None, ToolEvent::Tabs);
    Ok(value)
}

pub(super) async fn browser_open_profile(
    call: Call,
    input: crate::commands::browser_profiles::OpenProfileRequest,
) -> Result<Value, ToolError> {
    crate::commands::browser_profiles::open_for_run(call.runtime(), call.run(), input)
        .await
        .map_err(ToolError::refused)
}

fn question_limit(run: &TaskRun) -> Result<(), ToolError> {
    if harness::can_ask(run) {
        Ok(())
    } else {
        Err(ToolError::status(
            StatusCode::TOO_MANY_REQUESTS,
            harness::QUESTION_LIMIT_REACHED,
        ))
    }
}

pub(super) async fn ask_user(call: Call, mut input: AskUserInput) -> Result<Value, ToolError> {
    question_limit(call.run())?;
    if let Some(reply) = crate::commands::planning::question_gate(call.run(), &mut input) {
        return Ok(reply);
    }
    let prompt = crate::commands::agent_decider::ask(
        &call.service,
        call.run(),
        input,
        call.transport.question_wait(),
    )
    .await;
    call.runtime().record_asked_prompt(&prompt);
    json(prompt)
}

pub(super) async fn request_human_action(
    call: Call,
    input: HumanActionInput,
) -> Result<Value, ToolError> {
    question_limit(call.run())?;
    let (question, autonomy) =
        crate::commands::agent_decider::human_action(input).map_err(ToolError::invalid)?;
    let runtime = call.runtime();
    let prompt = harness::ask_routed(
        &call.run().id,
        question,
        autonomy,
        false,
        call.transport.question_wait(),
        |prompt| runtime.record_prompt(prompt),
    )
    .await;
    runtime.record_asked_prompt(&prompt);
    json(prompt)
}

#[derive(Deserialize, schemars::JsonSchema)]
pub(super) struct UserResponseInput {
    id: String,
}

pub(super) async fn user_response(
    call: Call,
    input: UserResponseInput,
) -> Result<Value, ToolError> {
    if let Some(answered) = call
        .runtime()
        .take_late_answers(&call.run().id, Some(&input.id))
        .pop()
    {
        return json(answered);
    }
    let prompt = call
        .run()
        .prompts
        .iter()
        .find(|prompt| prompt.id == input.id)
        .ok_or_else(|| {
            ToolError::status(StatusCode::NOT_FOUND, "Question not found in this attempt")
        })?;
    json(prompt)
}

pub(super) async fn record_validation_step(
    call: Call,
    input: RecordValidationInput,
) -> Result<Value, ToolError> {
    let step =
        crate::commands::evidence::checked_step(call.run(), input).map_err(ToolError::invalid)?;
    call.runtime().update(&call.run().id, |run| {
        run.activity.push(format!(
            "[Checkpoint: {}] {}",
            step.status.to_uppercase(),
            step.step
        ));
        run.validation_steps.push(step.clone());
    });
    json(step)
}

pub(super) async fn restate_goal(
    call: Call,
    input: crate::commands::outcomes::GoalRestatement,
) -> Result<Value, ToolError> {
    let understood = input.validated().map_err(ToolError::invalid)?;
    call.runtime()
        .update_checked(&call.run().id, |run| {
            run.understanding = Some(understood.clone())
        })
        .map_err(ToolError::failed)?;
    json(understood)
}

pub(super) async fn report_problem(
    call: Call,
    input: crate::commands::outcomes::ProblemReport,
) -> Result<Value, ToolError> {
    let report = input.validated().map_err(ToolError::invalid)?;
    call.runtime()
        .update_checked(&call.run().id, |run| {
            run.activity
                .push(format!("[Problem reported] {}", report.problem));
            report.clone().add_to(&mut run.problems);
        })
        .map_err(ToolError::failed)?;
    Ok(serde_json::json!({
        "status": "recorded",
        "message": crate::commands::outcomes::PROBLEM_ACKNOWLEDGMENT,
    }))
}

pub(super) async fn record_decision(
    call: Call,
    input: crate::commands::decision_trail::RecordDecisionInput,
) -> Result<Value, ToolError> {
    let runtime = call.runtime().clone();
    let run = call.caller.run;
    let entry = tauri::async_runtime::spawn_blocking(move || {
        crate::commands::decision_trail::record(&runtime, &run, input)
    })
    .await
    .map_err(joined)?
    .map_err(ToolError::invalid)?;
    json(entry)
}

pub(super) async fn computer_verify(
    call: Call,
    input: ComputerVerifyInput,
) -> Result<Value, ToolError> {
    crate::commands::verification::agent_verify(call.runtime().clone(), call.caller.run, input)
        .await
        .map_err(ToolError::refused)
}

pub(super) async fn verification_output(
    call: Call,
    input: crate::commands::verification::output::OutputRequest,
) -> Result<Value, ToolError> {
    crate::commands::verification::output::read(call.run().verification.as_ref(), input)
        .map_err(ToolError::refused)
}

pub(super) async fn simulator_app(
    call: Call,
    input: simulator::AppRequest,
) -> Result<Value, ToolError> {
    let summary = match (&input.bundle_id, &input.url, &input.path) {
        (_, Some(url), _) if input.action == "open_url" => format!("open_url {url}"),
        (_, _, Some(path)) if input.action == "install" => format!("install {path}"),
        (Some(bundle), _, _) => format!("{} {bundle}", input.action),
        _ => input.action.clone(),
    };
    let value = simulator::app(call.runtime(), call.run(), input)
        .await
        .map_err(ToolError::refused)?;
    record(
        call.runtime(),
        &call.run().id,
        None,
        ToolEvent::Interaction {
            label: "Simulator app",
            summary,
        },
    );
    Ok(value)
}

pub(super) async fn simulator_snapshot(
    call: Call,
    input: simulator::SnapshotRequest,
) -> Result<Value, ToolError> {
    simulator::snapshot(call.runtime(), call.run(), input)
        .await
        .map_err(ToolError::refused)
}

pub(super) async fn simulator_interact(
    call: Call,
    input: simulator::InteractRequest,
) -> Result<Value, ToolError> {
    let target = input
        .reference
        .clone()
        .or_else(|| input.text.clone().filter(|_| input.action == "wait"))
        .or_else(|| input.direction.clone())
        .or_else(|| input.x.zip(input.y).map(|(x, y)| format!("{x:.0},{y:.0}")))
        .unwrap_or_default();
    let summary = format!("{} {target}", input.action).trim().to_string();
    let value = simulator::interact(call.runtime(), call.run(), input)
        .await
        .map_err(ToolError::refused)?;
    record(
        call.runtime(),
        &call.run().id,
        None,
        ToolEvent::Interaction {
            label: "Simulator interaction",
            summary,
        },
    );
    Ok(value)
}

pub(super) async fn simulator_screenshot(
    call: Call,
    input: simulator::ScreenshotRequest,
) -> Result<Value, ToolError> {
    let (artifact, value) = simulator::screenshot(call.runtime(), call.run(), input)
        .await
        .map_err(ToolError::refused)?;
    record(
        call.runtime(),
        &call.run().id,
        None,
        ToolEvent::Screenshot(artifact),
    );
    Ok(value)
}

pub(super) async fn simulator_configure(
    call: Call,
    input: simulator::ConfigureRequest,
) -> Result<Value, ToolError> {
    let value = simulator::configure(call.runtime(), call.run(), input)
        .await
        .map_err(ToolError::refused)?;
    let applied: Vec<&str> = value["applied"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if !applied.is_empty() {
        record(
            call.runtime(),
            &call.run().id,
            None,
            ToolEvent::Interaction {
                label: "Simulator settings",
                summary: applied.join(", "),
            },
        );
    }
    Ok(value)
}

pub(super) async fn simulator_logs(
    call: Call,
    input: simulator::LogsRequest,
) -> Result<Value, ToolError> {
    simulator::logs(call.runtime(), call.run(), input)
        .await
        .map_err(ToolError::refused)
}
