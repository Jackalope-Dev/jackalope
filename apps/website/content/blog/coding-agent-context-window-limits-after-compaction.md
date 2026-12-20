---
title: "Coding Agent Context Window Limits After Compaction"
description: "Coding agent context window limits can interrupt task continuity; use a read-only audit to restore constraints and verify what remains."
author: "caden-sumner"
date: 2026-12-20
slug: "coding-agent-context-window-limits-after-compaction"
tags: ["coding agents", "context windows", "compaction", "project context"]
image: "https://app.lopebase.com/api/content/images/0d19747d-bd90-4639-a920-9e4d8a1d09fc/cover-a2ffba986b82f35d.png"
image_alt: "Coding Agent Context Window Limits After Compaction"
image_kind: "title_card"
faq: [{"q":"Should I Paste the Entire Conversation Back In?","a":"Start with the brief, approved decisions, recovery note, and relevant files. Retrieve a specific earlier message when a decision needs clarification. Avoid replaying unrelated investigation history."},{"q":"What If the Summary and Current Code Disagree?","a":"Use the code to establish current implementation state and the approved requirements to establish intended behavior. Record the mismatch. Don't silently rewrite either account to make them agree."},{"q":"Do I Need to Rerun Every Check After Compaction?","a":"Base that decision on what changed and what evidence you can inspect. Treat an unavailable result as unverified. Rerun stale checks when relevant changes invalidate their earlier results."}]
---

After a coding agent compacts a long conversation, ask it to reconstruct the current task before it edits again. Check its understanding against the original requirements, current files, and saved command results.

This is a recovery procedure for one continuing task. You'll separate confirmed decisions from assumptions, identify stale evidence, and give the agent one verified next action without replaying the entire conversation.

## Check What Survived Before Resuming Edits

![A compacted conversation is checked against requirements, source files, and saved results before editing resumes.](https://app.lopebase.com/api/content/images/0d19747d-bd90-4639-a920-9e4d8a1d09fc/0-a051c2799b52fa49.png)

Use this table as a read-only audit after compaction. Ask the agent to supply a source for each answer, rather than answering from the conversation summary alone.

| Task detail | Source to inspect | Acceptable recovery result |
| --- | --- | --- |
| Requested outcome | Original brief or approved task notes | The same outcome, without added work |
| Behavioral constraints | Approved requirements and relevant tests | Each constraint is explicit; gaps stay unresolved |
| Decisions already made | Decision notes or the original approval | Approved decisions stay separate from proposals |
| Current implementation state | Current source files | Completed work is distinguished from planned work |
| Verification status | Saved command output and subsequent edits | Results are marked current, stale, or unavailable |
| Next action | Reconciled task state | One specific action with no unresolved prerequisite |

A context window is measured in tokens, rather than a fixed number of files or messages. Anthropic's [context window documentation](https://platform.claude.com/docs/en/build-with-claude/context-windows) explains how conversation content, tool use, and responses fit within that limit.

Compaction addresses capacity. In Claude Code, it summarizes the conversation as the session approaches its auto-compaction boundary, as described in [how Claude Code works](https://code.claude.com/docs/en/how-claude-code-works). Treat the resulting summary as a starting point for recovery. Require fresh inspection before authorizing further changes.

## Keep a Small Record of Decisions and Uncertainty

For this workflow, keep a short task-local recovery note somewhere you can explicitly ask the agent to read. Its filename has no special meaning, and you shouldn't assume an agent loads it automatically.

Record what would change the next action. Leave out the investigation transcript, repeated search results, and explanations that the source code already provides.

For example, suppose the task is to fix whitespace handling in `normalizeDate` while preserving its existing empty-input behavior. A useful note could look like this:

```text
Outcome
- Fix whitespace handling in normalizeDate.

Approved constraints
- Empty input must still return null.
- Preserve the existing invalid-input error behavior.
- Do not change the public export name.

Current state
- Investigation complete.
- Implementation status must be checked against current files.

Open question
- Whitespace-only input behavior has not been approved.

Verification
- No current passing result recorded.

Next action
- Inspect the implementation and relevant tests.
- Report whether the open question blocks the proposed fix.
```

This example deliberately leaves uncertainty visible. Don't let the agent turn “not yet decided” into a plausible default during summarization.

Keep lasting repository conventions separate from temporary task state. The guide to [AGENTS.md and CLAUDE.md project instructions](https://jackalope.dev/blog/agents-md-claude-md-project-instructions/) covers where shared rules belong. An unresolved question about this particular bug belongs in the recovery note.

## Ask for Reconstruction With Sources

After compaction, send a bounded recovery request before saying “continue.” Use a prompt like this:

```text
Recover the task state before making further changes.

Read the original brief, the task-local recovery note,
and the current implementation and relevant tests.

Do not edit files, run formatters, or start test commands yet.

Report:
- The requested outcome and approved constraints.
- Decisions that have explicit approval.
- What the current files show is already implemented.
- Checks with saved results, and whether later edits affect them.
- Contradictions, missing evidence, and unresolved questions.
- The single next action you recommend.

Give a file location or other source for each factual claim.
Do not fill missing decisions with assumptions.
```

Review whether the sources actually support the report. A test that covers empty strings doesn't automatically answer what should happen with whitespace-only strings. A comment describing intended behavior doesn't establish what the implementation currently does.

Also distinguish a source from an interpretation. “The brief requires empty input to return `null`” is a requirement. “Whitespace-only input should count as empty” is an interpretation unless the brief or an approved decision says so.

When those disagree, resolve the disagreement before editing. Don't ask the agent to choose whichever version makes its existing patch easier to finish.

## Separate Remembered Progress From Current Evidence

![An earlier passing check is separated from a later source change that still needs verification.](https://app.lopebase.com/api/content/images/0d19747d-bd90-4639-a920-9e4d8a1d09fc/1-5bc6bb70e527fdf9.png)

Suppose the recovered summary says the whitespace fix is complete and all checks passed. The recovery note says implementation status is unknown. Inspect the current files and locate the claimed check result before accepting either account.

Use Git to orient the inspection:

```sh
git status --short
git diff
git diff --cached
```

[Git status](https://git-scm.com/docs/git-status) identifies staged changes, unstaged changes, and untracked files that aren't ignored. Use that inventory to decide which files need inspection, including any new test file.

The two diff commands show different comparisons. Ordinary `git diff` shows unstaged changes relative to the index; `git diff --cached` shows staged changes relative to the current commit. Neither displays the contents of ordinary untracked files. The [Git diff documentation](https://git-scm.com/docs/git-diff) explains those boundaries.

Don't infer task completion from an empty diff. Read the relevant implementation too. The recovery question is whether the requested behavior exists in the current files.

For check results, use explicit labels:

- **Current:** The saved result covers the relevant code and setup, with no subsequent change that invalidates it.
- **Stale:** Relevant code or setup changed after the recorded run.
- **Unavailable:** No result can be inspected, or the command's completion is unknown.

These are review labels for this procedure. Ask the agent to explain its classification. “Tests passed earlier” isn't enough to identify which command ran or which implementation it checked.

## Resume From One Verified Next Action

Once you've reconciled the task state, replace the recovery note's stale entries with the confirmed state. Preserve unresolved questions. Then authorize one next action, such as inspecting a particular caller, asking for a behavior decision, or running the repository's relevant check.

For the whitespace example, you might approve this next step:

```text
The empty-input constraint is confirmed.
Whitespace-only behavior is still undecided.

Inspect the existing whitespace-related tests and callers.
Report the compatibility implications of each behavior.
Do not change the implementation yet.
```

If compaction hasn't happened yet, Claude Code also supports supplying a focus to `/compact`, for example:

```text
/compact Preserve approved constraints, unresolved decisions, current implementation state, and verification evidence.
```

Use that focus to state what matters, then perform the same recovery audit afterward. Don't make acceptance depend on the summary retaining every detail.

If the session is stalled or commands are failing, start with [coding agent troubleshooting](https://jackalope.dev/blog/coding-agent-troubleshooting/) instead of assuming missing context caused the problem. If your real problem is coordinating several tasks, the guide to [running coding agents in parallel](https://jackalope.dev/blog/run-ai-coding-agents-in-parallel/) covers task independence and review capacity.

Before permitting the next edit, check the recovered outcome, constraints, implementation state, and next action yourself. Leave any unsupported claim marked unresolved.

## FAQ

### Should I Paste the Entire Conversation Back In?

Start with the brief, approved decisions, recovery note, and relevant files. Retrieve a specific earlier message when a decision needs clarification. Avoid replaying unrelated investigation history.

### What If the Summary and Current Code Disagree?

Use the code to establish current implementation state and the approved requirements to establish intended behavior. Record the mismatch. Don't silently rewrite either account to make them agree.

### Do I Need to Rerun Every Check After Compaction?

Base that decision on what changed and what evidence you can inspect. Treat an unavailable result as unverified. Rerun stale checks when relevant changes invalidate their earlier results.
