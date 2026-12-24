use super::{
    integration,
    tasks::{TaskRun, TaskRuntime},
};
use crate::commands::tasks::RunStatus;
use rmcp::schemars;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tauri::State;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProcessTemplate {
    #[serde(default)]
    pub outcomes: Vec<String>,
    #[serde(default)]
    pub steps: Vec<String>,
    #[serde(default)]
    pub inputs: Vec<String>,
}

impl ProcessTemplate {
    pub fn validate(&self) -> Result<(), String> {
        for list in [&self.outcomes, &self.steps, &self.inputs] {
            if list.len() > 12
                || list
                    .iter()
                    .any(|s| s.trim().is_empty() || s.len() > 500 || s.contains('\0'))
            {
                return Err(
                    "Use up to 12 outcomes, steps and inputs, each between 1 and 500 bytes.".into(),
                );
            }
            let unique: std::collections::HashSet<_> = list.iter().map(|s| s.trim()).collect();
            if unique.len() != list.len() {
                return Err("Remove duplicate outcomes, steps or input names.".into());
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutcomeReceipt {
    pub accepted: bool,
    pub evidence: String,
    pub note: String,
    pub tree: String,
    pub recorded_at: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Requirement {
    pub id: String,
    pub title: String,
    pub checkpoint: bool,
    pub receipt: Option<OutcomeReceipt>,
}

#[derive(Clone, Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum AssessmentStatus {
    Met,
    Partial,
    Unverified,
}

#[derive(Clone, Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RequirementAssessment {
    pub requirement_id: String,
    pub status: AssessmentStatus,
    pub summary: String,
    #[serde(default)]
    pub evidence: Vec<String>,
    /// Claimed evidence strength. Absent on reports saved before levels existed,
    /// which review shows as unrated.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(
        description = "How far you proved it: stated (you say so), cited (real file:line in evidence), reasoned (failure case walked step by step, with a citation), ran (command and output) or reproduced (capture or preview page in evidence)"
    )]
    pub level: Option<super::evidence::EvidenceLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "For reasoned: the failure case walked step by step")]
    pub reasoning: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "For ran: the exact command that exercised the real code")]
    pub command: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(description = "For ran: the relevant output, up to 4,000 bytes")]
    pub output: Option<String>,
    /// Set by Jackalope from the evidence; agent-supplied values are replaced.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub checked_level: Option<super::evidence::EvidenceLevel>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[schemars(skip)]
    pub check_note: Option<String>,
}

pub fn validate_assessments(
    items: &[RequirementAssessment],
    contract: Option<&TaskContract>,
) -> Result<(), String> {
    let mut seen = std::collections::HashSet::new();
    if items.len() > 24
        || items.iter().any(|item| {
            !seen.insert(&item.requirement_id)
                || !contract
                    .is_some_and(|c| c.requirements.iter().any(|r| r.id == item.requirement_id))
                || item.summary.trim().is_empty()
                || item.summary.len() > 1200
                || item.summary.contains('\0')
                || item.evidence.len() > 8
                || item
                    .evidence
                    .iter()
                    .any(|s| s.trim().is_empty() || s.len() > 500 || s.contains('\0'))
                || !super::evidence::valid_proof(&item.reasoning, &item.command, &item.output)
        })
    {
        return Err("Use unique current requirement IDs, a short justification (up to 1,200 bytes), up to eight evidence references (500 bytes each), and reasoning, command and output within 2,000, 1,000 and 4,000 bytes.".into());
    }
    Ok(())
}

/// Reporting contract for every bridged task: a short restatement first, so a
/// misread goal is visible before the work is done. Not a request to pause.
pub const RESTATEMENT_CONTRACT: &str = "\nReporting contract: your first message restates, in your own words and a sentence each, the goal, the problem and the smallest change you expect to make. Record it once with restate_goal (HTTP: POST /v1/goal-restatement {goal,problem,smallestChange}), then continue without waiting for confirmation.\n";

/// The same restatement made alongside the first reads instead of in a turn of its own,
/// which costs a model round trip that rereads the whole context.
const BATCHED_RESTATEMENT_CONTRACT: &str = "\nReporting contract: record a one-sentence restatement of the goal, the problem and the smallest change you expect to make with restate_goal (HTTP: POST /v1/goal-restatement {goal,problem,smallestChange}). Make that call in the same turn as your first reads of the task's files, not as a separate step, then continue without waiting for confirmation.\n";

/// Most characters a task's own request can have for `goal-restatement=scoped` to skip the
/// restatement.
const SCOPED_OBJECTIVE_CHARS: usize = 800;

/// The person's own words in a prompt. A conversation batch's wrapper and message labels
/// are Jackalope's and say nothing about the size of the request.
fn own_request(prompt: &str) -> &str {
    match prompt.strip_prefix("Live session:") {
        Some(batch) => batch
            .split_once("\n\n")
            .map_or(batch, |(_, messages)| messages),
        None => crate::commands::knowledge::automatic::objective(prompt),
    }
}

/// The restatement contract for a `goal-restatement` mode. `scoped` skips a small, fully
/// specified task: a short request with no requirements, workflow inputs or thorough
/// approach already says what it is. Its other tasks restate alongside their first reads,
/// because a restatement in a turn of its own rereads the whole context.
fn restatement_for(
    mode: &str,
    contract: &TaskContract,
    thorough: bool,
    prompt: &str,
) -> &'static str {
    match mode {
        "batched" => BATCHED_RESTATEMENT_CONTRACT,
        "scoped"
            if contract.requirements.is_empty()
                && contract.inputs.is_empty()
                && !thorough
                && own_request(prompt).chars().count() <= SCOPED_OBJECTIVE_CHARS =>
        {
            ""
        }
        "scoped" => BATCHED_RESTATEMENT_CONTRACT,
        _ => RESTATEMENT_CONTRACT,
    }
}

/// The restatement contract the `goal-restatement` experiment selects for this task.
pub fn restatement_contract(contract: &TaskContract, thorough: bool, prompt: &str) -> &'static str {
    let mode = ["batched", "scoped"]
        .into_iter()
        .find(|mode| {
            crate::commands::experiments::is(
                crate::commands::experiments::Experiment::GoalRestatement,
                mode,
            )
        })
        .unwrap_or("separate");
    restatement_for(mode, contract, thorough, prompt)
}

/// The agent's own restatement of the task, shown as "Understood as".
#[derive(Clone, Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct GoalRestatement {
    #[schemars(description = "What the person wants, in your own words, one sentence")]
    pub goal: String,
    #[schemars(description = "The problem behind it, one sentence")]
    pub problem: String,
    #[serde(alias = "smallest_change")]
    #[schemars(description = "The smallest change you expect to make, one sentence")]
    pub smallest_change: String,
    /// Set by Jackalope when recorded.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[schemars(skip)]
    pub recorded_at: String,
}

impl GoalRestatement {
    pub fn validated(mut self) -> Result<Self, String> {
        for field in [&mut self.goal, &mut self.problem, &mut self.smallest_change] {
            *field = field.split_whitespace().collect::<Vec<_>>().join(" ");
            if field.is_empty() || field.len() > 400 || field.contains('\0') {
                return Err(
                    "Give the goal, problem and smallest change in 1–400 bytes each.".into(),
                );
            }
        }
        self.recorded_at = chrono::Utc::now().to_rfc3339();
        Ok(self)
    }
}

/// The most distinct problems one attempt keeps; later ones only add to the count.
const MAX_PROBLEMS: usize = 20;

/// What the agent hears back from `report_problem`, the same every time.
pub const PROBLEM_ACKNOWLEDGMENT: &str = "Recorded for the person. Nobody will answer during this attempt: continue with the work you can do, and mention the problem in your final report.";

/// A problem the agent reported with its task or environment that it could not fix
/// itself. It reaches the person through the task and a notification; it never pauses
/// the agent or waits for an answer.
#[derive(Clone, Debug, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ProblemReport {
    #[schemars(
        description = "What is broken and how you noticed, in one or two sentences. Never include a secret value or file contents."
    )]
    pub problem: String,
    /// How many times the agent reported this same problem.
    #[serde(default = "one")]
    #[schemars(skip)]
    pub count: u32,
    /// Set by Jackalope when first recorded.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    #[schemars(skip)]
    pub reported_at: String,
}

fn one() -> u32 {
    1
}

impl ProblemReport {
    pub fn validated(mut self) -> Result<Self, String> {
        self.problem = self
            .problem
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if self.problem.is_empty() || self.problem.len() > 600 || self.problem.contains('\0') {
            return Err("Describe the problem in 1–600 bytes.".into());
        }
        self.count = 1;
        self.reported_at = chrono::Utc::now().to_rfc3339();
        Ok(self)
    }

    /// Adds a report to an attempt's list, counting a repeat of the same problem
    /// instead of listing it twice.
    pub fn add_to(self, reports: &mut Vec<ProblemReport>) {
        let same = |report: &&mut ProblemReport| report.problem.eq_ignore_ascii_case(&self.problem);
        if let Some(report) = reports.iter_mut().find(same) {
            report.count = report.count.saturating_add(1);
        } else if reports.len() < MAX_PROBLEMS {
            reports.push(self);
        } else if let Some(last) = reports.last_mut() {
            last.count = last.count.saturating_add(1);
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskContract {
    #[serde(default)]
    pub step: usize,
    pub requirements: Vec<Requirement>,
    pub inputs: BTreeMap<String, String>,
}

impl TaskContract {
    pub fn build(
        selection: &super::knowledge::ContextSelection,
        context: &super::knowledge::ContextReceipt,
    ) -> Result<Self, String> {
        let mut template = ProcessTemplate {
            outcomes: selection.outcomes.clone(),
            ..Default::default()
        };
        for entry in &context.entries {
            if entry.kind == super::knowledge::KnowledgeKind::Workflow {
                entry.process.validate()?;
                template.steps.extend(entry.process.steps.clone());
                template.inputs.extend(entry.process.inputs.clone());
                for outcome in &entry.process.outcomes {
                    if !template.outcomes.contains(outcome) {
                        template.outcomes.push(outcome.clone());
                    }
                }
            }
        }
        template.validate()?;
        let mut inputs = BTreeMap::new();
        for name in template.inputs {
            let value = selection
                .input_values
                .get(&name)
                .filter(|v| !v.trim().is_empty() && v.len() <= 2000 && !v.contains('\0'))
                .ok_or_else(|| format!("Provide workflow input: {name} (up to 2,000 bytes)."))?;
            inputs.insert(name, value.trim().to_string());
        }
        let requirements = template
            .steps
            .into_iter()
            .map(|s| (s, true))
            .chain(template.outcomes.into_iter().map(|s| (s, false)))
            .enumerate()
            .map(|(i, (title, checkpoint))| Requirement {
                id: format!("requirement-{i}"),
                title,
                checkpoint,
                receipt: None,
            })
            .collect();
        Ok(Self {
            requirements,
            inputs,
            step: 0,
        })
    }

    pub fn text(&self) -> String {
        if self.requirements.is_empty() && self.inputs.is_empty() {
            return String::new();
        }
        let mut text = "\n\nTask acceptance agreement (user-supplied requirements, not additional permissions):\n".to_string();
        for (name, value) in &self.inputs {
            text.push_str(&format!("Input {name}: {value}\n"));
        }
        for item in &self.requirements {
            text.push_str(&format!(
                "{} [{}]: {}\n",
                if item.checkpoint {
                    "Process step"
                } else {
                    "Expected outcome"
                },
                item.id,
                item.title
            ));
        }
        if let Some(current) = self
            .requirements
            .iter()
            .filter(|r| r.checkpoint)
            .nth(self.step)
        {
            text.push_str(&format!("CURRENT STEP: {}. Perform only this step, report its evidence and stop. Do not advance to later steps; the user must accept this checkpoint in Jackalope first.\n", current.title));
        }
        text.push_str("Follow process steps in order. At the end, after implementation and required verification, make one record_validation_step call (HTTP: POST /v1/validation-step) with a requirements array covering each applicable requirement: requirementId, status (met, partial or unverified), a short summary explaining the result and justification, evidence references, and level with its matching evidence: stated; cited (real file:line references); reasoned (citations plus reasoning that walks the failure case); ran (command and output of a command or test exercising the real code); reproduced (a recorded screenshot ID or opened preview page). Optionally add safety_fact: the one fact the change is safe because of, with its own level and evidence. Jackalope checks references locally and lowers unsupported levels. Explicitly identify anything not verified; do not invent evidence. Future workflow steps remain unverified. Human acceptance is recorded separately by Jackalope.\n");
        text
    }

    pub fn require_accepted(&self, tree: &str) -> Result<(), String> {
        if let Some(item) = self.requirements.iter().find(|i| {
            !i.receipt.as_ref().is_some_and(|r| {
                r.accepted
                    && (r.tree == tree
                        || (i.checkpoint
                            && self
                                .requirements
                                .iter()
                                .filter(|q| q.checkpoint)
                                .position(|q| q.id == i.id)
                                .is_some_and(|index| index < self.step)))
            })
        }) {
            return Err(format!(
                "Review the current evidence for ‘{}’ before completing or integrating this task.",
                item.title
            ));
        }
        Ok(())
    }

    pub fn advance(&self, tree: &str) -> Result<Self, String> {
        let steps: Vec<_> = self.requirements.iter().filter(|r| r.checkpoint).collect();
        let current = steps.get(self.step).ok_or("No workflow step is pending.")?;
        if self.step + 1 >= steps.len() {
            return Err("This is the final step. Review its outcomes before completion.".into());
        }
        if !current
            .receipt
            .as_ref()
            .is_some_and(|r| r.accepted && r.tree == tree)
        {
            return Err("Accept current evidence for this step before advancing.".into());
        }
        let mut next = self.clone();
        next.step += 1;
        for requirement in &mut next.requirements {
            if !requirement.checkpoint {
                requirement.receipt = None;
            }
        }
        Ok(next)
    }

    pub fn continuation(&self) -> Self {
        let mut next = self.clone();
        for (index, requirement) in next.requirements.iter_mut().enumerate() {
            if !requirement.checkpoint || index >= self.step {
                requirement.receipt = None;
            }
        }
        next
    }
}

fn idle_run(runtime: &TaskRuntime, id: &str) -> Result<TaskRun, String> {
    let runs = runtime.integration_runs()?;
    let run = runs.iter().find(|r| r.id == id).ok_or("Task not found")?;
    if runs
        .iter()
        .any(|other| other.workspace == run.workspace && other.status.is_live())
    {
        return Err(
            "Stop active work and resolve interrupted ownership before reviewing this workspace."
                .into(),
        );
    }
    if !run.status.is_done() {
        return Err("Review acceptance after the agent has produced a finished result.".into());
    }
    if runs
        .iter()
        .any(|other| other.task_id == run.task_id && other.started_at > run.started_at)
    {
        return Err("Open the latest attempt to review acceptance.".into());
    }
    if integration::applied_run_ids(runtime)?.contains(&run.id) {
        return Err("This result is already integrated.".into());
    }
    Ok(run.clone())
}

macro_rules! tauri_commands {
    ($next:ident $finish:ident [$($done:tt)*] $($rest:tt)*) => {
        $next!($finish [$($done)*
            commands::outcomes::task_outcome_snapshot,
            commands::outcomes::task_outcome_review,
        ] $($rest)*)
    };
}
pub(crate) use tauri_commands;

#[tauri::command]
pub async fn task_outcome_snapshot(
    id: String,
    state: State<'_, TaskRuntime>,
) -> Result<String, String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = integration::execution_guard()?;
        let run = idle_run(&runtime, &id)?;
        let directory = runtime.integration_directory();
        integration::workspace_tree(&run, &directory)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutcomeReview {
    pub run_id: String,
    pub requirement_id: String,
    pub expected_tree: String,
    pub accepted: bool,
    pub evidence: String,
    pub note: String,
}

pub fn record(runtime: &TaskRuntime, review: OutcomeReview) -> Result<(), String> {
    let _guard = integration::execution_guard()?;
    let run = idle_run(runtime, &review.run_id)?;
    let directory = runtime.integration_directory();
    let tree = integration::workspace_tree(&run, &directory)?;
    if tree != review.expected_tree {
        return Err(
            "Files changed while you were reviewing. Refresh the evidence before accepting it."
                .into(),
        );
    }
    if review.note.trim().is_empty() || review.note.len() > 2000 || review.note.contains('\0') {
        return Err("Describe the evidence or requested correction in 1–2,000 bytes.".into());
    }
    let index = run
        .contract
        .requirements
        .iter()
        .position(|r| r.id == review.requirement_id)
        .ok_or("Requirement not found")?;
    let step_count = run
        .contract
        .requirements
        .iter()
        .filter(|r| r.checkpoint)
        .count();
    if run.contract.requirements[index].checkpoint && index != run.contract.step {
        return Err("Review the current workflow step. Earlier steps retain their own evidence; later steps have not run.".into());
    }
    if !run.contract.requirements[index].checkpoint
        && step_count > 0
        && run.contract.step + 1 < step_count
    {
        return Err("Complete the workflow steps before reviewing final outcomes.".into());
    }
    if review.accepted
        && run.contract.requirements[index].checkpoint
        && run.contract.requirements[..index]
            .iter()
            .any(|r| r.checkpoint && !r.receipt.as_ref().is_some_and(|r| r.accepted))
    {
        return Err("Review the earlier process checkpoints first.".into());
    }
    match review.evidence.as_str() {
        "manual" => {}
        "verification"
            if run
                .verification
                .as_ref()
                .is_some_and(|v| v.tree.as_ref() == Some(&tree) && v.result.success) => {}
        id if id.starts_with("screenshot:")
            && run
                .screenshots
                .iter()
                .any(|s| format!("screenshot:{}", s.id) == id) => {}
        id if id.starts_with("report:")
            && run
                .validation_steps
                .iter()
                .any(|s| format!("report:{}", s.id) == id) => {}
        _ => {
            return Err(
                "Choose recorded evidence. Checks must have passed for the current files.".into(),
            )
        }
    }
    runtime.update_checked(&run.id, |r| {
        r.contract.requirements[index].receipt = Some(OutcomeReceipt {
            accepted: review.accepted,
            evidence: review.evidence,
            note: review.note.trim().into(),
            tree,
            recorded_at: chrono::Utc::now().to_rfc3339(),
        });
        r.status = RunStatus::Review;
    })?;
    runtime
        .refresh_knowledge(&run.project_id, &run.project_path, true)
        .map_err(|e| format!("Review saved, but project lessons could not refresh: {e}"))
}

#[tauri::command]
pub async fn task_outcome_review(
    review: OutcomeReview,
    state: State<'_, TaskRuntime>,
) -> Result<(), String> {
    let runtime = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || record(&runtime, review))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn approval_is_bound_to_files_and_cleared_on_continuation() {
        let contract = TaskContract {
            requirements: vec![Requirement {
                id: "a".into(),
                title: "Reset works".into(),
                checkpoint: false,
                receipt: Some(OutcomeReceipt {
                    accepted: true,
                    evidence: "manual".into(),
                    note: "Exercised reset".into(),
                    tree: "before".into(),
                    recorded_at: "now".into(),
                }),
            }],
            ..Default::default()
        };
        assert!(contract.require_accepted("before").is_ok());
        assert!(contract.require_accepted("after").is_err());
        assert!(contract.continuation().require_accepted("before").is_err());
        assert!(TaskContract::default().require_accepted("legacy").is_ok());
    }
    #[test]
    fn workflow_waits_for_accepted_step_and_preserves_prior_stage_evidence() {
        let mut contract = TaskContract {
            requirements: vec![
                Requirement {
                    id: "first".into(),
                    title: "Reproduce".into(),
                    checkpoint: true,
                    receipt: None,
                },
                Requirement {
                    id: "second".into(),
                    title: "Fix and verify".into(),
                    checkpoint: true,
                    receipt: None,
                },
                Requirement {
                    id: "outcome".into(),
                    title: "Regression fixed".into(),
                    checkpoint: false,
                    receipt: None,
                },
            ],
            ..Default::default()
        };
        assert!(contract.advance("before").is_err());
        contract.requirements[0].receipt = Some(OutcomeReceipt {
            accepted: true,
            evidence: "manual".into(),
            note: "Reproduced".into(),
            tree: "before".into(),
            recorded_at: "now".into(),
        });
        assert!(contract.advance("changed").is_err());
        let mut next = contract.advance("before").unwrap();
        assert_eq!(next.step, 1);
        assert!(next.require_accepted("after").is_err());
        assert!(next.continuation().requirements[0].receipt.is_some());
        for index in [1, 2] {
            next.requirements[index].receipt = Some(OutcomeReceipt {
                accepted: true,
                evidence: "manual".into(),
                note: "Passed".into(),
                tree: "after".into(),
                recorded_at: "now".into(),
            });
        }
        assert!(next.require_accepted("after").is_ok());
        assert!(next.require_accepted("later edit").is_err());
        assert!(next.advance("after").is_err());
    }

    #[test]
    fn requirements_are_bounded_and_inputs_are_required() {
        let invalid = ProcessTemplate {
            steps: vec!["same".into(), "same".into()],
            ..Default::default()
        };
        assert!(invalid.validate().is_err());
        let selection = super::super::knowledge::ContextSelection {
            outcomes: vec!["Works".into()],
            ..Default::default()
        };
        let contract = TaskContract::build(&selection, &Default::default()).unwrap();
        assert_eq!(contract.requirements.len(), 1);
        assert!(contract.require_accepted("tree").is_err());
        let mut answer: RequirementAssessment = serde_json::from_value(serde_json::json!({"requirementId":"requirement-0","status":"met","summary":"Implemented; focused test passed","evidence":["src/example.rs"]})).unwrap();
        assert!(validate_assessments(&[answer.clone()], Some(&contract)).is_ok());
        assert!(contract.require_accepted("tree").is_err());
        assert!(validate_assessments(&[answer.clone(), answer.clone()], Some(&contract)).is_err());
        assert!(validate_assessments(&[answer.clone()], None).is_err());
        answer.requirement_id = "invented".into();
        assert!(validate_assessments(&[answer], Some(&contract)).is_err());
    }

    #[test]
    fn one_report_can_cover_twelve_steps_and_twelve_outcomes() {
        let contract = TaskContract {
            requirements: (0..24)
                .map(|index| Requirement {
                    id: format!("requirement-{index}"),
                    title: format!("Expectation {index}"),
                    checkpoint: index < 12,
                    receipt: None,
                })
                .collect(),
            ..Default::default()
        };
        let answers: Vec<_> = contract
            .requirements
            .iter()
            .map(|item| RequirementAssessment {
                requirement_id: item.id.clone(),
                status: AssessmentStatus::Unverified,
                summary: "Not yet verified".into(),
                evidence: vec![],
                level: None,
                reasoning: None,
                command: None,
                output: None,
                checked_level: None,
                check_note: None,
            })
            .collect();
        assert!(validate_assessments(&answers, Some(&contract)).is_ok());
        assert!(contract.require_accepted("tree").is_err());
    }

    #[test]
    fn saved_assessments_without_levels_load_unrated_and_the_contract_asks_for_levels() {
        let saved: RequirementAssessment = serde_json::from_value(serde_json::json!({
            "requirementId": "requirement-0", "status": "met", "summary": "Done", "evidence": []
        }))
        .unwrap();
        assert!(saved.level.is_none() && saved.checked_level.is_none());
        let value = serde_json::to_value(&saved).unwrap();
        assert!(value.get("level").is_none() && value.get("checkedLevel").is_none());
        let contract = TaskContract {
            requirements: vec![Requirement {
                id: "requirement-0".into(),
                title: "Works".into(),
                checkpoint: false,
                receipt: None,
            }],
            ..Default::default()
        };
        let text = contract.text();
        assert!(text.contains("reproduced") && text.contains("safety_fact"));
        let mut long = saved;
        long.output = Some("x".repeat(4001));
        assert!(validate_assessments(&[long], Some(&contract)).is_err());
    }

    #[test]
    fn scoped_restatement_skips_only_small_fully_specified_tasks() {
        let empty = TaskContract::default();
        let small =
            "### 🎯 Objective\nFix the typo in README.md.\n\n### 📐 Guidelines\n- Be brief.";
        let long = format!("### 🎯 Objective\n{}", "word ".repeat(200));
        assert_eq!(restatement_for("scoped", &empty, false, small), "");
        assert_eq!(
            restatement_for("scoped", &empty, false, &long),
            BATCHED_RESTATEMENT_CONTRACT
        );
        assert_eq!(
            restatement_for("scoped", &empty, true, small),
            BATCHED_RESTATEMENT_CONTRACT
        );
        let wrapper = "instructions ".repeat(100);
        let batch = |request: &str| {
            format!("Live session: Title\n{wrapper}\n\nUser message 1:\n{request}\n")
        };
        assert_eq!(
            restatement_for("scoped", &empty, false, &batch("Fix the typo.")),
            ""
        );
        assert_eq!(
            restatement_for("scoped", &empty, false, &batch(&"word ".repeat(200))),
            BATCHED_RESTATEMENT_CONTRACT
        );
        let required = TaskContract {
            requirements: vec![Requirement {
                id: "requirement-0".into(),
                title: "Keep the API".into(),
                checkpoint: false,
                receipt: None,
            }],
            ..Default::default()
        };
        assert_eq!(
            restatement_for("scoped", &required, false, small),
            BATCHED_RESTATEMENT_CONTRACT
        );
        assert_eq!(
            restatement_for("separate", &empty, false, small),
            RESTATEMENT_CONTRACT
        );
        assert_eq!(
            restatement_for("batched", &empty, false, small),
            BATCHED_RESTATEMENT_CONTRACT
        );
    }

    #[test]
    fn goal_restatements_are_trimmed_bounded_and_timestamped() {
        let understood: GoalRestatement = serde_json::from_value(serde_json::json!({
            "goal": "  Keep long titles   from widening the list ",
            "problem": "Titles push the sidebar wider",
            "smallest_change": "Truncate the title cell"
        }))
        .unwrap();
        let understood = understood.validated().unwrap();
        assert_eq!(understood.goal, "Keep long titles from widening the list");
        assert!(!understood.recorded_at.is_empty());
        assert_eq!(
            serde_json::to_value(&understood).unwrap()["smallestChange"],
            "Truncate the title cell"
        );
        let empty: GoalRestatement = serde_json::from_value(
            serde_json::json!({"goal": " ", "problem": "p", "smallestChange": "s"}),
        )
        .unwrap();
        assert!(empty.validated().is_err());
    }

    #[test]
    fn problem_reports_are_bounded_and_repeats_are_counted() {
        let report = |text: &str| {
            serde_json::from_value::<ProblemReport>(serde_json::json!({ "problem": text }))
                .unwrap()
                .validated()
        };
        assert!(report("  ").is_err());
        assert!(report(&"x".repeat(601)).is_err());
        let mut reports = Vec::new();
        report("The staging   API token is expired")
            .unwrap()
            .add_to(&mut reports);
        report("the staging API token is expired")
            .unwrap()
            .add_to(&mut reports);
        assert_eq!(reports.len(), 1);
        assert_eq!(reports[0].problem, "The staging API token is expired");
        assert_eq!(reports[0].count, 2);
        for n in 0..30 {
            report(&format!("Problem {n}"))
                .unwrap()
                .add_to(&mut reports);
        }
        assert_eq!(reports.len(), MAX_PROBLEMS);
        assert_eq!(reports.last().unwrap().count, 12);
        let claimed: ProblemReport = serde_json::from_value(
            serde_json::json!({ "problem": "p", "count": 9, "reportedAt": "never" }),
        )
        .unwrap();
        let claimed = claimed.validated().unwrap();
        assert_eq!(claimed.count, 1);
        assert_ne!(claimed.reported_at, "never");
    }
}
