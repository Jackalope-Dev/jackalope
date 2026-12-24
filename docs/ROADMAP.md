# Roadmap

The roadmap describes direction, not release dates or a guarantee of availability.
[STATUS.md](STATUS.md) summarizes implemented behavior;
[TODO.md](TODO.md) lists contributor priorities.

The website uses apps/website/src/roadmap-content.ts for its interactive roadmap
and discovery output. Keep its Built, In progress, Up next and Further out stages
aligned with this guide when capabilities or priorities change.

Provider connections retain per-account models. Private runner settings support
integrity inspection, repair and idle-version cleanup with process leases.
Account-scoped catalog limits and prices supplement explicitly supplied Jev model
evidence; catalog facts do not prove quality, credit or upstream freshness.
Experiment settings share a versioned registry. Optional DeepSeek request metering,
quality-study feasibility planning and isolated warm API helpers support screening;
representative benefit and installed-platform acceptance remain open.

## Built: the local workspace

- One Work entry point, a recent-work sidebar and a bottom status bar for workspace,
  activity and quota freshness. Desktop preferences include power, running services, zoom,
  shortcuts, editor/shell choices and local voice to text. Task terminals offer each
  project's preparation, verification and saved commands as buttons, and split terminals
  can retain stopped output without replaying commands. Explicit
  ignored-file setup and bounded worktree size inspection support isolated work.
- One workspace layout keeps recent work in a collapsible sidebar beside the open item,
  with favorites, pinned work and folders, an Inbox as the single home (what needs you
  with questions answered on their cards, running work and each project's status), a
  Library of screenshots and files from work, and list and board views of the work list.
  One prompt can go to several agents in separate isolated tasks for side-by-side
  comparison. Composers accept pasted images and dropped or picked files, and command
  search opens or attaches project files. Work rows show elapsed time, changed lines and
  unread results; shortcuts switch between recently opened work in the sidebar's order and
  jump to the next work that needs the person. Review is one surface for readiness,
  checks and changes. Claude Code and Codex conversations
  from outside Jackalope appear read-only under their project and can be continued where
  they ran.
  Task terminals, detachable task views and reversible chat topics prepare source-linked drafts. Local timing exports
  and incremental session updates support performance investigation; installed acceptance
  and representative comparisons remain in progress.

- Projects, saved tasks, chat sessions and reviewed plans with isolated Git worktrees.
  Plan mode interviews read-only, then runs an approved plan as one agent, planned
  subtasks or a swarm with an independent review against it. A swarm (beta) runs in
  rounds until an orchestrator finds every acceptance criterion met. Agents can decide
  routine questions, checked rounds and in-scope deviations for the person, who is asked
  only for sign-ins, payment, secrets and changes of direction.
  Follow-ups, previews, recorded checks and guarded integration keep work reviewable.
  Saved line comments, visual element selection, a conversation beside review and
  GitHub/Linear/Jira issue intake keep corrections and source work together.
- Provider accounts, model/effort choices, capacity-aware routing and usage reporting.
  OpenCode accepts protected provider keys, including DeepSeek, alongside CLI sign-in.
  Guided API and local-model setup can prepare a private runner without a separate CLI install.
  A loopback OpenAI-compatible server and an ACP CLI can be connected from Agents.
  The Agents page is a setup checklist with one status and one action per agent, in-app
  installs and updates, and a view of what each agent gets. Gemini CLI receives
  Jackalope's tools as MCP, and Grok and Antigravity take a chosen effort level.
  A schedule can receive a loopback webhook; an overlapping call is skipped.
  Decisions can use local rules, an agent or optional Jev assistance. Jev supports
  repository/model evidence, cost objectives and opt-in context, result, monitor and
  assignment assistance; live calibration and installed acceptance remain open.
- Scoped parallel coordination, dependency snapshots, bounded verification repairs
  and provider delegation with sequential fallback.
- Recurring schedules, local change monitors, project lessons, codebase maps, MCP
  connections with curated discovery and guided setup, browser tools and Ask Jackalope.
  Browser and desktop control tools return what each action changed, batch steps, target
  controls by role and name and wait for the person's Allow once before a click that
  pays, sends or deletes.
- Plugins: Claude Code plugins and marketplaces install unchanged after a consent sheet
  that lists every command a plugin can run. Claude Code receives them per session, and
  other agents get their skills and MCP servers. The repository's `plugins/` folder is
  Jackalope's own marketplace, with eleven default plugins and an example to copy, and a
  folder on this computer can be added as a marketplace. Real-marketplace and installed acceptance remain open.
- Skill Sync: a Skills page lists personal and project agent skills, and the ones a
  person chooses sync through their account to the same folders on their other
  computers without being committed. Changes on two computers become a conflict to
  resolve. Installed two-desktop acceptance remains open.
- Shared appearance, guided setup, history recovery, archiving and optional local
  usefulness ratings. Optional local-model setup checks editing and continuation.
- Free signup with email confirmation and Turnstile protection, desktop account
  connection, platform downloads, optional settings sync, feedback and reporting.
  A configurable waitlist mode with referral progress remains available to operators.

These capabilities describe source behavior. Provider, platform, delivery and
installed-app acceptance remain separate. See [current capabilities and limits](STATUS.md)
for the detailed inventory and [contributor priorities](TODO.md) for outstanding checks.

## In progress: dependable everyday use

Native sleep prevention, macOS window/menu and unread-badge integration, and Windows
pairing with a separately configured WSL Linux host are implemented for native
acceptance. WSL requires its own running Jackalope host, Linux projects/accounts and
Python 3. Local voice to text needs native microphone and model-download acceptance. Installed permissions,
recovery and cross-platform behavior still require validation.

Trusted-host pairing and a responsive web companion support scoped task check-ins,
questions, follow-ups, dispatch and change review. Android and iOS companion apps
reuse those screens and add full conversations, per-file review, merging and pull
requests behind a confirmation, agent and model choice, photo attachments, usage
limits, change counts on work waiting for review and Undo on one-tap answers; these
screens have not run on a device, and notifications when work needs you are not built. SSH forwarding and HTTPS retain
the host's execution ownership. Native multi-device, transport and provider acceptance
remain in progress; implementation does not establish release availability.

Jackalope Relay, an end-to-end-encrypted relay Worker with a push gateway, is the first
piece of Jackalope Cloud: it is meant to let a phone pair with a computer without HTTPS
or Tailscale setup. The desktop host and the phone companion can pair and work through it,
which is tested against a local relay and the deployed one. Release builds carry its
address; pairing through it has not been accepted on installed apps, and notifications
through it are not wired. See [the relay guide](../apps/relay/README.md).

Focused task guidance and retrievable compact verification output are implemented.
OpenCode tasks also retain complete recovery files when compacting recognized
successful test output; native shell filtering remains specific to that adapter.
[Quality trials](AGENT-QUALITY.md) compare the changed behavior against a preserved
baseline; broader provider comparisons and independent acceptance remain in progress.
External container benchmarks can exercise the native task path with unchanged
upstream grading; representative benefits still require matched confirmation.
OpenCode's task-owned server connects permission prompts and structured questions
to task review while retaining session ownership and usage. Provider-advertised
effort requests and output filtering have separate validation; installed
cross-platform acceptance and repeatable quality or efficiency gains remain open.

The `jackalope` terminal command runs routed conversations from the current
directory through the desktop host, which it can start headless, and the app can hand a
conversation to the system terminal. When the directory is not a repository yet,
the command can create one after confirmation so the conversation has a worktree,
or edit the folder directly. Conversations run inline shell commands, mention
files and queue follow-ups, and `jackalope -p` runs one message for scripts and CI.
Agent questions can be answered in the terminal. A board of every open conversation
with peek and answer, rewind and undo, find, attachments, an external editor, a setup
check (`jackalope doctor`), `logs`, `rm` and desktop notifications are implemented.
Installed PATH setup and hand-off on each platform remain in progress.

Codex speed controls, fresh context for changed workspaces, dependency-priority
dispatch and CPU-based check capacity are implemented. Execution timings and offline
delivery comparisons retain waits, failures and missing review evidence. Validate
complete task delivery and quality on representative repositories before claiming gains.

Project review lessons require resolved feedback and matching successful checks.
Background learning keeps learned lessons on probation, archives unused ones, folds
near-duplicates and records their history; its thresholds and any effect on
corrections need real-use calibration. Opt-in account sync of learned lessons,
optional agent reflection, export to `AGENTS.md` and a Claude Code skill, and
person-made tool rules on lessons are implemented and need installed acceptance.
Chronological history comparisons and bounded offline prompt optimization have
separate validation and held-out gates. Representative first-pass acceptance and
actual correction counts still need measurement before making outcome claims.

Current prompt guidance and recoverable tool-result selection are implemented.
Ordinary tasks default to concise instructions, available tool schemas and final
automatic saved checks, with full ownership guidance for managed assignments.
Content-keyed syntax caching and recoverable explicit result selection are core
behavior. Local failure triage can avoid redundant classification of recorded facts.
Cross-agent adoption
and end-to-end savings remain evaluation work.
Final requirement assessments help users inspect evidence before acceptance.
Sanitized comparison exports retain matched configurations,
oracle outcomes and reporting limits. Broader independent acceptance remains open.
Optional Jev discovery ranking and local response-field selection have separate
evaluation suites; the public benchmark methodology keeps their scope explicit.
Source-attributed repair fixtures and matched tool and continuation comparisons
support screening. Human review exports and complete-attempt cost
accounting support independent confirmation before broader product claims.
Captured-result queries and previews, deferred OpenCode tool discovery,
conditional source reads, agent-callable typed Jev
questions with native evidence reads and shadow Jev assistance retain separate
evaluation controls.

Durable incremental history saves, concurrent loading, changed-record UI updates
and background rich rendering are implemented. A streaming reply renders only its own
row, startup loads only what the first view needs under a checked script budget, and
on-screen polling rests while the window is hidden. Local [performance fixtures](PERFORMANCE.md)
exercise these contracts; installed startup, memory and responsiveness acceptance remains open.

Validate first-run setup, agent sign-in and switching, recovery, accessibility and
large-project performance in installed builds. Validate installation, updates and
secure storage on each platform. Optional account connection,
settings sync, feedback and delivery need their own acceptance checks.
Cross-platform discovery, browser, process cleanup, credential storage and notification
hardening are implemented for native testing, including notification activation,
account/settings sync, Unix process guardians and tray/Dock recovery. macOS and X11
window-control helpers, a GNOME 46 Wayland extension and an XDG desktop portal
backend for other Wayland desktops are implemented for validation.
Installed acceptance remains in progress. Cross-platform signing and branch-based
release automation use Windows Store and Mac/Linux Cloud candidates, and public
downloads are available for all three platforms. In-app Store update checks and
installation are implemented; installed upgrades remain acceptance work,
with Ubuntu 24.04/GNOME 46 the first Wayland acceptance target and X11 compatibility
retained. KDE Plasma and other GNOME versions use the portal backend, which still
needs installed acceptance; desktops without the RemoteDesktop portal remain unsupported.

Saved bots keep standing instructions, an agent and model, a project and a connection
scope; their conversations repeat the instructions in every batch. Bots wake on
schedules, project changes and new connection data, consult each other, and bring
decisions, questions and sources to the person as cards. Connected apps use the person's own Composio project through one managed
on-demand connection. A Screen view shows the task browser's viewport and desktop
grant state with revoke controls. Persistent agent browser profiles, one per project and
optionally per bot, keep sign-ins between tasks with per-site permission and a
person-only sign-in window. Bots can also have their own computer, a Linux sandbox in
Docker, a paired cloud machine the person runs or a machine on their own Agent37
account, their Boat account, a GitHub codespace or a Sprite on their own Fly.io Sprites
organization, where desktop and browser tools act instead of on the person's desktop; tasks
get one only with the person's approval. A project can run its Claude Code and Codex
task agents on such a computer while checks, review and merging stay local, and a
swarm can spread its tasks across this device and the person's computers, each placed by
what it needs and which host has room, with a lost host's task retried once elsewhere.
Local sandboxes start when needed and stop when idle or when Jackalope quits.
Jackalope-hosted computers are planned, not available. Installed and live-account
acceptance remain open.

Review evidence levels with local checks, proven-findings Challenge review, judged
comparisons with Keep and combine, plan questions limited to preferences, per-attempt decision trails, the Since you left
catch-up, Sharpen, lesson-to-check enforcement and a feature map for review captures are
implemented. Real-agent behavior and installed-app acceptance remain open.

iOS projects on a Mac get the resolved Xcode toolchain, detected setup and checks, a
Simulator per task with agent tools that read and drive the app, reused Swift packages and
Pods, structured `project.pbxproj` merges, attached physical devices, TestFlight uploads the
person confirms and Mac computers. Installed-app, physical-device and TestFlight acceptance
remain open. See [iOS development](IOS-DEVELOPMENT.md).

Cloudflare Artifacts is available as a beta bring-your-own-account option for new and
existing projects, with pushes and expiring review snapshots. Live account and installed
acceptance remain open.

## Up next: broader workflows

Extend agent execution support, explicitly authorized GitHub publication and review
actions, repository understanding and usage reporting. Develop enforced monetary budgets and inspectable
routing guidance. Proactive proposals require opt-in scope, bounded cost and
explicit approval. Recovery must preserve ownership and never silently replay
unfinished work. See [usage and routing](USAGE-AND-ROUTING.md).

## Further out: work across machines

Jackalope Cloud, an always-on host that keeps coordinating work while the laptop is away so
phones and other computers stay useful, comes first in this direction; its relay is in
progress above, and the always-on host itself remains exploratory. Managed hosting
(including hosted Artifacts repositories), agent-native repository workflows, shared
workspaces and team collaboration depend on validated individual remote workflows. A
skills directory for browsing and submitting shared skills is also under consideration;
today a skill is shared by exporting its folder. These remain exploratory directions.
See [BACKEND.md](BACKEND.md).
