---
title: "Coding Agent Pull Request Workflow You Can Audit"
description: "Build a coding agent pull request workflow with a task brief, draft PR commands, evidence requirements, and human approval before merge."
author: "caden-sumner"
date: 2026-12-08
slug: "coding-agent-pull-request-workflow"
tags: ["coding agents", "pull requests", "GitHub", "code review", "Git"]
image: "https://app.lopebase.com/api/content/images/10b79d07-a80b-4dc9-9477-9d3ca47383be/cover-3e270c43d75e9852.png"
image_alt: "Coding Agent Pull Request Workflow You Can Audit"
image_kind: "title_card"
faq: [{"q":"Should a coding agent open draft or ready PRs?","a":"Use drafts by default. Let the agent prepare the change and evidence, then have a human decide when the PR deserves reviewer attention."},{"q":"Can the agent commit and push its changes?","a":"Yes, if you explicitly authorize those actions for the task branch. Keep direct pushes to the target branch outside this workflow, and require inspection of the files included in each commit."},{"q":"Should every agent task become a separate PR?","a":"Only when it produces an independently useful change. Keep a bug fix and its regression test together. Separate unrelated outcomes even if one agent implemented them in the same session."},{"q":"What happens if the agent pushes after approval?","a":"Review the new changes and refresh affected verification evidence. Treat the previously approved SHA as historical evidence, not permission to merge whatever is now at the branch head."}]
---

Give the agent a bounded change, let it prepare a draft pull request, and keep approval and merge with a human. Require the PR to explain the requested behavior, identify the exact revision tested, and expose anything still unverified.

This coding agent pull request workflow takes you from task brief to merge without turning the reviewer into the person who reconstructs the agent's session. The commands below assume GitHub, an authenticated GitHub CLI, and a repository whose target branch is `main`.

## Use These Gates From Task to Merge

Treat each gate as a decision. If the evidence is missing, leave the PR at that gate.

| Gate | What the agent provides | Your decision |
| --- | --- | --- |
| Task accepted | Outcome, scope, acceptance criteria | Is this one independently useful change? |
| Draft opened | Focused commits and a complete PR description | Is the patch ready for someone's attention? |
| Review requested | Current checks, tested revision, known gaps | Does the evidence support the requested behavior? |
| Corrections complete | A response to each finding and updated evidence | Were the actual findings addressed? |
| Merge authorized | Approved revision and satisfied repository requirements | Is this exact change ready to land? |

Use one task branch and one PR per independently useful outcome. Keep unrelated cleanup out. If a prerequisite deserves separate review, land it first rather than burying it inside the feature.

## Write a Brief That Ends at a Draft PR

Specify the stopping point before implementation starts. A useful default is to let the agent edit, test, commit, push its task branch, and open a draft. You decide when to request review and when to merge.

Here is an illustrative brief for a CSV parser bug:

```text
Outcome
Reject duplicate CSV column names with an actionable error.
Preserve imports that have unique column names.

Scope
Change the CSV parser and its existing tests.
Do not refactor the import UI or add dependencies.

Acceptance
Cover duplicate names, unique names, and the existing
case-sensitivity behavior. Preserve that behavior.

Verification
Use the repository's documented test and lint commands.
Record exact commands, results, and anything not checked.

Delivery
Commit only files needed for this fix.
Push the task branch and open a draft PR against main.
Include the tested commit SHA and remaining uncertainty.
Stop after opening the draft. Do not merge.
```

If the agent discovers that fixing the parser requires changing a public API, have it return that decision before expanding the patch. Keep reusable delivery rules in your [project instructions](https://jackalope.dev/blog/agents-md-claude-md-project-instructions/), with the task's acceptance criteria in the brief.

## Establish the Branch and Inspect the Actual Patch

Start from a clean checkout. Inspect `git status --short` before continuing and handle existing edits separately. The example creates a task branch from the fetched target branch with Git's documented [`switch -c`](https://git-scm.com/docs/git-switch) command.

```bash
git status --short
git fetch origin
git switch -c agent/reject-duplicate-csv-columns origin/main
```

After implementation, inspect both the proposed commit and the working tree. These commands answer different questions:

```bash
git status --short
git diff
git diff --cached
git diff --stat origin/main...HEAD
git diff origin/main...HEAD
```

The triple-dot comparison shows committed changes from the common ancestor of `origin/main` and `HEAD`. It excludes uncommitted edits, which is why the status and working-tree checks matter. See the [Git diff documentation](https://git-scm.com/docs/git-diff).

Make unexpected files a stop condition. A parser fix that includes a lockfile rewrite needs an explanation before it becomes a review request. Ask the agent to remove unrelated changes or explain the requirement that connects them.

## Attach Evidence to the Revision Being Reviewed

Ask for a PR description a reviewer can use without reading the conversation. Save this template outside the repository, then replace every placeholder before publishing:

```text
Requested behavior
<What should change for the user or caller?>

Implementation
<Main approach and affected entry points.>

Scope boundaries
<Related behavior deliberately left unchanged.>

Verification
- Tested commit: <full SHA>
- Command: <exact command>
  Result: <observed result or link to output>
- Regression case: <input and expected behavior>
- Not checked: <specific gap and reason>

Reviewer attention
<Decisions, compatibility concerns, or uncertain assumptions.>

Related issue
<Issue reference, if applicable.>
```

Record observed results only. An intended test belongs under “Not checked” until it runs. For the CSV example, ask for evidence that duplicate headers fail and that valid imports still succeed. “Tests pass” alone doesn't tell the reviewer which promise was exercised.

Prefer checks on a clean, committed revision. If the agent changes code after testing, require new evidence for the affected behavior. Use the [AI-generated code review checklist](https://jackalope.dev/blog/review-ai-generated-code-checklist/) for the inspection itself.

Jackalope brings finished agent work back with its checks and evidence for review. Use that handoff to prepare the PR description, then confirm that the GitHub branch contains the same changes. The [handoff guidance](https://jackalope.dev/blog/parallel-work-clearer-handoffs/) explains what the reviewer needs to receive. You still make the approval and merge decisions.

## Open the Draft With an Explicit Base and Head

Once the intended files are committed and checked, push the task branch. In this example, `/tmp/csv-pr-body.md` contains the completed description. Replace that path with your own local file.

```bash
git push -u origin agent/reject-duplicate-csv-columns

gh pr create \
  --draft \
  --base main \
  --head agent/reject-duplicate-csv-columns \
  --title "Reject duplicate CSV column names" \
  --body-file /tmp/csv-pr-body.md
```

The [GitHub CLI PR creation documentation](https://cli.github.com/manual/gh_pr_create) defines these flags. Explicit base and head values make the intended comparison visible in the command. Supplying a body file also gives you a description you can inspect before publication.

Have the agent return the PR URL and stop. Before requesting review, check the rendered description, target branch, changed files, and available CI results. A draft with a missing verification section stays a draft.

## Route Review Findings Through the Same PR

When the handoff is complete, mark the PR ready with `gh pr ready`, as documented in the [GitHub CLI reference](https://cli.github.com/manual/gh_pr_ready). Run it from the task branch or supply the PR number explicitly.

Give the agent bounded corrections that preserve the original scope. For example:

```text
Address the review finding about repeated headers after
whitespace normalization. Preserve case sensitivity.
Add a regression case and rerun the affected checks.
Update the PR's tested SHA and verification results.
Do not resolve the review thread or merge the PR.
```

Keep corrections on the same branch so the reviewer can follow the discussion. Prefer follow-up commits during review unless the repository requires another approach. Avoid asking for unrelated cleanup while fixing a blocking finding.

For each finding, require a response that identifies the correction and its evidence, or explains why no correction was made. The reviewer checks that response before resolving the thread. If new work expands the original acceptance criteria, decide explicitly whether it belongs in this PR.

## Merge Only the Approved Revision

Use repository controls alongside the brief. GitHub's [branch protection settings](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/managing-protected-branches/about-protected-branches) support required reviews, required checks, and dismissal of stale approvals. Configure the requirements your repository needs rather than relying on an instruction to stop.

From the task branch, inspect checks with:

```bash
gh pr checks --required --watch
```

The [`gh pr checks` documentation](https://cli.github.com/manual/gh_pr_checks) explains that `--required` filters to required checks and `--watch` waits for completion. Also inspect whether the checks relevant to this change actually ran.

Record the full commit SHA you approved. For a repository that permits squash merging and doesn't require a merge queue, the human merger can use:

```bash
# Set this to the full SHA you reviewed, not a newly fetched value.
REVIEWED_SHA="<full-approved-commit-sha>"
gh pr merge --squash --match-head-commit "$REVIEWED_SHA"
```

The [`--match-head-commit` flag](https://cli.github.com/manual/gh_pr_merge) requires the PR head to match that SHA. It prevents this command from merging a newer push you haven't approved. If your repository requires a merge queue, use that established path instead.

## Try the Workflow on One Bounded Fix

Choose a bug with a reproducible input and an existing test location. Fill in the brief, authorize draft creation, and inspect the resulting PR before requesting review.

Check whether you can answer these questions from the PR alone: what was requested, what changed, which revision was tested, what remains unverified, and who approved it. Fix missing handoff information before giving the agent another task.

## FAQ

### Should a coding agent open draft or ready PRs?

Use drafts by default. Let the agent prepare the change and evidence, then have a human decide when the PR deserves reviewer attention.

### Can the agent commit and push its changes?

Yes, if you explicitly authorize those actions for the task branch. Keep direct pushes to the target branch outside this workflow, and require inspection of the files included in each commit.

### Should every agent task become a separate PR?

Only when it produces an independently useful change. Keep a bug fix and its regression test together. Separate unrelated outcomes even if one agent implemented them in the same session.

### What happens if the agent pushes after approval?

Review the new changes and refresh affected verification evidence. Treat the previously approved SHA as historical evidence, not permission to merge whatever is now at the branch head.
