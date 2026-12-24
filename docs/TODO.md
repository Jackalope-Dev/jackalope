# Contributor priorities

Released today: Jackalope is publicly available for Windows, macOS and Linux at
[jackalope.dev/download](https://jackalope.dev/download/). The items below are open
acceptance and feature work, not a list of unreleased platforms.

Open work for contributors. Check [current capabilities](STATUS.md) and
[agent support](AGENT-SUPPORT.md) before starting a change; discuss larger features
in an issue first. The [roadmap](ROADMAP.md) describes direction without promising
release dates.

## Reliability and accessibility

- [ ] Accept iOS development end to end in the installed app: an agent task on an iOS project
  with its own Simulator (guidance, background boot, idle shutdown), the simulator tools and
  Screen view, the Simulator preview and review captures, the base-device and time-limit
  settings, a physical iPhone with a signed team build (`device_app`, `device_logs`, Run on
  device), a real TestFlight upload through processing, and a Mac computer installed as a
  LaunchAgent behind Tailscale HTTPS running real Claude Code and Codex tasks.
- [ ] Snapshot Swift packages that use local package references.
- [ ] Give agents on a computer a Simulator and the simulator tools on a Mac computer, and send
  file secrets to computers.
- [ ] Merge `.xcscheme` and `Package.resolved` structurally, and use one Xcode project detector
  for simulator tools, devices, TestFlight and host placement.

- [ ] Check virtualized transcripts in installed WKWebView, WebView2 and WebKitGTK: momentum
  scrolling, the CSS Highlight API, Ctrl+F in WebView2, and Copy as Markdown's pending
  clipboard write.
- [ ] Check the new default shortcuts (Mod+Shift+M/E/P/G, Mod+I) in installed WebView2,
  WKWebView and WebKitGTK, including IBus on Linux.
- [ ] Accept the optional account in installed builds: continue without an account on a clean
  profile, run a real task, connect later, and check that expiry and revocation only turn off
  account features. Update the Microsoft Store listing to say the account is optional.
- [ ] Accept Inbox's running work and project status in an installed app with real running
  work, previews and pull requests, answer a question from an Inbox card there, and load Cloudflare swarm state app-wide so swarms appear as one item.
- [ ] Finish the Android and iOS companion (apps/mobile): push notifications when work needs
  you (host registration of device tokens with the relay's push gateway and a notification
  extension that opens sealed text), signed device builds and CI builds for both
  platforms, and on-device checks of the keyboard over the reply bar, camera scanning and
  Tailscale HTTPS pairing before any store listing.
- [ ] Accept the companion's newer screens on Android and iOS devices against a current
  and an older desktop host: earlier-message loading and live activity, each question
  shape, per-file review, merge and pull request confirmation sheets, retry, agent and
  model choice, photo attachments, usage limits, settings, pull to refresh,
  change-aware polling, change counts on work waiting for review, Undo on a one-tap
  answer and the reply bar above the Android keyboard.
- [ ] Put Jackalope Relay (`apps/relay`) to use: deploy it with its domain (owner
  approval), set `JACKALOPE_RELAY_URL` for desktop release builds, then
  accept relay pairing between an installed desktop and Android and iOS devices on
  separate networks, including reconnect after sleep, a photo attachment and a computer
  that is offline. The host and companion clients exist and pass against a local relay
  only. Register the pairing link so a phone's camera app opens it in the companion.
- [ ] Design an always-on host (Jackalope Cloud): Jackalope running on a workstation or cloud
  machine as the coordinator, with the laptop and phone as clients, so work and the phone keep
  going while the laptop is offline. Today hosts don't relay to each other and agent computers
  depend on the desktop that drives them. The relay is its first piece and carries
  connections only.
- [ ] Decide how a desktop coordinates work across several hosts: a combined view of every
  paired host's work, and whether new work can be routed to an available host, while each
  host keeps execution ownership.
- [ ] Decide whether browser tools should reach cloud machines through an authenticated
  DevTools proxy.
- [ ] Publish the computer image (its definition installs the bundled agent-browser
  0.45.1; the image workflow has not run) and accept the browser tools' batches, role and
  name targets and `expect` on a built image. Give desktop control on bot and task
  computers the same batches, targets and `expect`, and decide whether a pay, send or
  delete click there should wait for the person as it does on this device.
- [ ] Extend the browser and Screen tools: JPEG screenshots, attaching to the person's own
  Chrome with consent, recorded flows that replay, and a streamed Screen view in place of
  polling.
- [ ] Accept the browser and desktop tool results with real agents in the installed app on
  Windows and macOS: deltas, batched steps, role targets, `expect`, annotated
  screenshots, network inspection, workspace uploads and the Allow once question before a
  pay, send or delete click.
- [ ] Add AT-SPI accessibility actions and stable refs to the in-sandbox agent.

## Agents and task execution

- [ ] Accept Edit from here in an installed app on macOS, Windows and Linux for Claude Code and
  Codex conversations and tasks, including Undo and the turn after a rewind; watch for changes
  to Claude Code's hidden `--resume-session-at` flag.
- [ ] Accept repository discovery on a fresh macOS install with sessions under protected
  folders (no permission prompts), and on Windows and Linux.
- [ ] Accept worktree lifecycle in an installed app on macOS, Windows and Linux:
  `.worktreeinclude` copies, worktree commands and their failure output, stopping a marked
  terminal on merge and archive, and an automatic cleanup pass keeping and removing the
  right worktrees.
- [ ] Leave files preparation wrote out of the secondary change lists too, such as the
  status bar's count.
- [ ] Accept the finish flow in installed apps on macOS and Linux: Review and merge
  preparing the merge, the recorded approval, the Merged state, and merge and clean up
  with a warm agent process in the worktree or a folder another program holds.
- [ ] Show changed-line counts on the terminal board's rows, and the update's state
  (available, downloading, ready) in `/upgrade`.
- [ ] Accept the terminal additions in installed builds on each platform: `/doctor`,
  `/rewind` and `/undo`, `/attach` and clipboard image paste, the external editor,
  `jackalope board` with peek and answer, `logs`, `rm` and desktop notifications in
  kitty, iTerm, Ghostty, WezTerm and foot.
- [ ] Accept Codex app-server sessions in an installed app on each platform: approvals,
  Send now, Stop, and resume after a restart.
- [ ] Accept composer side questions (Claude fork-session, `codex exec fork`) and per-send
  effort with real providers in an installed app; move the Codex side question to the
  app-server's thread fork.
- [ ] Accept importing Claude Code and Codex history in an installed app on each platform:
  the onboarding offer, a real import, updating a conversation that grew, and continuing an
  imported conversation through its CLI.
- [ ] Extend agents on a computer: automatic routing that does not require the CLI here.
- [ ] Accept the runner's local bridge in real runs: a protocol 4 image built and run on a
  local sandbox, a cloud machine and a live Agent37 account, with a real Claude Code and
  Codex agent using `computer_verify`, `verification_output`, `read_context` and every
  browser tool there (a dev server the agent starts reached at `localhost`, a site
  question answered, declined and remembered, a sign-in page paused, a screenshot opened
  by the agent and listed in the attempt and review after its changes come back), and a
  protocol 3 image on the same app keeping its earlier tool list.
- [ ] Accept agents on a computer end to end: real Claude Code and Codex runs on a local
  sandbox and on a live Agent37 account (template build under gVisor, auto sleep and
  wake, spend), bridge tools, on-demand connections, stdio connections running on the
  computer (npx and uvx servers, the uv install, Claude Code's approval hook and Codex's
  `mcp_servers` overrides), `execute_tool` approvals and project
  secrets through the relay, Keep API keys on this device with Claude Code and Codex
  streaming from Anthropic and OpenAI, Jackalope context (cloud resources manifest and pasted
  images) reaching the agent there, desktop control and the browser tools on
  the agent's computer, read-only planners and swarm orchestrators there, stop, quota
  handoff, lost contact, reattach and restart recovery.
- [ ] Accept Git-synced workspaces on a built image from Windows and macOS hosts: a first
  bundle with history, a retry and a post-checkpoint attempt sending only deltas, CRLF
  checkouts under `core.autocrlf`, a task worktree of a large repository falling back
  to the tar, copied setup files and context arriving and staying out of the result,
  `.jackalope/artifacts` screenshots coming back, a conflicting result leaving the
  workspace unchanged with its patch and output saved, two concurrent runs of one
  project, and an on-demand tool result between 512 KB and 1 MB reaching the agent whole.
- [ ] Accept swarms across hosts in the installed app on Windows and macOS: a swarm round
  spread across this device, the project's computer and an added local sandbox, cloud
  machine and Agent37 computer, with each fork's placement reason, the hosts' load on the
  swarm board and round view, forks waiting when every host is full, a browser-checked
  fork and one naming a device-only secret placed correctly, each **Swarms run on**
  choice, a computer stopped mid-round (the fork retried once elsewhere and the lost host
  skipped until it answers again), a restart mid-round, and the phone companion showing
  the host.
- [ ] Accept the lost-host follow-ups in the installed app on Windows and macOS: under
  **Computers only**, an `auto` fork with only Claude Code or Codex signed in for computers
  routed to one of them, and one with neither failing with the reason and nothing started
  on this device; a computer stopped mid-run and started again after its fork was retried,
  with the lost attempt showing **Changes recovered from** it, the patch opening from the
  copied path and the workspace untouched, on a tar-synced and a Git-synced computer; a
  later attempt of the same workspace placed back on that computer starting from its own
  upload; a continuation of a lost attempt that was not retried bringing its changes back;
  and Jackalope restarted within ten minutes of losing a computer still skipping it, then
  using it once the ten minutes pass.
- [ ] Publish the first computer image from `beta`, make its package public, and accept
  a local pull, a cloud machine started from it and an Agent37 registry import.
- [ ] Give Agent37 computers a viewer through signed port URLs and idle-time changes
  after creation.
- [ ] Run the Boat live round trip (`computers::boat::tests::live_round_trip`) on an
  account with an active plan: create, the in-sandbox image build, agent requests through
  the port cookie, the viewer, stop, resume and Docker's restart, delete.
- [ ] Accept every compute provider connection and computer in an installed app: Boat's
  sign-in and its rotating refresh token across restarts, a bot's and a project's
  codespace with Watch and Take over through the forward, the idle stop, and quit ending
  every `gh` forward.
- [ ] Run the Sprites live round trip on an organization with a payment method and accept
  a Sprites computer in an installed app: the install on a real Sprite, the service route
  and `0.0.0.0` bind, waking from warm and cold, that an idle Sprite with Chrome running
  does go to sleep, and spend; then give Sprites computers a viewer through Sprites' port
  proxy (`/v1/sprites/{name}/proxy`).

- [ ] Enforce Keep and combine worktree retention in native cleanup and integration (it is
  enforced only in Project worktrees today).
- [ ] Tighten the merge gate: launch a fresh plan review after the reviewer fixes
  gaps itself instead of continuing the same attempt; with a saved check, require a
  recorded passing plan review (with a relaunch path so plans are not stranded) bound
  to the tree it saw; optionally let a docs-only or identical-patch change keep an
  earlier verdict.
- [ ] Accept the combined check before automatic merging in the installed app: a
  failing and a passing combination, a target that moves during the check, quitting
  mid-check, and a long check beside running agents. Show the running check in the
  task and under Automatic coordination, and decide whether the manual Merge button
  runs it too.
- [ ] Measure automatic subtasks on representative requests: planning overhead versus
  single-lead time, how often plans return one assignment, validation failures, and
  combined-result quality. Tune the local-rules size threshold from those results.
- [ ] Calibrate Jev decision thresholds on held-out tasks and compare end-to-end cost,
  latency and outcomes with local rules and agent routing, including bounded tool
  discovery overhead and downstream retrieval failures. Include optional context
  reranking, failure/coverage advice, review priorities, monitor false negatives and
  assignment matching; compare complete costs including assistance calls and corrections.
- [ ] Run the implemented direct-CLI and effort [quality trials](AGENT-QUALITY.md)
  on representative repository-derived suites across providers with independent
  review. Preserve failures and missing usage. Meet separate training/held-out
  gates before enabling automatic effort escalation or learned routing.
  Use the Harbor adapter for pinned external repository tasks, validate upstream
  graders and compare matched native/Jackalope runs before expanding to other harnesses.
  Evaluate scope guidance, native output filtering and provider effort separately and
  combined; retain only supported benefits and use untouched tasks for confirmation.
- [ ] Measure documentation round trips, provider tokens and routing quality on matched
  tasks after context/prompt changes. Keep all eligible models and quality-first selection.
  Include frozen prompt comparisons, resumed sessions, bounded maps and recoverable
  tool-result selection. Require representative independent acceptance before broad
  website claims; retain failures, cache accounting and correction work.
  Compare locally parsed verification output, including format fallback, failure
  diagnostics, tool adoption and native-agent controls.
  Screen available-tool exposure and task-scoped guidance independently; freeze
  promising settings before new held-out confirmation.
  Include OpenCode deferred-tool discovery and client permission preservation;
  require native client compatibility before extending it to other adapters.
  Compare captured-result queries, repeated source ranges and dirty-file syntax reuse
  on workflows that actually exercise those mechanisms.
  Label shadow Jev false negatives independently before enabling new suppression.
  Compare optional agent Jev questions with agent-only judgments, including direct
  evidence reads, request overhead, all helper costs and uncertain-answer fallbacks.
  Evaluate combinations only with a concrete interaction hypothesis; include native
  output offloading, permission parity and every recovery turn. Freeze promising
  configurations before independent held-out confirmation.
  Require independent original-patch acceptance for quality claims. Counterbalanced
  review-time and correction measurements are separate prerequisites for claiming faster review.
  Exercise validated project lessons with identical chronological history available
  to both arms. Use the bounded training/validation/holdout optimizer before changing
  default guidance; measure reflection overhead and optional Jev reranking separately.
  Confirm first-pass acceptance gains on representative tasks before claiming fewer
  corrections; authored learning fixtures only screen mechanisms.
- [ ] Screen isolated warm API helpers for latency, memory and cancellation; reconcile
  request-level provider accounting with mixed agent-helper and routing costs before
  confirmation. Freeze independent family sampling and statistical power assumptions;
  use the study planner to reject infeasible confirmation sizes.
- [ ] Extend Grok/Antigravity permission protocols and scoped MCP delivery without
  weakening process ownership, usage accounting or saved-session compatibility, so
  their requests pass the same auto-approval risk check.
- [ ] Extend lesson tool rules beyond Claude Code `PreToolUse` and asked OpenCode/ACP
  permission requests: Codex has no pre-tool hook, OpenCode's default permissions do
  not ask for shell or edits, ACP replies carry no reason, one-shot Claude Code
  sessions register no hooks, and Claude Code on a computer runs without the
  persistent session that carries them. Exercise rules with real agents before
  claiming coverage.
- [ ] Run matched Claude Code session and hook trials on the continuation suite against
  the defaults (persistent session, hooks, fallback) and the off variants before
  changing isolation or shared prompt caching.

## Context, usage and integrations

- [ ] Accept GitLab merge requests (including from a fork) and Bitbucket pull requests
  against live repositories in an installed app: create, follow pipelines or builds, failed
  log and review drafts, each merge method, a merge blocked by a newer push, glab signed
  out, and a missing or revoked Bitbucket token.
- [ ] Accept usage-limit resume and account or agent switching against real Claude, Codex
  and Gemini limits in an installed app, and decide whether conversations may switch
  agent or account after a limit.
- [ ] Use Learning activity to calibrate background learning's cadence, probation,
  archive, miss and curator thresholds against real use, and measure whether learned
  lessons reduce repeated corrections before claiming it.
- [ ] Accept skill sync on two installed desktops on Windows and macOS: a personal and a
  project skill synced from one and written on the other, the project skill added to the
  local exclude file, an edit on each side shown as a conflict and resolved both ways, a
  tracked target refused, Stop syncing, Delete synced skills turning sync off on the other
  desktop, and settings sync turned off mid-sync.
- [ ] Design a skills directory for browsing and submitting shared skills, replacing the
  Coming later section on the Skills page. Today sharing means exporting a folder.
- [ ] Accept the Agents checklist in an installed app on each platform: each status with
  its one action, Set up all across a sign-in and an install, Update for an npm agent and
  for one with its own update command, and what an agent gets matching what a task shows.
  Run a Gemini CLI task that calls a Jackalope tool through its per-task settings file,
  including on a device with its own system settings, and Grok and Antigravity tasks at a
  chosen effort.
- [ ] Accept plugins in the installed app against real marketplaces: adding by
  `owner/repo`, Git address, link and a folder on this computer, a refresh that fails, the consent sheet for a plugin
  with hooks and MCP servers, an update whose commands changed, per-session delivery to
  Claude Code, skills and MCP servers reaching other agents, a one-project install, and
  turning off and uninstalling.
- [ ] Extend plugins: a hosted catalog API for the directory, a revocation list that
  turns off withdrawn plugins, and `npm` and `archive` sources.
- [ ] Decide whether synced free text (learned lessons and skills) should be end-to-end
  encrypted, and how a new computer would get the key.
- [ ] Extend codebase semantic coverage, project knowledge and scheduled continuation.
- [ ] Improve provider reporting, model inventory, capacity and monetary budgets.
  Keep reported, estimated, stale and unavailable data distinct.
- [ ] Evaluate protocol and credential-store migrations against real providers
  while preserving existing adapters and encrypted saved data.
- [ ] Add broader GitHub remote publication, review-thread resolution and proactive
  proposals, preserving explicit authorization for remote writes.
- [ ] Accept followed pull requests in the installed app on Windows and macOS against a
  live repository: a pull request opened from Delivery moving through running, failed and
  passing checks, a requested change, a conflict, approval and merge, with the lane,
  notification and next step for each; Push update after an agent's fix; each merge method
  and a merge GitHub refuses; GitHub CLI signed out or offline keeping the last state.
  Then decide whether a project may opt into sending failed checks and review comments to
  the task's agent without a click, follow pull requests opened from the terminal command
  and the phone, and show the state in the phone companion.
- [ ] Run each known ACP agent preset (Cursor, GitHub Copilot CLI, Goose, Qwen Code,
  Auggie, Kiro, Hermes Agent, Command Code, Oh My Pi) through a task with permissions, a
  question and a continuation, on Windows and macOS, and remove or correct any whose
  command differs.
  Give custom ACP agents their model list from the session and a product mark.
- [ ] Tune swarm assignment and subtask limits from installed swarm trials: how often
  agents use peers, peer_adopt and propose_subtask, duplicate implementations avoided,
  conflicts caught before completion, and whether planner briefings reduce worker discovery.
- [ ] Accept multi-round swarms with installed providers: orchestrator verdict accuracy
  (false done, missed criteria), rounds and cost to completion, round sizes on agents on a
  computer, recovery after a restart mid-review, how often people edit proposed rounds,
  and whether parallel area orchestrators catch more than one. Consider showing
  proposals in the phone companion.
- [ ] Accept agent decisions with installed agents on Windows and macOS: a swarm build
  where a decider from another model family answers routine questions, approves checked
  rounds and accepts in-scope deviations, with escalation rates by category, answers people
  overrode, decider time and cost, restart while deciding, and `request_human_action`
  steps for a sign-in and a secret.
- [ ] Accept the turn advisor with installed agents on Windows and macOS: how often its
  concerns and blockers are right, how often working agents push back, follow-up chains,
  skips for quota and busy slots, advisor time and cost per turn, and a restart mid-review.
- [ ] Accept automatic delivery end to end in the installed app: a swarm goal on a new
  Artifacts project merges under a committed policy, pushes the branch to Artifacts and
  deploys to a Workers preview, including a failing check that rolls back and pauses merging.
- [ ] Accept one-click Swarm setup against a live Cloudflare account: Connect Cloudflare with
  the Workers scope (and its invalid-scope fallback), an API token with Workers Scripts: Edit, an
  account without a workers.dev subdomain, a first publish, and an in-place update that keeps
  the token working on a second computer.
- [ ] Accept Cloud resources against a live Cloudflare account on Windows and macOS: each
  resource created and then reused on retry, Connect Cloudflare's product scopes (and the
  invalid-scope fallback to an API token), a token missing one permission, an account without
  R2 turned on, a Hyperdrive origin and Turnstile domains, and deleting an empty and a
  non-empty bucket.
- [ ] Explore agent-native Artifacts workflows: a fork per task attempt instead of a local
  worktree, provenance notes on integrated commits, push-event review and check triggers,
  and opening an existing Artifacts repository as a project. Keep the coordinator,
  reservation and integration guarantees; a fork does not replace review or merge approval.

## Platform releases

- [ ] Add a CI fixture that drives a real XDG portal desktop-control session.

Managed hosting and collaboration remain exploratory
directions in [BACKEND.md](BACKEND.md) and the roadmap.
