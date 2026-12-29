# Agent support and acceptance

Jackalope has native Codex, Claude Code, Grok Build, OpenCode, Kimi Code, Antigravity and
Gemini CLI adapters.
The agent catalog `src/lib/agents.json` holds each agent's names, executable,
install package, update command, sign-in directory and variables, protocol and
capabilities; native code reads it through `commands/agents.rs` and the desktop through
`src/lib/agent-catalog.ts`. Its `features` record is the one statement of
[what each agent gets](#what-each-agent-gets). New agents need a real CLI protocol adapter, not just
a catalog entry. Manually configured executables must implement their
selected adapter's CLI contract.

Antigravity uses `agy` with streamed events, exact-session continuation and the
existing CLI sign-in. See [Antigravity support](ANTIGRAVITY.md) for permissions,
account limits and verification, and [orchestration capabilities](ORCHESTRATION-CAPABILITIES.md)
for shared tools and notification coverage.

## What each agent gets

Each catalog entry has a `features` record with a level for every row below, and a
`featureNotes` entry saying what is missing for every level that is not full. Native
code reads them with `AgentSpec::feature` and `feature_note`; tests in
`commands/agents.rs` keep the record in step with the adapters (bridge kind,
connection types, effort flags, plugin delivery, side questions, install). Change the
record with the adapter, not after it.

The app shows the same record: on the Agents page an agent's menu opens **What it gets
in Jackalope**, and Agent Configuration shows it for the selected adapter, as what works
in full, what is partial and what is not available, each with its note
(`components/agents/AgentSupport.tsx`). The same menu offers **Update…** for an installed
agent whose catalog entry has an `updateCommand`: the dialog shows that command, and
after the person clicks Update the native `agent_update` command runs it in an owned
terminal with its output visible, then agents are checked again. Only npm or the agent's
own executable is run; a catalog command naming any other program is refused, and an
agent without an update command (an ACP agent) has no Update item.

F is full, P is partial, – is none.

| Feature | Codex | Claude Code | Grok | Kimi Code | OpenCode | Antigravity | Gemini CLI | ACP agent |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Start a task with live activity | F | F | F | F | F | F | P | F |
| Continue the saved conversation | F | F | F | F | F | F | F | F |
| Warm process between turns | F | P | – | – | P | – | – | – |
| Model choice | F | F | F | F | F | F | P | P |
| Reasoning effort | F | F | P | – | P | P | – | – |
| Pasted images, by path | F | F | F | F | F | F | F | F |
| Questions to the person | F | F | P | F | F | P | F | F |
| Permission prompts | F | F | – | F | F | – | – | F |
| Jackalope tools (coordination, browser, desktop, devices) | P | F | P | F | F | P | F | F |
| The person's connections | P | F | P | F | F | P | P | P |
| Skills | F | F | P | P | P | – | P | – |
| Plugins | P | F | P | P | P | – | P | – |
| Project instructions and context | F | F | F | F | F | F | F | F |
| Usage | F | F | F | P | P | F | P | P |
| Context window | F | F | – | – | – | – | – | – |
| Edit from an earlier turn | F | F | – | – | – | – | – | – |
| Plan without edits, enforced by the CLI | F | F | P | P | P | P | P | P |
| Side questions | F | F | – | – | – | – | – | – |
| Conversations from outside Jackalope | F | F | – | – | – | – | – | – |
| Sign-in checked before a task | F | F | F | F | – | P | P | – |
| Install from the app | F | F | F | F | F | – | F | – |

Every adapter runs its CLI headless; none drives the CLI's own terminal interface.

What the partial and missing cells mean:

- **Jackalope tools and questions.** Grok and Antigravity have no per-process MCP
  setting, so they reach the bridge over authenticated HTTP, which needs a shell or
  network tool the CLI permits. Every other agent gets the bridge as MCP tools. Codex
  browser actions may need Codex's own approval.
- **Connections.** Claude Code, Kimi Code and OpenCode take stdio, HTTP and legacy SSE
  directly. Codex and ACP agents take stdio and HTTP. Grok, Antigravity and Gemini CLI
  use selected connections through [on-demand discovery](MCP-DISCOVERY.md) only.
- **Reasoning effort.** Codex and Claude Code get the task approach's level and any
  level chosen in the composer. Grok (`--reasoning-effort`) and Antigravity (`--effort`)
  get low, medium or high only when a level is chosen; the task approach alone leaves
  their own default. OpenCode follows the task approach through the model's variants.
- **Skills.** Skill Sync covers Claude Code's and Codex's folders and the shared
  `.agents/skills` folders. Grok, Kimi Code, OpenCode and Gemini CLI read the personal
  `~/.agents/skills` folder (`sharedSkills` in the catalog); their own skill folders are
  not synced. Antigravity tasks run with skill and slash-command expansion off.
- **Plugins.** Claude Code loads the whole plugin. Agents with `sharedSkills` get a
  plugin's skills, and agents that take direct connections get its MCP servers
  ([plugins](PLUGINS.md)). Commands, agents and hooks stay with Claude Code.
- **Plan mode.** Codex plans in a read-only sandbox and Claude Code without its edit
  tools. Other CLIs' plan flags are not used: Gemini CLI's headless plan mode approves
  its own exit and then runs in YOLO mode.
- **Permission prompts.** Headless Grok, Antigravity and Gemini CLI accept no permission
  replies, so outside plan sessions Jackalope starts them with every tool approved:
  Grok with `--permission-mode bypassPermissions`, Antigravity with
  `--dangerously-skip-permissions` and Gemini CLI with `--approval-mode yolo`. They can
  commit, push, merge and deploy when asked. Their commands do not pass through
  Jackalope's per-command check or the project's tool rules, so nothing asks before a
  command runs and the limits on force-pushing, rewriting published history and deleting
  branches, workspaces or data rest on the task instructions alone. A plan session keeps
  the narrower launch: Grok with `--permission-mode acceptEdits`, Gemini CLI with
  `--approval-mode auto_edit` and Antigravity with the person's own `agy` settings. A
  tool the CLI still denies fails the attempt.

## Failure reasons and served models

A failed attempt keeps the agent's own message: a provider error the CLI printed,
then the result or error event's message, then its last stderr lines, then the exit
code. A turn whose only answer is a printed provider error (Claude Code's
`API Error: …`, goose's `Ran into this error: …`) fails with that message instead of
reaching review; an error the CLI retried past keeps the later answer. Beside the
message, `tasks/failure.rs` records a kind (authentication, quota exhausted, rate
limited, provider refused, model unavailable, context too long or agent exited).
Authentication is judged on the message's first line only. Claude Code's rejected
`rate_limit_event` means a five-hour, weekly or extra-usage window is used up. It is
recorded as quota exhausted, naming the window and, when the event carries `resetsAt`,
when it resets. A 429 or "too many requests" stays rate limited. The kind is descriptive;
quota handoff still requires a provider quota event.

The requested model is saved separately from the model the agent reports serving.
A served model that differs beyond a vendor prefix, a dated or versioned suffix, or a
CLI family alias such as `opus` is recorded once with an activity note; Claude Code's
configured overload fallback is labeled as the fallback. CLI-default models are not compared.

## Adapter capabilities

| CLI | Sign-in discovery | Project-selected MCP |
| --- | --- | --- |
| Codex | `login status` | stdio, HTTP |
| Claude Code | `auth status` | stdio, HTTP, SSE |
| Grok Build | ACP account identity; access checked at launch | On-demand discovery through HTTP bridge |
| Kimi Code | ACP authentication; access checked at launch | stdio, HTTP, SSE, plus on-demand discovery |
| OpenCode | Provider validates at launch | stdio, HTTP, SSE, plus on-demand discovery |
| Antigravity | Provider validates at launch | On-demand discovery through HTTP bridge |
| Gemini CLI | Profile credential files; access checked at launch | On-demand discovery through Jackalope's MCP server |

Validate the selected CLI version, account and model with the opt-in lifecycle
test below. It exercises real file output, worktree isolation, usage, continuation,
account binding, process stop and saved history. Ordinary tests cover permission
failures, questions, verification, integration and corrupt history; they do not
establish provider-specific interactive tool or installed-package acceptance.

OpenCode tasks use a task-owned, authenticated loopback server and its event API.
Permission requests appear in the existing task question flow with **Allow once**
and **Deny**; no answer, denial or an unrecognized answer grants no permission.
An explicit **Deny** rejects the action while permitting independent work to continue.
The task-owned server enables OpenCode's native `continue_loop_on_deny` setting;
saved tool permission rules remain in force. A repeated request containing the same
denied permission name and pattern stops the attempt without asking again, including
requests from owned child sessions. Eight denied requests also stop the attempt.
This guard compares provider-reported scopes, not semantic equivalence between commands.
A request a project [tool rule](PROJECT-KNOWLEDGE.md#tool-rules) blocks is rejected
with the rule's message, which OpenCode returns to the model, and counts toward the
eight denials.
Unanswered and unrecognized responses stop the attempt after rejecting the action.
Structured questions retain their choices and descriptions. Stop terminates the
owned server/process tree. Continuation requires the original idle session and
workspace; paginated root and child history excludes previous-turn usage. Restored
and new owned child sessions retain permission handling and contribute new usage
without replacing the root session. Duplicate message IDs
do not double-count usage. A new completed assistant response is required for review;
server termination, errors and incomplete turns cannot manufacture success.
Model IDs use OpenCode's `provider/model` format. Provider configuration and
credential validity remain OpenCode's responsibility; no credentials is not
equivalent to no available model.

## Gemini CLI

Gemini tasks run `gemini --output-format stream-json --approval-mode yolo`
with the task on stdin, as described in the
[headless mode reference](https://geminicli.com/docs/cli/headless/).
`yolo` approves every tool, shell commands included, because a headless run has
nothing to answer a confirmation. Plan sessions run with `--approval-mode auto_edit`,
which approves file edits only; tools that need interactive confirmation, including
shell commands unless the CLI's own policy allows them, are unavailable there.
A device whose Gemini CLI settings or administrator turn off YOLO mode refuses that
launch, so only plan sessions start there and the task names the setting. A device
whose own policy files deny a tool keeps that restriction. Jackalope passes no sandbox
flag.
Task processes suppress browser sign-in prompts; an expired or missing login must
be renewed through account setup before retrying.
Gemini CLI has no MCP flag, so a bridged task points `GEMINI_CLI_SYSTEM_SETTINGS_PATH`
at a settings file of its own under the task history folder: the device's system
settings, when there are any, plus Jackalope's bridge as the `jackalope` MCP server.
The CLI merges `mcpServers` across its
[settings files](https://geminicli.com/docs/reference/configuration/), so the person's
own servers stay available and their settings files are never written. The entry is
trusted, because a plan session runs only tools that need no confirmation, and its
bearer token is a `${JACKALOPE_BRIDGE_TOKEN}` reference the CLI fills in from the task
process environment; the file holds no secret and is removed when the attempt ends. A
system settings file that is not plain JSON fails the launch with a message naming it.
A device that turned on Gemini CLI's folder trust must trust the workspace, as before.
Jackalope does not write the CLI's policy files.
Automatic saved checks run natively after a successful attempt even when in-agent
checks are unavailable.
A selected model is passed with `--model`; Gemini CLI has no model catalog command,
so model discovery reports none and the model in use comes from the stream.

The stream supplies the session ID, assistant text, tool calls and results, errors
and final stats. Continuation passes the saved ID to `--resume` after preview and
verification processes are idle. Completion requires one successful result event
with a nonempty response after the final tool call. A different resumed session ID,
malformed, oversized, out-of-order or missing events fail
the attempt. Usage comes from the result stats; missing or empty stats and resumed
attempts, whose counters can include earlier turns, stay unknown. Permission
denials and terminal quota errors fail the attempt, and quota errors hand off during
routing. Recoverable warnings and stderr retries cannot trigger handoff; stderr is
classified after an unsuccessful process exit. Attempts have a 30-minute limit.

## Kimi Code

Install the current [Kimi Code CLI](https://www.kimi.com/code/docs/en/kimi-code-cli/guides/getting-started.html)
with `npm install -g @moonshot-ai/kimi-code`, then run `kimi login` or use
Add account & sign in. Windows also needs Git for Windows. Legacy Python
kimi-cli installations need the provider's migration flow; named Jackalope
profiles target the current CLI and its `KIMI_CODE_HOME` data root.

Kimi runs as a worker through [ACP](https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-acp).
Tasks stream text and tool activity, retain the provider session ID and load
that exact session on continuation. Replayed history is excluded from the new
result. Selected model aliases are set before prompting; a rejected model or
resume fails without silently starting a new session. Completion requires an
explicit successful turn response and a nonempty result. Jackalope terminates
the owned ACP server after the turn; its process exit code is not the turn result.
Stop terminates the owned process tree. Attempts have a 30-minute limit.

Tool approvals show the CLI's choices, including approval for the session. Declined,
unknown or unanswered responses stop the attempt; waits expire after 10 minutes.
ACP elicitation preserves Kimi's multiple-question and multiple-selection forms.
Unsupported schemas return an explicit protocol error; no answer is invented.
Direct project MCP connections use session parameters, with HTTP/SSE capability
negotiation. The shared Jackalope harness is delivered as native MCP tools.

For current CLI versions, the adapter waits for the deferred command palette before
starting the task. The advertised local `/usage` command supplies before/after session totals. Their
delta is the current attempt's input/output usage, excluding resumed history.
Context occupancy stays separate. Missing cache breakdown, cost, interrupted-turn
totals and helper usage remain unknown. Optional post-turn usage failure does not
erase the completed turn. Usage probes are bounded separately from model execution.
Managed membership quota uses the selected profile's current OAuth access token
against its official Kimi endpoint; custom endpoints and expired tokens fail closed.
The reader does not rotate credentials. Extra-usage balances are separate. Routing
uses membership quota only for aliases configured with the managed Kimi provider.

Kimi can coordinate automatic assignment and power Ask Jackalope. Those processes
use a private temporary agent definition with `tools: []` and `subagents: []`.
The definition is removed when the process finishes, fails or is canceled. It carries
the bounded helper context without putting that context in command arguments.

Models come from the account's ACP session configuration, including grouped
model aliases. Model discovery creates a temporary provider session without a
model prompt. Account checks use ACP authentication and do not infer identity
from saved files. Quota comes from the membership API, not credential presence.
Named profiles isolate config, OAuth data and sessions
using [KIMI_CODE_HOME](https://www.kimi.com/code/docs/en/kimi-code-cli/configuration/env-vars.html).
Inherited model credential overrides are cleared for named accounts.

Protocol tests cover permission decisions, malformed output, interrupted turns,
model selection and exact-session resume. A disposable native process fixture
covers approvals, process shutdown, continuation, stop and history recovery.
Provider authentication and installed-app acceptance require separate real-account
trials; a local fixture provider does not establish either.

## Accounts and boundaries

The account panel offers Add account & sign in and inline Work/Personal/Other
grouping for saved accounts and the existing CLI login. The latter is metadata
only; it does not copy or relocate the CLI's credentials. A completed sign-in can
be selected for new tasks without rebinding existing attempts. Interactive
two-account acceptance remains required before claiming provider login coverage.

Local Codex turns run in a warm `codex app-server` session per live conversation and fall
back to `codex exec` when the app-server cannot run the turn; Codex asks before leaving its
sandbox, and those requests follow the project's permission settings (see
[Codex app-server sessions](AGENT-QUALITY.md#codex-app-server-sessions)).

Codex uses `CODEX_HOME`, Claude uses `CLAUDE_CONFIG_DIR`, and Grok uses `GROK_HOME`.
OpenCode uses `XDG_DATA_HOME` for credentials and session data. Named OpenCode
profiles also redirect XDG config, cache and state directories; the
default profile preserves the user's existing CLI configuration. Use OpenCode's `debug paths` command to inspect the selected profile.
The temporary-directory path remains controlled by OpenCode and the OS.

A continuation resumes the agent's own session from these directories. When the
session is no longer there (deleted, pruned, another home), Codex starts a new thread
and Grok tries to restore it from xAI. On this device, Codex and Grok continuations
therefore check the store first: Codex rollouts under `sessions/` and
`archived_sessions/` by thread ID, and Grok's `sessions/<directory>/<id>/`. A missing
session starts a new conversation in the same workspace, with the earlier request and
the quota handoff's progress context in the prompt, and the attempt's activity says so.
A store without the expected `sessions/` directory, or one too large to read, leaves
the decision to the CLI. Codex reporting a different thread on resume is recorded in
activity. Claude Code (`No conversation found with session ID`), OpenCode's server (HTTP
404 for the session) and ACP agents (a failed `session/load`) refuse an unknown session
themselves. On this device the attempt then starts once more as a new conversation with
the same earlier request and progress; activity keeps the CLI's own refusal and says so.
It starts over at most once, and a failure of the new conversation fails the attempt
with its own error. A continuation of a session from outside Jackalope never starts
over. A lost session fails it as a lost conversation. Gemini CLI and Antigravity fail
when a different session comes back. Continuations on a computer rely on the CLI there.

Gemini account setup uses `GEMINI_CLI_HOME` as the parent of `.gemini` and
`GEMINI_FORCE_FILE_STORAGE=true` to isolate credentials from the shared keychain.
Antigravity profiles use the documented
[Gemini API-key mode](https://antigravity.google/docs/cli/install/), with separate
API billing. Its existing subscription login remains available but does not
support multiple isolated identities. Managed keys use DPAPI on Windows and
native Keychain/Secret Service storage on Unix. Existing account identities remain stable.

The desktop never marks Grok or OpenCode authenticated merely because an
executable or saved credential exists. Profiles are account organization,
not a sandbox: inherited provider environment variables, CLI plugins, project
configuration and filesystem permissions still apply. Child processes do not
inherit Jackalope's own `JACKALOPE_*` credentials (keys, tokens, secrets and
passwords) from the app's environment; one reaches a process only when Jackalope
sets it for that process, as it does an attempt's bridge token. Values an attempt
gives its agent are redacted from its record
([project secrets](AGENT-ACCOUNTS.md#project-secrets)). Grok's prompt file is created
new, owner-only on Unix, and removed when the attempt ends. Real account switching
between two authenticated identities, revoked/expired credentials and every
provider/model combination remain release acceptance work.

Direct project-selected MCP delivery fails explicitly for Grok, Antigravity and Gemini CLI.
All seven native adapters can use connections configured for
[on-demand discovery](MCP-DISCOVERY.md) through the bridge.
Their own CLI configuration can still supply tools.
The common coordination bridge is available to agents through task instructions;
Codex, Claude, OpenCode, Kimi and Gemini CLI receive it as MCP tools, Grok and
Antigravity over HTTP. Do not claim that every
agent has passed real browser, question or third-party OAuth tool trials.

## Capability boundaries

This table describes Jackalope's adapter interfaces. Missing integration does not
imply that the provider lacks the underlying capability.

Jackalope coordinates installed agent harnesses; it does not own every model turn
inside those processes. Accounts created through Connect an API provider use the
OpenCode harness and its tool loop, with a private runner available through setup.
Changing credentials from a CLI login to an API key does not by itself
give Jackalope control of the model's conversation history or built-in tools.

| Execution control | Current scope |
| --- | --- |
| Task instructions, selected context, workspace ownership and final saved checks | Shared task runtime across native adapters. Required user/repository checks still apply. |
| Model reasoning effort | Native flags for Codex and Claude Code, clamped to the levels measured for the selected model and omitted for models the CLI runs without effort. Grok and Antigravity receive their flag only for a level chosen in the composer, clamped to low, medium or high. OpenCode requests only enabled low/medium/high variants advertised for the selected provider/model; DeepSeek Balanced requests high. Unsupported variants and absent effort preserve provider defaults. Requested effort is not proof of provider behavior. |
| Exact result selection and recovery | Shared broker for selected on-demand connections. Codex, Claude, OpenCode, Kimi and Gemini use native MCP; Grok and Antigravity use the HTTP bridge. Explicit selections retain the captured original. These do not intercept the agent's own shell or file tools. |
| Optional browser, desktop, device, simulator and coordination schemas loaded during execution | Opt-in lean OpenCode discovery, using MCP list-changed notifications. Other adapters retain existing catalogs until client refresh and permission behavior are verified. |
| Source-range reads | Experimental native MCP tool for Codex, Claude, OpenCode and Kimi; no equivalent new HTTP endpoints are supplied. |
| Claude Code sessions and hooks | Claude Code streams partial text by default. Warm per-conversation processes, overload fallback, shared prompt caching, and SDK hooks for edit checks, stop-time saved checks, context delivery, permission decisions and tool timing are evaluation settings ([agent quality](AGENT-QUALITY.md#claude-code-sessions-and-hooks)). A project can turn off **Use my Claude Code setup** to skip personal settings, plugins, hooks and global MCP servers. |
| Native test-output filtering | OpenCode shell results can omit recognized passing-test detail after saving the complete original. Failed, truncated or unsupported output remains unchanged. Native file reads and tool permissions remain intact. |

Ordinary tasks use concise launch instructions and hide unavailable tool schemas
by default. Static MCP clients retain coordination tools; dynamic loading remains
an OpenCode-only experiment. Managed assignments retain full ownership guidance.
When automatic verification is configured, the final workspace receives the saved
check without requiring a duplicate agent call. Explicit user/repository checks
and necessary diagnostics still apply; automatic checks remain pending until run.
Content-keyed syntax caching and local classification of recorded quota/check
interruptions are enabled by default. These avoid repeated local work; they do not
establish universal token, latency or quality improvements.

Additional providers using OpenCode share its adapter protocol and tools. They
still need model-specific tool-call, usage, cancellation, continuation and quality
acceptance. A new agent harness needs its own protocol adapter and capability checks;
a new model name alone does not establish those contracts. See
[evaluation controls](AGENT-QUALITY.md#local-optimization-controls) for opt-in settings.

| Area | Finding and current behavior |
| --- | --- |
| Kimi tools, questions, usage and helpers | Implemented through ACP, local session totals, the membership API and explicit tool-free agent definitions. Cache/cost and helper token totals are absent from these output interfaces; unknown values are preserved. |
| OpenCode project tools | Implemented with per-process `OPENCODE_CONFIG_CONTENT`, merging unrelated inline settings and resolving connection credentials only for the task process. stdio and remote HTTP/SSE are supported. |
| Grok account and models | Account checks use `_x.ai/auth/info`; model discovery reads the ACP session model catalog without a model turn. |
| Antigravity quota and model | Implemented with version-gated read-only `/usage` and `/model` commands. `/usage` returns subscription groups; `/model` reports one selected model, not a full catalog. |
| OpenCode account quota | OpenCode routes to independent providers, API keys and local models. Its task usage events do not supply a universal remaining-account allowance. No arbitrary provider balance is assigned to an OpenCode profile. |
| Grok / Antigravity direct MCP | The retained headless interfaces lack a per-process MCP override: `grok mcp` and `agy mcp` write the person's own configuration, which Jackalope does not change. Project tools work through on-demand discovery. Grok ACP advertises MCP; moving execution to it needs usage, permission and resume parity with the existing adapter, rather than silently changing an established session protocol. |
| Antigravity coordinator, native prompts and subscription profiles | Headless stdin accepts user messages, not permission replies, so tasks approve every tool outside plan sessions; no verified tool-free invocation or isolated subscription-keychain override is connected. Worker tools and questions use the shared harness; named profiles use separate Gemini API keys. Plan mode alone is not a no-tools guarantee. |
| Gemini CLI direct MCP, prompts, quota and helpers | The bridge is delivered through a per-task system settings file. Selected connections are not added there, because a headless run could use them only as trusted servers with every tool approved, so project tools use on-demand discovery. Headless mode has no permission-reply channel, so tasks approve every tool outside plan sessions; questions use the shared harness. No quota reader or tool-free helper interface is connected, so Gemini runs as a worker with unknown capacity. |
| Codex legacy SSE | Its direct MCP interface uses stdio or streamable HTTP. Use a supported transport; legacy SSE must not be silently relabeled HTTP. Claude, Kimi and OpenCode support direct SSE. |

Sources: [Kimi ACP](https://www.kimi.com/code/docs/en/kimi-code-cli/reference/kimi-acp),
[Kimi custom agents](https://www.kimi.com/code/docs/en/kimi-code-cli/customization/agents.html),
[Kimi account API](https://www.kimi.com/code/docs/en/kimi-code-cli/reference/server-api.html),
[OpenCode configuration](https://opencode.ai/docs/config/),
[OpenCode MCP](https://opencode.ai/docs/mcp-servers/),
[Grok headless and ACP](https://docs.x.ai/build/cli/headless-scripting),
[Antigravity headless](https://antigravity.google/docs/cli/headless/), and
[Antigravity command changes](https://antigravity.google/changelog?tab=engine).

## Other candidates

An installed CLI that speaks the Agent Client Protocol can be added from Agents with its
executable path and arguments. Jackalope starts that process over ACP and keeps the CLI's
own sign-in. It does not probe that sign-in. Agents without ACP or a native adapter
cannot execute tasks.

Add agent offers known ACP CLIs by name from `lib/acp-presets.ts`, with the command and
arguments each CLI's own documentation gives: Cursor (`cursor-agent acp`), GitHub Copilot
CLI (`copilot --acp`, 1.0.93 or newer), Goose (`goose acp`), Qwen Code (`qwen --acp`,
0.16 or newer), Auggie (`auggie --acp`), Kiro (`kiro-cli acp`), Hermes Agent
(`hermes acp`), Command Code (`cmd acp`, `cmdc acp` on Windows) and Oh My Pi
(`omp acp`). `agent_locate_executables`
looks for those commands on PATH and in the usual install folders without running them, and
a preset found there fills in its path. A preset is only a starting point for the form. It
runs as a generic ACP agent, with the same permission, question and session handling, and
has not been accepted with each CLI. On-demand project connections reach it through the
Jackalope MCP endpoint. Direct connections are stdio and HTTP; legacy SSE is not.

When the session reports a `model` config option and the agent refuses
`session/set_model`, as Oh My Pi does, a chosen model is set once more through
`session/set_config_option`. Agent questions are answered when every required field is a
choice; optional free-text fields, such as Oh My Pi's "Other" answer, are left out, and
plain `enum` choices are offered like `oneOf` ones. Oh My Pi asks for permission for
shell commands and destructive file changes unless its own `tools.approvalMode` is
explicitly `yolo`; boolean confirmations and free-text prompts are declined, which Oh My
Pi treats as a refusal.

A loopback OpenAI-compatible server, such as LM Studio or vLLM, is saved as an OpenCode
account after `GET /v1/models` succeeds. Only `127.0.0.1`, `localhost` and `::1` are accepted.

## Private OpenCode runner

API-key connection and Local AI setup can download a private OpenCode 1.18.31
runner without npm, Node, Bun or a separate CLI installation. Supported downloads
are Windows, macOS and GNU Linux on x64 and ARM64; x64 uses the baseline CPU build.
Installed-platform acceptance is separate from the download manifest.

`commands/managed_runtime/assets.json` pins registry URLs and SHA-512 archive
digests. Native code bounds the download and extraction, accepts only the exact
regular executable, retains its upstream MIT license and atomically activates a
receipt with an executable SHA-256. Downloads run only from explicit setup, with
progress, operation-owned cancellation and a cross-process installation lock.
Interrupted attempts never replace the active receipt. Failed preparation is
retryable; abandoned staging folders after a process crash are inert.

Runners live under `task-runs-v1/agent-runtimes` in the app's selected profile.
Explicit executable overrides win, followed by the verified private runner and
then ordinary CLI discovery. A damaged active runner fails with a repair message
instead of silently selecting another executable. Reconnect an API provider or
use **Agents → OpenCode → Models & Executable** to check and repair it. Valid installations work offline and are reused
after restart; provider requests and first-time model discovery still need their
own connectivity. Automatic runner updates are disabled for managed launches.
To update the pin, verify all platform digests and license provenance, change the
version and manifest together, then repeat native setup and lifecycle checks.
Runner settings show the installed version, pinned version when different,
integrity status and disk use. Clean unused versions removes idle obsolete versions
and abandoned downloads. Remove idle runner also removes an idle selected version,
without deleting accounts. Owned tasks, discovery, sign-in, probes and warm helpers
hold cross-process leases; maintenance retains their versions. Unknown folder
contents and links are preserved. Failed cleanup is retryable.
Resetting Jackalope removes its private runner along with other app-owned data.

This changes executable delivery, not task permissions, account binding, process
ownership or MCP contracts. API tasks retain their owned child processes; the
default warm helper pool is restricted to managed local-model accounts.
`JACKALOPE_WARM_API_HELPERS=on` also permits protected named API accounts for
helper-only calls with all tools denied, project configuration disabled and only
the bound provider enabled. The pool separates executable, account, credentials,
model, configuration and working directory. It retains at most two servers for
120 idle seconds; cancellation, failure and shutdown terminate owned servers.
Replacing or removing an account key invalidates that account's servers and in-flight
starts without clearing other accounts' pools.
This experiment remains off by default pending representative latency and memory
measurements. A warmed helper uses a new session for every request.

The ignored `installed_runtime_trial` test downloads and runs the pinned binary
under a fresh absolute `JACKALOPE_RUNTIME_TRIAL_DIR`. It checks private resolution,
the version, offline reuse and executable override precedence without model usage.
Provider lifecycle validation remains a separate check.
Set `JACKALOPE_RUNTIME_TRIAL_DIR` to an existing prepared trial directory when
running `installed_agent_lifecycle_trial` with OpenCode to test that private binary.

## Run opt-in validation

The test uses the selected installed agent and may consume provider usage.
It retains its disposable repository/history and prints the fixture location.
It creates only fixture commits; it never commits this repository.

```powershell
$env:JACKALOPE_AGENT_TRIAL = 'opencode'
$env:JACKALOPE_AGENT_MODEL = 'opencode/mimo-v2.5-free'
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib --no-default-features installed_agent_lifecycle_trial -- --ignored --nocapture
Remove-Item Env:JACKALOPE_AGENT_TRIAL, Env:JACKALOPE_AGENT_MODEL
```

Use `codex`, `claude` or `grok` without `JACKALOPE_AGENT_MODEL` to use that CLI's
configured model. Free-model availability can change. Install OpenCode from
[its official documentation](https://opencode.ai/docs/); the Windows npm binary
layout and `.opencode/bin` are discovered alongside PATH executables.

### Agent × model matrix

The ignored `installed_agent_matrix` test runs scenarios per listed agent and model on
the lifecycle trial's fixtures, each pair in its own disposable repository and history.
It spends provider usage only when invoked and never runs in `pnpm verify` or CI.
List every pair explicitly. Each model is a pair, the next model listed for that
agent is its switch partner, and an agent without models uses its CLI default.

```powershell
$env:JACKALOPE_AGENT_MATRIX = 'claude=claude-haiku-4-5,claude-sonnet-4-5;codex'
cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib --no-default-features installed_agent_matrix -- --ignored --nocapture
Remove-Item Env:JACKALOPE_AGENT_MATRIX
```

One session per pair runs, in order: a first turn, a follow-up that must keep the
session, a switch to the partner model and back, a named file with exact content
in the attempt's worktree, and a restart. The restart closes the runtime as an app
exit does (warm sessions and helpers end), reopens the same history, checks the
saved attempt, session and file came back, then asks for the first turn's word. It
proves continuation from saved history and the CLI's own session store. A pair
stops at its first failing scenario; a scenario without an answer within
`JACKALOPE_AGENT_MATRIX_TURN_SECONDS` (default 300) fails. An adapter failure runs
the pair once more and keeps the first try beside the retry.

Findings are reported apart from verdicts: a served model other than the requested
one (`served_model.rs`), a completed turn that named no served model, a Claude pair
with at least 10,000 input tokens and no cache reads, and missing usage. Pairs with
a substituted or unconfirmed served model are left out of the pass count.
Authentication, quota, rate-limit and model-access failures (`failure.rs`) stop the
pair as account findings, without a retry. `report.json` and `report.md` go to
ignored `output/agent-matrix/<time>/`, or the absolute `JACKALOPE_AGENT_MATRIX_OUT`;
fixtures stay in the temporary folder for diagnosis. Agent sign-ins and global CLI
configuration are shared with your everyday use.
