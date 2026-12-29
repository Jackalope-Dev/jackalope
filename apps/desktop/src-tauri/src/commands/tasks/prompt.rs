// Facts and contracts the agent cannot infer from the workspace. Working-style advice
// belongs to the native harness, which is tuned per model release; matched trials showed
// added workflow guidance slowing native agents without improving outcomes.
const CORE: &str = "Jackalope task context: Use the assigned workspace; preserve user intent, existing work and repository instructions. Jackalope commits and merges work the user reviews, so leave changes uncommitted unless the user or repository instructions ask you to commit, push, merge, open a pull request or deploy; then do it as part of the task. Do not force-push or delete the workspace. Permission denials prohibit retries or bypasses; continue independent authorized work. Use the supplied question tool for blocking decisions and retrieve the answer. Do not weaken tests to fit a change. Report the outcome, changed files, checks actually performed and unresolved issues. If files changed, end with: Commit message: <imperative summary of actual changes>.\n";

/// Shell-scripted edits bypass the per-file permission check and edit tracking, and a
/// captured screenshot is evidence only once it has been compared with the request.
const EVIDENCE: &str = "Change files with the edit and write tools, not shell scripts or heredocs, so Jackalope can check and track each edit. Before reporting visual work as done, compare your screenshots with the request.\n";

/// A watcher or server left running keeps rebuilding and holding ports after the task ends.
/// The permission check approves `kill $PID` and `kill -- -$PGID` but asks about literal IDs.
const PROCESSES: &str = "Run servers and watchers without file watching when possible, such as --no-watch. Wait for readiness by polling a port, URL or plain-text marker, not colored log output. Before finishing, stop every process you started and its children; kill $PID and kill -- -$PGID with a saved ID need no approval.\n";

const WORKFLOW_GUIDANCE: &str = "Use supplied context, batch independent reads, and expand investigation when needed. Complete implementation before batching required checks, except when repository instructions or a necessary diagnostic require an earlier check. Recheck changed code or failed checks; preserve successful unchanged evidence. Keep small or coupled tasks with one agent; delegate only permitted independent work whose benefit exceeds coordination and duplicate context costs.\n";

/// `JACKALOPE_SCOPE_GUARD=on` restores the workflow and scope guidance for comparison runs.
pub(super) fn workflow_guidance() -> bool {
    crate::commands::experiments::is(crate::commands::experiments::Experiment::ScopeGuard, "on")
}

pub(super) const SCOPE_GUIDANCE: &str = "\nSeparate required outcomes from suggested implementation options. Choose the smallest complete change that meets the requirements and preserves existing contracts. Add persistence, new abstractions, dependency changes or unrelated defaults only when the task requires them. Inspect existing regression coverage; do not weaken tests to fit a patch. Read relevant symbols/ranges first, expanding to callers and full files when needed. Select checks that cover the changed behavior and its dependents, plus every user/repository-required check. A necessary early reproduction is useful; repeated unchanged full builds are not. Before finishing, inspect the final diff for scope and compatibility regressions and state any unverified requirements.\n";

pub(super) fn lean_preamble() -> String {
    lean_contract(workflow_guidance())
}

/// Claude receives the lean contract as one command-line argument, and Windows refuses a
/// line break in an argument to a .cmd shim such as npm's `claude.cmd`, so the parts
/// share one line.
fn lean_contract(workflow: bool) -> String {
    let parts = [
        CORE,
        EVIDENCE,
        PROCESSES,
        if workflow { WORKFLOW_GUIDANCE } else { "" },
    ];
    let line = parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    format!("{line}\n")
}

/// The facts and boundaries a managed lead needs beyond the lean contract. Which work to
/// delegate and how to divide it are left to the agent, as working style is for ordinary
/// tasks; `JACKALOPE_MANAGED_GUIDANCE=full` restores the earlier workflow and delegation
/// guidance for comparison runs.
const MANAGED: &str = "A client timeout does not stop a running check: let it finish before editing its workspace or starting another. Jackalope automatic task coordination: you lead and own the complete request. Delegate only when independent work is worth the extra time and usage; do not ask the user whether to split it, and follow any user or repository limit on delegation, including plan-only or read-only scope. Use only subagent tools already available and permitted in this session, without recursive teams; do not start other agent CLIs, create Jackalope queue tasks, switch accounts or create worktrees to stand in for missing subagent tools. Workers keep this session's account, model, workspace and permissions, and leave committing, pushing, merging and deploying to you. You check and verify the combined result, and wait for or stop every worker before finishing. Report only results, checks and usage the provider reported.\n";

pub(super) fn managed_preamble() -> String {
    if crate::commands::experiments::is(
        crate::commands::experiments::Experiment::ManagedGuidance,
        "full",
    ) {
        return preamble();
    }
    format!("{}{MANAGED}", lean_contract(false))
}

fn preamble() -> String {
    format!("Jackalope task context: Work in the current workspace. Preserve the user's intent and follow repository instructions. Do not delete the workspace. In your final response explain the outcome, changed files, verification actually performed, and anything unresolved. For clarification use the supplied Jackalope question tool and retrieve the answer. Respect permission denials: do not repeat or bypass the denied action. Continue independent authorized work when useful and report what remains blocked.\n{EVIDENCE}{PROCESSES}{}{}\nJackalope commits and merges work the user reviews. Leave changes uncommitted unless the user or repository instructions ask you to commit, push, merge, open a pull request or deploy; then do it as part of the task, without force-pushing. If files changed, end your result with: Commit message: <imperative summary of the actual changes>.\n", super::efficiency::INSTRUCTIONS, super::delegation::INSTRUCTIONS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lean_contract_is_one_line_with_or_without_workflow_guidance() {
        for workflow in [false, true] {
            let contract = lean_contract(workflow);
            assert!(!contract.trim_end().contains(['\r', '\n']), "{contract:?}");
            assert!(contract.ends_with('\n'));
        }
    }

    #[test]
    fn focused_and_managed_launches_both_stop_their_background_processes() {
        for contract in [
            lean_contract(false),
            lean_contract(true),
            managed_preamble(),
            preamble(),
        ] {
            assert!(contract.contains(PROCESSES.trim()), "{contract}");
        }
    }

    #[test]
    fn the_managed_contract_keeps_its_boundaries_without_workflow_advice() {
        let contract = managed_preamble();
        for boundary in [
            CORE.trim(),
            "Do not weaken tests",
            "do not start other agent CLIs",
            "leave committing, pushing, merging and deploying to you",
            "wait for or stop every worker",
            "A client timeout does not stop a running check",
        ] {
            assert!(contract.contains(boundary), "{boundary}");
        }
        for advice in [
            "batch independent",
            "final verification phase",
            "Prefer a small number",
        ] {
            assert!(!contract.contains(advice), "{advice}");
        }
    }

    #[test]
    fn every_contract_lets_a_requested_commit_or_push_through() {
        for contract in [lean_contract(false), managed_preamble(), preamble()] {
            assert!(
                contract
                    .contains("unless the user or repository instructions ask you to commit, push"),
                "{contract}"
            );
            assert!(!contract.contains("do not merge, push"), "{contract}");
            assert!(
                !contract.contains("Do not commit, merge, push"),
                "{contract}"
            );
            assert!(!contract.contains("no-commit"), "{contract}");
        }
    }

    #[test]
    fn initial_tools_require_a_complete_small_successful_catalog() {
        let mut catalog = serde_json::json!({"tools":[{"tool":{"name":"read"},"handle":"a"}],"total":1,"errors":[],"nextOffset":null});
        assert!(small_tool_catalog(&catalog).is_some());
        catalog["total"] = serde_json::json!(2);
        assert!(small_tool_catalog(&catalog).is_none());
        catalog["total"] = serde_json::json!(1);
        catalog["errors"] = serde_json::json!([{"server":"failed"}]);
        assert!(small_tool_catalog(&catalog).is_none());
        catalog["errors"] = serde_json::json!([]);
        catalog["tools"][0]["description"] = serde_json::json!("x".repeat(6000));
        assert!(small_tool_catalog(&catalog).is_none());
    }
}
pub(super) fn small_tool_catalog(catalog: &serde_json::Value) -> Option<String> {
    let tools = catalog["tools"].as_array()?;
    if tools.is_empty()
        || tools.len() > 4
        || catalog["total"].as_u64()? != tools.len() as u64
        || !catalog["errors"].as_array()?.is_empty()
        || !catalog["nextOffset"].is_null()
    {
        return None;
    }
    let text = serde_json::to_string(tools).ok()?;
    (text.len() <= 6000).then_some(text)
}
