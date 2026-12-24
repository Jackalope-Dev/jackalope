# Architecture

Jackalope has three applications and shared UI, branding, knowledge and contract packages. Desktop execution
is local and needs no Jackalope account. An optional account adds service-backed
features such as settings sync and invitations.

## Repository ownership

| Location | Owns |
| --- | --- |
| `apps/desktop/src` | React views, local UI state and clients for native commands |
| `apps/desktop/src-tauri` | Execution, persistence, process ownership, Git safeguards and native packaging |
| `apps/website` | Marketing, browser account flows, static discovery output and website verification |
| `apps/server` | Account/access services, optional ingestion and database migrations |
| `apps/swarm` | Bring-your-own Worker that forks Artifacts repositories per agent attempt and reports cross-fork conflicts |
| `apps/relay` | End-to-end-encrypted relay Worker between hosts and their clients (one hibernating Durable Object per host) and the push gateway; not deployed and not yet used by the desktop or phone |
| `plugins` | Jackalope's own Claude Code marketplace, its contribution guide and the content `scripts/check-plugins.mjs` validates |
| `packages/ui` | Browser-safe React controls shared by desktop, website and admin |
| `packages/brand` | Shared theme, tokens, typography and character geometry |
| `packages/knowledge` | Shared public guides, Markdown serialization and generated native help catalog |
| `packages/contracts` | Cross-application shapes: telemetry, account and download responses, platforms, release distribution (targets, CDN URLs, installer names, R2 layout, Store links), run statuses and agent questions, the remote companion protocol (snapshot, actions, status labels, draft keys), and the relay protocol with its reference implementation of both ends (`relay.ts`) |
| `scripts/release` | Cross-application build, signing, release receipts and publication orchestration |
| `scripts/verification` | Browser regression fixtures and local acceptance helpers |
| `docs` | Public architecture, feature contracts, verification and release guidance |

Application runtime imports share code through `packages/ui`, `packages/brand`, `packages/knowledge` and
`packages/contracts`; applications do not import each other's runtime modules, except that the mobile
companion renders the desktop's remote workspace hook and a few task components (questions, changed
files, provider marks) from `apps/desktop/src`. Release scripts import
`packages/contracts` for release names and URLs. Release tooling intentionally spans
applications. The website generates its monochrome SVG and PNG icons directly
from shared character geometry during development and builds. The server bundles
its React admin frontend from `apps/server/admin` using `pnpm admin:build`; Wrangler
and the server tests run this build automatically. Generated assets stay ignored.
The UI package owns control behavior and CSS; each application provides brand
theme variables and keeps its own navigation, data fetching and domain workflows.

## Desktop execution

App.tsx owns the execution observer and theme clock independently of navigation.

Codebase views own bounded `notify` subscriptions through `codebase_watch`; events
invalidate the displayed snapshot and never launch tasks or alter branch monitors.
Project readiness uses isolated gix metadata reads with Git fallback. Review rendering
uses Pierre Diffs and task-result rendering uses Streamdown; neither owns integration
approval or native execution. See [dependency integration contracts](DEPENDENCY-INTEGRATIONS.md).
Shell selects Tasks, Project or Agents. Agents groups runners, usage and quota,
MCP connections and marketplace, and Skills. Workspace views are registered once in
lib/navigation.ts (label, group, icon, telemetry feature, search keywords) with
their pages in layout/workspace-views.tsx; Shell, its subnavigation and command search
read that registry. Commands shared by keyboard shortcuts, the tray and window menus,
command search and the shortcut sheet live in layout/commands.ts; the tray and macOS
menu items name their command in layout/menu-actions.json, which the native menus read.
Every app-level keyboard shortcut is an action in lib/keybindings.ts with its default
binding, group, label and context; `settings.shortcuts` keeps only the person's changes.
Components run actions through `useKeybindingHandlers` (hooks/useKeybindings.ts), whose
single window listener resolves bindings at key time, so Settings changes apply at once. Work is read through
lib/work-selection.ts (`useWorkspaceWork`, `useAllRuns`) and opened with `openWork`,
`openRun` or `openConversation`, which clear the other selections and focus the
project. Zustand stores keep
selection, drafts and preferences; they do not establish that native work ran.

~~~text
Composer / saved idea / queue / native schedule
  → typed client and Tauri command
  → Coordinator reservation and TaskRuntime
  → default-agent routing and quota admission for automatic tasks
  → installed CLI in the selected account and workspace
  → parsed events and durable attempt history
  → task detail, questions, checks and patch review
  → prepared integration receipt → explicit application
~~~

The webview owns the agent policy (stores/agentConfigStore.ts). The main window
saves it to the native side on every change, and the transport saves it again
before each command that reads it (task starts, discovery, queue creation and
dispatch, schedules, Chat and others listed there), so no caller syncs by hand.
Each native module
lists its own commands in a `tauri_commands!` macro; src-tauri/src/lib.rs chains
those lists into the one handler, and a test checks that every
`#[tauri::command]` is registered exactly once. Managed services that own
background work implement `Service`, and src-tauri/src/services.rs lists the
order they stop in when the app exits.
Every webview call goes through invokeNative in lib/native/transport.ts, which
rejects in the browser preview and reports operation telemetry and timing;
lib/native/env.ts detects the desktop app and opens links. lib/run-types.ts holds
the attempt DTOs and `@jackalope/contracts/runs` the named status predicates and
labels.
Per-domain clients (lib/task-client.ts, lib/queue.ts, lib/agent-profiles.ts,
lib/git-worktrees.ts, lib/mcp-client.ts, lib/system-info.ts, lib/codebase.ts and
others) own their command names and DTOs. DTOs follow Rust serde field names;
changes must preserve both sides and old saved records.

## Native modules

| Under src-tauri/src/commands | Responsibility |
| --- | --- |
| tasks.rs, tasks/ | DTOs, lifecycle, storage/recovery, discovery, adapter events and IPC |
| tasks/routing.rs, tasks/routing/ | Validated default-agent selection, quota admission, routing subprocess ownership and bounded handoff |
| coordination.rs, coordination/ | Queue contracts, eligibility, storage, guarded dispatch and loopback bridge |
| integration.rs | Captured source snapshots, review receipts and guarded fast-forward application |
| cli_host.rs, cli_host/, cli_install.rs, cli_terminal.rs, project_registry.rs | Terminal-command host endpoint and its mapping of conversations, plans and projects onto the terminal protocol, PATH links, opening the command in the system terminal and the shared project mirror (settings and their defaults live in cli/project_settings.rs, shared with the CLI) |
| scope_path.rs | Repository-relative paths tasks own or name, with one case-folding rule for containment and overlap |
| git.rs, git_command.rs, repo.rs, worktree_cleanup.rs | Worktree operations, explicit Git environment policies and Git plumbing shared with the CLI (private indexes, synthetic commits, `-z` parsers) |
| merge_tree.rs, pbxproj.rs | `merge-tree` and stopped `git merge` results with Xcode project files merged object by object |
| history.rs, reset.rs | Atomic writes, quarantine, recovery and explicit reset |
| process_control.rs, pty.rs | Owned process trees, Unix pipe-based crash guardians and separate tested PTY primitives |
| notifications.rs, notifications/, window_behavior.rs | Native task notification activation, bounded listeners, tray-host availability and Dock reopening |
| agents.rs | The agent catalog read from src/lib/agents.json: names, executables, sign-in directories and variables, protocols and capabilities |
| agent_policy.rs, agent_profiles.rs, capacity/ | Allowlists, profile binding/sign-in and capacity |
| mcp.rs, mcp_broker.rs, harness.rs | Connection configuration, attempt-owned discovery/execution and task-scoped questions |
| bridge.rs, bridge/ | The attempt bridge: one table defines every tool (input, description, hints, placement, HTTP route, optional group, who is offered it, handler); the MCP server, HTTP routes and help, runner placement, Codex approvals and deferred loading are derived from it, and each handler serves both transports after one authorization |
| agent_decider.rs, question_risk.rs | Autonomy policy, question classification and read-only decider attempts that answer plan questions, rounds and deviations for the person |
| turn_advisor.rs, turn_advisor/ | The opt-in turn advisor: a tool-free helper turn from another model family that grades notes on finished task attempts and routes concerns and blockers back to the working agent |
| schedules.rs, browser.rs, codebase.rs | Recurring dispatch, browser sessions and repository analysis |
| bot_hub.rs, bot_hub/ | Mirrored bot directory, wake-ups, bot-to-bot hand-offs, cards and suggestions over persona live sessions |
| desktop_control.rs, desktop_control/, resources/gnome-extension/ | Attempt-scoped window, app and desktop grants, remembered project permissions, resident native helpers, accessibility refs, capture and guarded Windows/macOS/X11/GNOME 46 Wayland input |
| devices.rs, devices/ | The person's iPhones and iPads through `devicectl` JSON: listing, conversation and project grants, the `device_app` and `device_logs` tools, owned console capture and Run on device builds |
| simulator.rs, simulator/, resources/simulator-driver/ | Agent tools for iOS apps in the Simulator: `simctl` app, settings, screenshot and log commands, and the bundled XCUITest driver, built once per Xcode and run per device as an owned process, that reads accessibility trees and acts by ref |
| computers.rs, computers/, desktop_control/computer.rs, resources/computer/ | Bot, task and project computers: provider trait, local Docker sandboxes, paired cloud machines, Agent37 machines, the in-sandbox agent image, run routing for desktop and browser tools, and the run protocol, command translation and sign-ins for agents on a computer |
| computers/runner.rs, computers/policy.rs | The control plane / runner boundary: runner capability negotiation, the table of where each bridge tool executes for any runner (this device's included) and each running attempt's attached placement, and the device's answers to a computer runner's policy callbacks and events |
| computers/pool.rs, coordination/hosts.rs | The capacity pool of execution hosts (this device and the person's computers): per-project host choices, limits, health, the deterministic placer for planned and swarm forks, and the one retry of a fork whose host was lost |
| computers/sync.rs, computers/artifacts.rs | How workspaces and files travel to a runner with `git-sync` and `artifacts`: Git bundles against a per-project repository on the computer, and chunked, content-addressed, resumable transfers for bundles, saved output and large bridge answers |
| tasks/runner.rs, tasks/runner/ | The runner of every attempt: one path through prepare, start, follow, stop and collect for the local runner (the agent CLI in this device's worktree, its process ownership and persistent Claude Code sessions) and the remote runner (upload as a bundle or tar, output relay, stop and quota, and applying its changes), one record of what workspace tools did, and the recovery of changes a lost attempt left on a computer, saved as a patch and never applied |
| knowledge.rs, monitors.rs | Project lessons/workflows, immutable task context receipts and local Git change checks |
| plugins.rs, plugins/ | Claude Code plugins and marketplaces: bounded marketplace fetches and manifest parsing, the content hash and consent lines an install is bound to, saved install state, `--plugin-dir` launch arguments for Claude Code sessions, and skill and MCP delivery to other agents; see [plugins](PLUGINS.md) |
| skills.rs, skills/ | Agent skills on this computer for the Skills page: personal and project skill folders, bounded reading, Git tracking and what keeps a skill local, creation, import and export, saved skill sync state, sync and conflict decisions, and the only writes of synced content, which refuse tracked files |
| account/skill_sync.rs | Opt-in account sync of chosen skills behind settings sync consent: account binding, the per-account choice, pull, revision-checked push, device holdings and deletion |
| outcomes.rs | Frozen task contracts, workflow step gates and snapshot-bound human acceptance |
| readiness.rs, previews.rs | Read-only workspace suggestions and owned local preview process trees |
| xcode.rs, xcode/, simulators.rs, simulators/ | The resolved Xcode toolchain, Xcode project detection, and each iOS workspace's own Simulator with its ledger, boot pool and cleanup; see [iOS development](IOS-DEVELOPMENT.md) |
| issues.rs, github_workflows.rs | Read-only issue intake and protected Linear/Jira connections |
| cloudflare.rs, cloudflare/ | The protected Cloudflare connection and Connect Cloudflare sign-in, the product scopes it may request, and the v4 account API client shared by Artifacts, cloud resources and Swarm setup |
| cloudflare_artifacts.rs, cloudflare_resources.rs | Artifacts repository creation, host-scoped token pushes and review snapshots; per-project cloud resources and their manifest |
| http.rs | Outbound HTTP clients that refuse redirects, shared per timeout, and bounded response reads |
| site_gate.rs, artifacts.rs | The once-per-site question shared by every agent-driven browser; screenshot evidence and saved output in the workspace |
| resources.rs | Files bundled under `resources/`, with the source tree's copy in development builds |
| remote.rs, remote/ | Project-scoped pairing API, protected host connections, SSH forwarding and companion assets |
| verification.rs, artifacts.rs, release.rs | Saved checks, artifacts, diagnostics and signed updater |

Lock order is **coordinator state → execution guard → runtime state**, and the
types carry it. Coordinator code takes the guard through `Coordinator::transact` or
`Coordinator::execution`, which need the locked coordinator state, and
`TaskRuntime::start_locked` takes the `&ExecutionGuard` it runs under. Coordinated
attempts start through `Coordinator::launch_assignment`, and ledger changes go through
`Coordinator::commit`, which keeps a change only once it is saved. Successful
agent exit is not an integrated dependency. Integration rechecks source/target
identity, saved checks and local files before changing a checkout. See
[PARALLEL-WORKFLOWS.md](PARALLEL-WORKFLOWS.md) for the full contract.

## Persistence and trust

`browser.rs` owns task browser reservations and cancellation; `browser/engine.rs`
owns the bundled agent-browser daemon, process tree and disposable profile. Native
MCP and HTTP handlers use the same seven tools and existing screenshot artifacts.
The daemon is a pinned local implementation detail, not a hosted service or an
agent-supplied executable. See [BROWSER-AUTOMATION.md](BROWSER-AUTOMATION.md).

An agent on a computer splits one attempt across two planes. This device is the
control plane: it keeps identity and credentials, approvals and policy (including
autonomy deciders), orchestration, history and review, and the final Git integration,
and it never runs a tool against the computer's workspace. The computer's agent
(`resources/computer/agent.py`) is the runner, the execution plane: it owns the
uploaded workspace and everything that touches it. They speak one versioned run
protocol (`runs` in `run_status`); from protocol 4 the runner lists `capabilities`,
and each behaviour past protocol 3 is enabled only by a listed capability, so older
images keep their earlier behaviour. Each bridge tool's entry in the bridge's table places it
as Workspace (served by the runner's local bridge when it has the capability) or
Control (forwarded to this device through the relay queue). The runner asks this
device before anything a person or rule governs through `POST /v1/policy` (kinds
`tool`, `site`, `secret`); anything but an explicit allow, including no answer, is a
refusal. See [agents on a computer](BOT-COMPUTERS.md#agents-on-a-computer).

Placement is a parameter of every attempt, not a separate code path. The task runtime
assembles the agent's command and prompt, then runs it through an `AttemptRunner`
(`tasks/runner.rs`): `LocalRunner` uses this device's worktree as it is and owns the agent
process, and `RemoteRunner` is the computer's runner seen from here. Both go through
`TaskRuntime::run_attempt` (prepare, attach the placement, start, follow, collect) before
the shared completion path, so checks, checkpoints, review, integration and the lock order
are the same. The local runner reports the `device` capability and every workspace
capability, so its tool list comes from the same bridge tool table, and the
bridge applies each attempt's attached placement to `tools/list`. Tool events from the
bridge's own handlers and from a runner's `/v1/runner/event` are recorded by one function.
See [the runner](BOT-COMPUTERS.md#the-runner).

Which runner an attempt gets is decided on this device. When the coordinator's dispatch
reserves planned or swarm work, the capacity pool's placer (`computers/pool.rs`) picks one
host from this device and the computers the project may use, by the fork's needs, the
project's choice of hosts and free capacity, under the coordinator lock and before the
execution guard; the choice reaches the attempt when it is created and is saved on it.
Attempts the queue does not dispatch, continuations included, keep the project's computer
rule or their earlier host. A fork whose host was lost is retried once on another host
through the same dispatch path, so reservations, quota handoff and the lock order are
unchanged. Recovering the changes a lost attempt left on its computer
(`tasks/runner/recovery.rs`) takes neither the coordinator lock nor the execution guard:
it writes only beside the attempt's history and on the computer, never to a workspace,
and its own lock keeps it apart from a run preparing on that computer. See
[swarms across hosts](BOT-COMPUTERS.md#swarms-across-hosts).

`desktop_control.rs` separately owns explicit window, app and desktop grants, the
session's resident helper process and a single desktop input lease. Both transports share task authorization, cancellation and snapshot
checks. See [DESKTOP-CONTROL.md](DESKTOP-CONTROL.md) for platform support and limits.

Native profiles store task journals, queues, schedules, integration receipts and
preferences. Locks prevent concurrent writers. Interrupted attempts are retained,
not automatically replayed, until the person resumes them. Unreadable files are preserved; unsaved history blocks
operations that would lose continuity. Legacy plan-only schedules and saved ideas
remain compatible.

JACKALOPE_PROFILE_DIR selects an isolated test profile. It does not isolate installed
CLI sign-ins or global MCP configuration. Browser preview exposes unavailable states
or explicit fixtures rather than manufacturing execution results.

The coordinator binds to loopback and gives active tasks scoped credentials.
This is not a security boundary against another process running as the same OS
user. Agent CLIs and configured MCP programs run with local privileges; worktrees
are not a sandbox. Credentials must not enter journals, browser persistence,
source files or public support reports.

## UI and shared code

The helper service owns a separate conversation and loopback MCP surface. It
reuses provider process primitives and exposes reviewed app actions through one
typed dispatcher. See [Ask Jackalope](HELPER.md) for context, persistence and
authorization boundaries.

The shell companion collects global task, update, schedule and history notices.
Sources publish through useCompanionNotices and retain ownership of their dialogs
and actions. companionStore persists read identifiers only; reading a notice does
not change native task, update or recovery state. Keep action-local errors inline.

components/tasks separates collection/composer, detail/result review, queue/add-work
and integration review. Browser-safe controls live in packages/ui, consumed as
@jackalope/ui by desktop, website and admin; desktop imports them from there directly.
Desktop components/ui holds only app-specific compositions such as workspace navigation
and error boundaries. System information belongs to Settings; saved task editing
belongs to Tasks. TaskDetail composes TaskRunDetails, TaskFollowUpPanel and the
useTaskFollowUps queue hook; OnboardingFlow composes one component per step.

Subscribe to native events with hooks/useTauriEvent. Requests between parts of a
window (navigate, open settings or the Agents page, open a helper draft, attach to the
composer, changes or feedback saved) are typed events in lib/app-events: send them with
its helpers or emitAppEvent and listen with useAppEvent. Settings categories, their
groups, icons and search words are one registry in lib/settings-categories.ts;
the in-app helper's page names are lib/helper-destinations.json, which the native
helper validates against and workspace views name with `helper`. The mascot's mood is
derived in stores/mascotStore from activity sources (running work, a requested
repository scan) rather than set by callers. Open links through openInBrowser in lib/native/env, which reports
failures to the caller. Select store fields with useShallow rather than
subscribing to a whole store. PROMPT_MAX_CHARS bounds task, follow-up and
schedule instructions in the composer; the native side accepts longer ones.

The UI package owns portable styling, accessible controls, overlays, feedback
states and basic layout/data primitives. It has no native bridge, stores, routing
or service calls. Consumers own data, permissions, irreversible actions and theme
persistence. Its standalone gallery runs with pnpm ui:dev; gallery assets are not
included in application release builds. Shared styles use the components cascade
layer so application styles and utility classes can refine them.

SearchField, native Disclosure/DisclosureSummary, SettingRow/SettingGroup and
Panel compositions share repeated screen patterns. Button owns the visual loading
state; the caller owns the operation, pending guard and recovery. Shared Badge
appearances and Lucide action icons keep labels, glyphs and sizing consistent.

packages/brand owns theme/geometry exports and fonts. Both apps import that package;
the website renders its own monochrome icon assets. Desktop stores own theme persistence. The lab is available
in development or an explicit lab build, but excluded from normal release output.

## Website and optional service

The website is a separate React/Vite app with explicit marketing fixtures and
configured release URLs. apps/server is a Cloudflare Worker: contracts validate
ingestion, storage owns D1 persistence/retention, and the entrypoint serves ingestion
and R2-backed update objects. Defaults disable ingestion; live resource identifiers
belong in an ignored explicit deployment config. Local development needs no cloud login.

Native commands/community.rs owns saved disclosure/privacy/channel choices and
bounded native HTTP delivery. communityStore and telemetry.ts manage the in-memory
client queue; Settings owns explicit feedback review/Send. Server contracts/storage
own strict validation and aggregation; admin.ts checks Access JWTs, admin-page.ts
renders the private inbox, and feedback-mail.ts leases notification retries.
Native account/feedback.rs owns bounded local feedback milestones and saved pending
preferences; feedbackStore and the task-result touchpoint coordinate its UI. Worker
access/feedback.ts owns authenticated campaign state, shared cooldowns, opt-in email
eligibility and scoped website replies through the existing inbox/outbox. Anonymous
telemetry remains separate. See [feedback invitations](FEEDBACK-INVITATIONS.md).
Shared brand/tokens exports pure theme calculation for browser and Worker rendering.
Native commands/account.rs owns the optional account connection and `AccountFeature`,
the one gate every service-backed feature passes before a request; its
credential is protected by account_storage.rs with Windows DPAPI or a macOS Keychain /
Linux Secret Service reference. platform.rs initializes the Unix GUI login PATH before
runtime threads start; children inherit the discovery environment. Worker access/devices.ts
owns approval, hashed credentials and revocation; the website owns explicit browser
approval, device management and email invitation entry. The Worker derives bounded
referral milestones from member/download/device state; the desktop account command
validates and exposes that view without receiving project, prompt or task data. See
[DESKTOP-ACCOUNT.md](DESKTOP-ACCOUNT.md).
Optional account-linked preference sync uses strict renderer/native/server
allowlists and per-device consent. Opt-in learned-lesson sync builds on that consent;
the native host owns its payloads and merge. See [settings sync](SETTINGS-SYNC.md) for
versioning, conflict handling, deletion and rollout.
Waitlist access/waitlist.ts owns separate verification sessions and shared ranking;
access/growth-mail.ts turns durable referral/pass events into the existing outbox.
See [WAITLIST-REFERRALS.md](WAITLIST-REFERRALS.md) for the distinct waitlist and pass
contracts, migration and email lifecycle.
See [BETA-MONITORING.md](BETA-MONITORING.md). Remote execution pairing,
teams and distributed execution remain future work. Read
[BACKEND.md](BACKEND.md) and the [service README](../apps/server/README.md).

## Verification

Project knowledge is stored in the native profile, scoped by project and canonical
folder. The launcher freezes bounded matching lessons and selected workflows in
task journals; continuations reuse that original context. Native schedules can
check Git content before dispatch and retain inspectable change receipts without
model calls. See [PROJECT-KNOWLEDGE.md](PROJECT-KNOWLEDGE.md) for usage and limits.

The launcher also injects a bounded repository map built by `codebase.rs` static
analysis: file names and resolved imports for the files a task's own words and the
paths recent attempts touched rank highest. It costs no model calls, is capped well
below the prompt budget and is presented as a starting point, not an authoritative
file list. The scan is cached by repository and commit rather than directory, so an
isolated task in a fresh worktree reuses the analysis of the repository it branched
from instead of repeating it. `JACKALOPE_REPO_MAP=off` removes it for comparison runs. Launches add facts and
contracts the agent cannot infer, not working-style advice the native harness
already tunes per model; Claude Code and Codex take the invariant contract as system
or developer instructions. The launch prompt is ordered invariant text, then project-stable text, then the task, so the prefix a
provider may serve from cache stays byte-identical between tasks. Actual serialized
request boundaries and cache policy belong to the installed CLI; stable text alone
does not establish a cache hit or lower cost.

pnpm verify is the local/CI gate. JavaScript tests exercise derived state, contracts
and persistence. Rust tests use disposable repositories/profiles, with opt-in
provider/browser trials separate. Worker tests use local workerd/D1/R2. Rendered
checks and signed installed-upgrade trials supplement the suites; see [TODO.md](TODO.md).

Native launch, coordination, scheduled dispatch and PTY creation do not consult the
account. Account verification supplies a bounded lease (`account/lease.rs`) that only
account features check. The renderer mirrors the feature list in `lib/account.ts` and
gates their views with `RequiresAccount`, but cannot grant access. Store builds use
Microsoft Store updates; see [STORE-RELEASE.md](STORE-RELEASE.md).
