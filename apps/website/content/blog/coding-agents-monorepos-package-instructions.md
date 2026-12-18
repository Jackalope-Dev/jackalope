---
title: "Coding Agents for Monorepos Without Conflicting Rules"
description: "Give coding agents for monorepos a package-specific brief that resolves instruction conflicts, limits edits, and identifies shared configuration."
author: "caden-sumner"
date: 2026-12-18
slug: "coding-agents-monorepos-package-instructions"
tags: ["coding agents", "monorepos", "project instructions", "AGENTS.md"]
image: "https://app.lopebase.com/api/content/images/051c2c16-b2c5-4a1f-9aaa-ceedc2951aaa/cover-49570b295913aae5.png"
image_alt: "Coding Agents for Monorepos Without Conflicting Rules"
image_kind: "title_card"
faq: [{"q":"Should every package have its own instruction file?","a":"No. Add one when the package has meaningful local rules. If it follows the root conventions without exceptions, another file adds maintenance without useful context."},{"q":"Should you launch the agent from the root or the package?","a":"Use the package directory when the target is known, after checking your agent’s instruction-discovery behavior. Start at the root when locating the implementation is part of the task, and require a package context brief before edits."},{"q":"What if the fix needs changes in another package?","a":"Pause and expand the brief. Inspect the second package’s instructions, identify its public interfaces and shared configuration, and approve specific additional edit paths before continuing."}]
---

Give your coding agent the target package’s rules before it edits anything. In a monorepo, root instructions can describe the whole repository while missing the package-specific commands, generated files, and public interfaces that matter to your task.

Use a package-specific brief to connect those layers. This guide covers how to identify applicable instructions, resolve conflicts, and confirm that the agent understands its edit boundary before you approve changes.

## Start With a Package Context Brief

Ask for a read-only inspection first. The output should name the target package, the instructions that apply, and any conflict that needs your decision. Here’s a reusable prompt for a fictional money-formatting package.

```text
Task: Prepare to fix negative-amount rounding in @acme/money.
Do not edit files yet.

Inspect:
- Root project instructions
- Instructions on the path to packages/money
- Additional instructions inside directories the task may touch
- Workspace configuration and relevant package manifests

Return a package context brief:
- Target package name and path
- Instruction files found, with their applicable directories
- Public entry points and generated files
- Package scripts relevant to this task
- Shared configuration inherited by the package
- Consumer code worth reading
- Proposed edit paths
- Conflicting or missing instructions

Proposed boundary:
- Read packages/money and relevant consumer code.
- Edit only packages/money/src and packages/money/test.
- Preserve public exports and function signatures.
- Do not change manifests, lockfiles, or shared configuration.

Stop if the task requires a wider edit boundary.
```

The read scope is deliberately broader than the edit scope. You want the agent to inspect how checkout uses the formatter without treating that inspection as permission to rewrite checkout.

Keep durable conventions in project instruction files. Put the current bug, proposed edit paths, and exceptions in the task brief. The guide to [AGENTS.md and CLAUDE.md project instructions](https://jackalope.dev/blog/agents-md-claude-md-project-instructions/) covers how to write those durable instructions.

## Establish Which Instructions the Agent Will Read

Instruction discovery depends on the agent. A file’s presence in the repository doesn’t establish that the agent has loaded it. Check the documented behavior for the agent you launch, then ask it to report the relevant paths.

### Codex and its working-directory instruction chain

Codex discovers instructions along the path from the project root to its working directory. Its [AGENTS.md documentation](https://developers.openai.com/codex/guides/agents-md) describes discovery order and the precedence of `AGENTS.override.md` within a directory.

This fits packages with their own instructions when you launch Codex from the intended package directory. Starting at the repository root does not put every nested package instruction file in that startup chain.

**Best for:** Tasks with a known target package and a deliberate launch directory.

For example, inspect the root and package instructions, then launch from the package:

```bash
cd packages/money
codex
```

If the task later reaches another package, inspect that package’s instructions before allowing edits there. Don’t assume the initial instruction chain covers the expanded task.

### Claude Code and directory-scoped memory

Claude Code uses `CLAUDE.md` files for project instructions. Its [memory documentation](https://code.claude.com/docs/en/memory) explains how ancestor instructions load and how instructions in subdirectories load when Claude reads files there.

This fits work that begins at the monorepo root and moves into a package. The tradeoff is that package-specific context may arrive during exploration rather than at the start of the conversation.

**Best for:** Tasks that need repository-wide exploration before the target package is certain.

For example, launch at the root and explicitly request a package inspection:

```bash
claude
```

Then ask it to read `packages/money/CLAUDE.md`, if present, before proposing edits. Have it include that path in the package context brief.

## Resolve Conflicts Before They Become Changes

Separate instruction conflicts from legitimate local differences. A root instruction might say to use the repository’s test runner, while a package instruction names that package’s test command. Those can agree. A root instruction forbidding generated-file edits and a package instruction requesting direct edits to generated output need clarification.

Consider this example:

```text
Root instructions:
Do not edit generated files. Update their source and regenerate.

Package instructions:
For formatter changes, update src/generated/formats.ts.

Package inspection:
src/generated/formats.ts has a generated-file header.
The package manifest contains a generation script.
```

Ask the agent to report the conflicting file paths and the proposed resolution. Check the generator source before authorizing a change. Don’t let the agent silently choose whichever instruction makes the task easier.

Avoid copying the full root instructions into every package. Repeated rules create more places for guidance to disagree. Package instructions should explain local differences, such as a required build prerequisite, a generated directory, or a public API that must remain stable.

If you use multiple agents, record the resolved decision in a shared, durable place when it applies beyond this task. Coordination between simultaneous tasks is a separate concern covered by the [parallel coding-agent workflow](https://jackalope.dev/blog/run-ai-coding-agents-in-parallel/).

## Trace Package Boundaries Beyond Directory Names

![A target package has editable source files while shared configuration, generated files, and a consumer package remain outside its edit boundary.](https://app.lopebase.com/api/content/images/051c2c16-b2c5-4a1f-9aaa-ceedc2951aaa/0-97f513d71d941978.png)

A directory named `packages/money` is a starting point. Inspect its manifest to establish its package name, exports, scripts, and declared relationships. Confirm workspace membership through `pnpm-workspace.yaml` in a pnpm repository, as described in the [pnpm workspace documentation](https://pnpm.io/workspaces).

Then trace shared configuration. A package’s TypeScript configuration might extend a root file. Its lint command might use a repository-wide configuration. Its generated types might come from a schema owned elsewhere.

Record those relationships without expanding edit permission:

| Item found | What belongs in the brief |
| --- | --- |
| Public export in `package.json` | Interface the fix must preserve |
| Root configuration inherited by the package | Shared file the agent may inspect but cannot edit |
| Generated-file header | Source or generation step to investigate |
| Consumer importing the formatter | Usage to read before changing behavior |
| Package-local instruction file | Additional rules for the proposed edit paths |

In Jackalope, the interactive codebase map can help you inspect this structure before assigning the task. Each task gets its own Git worktree, so the approved brief can accompany a separate working tree. Still require the agent to identify instructions and boundaries explicitly. A worktree separates file changes; it doesn’t establish which rules apply.

The brief is also a behavioral boundary, not filesystem enforcement. Use the [coding-agent sandboxing guide](https://jackalope.dev/blog/coding-agent-sandboxing/) when you need restrictions the process cannot simply ignore.

## Test the Brief Before Approving Implementation

Use one bounded task to check whether your instructions are usable. Ask the agent for its package context brief, then compare that brief against the repository yourself.

Check that every proposed edit path has applicable instructions accounted for. Confirm that the named scripts exist in the relevant manifest. Open any claimed generated file and locate its source. Verify that a consumer path actually imports or otherwise uses the package.

Approve implementation only after the unresolved items are closed. A useful approval is specific:

```text
Approved:
- Edit packages/money/src and packages/money/test.
- Follow the root and money-package instructions identified above.
- Read checkout usage to preserve the existing formatter contract.

Not approved:
- Shared configuration changes
- Public export changes
- Generated-file edits

Stop and explain if the fix requires any of those changes.
```

If the agent discovers another package needs an edit, repeat the instruction check for that package before widening the boundary. Once implementation is complete, use the [coding-agent pull request workflow](https://jackalope.dev/blog/coding-agent-pull-request-workflow/) for evidence and review. The package context brief should explain why the changed files belong to the task.

## FAQ

### Should every package have its own instruction file?

No. Add one when the package has meaningful local rules. If it follows the root conventions without exceptions, another file adds maintenance without useful context.

### Should you launch the agent from the root or the package?

Use the package directory when the target is known, after checking your agent’s instruction-discovery behavior. Start at the root when locating the implementation is part of the task, and require a package context brief before edits.

### What if the fix needs changes in another package?

Pause and expand the brief. Inspect the second package’s instructions, identify its public interfaces and shared configuration, and approve specific additional edit paths before continuing.
