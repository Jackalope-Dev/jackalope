# Current capabilities and limits

Jackalope is publicly available for Windows, macOS and Linux, with open signup.
This page describes source behavior, not a record of completed trials or deployed
environments. See [contributor priorities](TODO.md)
and [release requirements](RELEASE.md) for outstanding acceptance work.

Provider connections retain per-account models. Private runner settings support
integrity inspection, repair and idle-version cleanup with process leases.
Account-scoped catalog limits and prices supplement explicitly supplied Jev model
evidence; catalog facts do not prove quality, credit or upstream freshness.
Experiment settings share a versioned registry. Optional DeepSeek request metering,
quality-study feasibility planning and isolated warm API helpers support screening;
representative benefit and installed-platform acceptance remain open.
OpenCode tasks locally compact recognized passing test and build output (pytest,
Node TAP, Jest, Vitest, Playwright, Cargo, Go, TypeScript) by default while
retaining exact recovery files and diagnostics; failing or flaky runs stay whole. Other adapters retain their native
shell output. Fresh-profile setup costs and representative task benefits need
separate acceptance; smaller responses do not establish general cost or speed gains.

## Desktop workspace

- Work is the shared entry point for conversations, tasks and plans. The sidebar
  lists projects as a tree of their work, needs-you first, then running and recent;
  a project row opens that project's work and its menu opens project pages, including
  Appearance. Favorites sit above the tree as tiles sized by how many there are; pinned
  work stays at the top of its project, folders group a project's work and project
  folders group projects under the Projects heading, all saved locally. A project with no work leads with a launchpad of starting points and project
  pages; a project with work shows it below the work list, where it can be hidden per
  project and brought back from the list's menu.
  The sidebar and the Work project switcher offer General, a place without a project for
  work such as operating a web page or checking a connection; the sidebar lists it above
  the projects, and once added it holds work like any project.
  Inbox gathers work that needs the person, new results, app alerts (including accounts
  at or near their limits), running work, each project's status with PRs, checks and
  previews, and pull requests waiting on others across projects. Each waiting item is one
  compact row with one action, a question is answered on its row, and Mod+Shift+U opens the next item that
  needs the person. Library
  shows task screenshots, files agents saved under `.jackalope/artifacts`, pasted
  attachments and images or PDFs a task's latest workspace changed, filtered by project
  and kind. Items Jackalope saved can be moved to the system Trash one at a time or
  selected in bulk; images and PDFs a task changed stay with the repository.
  The title bar holds command search; the bottom bar shows the focused project,
  branch, local activity and visual account allowances with freshness and reset times.
  The branch menu switches the project checkout to a local or remote branch or creates
  one at the current commit; switching needs a clean checkout and waits for tasks working
  in it, and a branch held by a task worktree opens that task.
  Settings → Editor & terminal holds sleep prevention, owned terminals and preview ports.
  Settings groups account and support details.
- Claude Code and Codex conversations people had outside Jackalope (a terminal, another
  app) appear read-only under each project in an Outside Jackalope group, read locally from
  those CLIs' session files for the accounts Jackalope uses; Jackalope's own attempts are
  left out. Continue in Jackalope starts a conversation that resumes the CLI's session
  directly in the checkout or worktree it ran in. Settings → Privacy turns reading off.
  Import Claude and Codex history (command search, Settings → Data & reset, and offered
  once after the first work finishes) copies those conversations into Jackalope by project, in the
  background with progress, cancel and idempotent updates. Imported conversations open
  read-only in an Imported group under their project and continue by resuming the CLI
  session. Checked with fixtures and a read-only local trial; installed acceptance is open.
  Project setup (first run and Add project) and command search (Find projects on this
  computer) list repositories
  found from Claude Code and Codex session folders, common code folders and recent VS Code,
  Cursor and Windsurf folders, reading only Git metadata. On macOS, Desktop, Documents,
  Downloads, the media folders, ~/Library, iCloud and volumes are never opened, here or when
  listing and importing sessions. Windows and Linux suggest a repository under Desktop or
  Documents that a session or an editor names without walking those folders, and no
  platform suggests one under Downloads. The scan's time limit starts once the session
  folders are read. Chosen repositories are added with detected commands.
  See [conversations from outside Jackalope](CORE-WORKFLOW.md#conversations-from-outside-jackalope).
- Non-code work (a short request to read or operate a web page or a connection, work on an
  attached window that names no code, and everything in General) runs in the project folder as it is: no
  worktree, preparation, automatic checks or planning check, and the agent is told not to
  edit files unless asked. It does not reserve the checkout. Options → Treat as code work
  overrides the guess. General is a plain folder in Jackalope's data directory, never a
  Git repository. See [capture and context](CORE-WORKFLOW.md#capture-and-context).
- The window is frosted on Windows 11 (Acrylic) and macOS (vibrancy) by default, keeping
  text on tinted panes; Settings → Appearance → Frosted window turns it off, and Windows 10,
  Linux and reduced-transparency settings keep the opaque look. New installs use the Auto
  theme in Jackalope Violet, which follows the system's light or dark setting. Native macOS acceptance remains
  open.
- Desktop preferences include interface zoom, editor and shell selection, terminal
  font size and HTTP links. Every app shortcut, including open-work switching, Back/Forward, `?` and the
  composer's agent, effort, plan and branch pickers, is a named action that can be searched,
  recorded (including two-key chords), cleared, reset, swapped on a clash, and imported or
  exported as JSON in Settings → Keyboard shortcuts; the `?` sheet and command search show
  the person's keys. Saved
  prompts and commands can apply to all projects or one project; commands require an
  explicit Run action. Voice to text inserts editable text at the cursor and never sends
  the task automatically. It transcribes on the computer with a downloaded Whisper model
  (base, small or large-v3-turbo, pinned and checksum-verified, Metal on macOS); a
  configured loopback transcription service remains an option. Native microphone and
  download acceptance remain open.
- Idle-sleep prevention supports off, active-work and app-open modes using native
  Windows, macOS and Linux APIs, and starts on active work, so an agent run is not cut
  short by the computer idling to sleep. macOS retains native traffic lights and application
  menus, with an unread Dock count. Notifications can be marked unread again.
  Native platform acceptance remains open.
- Windows can pair with an already running Linux Jackalope host inside a selected
  WSL distribution. Linux owns its projects, agents, accounts and execution. This
  requires Python 3 and host setup inside WSL; it does not translate Windows projects
  or launch a Linux host automatically. Remote terminal and embedded-preview control
  remain in the Linux app.
- Project setup can explicitly copy listed Git-ignored files into new task worktrees
  before the existing preparation command. Both checkouts must ignore each file;
  links, parent paths and overwrites are refused. Worktree size inspection counts
  bounded logical file sizes, labels partial results and retains existing cleanup guards.
- A new task worktree with a preparation command first clones the checkout's installed
  `node_modules` folders copy-on-write (APFS `clonefile`, Linux `FICLONE`) when both
  checkouts' dependency manifests match; the command still runs. Other volumes and
  Windows install in full, never by byte copy. Native acceptance remains open.
- Files that preparation creates or rewrites in paths Git does not ignore, such as a
  lockfile from the install command, are not the attempt's change while they still hold
  what preparation left: they stay out of changed files, line counts, the review patch,
  automatic commits and the merge, and do not keep a merged worktree from cleanup. An
  edit by the agent or the person makes one a change again. The status bar's count, the
  uncommitted-changes lists of a task worktree, Library, review screenshots, the Turn
  advisor and the change counts sent to phones leave them out as well; a project
  checkout lists every uncommitted file.
- A conversation's new worktree leaves dependency cloning and the setup command for the
  first turn that asks for a change, when every message of the starting turn only asks or
  says it wants no file changes. The turn is told setup has not run; a failed or stopped
  setup is tried again on the next turn.
- A project's `.worktreeinclude` (gitignore syntax) copies matching Git-ignored files into
  each new task worktree, copy-on-write where the volume allows, bounded and never
  following links out. Saved terminal commands can run when a worktree is created or stop
  their terminal when the task is merged or archived. Remove finished worktrees (off by
  default) removes merged or archived task worktrees after a chosen period through the
  existing cleanup guards; worktrees with local files, a running process or unmerged work
  are kept and logged. Before any worktree is removed, the warm agent processes Jackalope
  keeps in it between turns are stopped, so merge and clean up works on Windows; a folder
  another program still holds is refused before Git runs and reported. Native acceptance
  remains open.
- The workspace has one layout: a collapsible sidebar beside the open
  item, with review, preview, terminal or activity next to its conversation. The sidebar
  switches between Inbox, a queue across projects of what needs you, what is running and
  what waits on others, and Projects, the same work filed by project. Work's home leads
  with the composer and opens the full list on request; a task keeps its conversation on
  screen with Review, Preview and the other sections beside it. Bots, Schedules, Skills
  and Plugins are pages of the Agents section. The work
  list offers list and board views, and its filters save per project.
  Needs you prioritizes recovery and questions, then older reviews. Task context
  retains a compact visit receipt, workspace identity and checks.
- Task workspace tools include a native terminal with bounded reconnectable output,
  VS Code/Cursor workspace links and separate result, review, preview and terminal
  windows. A running task terminal reserves its workspace against agent work, checks,
  previews, integration and cleanup. Closing a pane keeps it running; quitting stops it.
  Two terminal panes can share a task workspace, with output search and buttons for the
  project's preparation, verification and terminal commands (Project settings), each run
  only when chosen. Saved prompts from earlier versions become project workflows and saved
  commands become terminal commands when a project first opens; the saved list is kept
  unchanged. Local output retention, on by default, restores a stopped
  snapshot of up to 256 KiB per pane; it never restarts commands.
  Feedback from separate panes is saved locally for explicit addition to the reply draft.
  Separate panes retain their own task drafts; their refreshes do not replace the main
  window's draft or selection. Queue pause and stop remain visible with the sidebar collapsed.
- The `jackalope` terminal command holds routed conversations in the current
  directory, lists and rejoins sessions, and streams status from the process that
  owns the profile, starting a windowed or headless host when none runs. Outside a
  repository, an interactive session asks before creating one; declining, or a
  non-interactive run without `--init`, edits that folder directly. `--init` skips
  the question, and a home directory or drive root is refused. A second app
  launch raises the running host. Inside conversations, `!` runs shell commands with
  streamed output, follow-ups queue behind running work, `/bg` starts parallel
  conversations, open conversations appear as tabs with their state (Alt+1–9 or a click
  switches; `×` or `/close` hides one while its work continues), agent questions dock in
  place of the input, a pinned banner says what a blocked conversation needs, `@` names agents as
  well as files, a leading `/`, `!` or `@` sets the input's mode, the input wraps and
  grows, and dragging copies text. With 24-bit colour it paints the app's surfaces in a
  rounded card with clickable header and status lines. The latest run reads as a run card:
  its reply, a gauge of its recorded stages, counts of its steps, its check and changed
  files, and the commands that move it on; `/board` lists every open conversation, those
  that need you first. Menu, picker and board rows, card commands and tips can be clicked. `/learn` sends session learnings through
  the learning gate, `/learnings` lists, shows, archives and restores learned lessons, `/model` and `/usage` choose a model and show account quota,
  `/init` writes `AGENTS.md`, and `--resume` picks or rejoins a conversation.
  The status bar, command search and Cmd/Ctrl+J open it in an app window that can
  hand the conversation to the system terminal. Release builds link the command onto
  PATH; agent questions can be answered in the terminal. The transcript shows every
  retried attempt, the view reconnects after a host restart, `jackalope -p` settles on
  stopped or paused work and takes a timeout, and `ls`, `status` and `stop` serve
  scripts with `--json`. `/context`, `/rename`, `/find`, `/expand`, `/attach` (and pasting
  a clipboard image), `/rewind` and `/undo` work on the open conversation; `/mcp`,
  `/skills`, `/permissions`, `/login`, `/upgrade` and `/feedback` show the project's
  tools, accounts and version; `/doctor` and `jackalope doctor` check the setup with a fix
  under each problem. Ctrl+G opens any draft in the external editor. `jackalope board`
  opens on the board, where a conversation can be peeked at and answered and `/next`
  jumps to the next one that needs the person; `jackalope logs` prints a transcript,
  `jackalope rm` archives a conversation, `-p --name` titles one, and work that finishes or
  needs the person while the terminal is unfocused raises a desktop notification where
  the terminal supports one. Board rows do not
  show changed-line counts, and `/upgrade` prints the version and update source without
  the update's state.
  See [terminal command](CLI.md).
- Chat topics are reversible, revision-checked groups of source messages. Local
  suggestions use headings and opening lines; a saved topic can prepare a separate task
  draft without launching it. Original conversations remain intact.
- Live-session snapshots transfer changed records and preserve unchanged renderer
  objects. A streaming reply re-renders only its own row, not the sidebar or finished
  messages; the first paint loads only what Work needs, loaders it does not need start
  when the page is idle, and polling that only refreshes the screen rests while the
  window is hidden. `node scripts/check-startup-budget.mjs` holds the startup scripts to
  a byte and file budget after a desktop build. Long conversations render only nearby rows, follow new replies only at the end with Jump to latest, and Mod+F finds text across the whole conversation; the open conversation loads its newest 40 replies over IPC and fetches older ones as they scroll into view, with older runs sent as compact summaries. Usage & quota
  can record and export bounded local UI/native timings without uploading content.
  Installed multi-window acceptance and comparative workflow measurements remain open.

- Projects, saved task drafts, queues, recurring schedules and local change monitors.
  A schedule can also expose a loopback webhook. The token is shown once, and a call
  while an earlier run is still active is skipped instead of queued.
- Project setup asks for the project, its agents and an optional first task;
  decisions, Git behavior and appearance start from defaults edited in Project settings.
  First run opens on the repository list while the scan fills it in, lists ready agents
  first with one preselected, and sends a first task typed there as soon as setup ends,
  so the person lands in the conversation; plan mode, a comparison or no usable agent
  leave it as a draft. Accounts, phone pairing, plugins and tools wait in Agents and Devices.
  Project settings open from the project's own Settings tab and group into Basics,
  Commands, Automation, Secrets, Integrations and Feature map; Automation's Hands-on,
  Balanced and Autonomous presets set the task, learning and plan-autonomy switches
  together, read back from those switches and undoable.
  When no agent is detected, the agents step offers API-key and local-server
  connections through the private runner, applied app-wide. It re-scans agents when the
  window regains focus, signs a signed-out account in through the in-app sign-in, and
  offers an environment API key for an installed agent without a working account; the key
  is imported only when chosen. Background command detection fills unset preferences without running
  commands or replacing explicit choices; inspection failure does not block setup.
- Work combines a new-conversation composer and the project-scoped work list,
  with remembered filters, compact capture and keyboard row navigation. Work rows show
  each agent's character, live or next-action status and who is working now. Task and
  project command search covers both, and also finds Git-listed project files to open in
  the preferred editor or attach to new work.
  The composer shows its agent choice beside Send: Automatic, one agent, or up to four
  agents that each receive the prompt as a separate isolated task. Compared tasks link to
  each other and show status, time, check, changed lines and reported tokens side by side;
  keeping one archives the other finished attempts. Composers (new work, conversations and
  follow-ups) offer `/` commands (/model, /effort, /plan, /clear, /btw and Claude skills),
  `@` file mentions, prompt history, large pastes saved as text attachments, a per-send
  effort picker limited to levels the run uses, and a context meter shown only when the
  provider reports its window. `/btw` asks a read-only, unsaved fork of a Claude Code or
  Codex session without touching the main conversation. Real-provider and installed
  acceptance remain open. Composers accept pasted images, dropped
  files and picked files as editable path lines. Pasted images are saved under the
  project's Git-excluded `.jackalope/attachments` and copied into each task workspace that
  names them, worktree or computer alike; project files are referenced relative to the
  project so isolated worktrees read their own copy. Project instructions and the project's
  Jackalope context (the cloud resources manifest) reach every agent at launch without
  being committed; see [Jackalope context](CORE-WORKFLOW.md#jackalope-context). Empty
  projects offer editable starter requests.
  Work rows show elapsed time while an attempt runs, changed lines from a bounded native
  Git count, and an unread marker for finished work not yet opened; work can be marked
  unread again. Sidebar rows keep their width for the title: they mark finished work whose
  changes have not landed with an icon, and show the changed lines on hover and in the task
  header. Rows are one line each, a collapsed project shows its counts by status, and a
  project's quiet work opens in place from "N more". Mod+1–9 and Ctrl+Tab switch between
  recently opened tasks, chats and plans in the sidebar's order; closing a row never stops
  or archives work. Review is one surface: readiness and the merge or pull request action,
  then checks, then the changes. Changes shows
  recent commits across local branches with Git's graph, and ? lists keyboard shortcuts.
  Returning users with current access open directly to their work.
  Active task, plan and chat views show recent tool activity, workspace file labels and
  native check output from existing events, without extra model calls.
  Project opens an overview with unfinished work, setup and recorded local deliveries.
- The sidebar marks review and blocked work as needing you, ahead of active work, and the
  Work link counts it across projects. A project without a chosen mark gets its own logo
  once: a logo file kept in the project, else the icon of the site its files or README name
  (fetched straight from that site); removing or changing the mark is never undone. Task
  and session sections remember where the user was reading. Project readiness distinguishes
  unavailable inspection from a clean checkout.
- Result views prioritize unanswered questions, recovery and failed checks. Isolated
  work keeps review, merge into the target branch and workspace cleanup on the Review
  tab. Task, managed-task and chat reviews share a searchable changed-file browser,
  checks and evidence; a blocked merge does not hide the workspace diff. Worker links
  reopen the parent task. Review is one scrolling surface with no tabs inside it: a
  readiness section (files changed, checks, merge target, approval and optional review
  tools, merge and delivery), checks folded unless they need attention, screenshots,
  then the full-width changes. The Review tab of a conversation counts the
  changed files still to merge, and the reply box stays under Review and Preview, so a
  follow-up sent from either returns to the conversation. File review markers persist locally
  for the displayed patch and reset when it changes. Finished work in its own worktree
  leads with Review and merge, which opens Review at its readiness section; the merge is
  prepared as it opens, and merging records the approval before applying. Approve work
  stays for accepting without merging. Work waiting for review shows its result state,
  such as Ready for your review, and Merged once it has landed. Agent review opens an editable request
  through the task composer and runs only after submission. Planned tasks use one
  navigation row for overview, review,
  preview, activity and details, with the agent beside the task heading.
  Preview explains setup requirements
  and attaches captured evidence to the single follow-up composer.
  The work list prioritizes existing tasks, with new capture opened explicitly.
  Running tasks offer saved
  queued follow-ups or explicit stop-and-send; queues pause after failures and restart.
  Failed checks can send their
  output into the follow-up draft. Local previews remember project commands, choose a free
  port, check HTTP readiness and embed a sandboxed loopback page. Fresh isolated browser
  captures attach screenshots, page elements and errors to follow-up drafts; they do not
  reproduce embedded-page sign-in or unsaved interactions. Finished work with changes
  gets automatic review screenshots from the saved preview command in a disposable
  headless browser: up to six pages (configured, named by browser plan criteria, or
  visited by the agent), desktop and optional narrow, compared before/after in Review.
  "Before" needs a separate worktree and a clean project checkout at the starting
  commit; otherwise only the result is captured, with a note. Capture runs after the
  result is recorded, so it never delays review. A per-project feature map (page,
  what working looks like, source globs), suggested locally from route files and router
  setup, makes captures prefer pages whose sources changed and labels each with what to
  check; entries whose files are gone are flagged.
- Requirement assessments and an optional safety fact carry an evidence level (stated,
  cited, reasoned, ran, reproduced) that Jackalope checks locally and lowers when cited
  files, command output or captures are missing; Review shows each checked level and the
  weakest. Bridged tasks report a short goal restatement in the same turn as their first
  file reads, shown as Understood as; small, fully specified requests (up to 800
  characters with no requirements, workflow inputs or thorough approach) skip it.
- Review's **Challenge this change** runs one or two reviewers, preferring a different
  model family, in worktrees at a snapshot of the result. Only findings proven by a
  command count; Checks shows each command, its output, the expected output and dropped
  counts, with Run again in a disposable worktree (its latest output per command is kept
  across reloads) and Send to the author into the follow-up draft. Agent review and a
  plan's combined review also default to a reviewer from another model family.
- The opt-in Turn advisor in Project settings has an installed agent, preferably from
  another model family, read each finished task attempt without tools and leave up to
  five graded notes. Asides stay with the person; concerns and blockers return to the
  working agent as a follow-up it may push back on, at most two in a row. Per-task review
  limits, low quota and busy execution slots skip the review with a recorded reason. The
  task's Result tab shows the notes under each reply. Advisor runs with installed agents
  remain to be accepted on Windows and macOS.
- Compared attempts can start a read-only judge, defaulting to a different agent family,
  that scores them against criteria taken from the request, recommends a base and lists
  parts worth porting. Keep and combine drafts a follow-up on the kept attempt and holds
  the source worktrees from cleanup in Project worktrees until that follow-up finishes.
- Agents keep an append-only decision trail for each attempt (forks, pivots, reverts,
  blockers, finished units). Jackalope checks its evidence pointers locally when the
  attempt ends and shows the Decision log in task Activity and bot conversations.
- After 15 minutes away, Work opens with Since you left: what needs you, what finished or
  failed meanwhile with screenshots first, and every waiting item with its decision,
  evidence, risk and a suggested next step when the record supports one. It is built
  locally and stays hidden when nothing changed.
- Sharpen rewrites a composer or terminal draft into a deeper version of the same task
  with one-step undo, using one helper call recorded with helper usage.
  Real-agent runs and installed-app acceptance of these review, comparison, trail and
  Sharpen features remain open.
- Persistent agent browser profiles: a Project browser per project and an optional
  browser per bot keep sign-ins between tasks in a separate Chromium profile. Agents opt
  in with `browser_open_profile`; each site asks before first use, sign-in pages pause
  the agent while the person signs in in a visible window, and only cookie domain names
  are recorded. Project settings, the bot editor and `/browser` open, clear and delete
  profiles.
- Delivery inspects local Git state and optionally reads PR/CI through the GitHub CLI.
  Delivery, pull request following, issue import and workflow starters also work with
  GitLab (gitlab.com and self-managed, through the person's glab sign-in, as merge requests
  and pipelines; a fork's merge request targets the parent project unless kept in the fork)
  and Bitbucket Cloud (through an API token in protected storage). Merges are pinned to the
  reviewed commit on GitLab and checked against it on Bitbucket. GitHub is unchanged. Not
  yet accepted against live GitLab or Bitbucket repositories.
  PR, CI and deployment preparation carry evidence into editable drafts. Failing PR
  checks are listed openly with a draft asking the agent to reproduce and fix them.
  Create pull request drafts an editable title and description from the branch's diff alone
  (never the request or conversation), asks for the draft choice, then commits any
  remaining task changes with the project's commit policy, pushes the task branch and
  opens the PR through the GitHub CLI; nothing is published before that confirmation. Write
  with AI redrafts the title and description on request.
  Work done in the project checkout lands locally instead: a task on the target branch offers
  Commit to the branch in place of a pull request, and a task on its own branch offers Merge
  into the target (`task_merge_locally`), which undoes a failed or conflicting merge and
  restores the task branch. Both draft the commit message from the changes and push only
  when chosen. Worktree tasks keep their guarded integration. Publishing and deployment
  remain explicit user-approved steps; a local merge does not establish either.
- Finished work is checked with the project's saved check command by default, in every
  place work starts and in Project settings alike; turning off Check results automatically
  stops it. The Balanced automation preset includes it.
- The board view shows Needs you, Working, In review, Drafts and Finished as side-by-side
  lanes that scroll sideways in a narrow window instead of wrapping, and stack below 640
  pixels. Work rows and cards say why they need the person (a waiting question, a failed
  check, a failure message, stopped or interrupted work) rather than a general status.
- Replies in a conversation offer Read aloud, which speaks the reply with the system voice
  on this computer after naming code blocks and dropping tables and link addresses. It
  appears only where the webview has speech synthesis and has not been accepted in the
  installed app on each platform.
- A pull request a task opens, or one found on its branch by Check pull request and CI, is
  followed on this device: the GitHub CLI is read every 45 seconds while checks run and
  every three minutes otherwise (half as often while the window is hidden), one pull
  request at a time, until it merges or closes. The work list, board and sidebar place the
  task by it: failed checks, requested changes and conflicts under Needs you, a pull
  request waiting on checks or reviewers in an In review lane, an approved, mergeable one
  as PR ready to merge, and a merged one as finished. Moving into a failing, changes-requested,
  conflicting, ready or merged state raises a notification under the existing preferences.
  Delivery shows the pull request with its checks and one next step: an editable follow-up
  to the task's own agent for failed checks, review threads (read through the CLI) or a
  conflict, Push update (commits remaining changes and pushes, after confirmation) and
  Merge pull request with a chosen method, after confirmation. Nothing is sent to an agent,
  pushed or merged automatically. Pull requests opened from the terminal command or the
  phone are not followed until Delivery finds them, required-review rules are read only as
  GitHub's review decision, and following has not been accepted against a live repository
  in an installed app.
- Live sessions capture short messages while work runs, batch them in order in one
  isolated workspace, and retain drafts, results and cumulative patch exports. Chat
  starts a session from the first message and groups history automatically.
  Sessions can pop out into a compact window with an always-on-top pin. Dispatch pauses after
  failures or restart; installed-provider and native-window acceptance remain open.
- Paused sessions can review, check and explicitly merge their latest batch through
  the existing guarded integration path. Queued messages must run or be canceled first.
  Applied receipts close execution in the old session, including after restart; a new
  chat can carry the delivery handoff forward. Review positions compare subsequent file
  snapshots without accepting changes. Source/target drift still requires a fresh merge review.
- Chat offers editable issue, PR-review, CI-repair and dependency-update starters.
  GitHub evidence uses the installed authenticated CLI and remains read-only; excerpts
  are labeled. Optional batch and estimated-cost limits pause subsequent batches, with
  unknown cost blocking further dispatch when a cost threshold is set. These are not billing caps.
- Codex, Claude Code, Grok Build, OpenCode, Kimi Code, Antigravity and Gemini CLI adapters with
  [provider-specific capabilities](AGENT-SUPPORT.md). A continuation whose native session
  the CLI no longer has is reported in the attempt rather than answered as if resumed; it
  starts once as a new conversation in the same workspace with the earlier progress (Codex
  and Grok before launch, Claude Code, Kimi, ACP agents and OpenCode's server after they
  refuse it). Continuations of sessions from outside Jackalope fail instead.
  Local Codex conversations run in one warm `codex app-server` session (falling back to
  `codex exec` with the reason shown). Requests to leave its sandbox follow the project's
  permission settings, Stop interrupts the turn, and Send now adds a message to a running
  Codex turn. A real smoke run passed; installed acceptance on each platform is open.
  Gemini CLI receives Jackalope's tools as an MCP server through a settings file made
  for each attempt and removed when it ends; the person's Gemini settings are not
  written. Grok and Antigravity still reach them over authenticated HTTP. Claude Code's
  own AskUserQuestion tool is turned off in sessions Jackalope runs, so questions reach
  the person through `ask_user`. Not yet run with an installed Gemini CLI.
- Agents → Agents is a checklist: each agent has one status (Ready, Installed, Sign in
  needed, Sign-in not checked, CLI needed, Not installed, No models allowed or Turned
  off) and the one action that fixes it, and Set up all runs the chosen sign-ins and
  installs in turn, stopping at a failed step. An agent's menu shows what it gets in
  Jackalope (full, partial and unavailable features with the reason, from the catalog's
  `features` record) and offers Update, which shows the catalog's update command and
  runs it in an owned terminal after the person confirms (`agent_update`; npm or the
  agent's own command only). Agents groups Connections, Marketplace and Apps under
  Tools, and Usage and Routing under Usage. Installed acceptance is open.
- Project-scoped agent lists, task defaults and account choices; app-wide limits
  remain explicit. The terminal follows saved project accents, including live updates.
- Agent accounts, model choices, reported usage, capacity-aware routing and bounded
  quota handoff. Explicit assignments and continuation identities remain pinned.
  Provider refusals never trigger handoff. Retrying a quota-stopped attempt continues
  its worktree changes with an optional focus line; the handoff context sent is kept
  on the attempt.
  Usage, rate and billing limits are typed with the reset time the provider reports.
  Stopped tasks and conversations show a usage-limit banner with a reset countdown and
  can resume at the reset; tasks can also switch to another allowed account or agent.
  Not yet accepted against live provider limits in an installed app.
  The Agents page connects API providers directly, including DeepSeek and OpenRouter,
  using protected OpenCode account keys and discovered models. A local OpenAI-compatible
  server on this computer can be saved the same way after its model list is read.
  An ACP CLI can be added by its executable path and arguments; sign-in stays with that CLI.
  Add agent lists known ACP CLIs by name (Cursor, GitHub Copilot CLI, Goose, Qwen Code,
  Auggie, Kiro, Hermes Agent, Command Code and Oh My Pi), marks the ones found on this
  computer and fills in their path and arguments, which stay editable. None of these has
  been run through Jackalope in an installed app.
  First connection can
  prepare a pinned private runner with progress and retry; no separate OpenCode
  installation is needed. Local AI setup shares that runner. It also supports local
  key import alongside provider CLI sign-in. Saved keys do not prove model access.
  Capacity discovery shares bounded concurrent refreshes. Equivalent explicit
  agent/model choices select an account without an extra model call.
  Jackalope Decisions offers local rules, agent-powered or optional Jev-assisted
  routing, with project overrides and protected device keys. Agent-powered routing sends a
  scoped request answered without tools at low effort on a fast model; a router that takes
  over eight seconds or fails leaves the choice to local rules. Jev fallback defaults to
  local rules, with an optional agent attempt; both providers retain usage reports.
  Jev selection uses shared repository context, sourced model evidence, individual
  suitability gates and optional cost-aware objectives. Opt-in context selection,
  failure triage, requirement coverage, review priorities, monitor filtering and
  Automatic assignment matching retain typed receipts and separate usage.
  An off-by-default bounded tool-discovery experiment can rank ambiguous searches
  through Jev. Reproducible coding, tool-response and discovery suites supply
  sanitized measurements for the website methodology page; general savings and
  real-project quality equivalence are not established by authored fixtures.
  Live provider calibration and native cross-platform acceptance remain open.
- Isolated Git worktrees, task checkpoints, verification, snapshot-bound outcome
  acceptance, combined patch review and guarded integration with recoverable cleanup.
  Each project chooses where new tasks, composer drafts and conversations work: an
  isolated worktree (the default), a new `jackalope/<id>` branch in the project
  checkout, the checkout's current branch, or a choice asked when each task starts.
  In-place modes hold the checkout for one task at a time, never carry, stash or
  discard the person's changes (a new branch requires a clean checkout), create no
  automatic checkpoint commits and have no merge step; a new branch stays for review
  or a pull request. Parallel subtasks, comparisons, schedules and coordinated work
  keep isolated worktrees.
  A ready review can be split into up to 12 ordered commits the default agent proposes
  and the person approves; Jackalope applies the split only when the rebuilt commits reach
  exactly the reviewed tree. Installed-app acceptance of the split remains open.
  Agents can report
  all requirement assessments in one call; review shows their justifications and
  evidence separately from human acceptance.
- Durable ownership handoffs, explicit interface agreements and changed-file scope
  checks gate dependent work and integration. Running agents can read and adopt other
  tasks' live unintegrated files, are told when their work stops merging with another
  task's, and can split off subtasks with the user's consent; planned tasks show
  whether their assignments' current work merges cleanly and how the work was split. Projects can opt into agent reconciliation,
  which resolves diff3 conflict blocks one block at a time through hash-guarded bridge tools,
  and verified local merging; a committed `.jackalope/autonomy.json` limits which paths
  and change sizes merge automatically, can accept outcomes agents proved by running
  them, and lets ready planned and swarm results merge too. Such projects push each
  merged branch head to their linked Artifacts repository and, when the policy has a
  `deploy` section, deploy it from a clean checkout with an optional check and rollback;
  a failed deploy pauses automatic merging. Before an automatic merge is applied, the
  saved check runs on the combined result in a temporary worktree unless a task's own
  passing check already covers exactly that tree; a failing combination is not merged
  and waits for the person with the output on each task. Merging from Review & merge by
  hand does not run it, the running check is not shown, and installed-app acceptance
  of the combined check remains open. Source worktrees remain
  available. See
  [coordination contracts](ORCHESTRATION-CAPABILITIES.md).
- Repository-aware plans, optional verified predecessor snapshots, dependency-aware
  scheduling, structured coordination reports and workspace verification reservations.
- The queue's limit on agents at once on this device is Automatic by default: one per two
  CPUs and per 4 GiB of memory, whichever allows fewer, from 1 to 16, marked as
  recommended in the menu. A chosen number (1 to 16) is saved and kept, with a note
  above the recommendation; swarm placement and plan size use the effective limit.
- New tasks can assess focused work, investigation or a plan through the project's
  Decisions preference. Substantial requests are split into subtasks that start
  without a review click by default; a project setting or Review before starting
  keeps the reviewed-plan flow. Local fast paths and reused assessments avoid model
  calls. Plans retain one parent, scoped assignments, attempts and usage; multiple
  assignments receive progressive integration checks and a final combined result.
  New plans retain conflict resolution and bounded verification repairs within the task.
  Plan, Work, Check and Review lead to one result, preview, combined diff and outcome
  review before explicit application. Focused review and elapsed integration time remain
  distinct local measurements. Installed-provider and cost/quality acceptance remain open.
- Edit from here rewinds a Claude Code or Codex conversation or task in a Jackalope worktree
  to an earlier turn: files return from a hidden per-turn checkpoint, the agent's own
  conversation resumes from the turn before (Claude `--resume-session-at --fork-session`,
  Codex app-server thread fork), current files are kept in a safety snapshot, undone turns
  stay in history collapsed, and Undo works until the next turn. Real Claude and Codex trial
  runs passed; installed acceptance remains open.
- Plan mode is explicit: **Plan with me** in the composer or beside a plan or
  investigation assessment, `/plan` in the terminal or `jackalope plan`. A read-only
  planning attempt explores, asks at most the project's question cap (default 5) and
  returns one plan document with assumptions, tasks, acceptance criteria and a
  recommended shape. The planner checks facts in the code itself and records them as
  checked assumptions with evidence; only preference questions reach the person, each
  saying why checking could not settle it. **Write the plan myself** turns hand-written tasks and outcomes into
  the same plan document. Revisions, section diffs, direct edits, Save to repo (never
  committed), exact-revision approval, single/subtasks/swarm hand-off through managed
  tasks, an independent plan review, deviation decisions and re-planning are
  implemented; see [plan mode](PLAN-MODE.md). A swarm (beta) runs in rounds: after each
  round merges, a read-only orchestrator reviews the integrated tree against the
  criteria with the project's check and either declares the plan done or queues the
  next round (up to 24 assignments where the project's agents have slots), within a
  round limit (default 5), pause/stop and restart recovery. A plan can ask before each
  next round (approve, edit or stop the proposal in the app; approve from the terminal),
  and up to 4 orchestrators can review a large plan's areas in parallel with a merged
  verdict. It no longer needs a swarm Worker. Approval verifies with the project's check,
  else the plan's command and test criteria, else review only (no check gate; the plan
  review must pass). Pending deviations and proposed swarm rounds raise a notification
  and the amber needs-you state in the terminal. Planning settings live in Project settings and the terminal's
  `/settings`. Read-only enforcement covers Codex and
  Claude Code; other agents are constrained by prompt and a discarded worktree.
  Installed-provider interviews, plan-to-merge and multi-round swarm acceptance remain
  open.
- Autonomy in Project settings lets agents decide for the person on approved plans:
  routine questions from plan work, proposed swarm rounds once the merged round passed its
  check, and declared deviations inside the plan's scopes. A local classifier sends
  secrets, payment, sign-ins, accounts, publishing, protected paths, changes of direction
  and destructive actions to the person; everything else goes to a read-only decider
  attempt from another model family, whose answer stands only at 70% confidence or more,
  within a per-plan limit (default 50) and a 3-minute timeout. The asking agent receives
  the answer marked as an agent's; the plan view and task activity show who decided, why
  and how sure, with Override, and say why anything was sent to the person. A committed
  `decide` section in `.jackalope/autonomy.json` can only make it stricter. Agents ask for
  sign-ins, payment, accounts and secrets with `request_human_action`, which always reaches
  the person. Problems an agent cannot fix itself, such as an expired credential or a
  missing file, go through `report_problem` to the task page and a notification without
  pausing the agent. Isolated work in a repository without commits creates the first commit
  (leaving out `.env` files and keys); plans also initialize a plain folder. Decider runs
  with installed agents remain to be accepted on Windows and macOS.
- Requests continuing with one lead can delegate through available provider subagent
  tools. Unsupported or denied delegation stays sequential. See
  [agent quality](AGENT-QUALITY.md) for boundaries.
- Individual and bulk task archiving with undo and restore, preserving results and workspaces.
  Durable incremental task saves, bounded concurrent history loading, recovery
  exports and [archive management](HISTORY-RECOVERY.md).
- Project guidance, editable lessons and codebase maps. Context
  previews and saved receipts explain lesson selection with revision/source evidence;
  Chat supports per-request lesson opt-outs. Cursor, Windsurf, Cline and GitHub Copilot
  rule files in the project are offered as paused lessons that tasks receive only after
  being turned on. Automatic review lessons require a later
  accepted revision and a successful check of the accepted tree; unresolved notes
  remain visible without entering task context.
- Per-project background learning, on by default: local reflection every 50 reported
  tool calls (configurable) and when work ends proposes adding, merging, patching or
  retiring learned lessons. One promotion gate refuses credential-like or personal
  data, duplicates, conflicts with hand-written lessons and oversized lessons, and
  changes only unedited lessons it wrote. Lessons start on probation, become active
  after two deliveries, are archived when unused or over the 20-lesson project cap,
  and can be restored; an append-only history records every change with redacted
  evidence. Project → Context and the terminal show status, use and history, and
  Learning activity shows local counts for calibrating the thresholds, which live in
  one `Thresholds` definition. A deterministic curator folds near-duplicate unedited
  lessons into the most used one, reversibly. A supplied lesson the person restates
  later in that work counts as missed; repeated misses flag it, raise its rank among
  equal matches and archive it while new. The curator schedule also archives learned
  lessons naming a project path, package script or make target that no longer
  exists, and only flags other lessons. **Make it a check** drafts a task that turns a
  lesson, especially one agents keep missing, into an architecture, type, lint or test
  check proven against a past instance; accepting it marks the lesson enforced and
  retires learned lessons, and a check that later disappears restores or flags the
  lesson. A person can give a lesson a **tool rule** (a regular expression over a shell
  command or written text and/or a path glob) that warns or blocks: Claude Code
  persistent sessions check shell commands, writes and edits through `PreToolUse`, and
  OpenCode and ACP permission requests are refused on a block; every match is recorded
  in the attempt's activity. Codex calls, Claude Code without persistent sessions and
  agents on a computer are not checked. On by default per project: agent
  reflection with the default agent after work ends (bounded to 4 an hour and 20 a
  day, on that account's quota, through the same gate). Off by default: mirroring
  active lessons into a marked `AGENTS.md` section and a Claude Code skill. Opt-in account sync of learned lessons,
  off by default and layered on settings sync, matches projects by repository and
  merges by revision; evidence, use counts and paths stay local. Installed
  multi-desktop sync, real-provider agent reflection and exported-file use by other
  agents are unverified; any effect on task outcomes is unmeasured.
- MCP connections with a curated marketplace, publisher setup presets, token entry,
  agent sign-in guidance and save-and-check results. Full AllMCPs search and custom
  connections remain available; live publisher/account acceptance remains open.
  Task-owned Chromium sessions and scoped desktop grants. Agents can operate native
  apps and the user's logged-in browser with a one-window, one-app or full-desktop
  grant; window and app grants can be remembered per project, browser sites are asked
  once each, and actions target accessibility element refs through a resident helper.
  On Windows and macOS window and app grants keep working while the person uses other
  apps: reads, captures and element actions continue in the background, input that
  needs the window in front waits for it, and only the person's clicks, scrolls or keys
  in the granted window pause control. Paused calls wait for Resume instead of failing.
- Browser and desktop control tools report what an action did: each result says whether
  anything changed and carries the lines removed and added, so an agent snapshots again
  only to read more. Steps can be batched (20 in the browser, 12 on the desktop) and stop
  at the first failure, a target can be a role and name, and `expect` waits for text, a
  role, a URL or text to go away. Snapshots list controls only unless more is asked for.
  The browser tools also read network requests, number controls on annotated screenshots
  and upload files from the task workspace, refusing ones that look like credentials.
  A click on a control labelled as paying, sending, publishing or deleting waits for the
  person: Allow once lets that one click through and Deny refuses it. Nothing an agent
  sends approves its own click (`confirm` is ignored), and a project that auto-approves
  agent requests still asks. Page and window text is fenced
  as untrusted data. The bundled engine is agent-browser 0.45.1, and the computer image's
  definition installs the same version; that image is not published yet. On a bot or
  task computer the browser tools take the same batches, role and name targets and
  `expect`, but a pay, send or delete click there is gated by the computer's per-site
  question, not held for Allow once; desktop control on a computer takes refs and
  coordinates only. Screenshots are PNG only; attaching to the person's own Chrome,
  recorded flows and a streamed Screen view are not implemented. Real-agent and
  installed-app acceptance remain open. See [browser automation](BROWSER-AUTOMATION.md)
  and [desktop control](DESKTOP-CONTROL.md).
- Plugins (Agents → Plugins: Installed, Browse and Marketplaces) install Claude Code
  plugins from Claude Code marketplaces unchanged; Jackalope defines no package format.
  Opening a plugin shows its source and one line for every hook command, MCP server
  command and script it can run, and installing is refused unless the content matches
  what was shown; an update whose lines differ asks again. Claude Code receives enabled
  plugins per session, leaving the person's own Claude Code settings untouched; other
  agents get the skills and the MCP servers they can accept, not commands, agents or
  hooks. The repository's `plugins/` folder is Jackalope's own marketplace, added from
  the start: eleven default plugins of skills and commands that run nothing on install,
  an unlisted `example-plugin` to copy, a contribution guide and
  `node scripts/check-plugins.mjs`. A marketplace can also be a folder on this computer,
  read in place and refreshed on request. `npm`,
  `archive` and `command` sources are listed but cannot be installed, tasks on another
  computer receive no plugins, and there is no hosted catalog or revocation list.
  Covered by native tests; not yet exercised against a real marketplace. See
  [plugins and marketplaces](PLUGINS.md).
- Connected apps link the user's own Composio project. The project key and Composio
  identifiers stay in protected storage; apps connect through Composio's hosted sign-in
  in the user's browser, and one managed on-demand connection delivers them to every
  agent. Composio holds third-party tokens and bills usage to that project. See
  [Connected apps](MCP-DISCOVERY.md#connected-apps-through-composio).
- Bots can have their own computer: a Linux sandbox in Docker on this device (Docker
  Desktop, Colima or Docker Engine, detected but never installed), a cloud machine the
  person runs and pairs with an HTTPS address and a secret kept in protected storage, or
  an auto-sleeping machine on the person's own Agent37 account from one saved API key,
  built from the same image as an Agent37 template, in a size chosen with its list price.
  Settings → Computers lists compute providers (Agent37, Boat, GitHub Codespaces and
  Fly.io Sprites) with their prices, regions, connection, spend and the computers using
  them; several can be connected at once. Boat connects through a browser sign-in,
  Codespaces through the GitHub CLI's sign-in with the `codespace` scope, and Sprites
  with an organization token. Boat computers are sandboxes running the computer image in
  Docker, reached through Boat's private hosted ports, stopped by Jackalope's idle stop
  and resumed with their disk. Sprites computers are one Sprite each, the agent installed
  with the Linux script and run as a Sprites service on the Sprite's URL, which wakes it;
  it sleeps by itself and shows this month's estimated spend. GitHub Codespaces computers
  are codespaces made from the project's GitHub repository or one the person picks for a
  bot, running the computer image in the codespace's Docker (built there when it is not
  published) and reached through a supervised `gh codespace ports forward`, with a viewer
  and Jackalope's idle stop.
  Tasks get one only after the person approves `computer_request`. Desktop control acts
  on the computer without an access question, browser tools drive its Chromium for local
  sandboxes with networking on, each site still asks first, and `computer_exec` runs
  bounded commands inside it. A stopped computer starts when an agent, the browser tools
  or a viewer needs it, waiting up to 90 seconds. Local sandboxes stop after an idle
  time (10 minutes by default; 5, 30, 60 or never) unless an active run or open viewer
  holds them, and stop when Jackalope quits unless the person keeps them running;
  cloud machines are never stopped. Bot settings, the Screen view and Settings →
  Computers show idle time and start, stop, watch, take over and delete computers;
  `/computer` shows and changes one in the terminal. Jackalope-hosted computers are
  listed as coming soon. The image is published for amd64 to GitHub Container Registry
  from `beta` and `stable`; local sandboxes pull and Agent37 imports the tag for the
  app's version and image definition, building it when that is unavailable. See
  [bot computers](BOT-COMPUTERS.md).
- A project can run its Claude Code and Codex task agents on a computer (**Agents run
  on** in Project settings; beta). The workspace's non-ignored files and copied setup
  files are uploaded (to a current image as a Git bundle of only what the computer's
  per-project repository lacks, with the project's history; otherwise, or for
  repositories a bundle cannot carry such as LFS or shallow clones, as a tar), the
  agent runs there with a Claude Code token or API key saved for
  computers and without the CLI installed on this device, its output feeds the usual
  parsers and its changes come back as a patch applied to the local workspace before
  checks, checkpoint, review and integration, which stay on this device; saved output
  and large bridge answers travel as resumable, hash-checked artifacts. This device is
  the control plane and the computer's agent is the run's runner: from runs protocol 4
  it reports capabilities and serves the tools that touch the workspace itself, so for
  writing agents on every computer type `computer_verify`, `verification_output`,
  `read_context` and the browser tools (agent-browser on the computer's Chromium) run
  there, screenshots land in the computer's workspace and are listed with the attempt
  when its changes come back, and each website is asked about on this device first.
  `read_context` search there ranks paths and declarations found by line patterns
  (Rust, TypeScript, JavaScript, Python and Go) the way this device ranks its symbol
  map, then plain text matches.
  Control tools reach this device through a relay that keeps the bridge credential here;
  desktop control acts on that computer. With **Keep API keys on this device** (Settings
  → Computers, off by default) an Anthropic or OpenAI API key stays here too: the agent
  gets a per-attempt token and reaches only the provider's model routes through that
  relay, which adds the key and streams the answer back; a Claude Code sign-in token still
  goes to the computer. An image on protocol 3 or older keeps the
  earlier tools: browser tools only on a local sandbox with networking and
  workspace-reading tools only for read-only attempts. `peer_adopt` and
  `browser_open_profile` are unavailable. Selected on-demand HTTP connections, and every on-demand connection of a
  read-only attempt, reach it through the broker on this device, with Claude Code's
  `execute_tool` approved at the bridge. A writing attempt's on-demand stdio connections
  run on the computer in the workspace the agent edits, with their command and
  environment resolved here and sent like project secrets, a pinned, hash-checked uv
  release installed when needed, and
  Claude Code asking the bridge before each of their tools runs; one the computer cannot
  run (Docker, a program on this device) falls back to this device only when it does not
  use the workspace. Directly delivered connections are withheld; the attempt's activity
  names where each connection runs or why it is withheld. Plan-mode planners and swarm orchestrators run there
  read-only and bring nothing back. Lost contact is retried for 30 minutes, and changes
  left on the computer come back when that attempt continues; once another attempt
  replaces it, they are saved as a patch on the lost attempt when the computer answers
  again, never applied, and removed from the computer. Such agents have their own
  concurrency limit (8 by default, up to 32, set in the project's queue); other agents
  stay local. See [agents on a computer](BOT-COMPUTERS.md#agents-on-a-computer).
- Planned and swarm work spreads across a capacity pool (beta): this device, the project's
  computer and other computers the person adds under **Swarms run on** in Project
  settings, which also chooses anywhere (the default), computers only or this device only.
  A deterministic placer puts each fork on a host by its needs (agents that cannot run on a
  computer, secrets available to only one place, selected connections that cannot reach a
  computer, browser-checked criteria), the project's choice and free capacity, preferring
  the project's computer, and records why in its activity. Each host has a concurrency
  limit (the project's computer takes up to the shared limit on agents on computers; an
  added computer takes the `slots` its runner derives from its CPUs and memory, 1 to 8,
  or sets through `JACKALOPE_RUNNER_SLOTS`, and two on an earlier image) and health from its
  runs, saved so a computer lost just before a restart stays skipped for the rest of its
  ten minutes; a fork whose host was lost is retried once on another host. Under
  computers only, a fork on a computer never runs on this device: automatic routing
  offers only Claude Code and Codex, and the fork fails with the reason when neither can
  run. Without added
  computers, forks run where they did before. The swarm board, map, round view and task
  details show each fork's host and each host's load, and task details show changes
  recovered from a lost computer with their patch path; the phone companion shows the host.
  See [swarms across hosts](BOT-COMPUTERS.md#swarms-across-hosts).
- Project secrets (Project settings → Secrets) give a project's task agents environment
  variables such as service API keys, on this device, on its computer or both. Values
  stay in protected storage and reach only agent processes; the app shows names and
  save times. Their values and managed keys given to an agent are redacted from the
  attempt's saved and displayed record; the agent itself can still use or send them.
  See [project secrets](AGENT-ACCOUNTS.md#project-secrets).
- Feedback reports, companion responses, Jev requests and exported plans mask known
  secret values and common credential shapes before they leave the app; local
  history and agent input are unchanged. See [SECURITY.md](../SECURITY.md).
- Task and chat Screen views poll the attempt's existing task browser viewport and
  desktop grant state without opening a browser, requesting access or saving an
  artifact. They list recent desktop actions with small after-action captures. People
  can stop the browser, revoke desktop control or always allow the granted app there.
- Saved bots keep a name, role, standing instructions, agent and model, a home project
  plus any other projects they work in, connection scope and a chosen character and
  colour locally. The Bots page starts with a card per project showing its bots and
  their activity, then lists one project's bots. Messaging a bot starts a
  chat inside the Bots page, or continues its latest open one, whose native persona is
  repeated in every batch prompt and follows later edits; those chats skip workspace
  preparation and automatic checks and open only on the Bots page. Bots keep up to 30
  notes for later conversations and recall how their latest conversations ended; the
  roster shows real activity and unread replies.
  A project's bots can be saved as one file (Share these bots) and added to another
  project or computer after a review (Import bots). The file holds names, descriptions,
  instructions, looks and schedule or project-change wake-ups; credential-shaped text is
  removed and reported. Imported bots use Automatic, have no connections and arrive with
  wake-ups off. Bot rows have a right-click menu matching their options menu, with Mark as
  read and Mark as unread.
  Bots wake themselves on schedules, project changes or new results from a read-only
  connection tool, message each other with replies routed back, show decision, input,
  action, source and update cards, and suggest new bots for the person to review. Every
  wake, message and card is labelled in the transcript and activity; hourly, hand-off
  and batch limits bound autonomous work. Templates cover review, fixing, testing, docs,
  security, release notes and onboarding; Triage classifies reports, reproduces bugs
  before drafting fixes and asks before replying or closing. Earlier routines remain
  ordinary schedules.
  See [bots](BOTS.md).
- A conversation's short question-only turns run in the project folder with no worktree,
  setup, planning check or automatic checks. Its first turn that asks for changes moves
  it into a prepared worktree with the earlier exchange carried over as text. Focused
  attempts that change no files skip automatic checks; planned assignments always verify.
- The composer's agent picker lists every discovered agent in a rail, dims unusable
  ones with their reason, and offers each agent's discovered models within its saved
  restrictions; a chosen model applies to single-agent starts.
- Codex/Claude effort requests, Grok and Antigravity effort (low, medium or high) only for a level chosen in the composer, and advertised OpenCode provider variants, focused isolated-task coordination, verification
  timeout alignment, usage attribution
  and direct-CLI quality comparisons with separate routing evaluation gates. See
  [agent quality](AGENT-QUALITY.md); automatic escalation and learned routing
  remain dependent on broader independent acceptance.
- Optional Codex Fast processing for tasks and chats, preserved through planned
  assignments and continuation, with higher-usage disclosure and requested-tier receipts.
  Fresh context for changed checkouts, recorded setup guidance, dependency-priority
  dispatch and CPU-based check capacity reduce avoidable execution work. Task timing
  separates command waits and execution; offline comparisons include independently
  supplied review/correction time. Representative speed and quality acceptance remains open.
- Ask Jackalope documentation answers and reviewed local actions, backed by bounded
  model-free documentation retrieval. Optional [OpenCode/Ollama setup](LOCAL-AI.md)
  checks file edits and session continuation before connecting a local account.
  Optional installed title models receive a separate check and context limit;
  managed local helpers can reuse authenticated servers with bounded idle lifetimes.
- A single Usage & quota page with account limits, app-wide usage trends,
  project/agent/task breakdowns, measured routing overhead
  and usage by saved outcome, with missing reports and helper usage kept explicit.
  Ask Jackalope turns record a date and, when project sharing is current, the open
  project. Archived conversations stay in that ledger. Older turns have no date.
  Unreadable helper files stay on disk and are reported as unavailable.
  Usage separates context a provider read as new from cached re-reads, with a cache
  hit rate, and reports model calls and average context, because cumulative tokens
  track turn count rather than work done. Per-message usage is recorded for Claude,
  Grok and OpenCode; an attempt that ends without the agent's final total (stopped,
  failed or interrupted) keeps the sum of the calls it observed, without a cost, and
  says so in its activity.
- Finished tasks have a Report tab: total time, the agent's session, checks, setup,
  waiting on the person, tokens, cost and changes, with the agent's working time split
  by activity (thinking and writing, reading, tests and builds, trying the app, other
  work) and per-tool calls and durations. Usage & quota compares the same split across
  agents. Activity is timed for Codex, Claude Code, Grok, OpenCode, Gemini CLI and
  Antigravity attempts started from this version; ACP agents and earlier attempts show
  stages and tool counts only.
- Failed attempts keep the agent's own message with a typed kind (authentication,
  quota, rate limit, provider refusal, unavailable model, context length or exit),
  and a next step for sign-in, model and context-length failures. Requested and served models are compared;
  a differing served model, including Claude's overload fallback, is shown on the attempt.
- Task launches carry a bounded repository map from static analysis, seeded by the
  paths recent attempts in the project touched, so a worker starts from the relevant
  files instead of searching for them. Token effect is not yet measured on real work;
  `pnpm evaluate:execution --repo-map=on,off` is the comparison.
  Symbol definitions, related tests and explicit file locations sharpen retrieval;
  per-repository locks allow independent scans. Detailed launch timings and latency
  summaries retain failures and missing measurements in quality comparisons.
- Ordinary tasks carry Jackalope's workspace, permission, question and reporting
  contracts plus task facts; working-style advice is left to each native harness.
  Claude Code and Codex receive the contract as system or developer instructions. Managed
  assignments retain full ownership guidance. Context selection and Automatic
  routing run while the workspace and its setup command are prepared.
  Locally parsed test summaries and compact successful output preserve captured
  diagnostics and recoverable originals; comparative task savings remain unproven.
  Required checks remain explicit; final automatic checks reuse a successful result only
  for the same workspace snapshot. Content-keyed syntax caching and recoverable
  result-field selection are core behavior, with static-client coordination tools
  preserved. Local failure triage can classify recorded quota/check facts.
  Remaining evaluation controls cover captured-result queries and previews, small
  tool catalogs, conditional source reads, deferred OpenCode tools and shadow Jev
  assistance. Optional agent questions expose typed Jev judgments over native
  file/captured-result evidence, with separate usage accounting.
  Matched exports retain complete-attempt usage, failures and private-receipt
  boundaries. Source-attributed repair fixtures and randomized review sets support
  screening. Chronological shared-history fixtures, bounded offline prompt candidates
  and separate validation/holdout gates support learning experiments. Quality reporting
  distinguishes first-pass acceptance from unmeasured correction rounds; representative
  quality, monetary savings and installed acceptance
  remain open. Connection execution avoids holding the shared broker catalog lock
  during network calls. General task savings remain unproven.
  An external Harbor adapter runs prepared Git repositories through the same native
  task path with separate upstream grading and optional request metering. Its initial
  payload targets Linux x86_64/OpenCode; broader provider and benchmark acceptance remain open.
  Projects auto-approve agent requests by default: Claude Code, Kimi Code/ACP and
  OpenCode permission requests pass a native risk check that approves routine tool
  use and asks only for recursive or out-of-workspace deletes, risky Git pushes,
  history or working-tree loss, piped or encoded code, elevated or system changes,
  software installs beyond the project (system packages, toolchains, global tools),
  credential files, deliveries nobody asked for, writes outside the workspace, and
  process kills. A delivery is a push to a protected or default branch or of a tag, a
  pull or merge request merge, a release, a workflow run, a deploy or a package or
  image publish. It is approved, with an activity line naming the request, when the
  person's own messages in that conversation batch asked for that kind (push,
  merge, release, deploy or publish) and asks otherwise. Only a direct request typed by
  the person counts: prompts Jackalope or an agent composes, wake-ups, bot messages,
  saved project instructions, questions, mentions, file paths, headings, quoted or
  pasted text and requests that wait on the person
  ("merge after I approve") grant nothing, a refusal ("don't deploy") withdraws the
  kind, and a grant does not carry to the next batch. A push of the shared branch the
  task works on needs a request to push, merge or deploy; a push to another shared
  branch needs merge or deploy ("push to main" counts as both); a tag push needs a
  release (pushing a named tag counts); a workflow run needs release or deploy. A
  compound command needs every delivery in it, and any risky part still asks. A plain
  push of another existing local branch to a configured remote stays routine. These
  always ask: force pushes, deleting remote refs, `--mirror`, `--all`, pushes to a URL
  or unconfigured remote, from another repository (`--git-dir`, `-C` elsewhere) or with
  configuration given on the command line (`git -c`),
  `gh pr merge --admin` or with `--delete-branch`, `gh`/`glab` commands naming another
  repository, deleting a release, changing secrets, service deletes and rollbacks,
  infrastructure tools (`terraform`, `kubectl`, `cdk`, `sam`, `serverless`), unpublishing
  or changing a package's owners, and API writes. Only conversation messages carry a
  delivery request: a task started any other way (the task board, a follow-up on a
  task, a comparison, a plan, a schedule or a coordinator's assignment) carries none
  and asks, and a retry keeps the request of the attempt it retries. On macOS and Linux, `kill` by ID of a process the attempt started, in its
  agent's process tree or running inside the attempt's own worktree (never the project
  checkout), is routine; kills by name (`pkill`, `killall`) always ask. Here-document bodies read as data, such as commit messages, and command
  output assigned to a variable are not parsed as commands. A commit message, or a pull
  request, issue or release title and body given as text, may name a secret file without
  being read as touching it; a file passed to those flags still asks. Agents are asked to edit
  files with their edit tools so each edit is checked, and `record_decision` replies
  flag evidence pointers that resolve to nothing. Each automatic approval and escalation is recorded in the
  task's activity. ACP requests are read the way tool rules read them: Kimi's carry no kind or
  input, so its earlier streamed arguments stand in. A command argument is checked
  whatever kind the request claims. A connected tool named for deleting asks, with or
  without an `mcp__` prefix; one whose name has a word for pushing, merging, releasing,
  deploying or publishing is that delivery, unless the name also undoes or forces
  (`rollback_deployment`, `force_push`), which asks; and a name that starts with a
  read verb (`get_release`) is routine. A shell request with no readable
  command, a file change with no readable path, and a request with neither a kind nor
  any input ask. Saved always-allow rules still apply to requests the check passes or
  classes as a delivery, with auto-approval on or off; a request it classes as a plain
  risk always asks and is not offered a rule, so a rule for `git push` never covers a
  force push. A chained command (`&&`,
  `;`, `|`) is allowed when every command in it has a rule, and choosing always
  allow saves one for each, except chains through shells, interpreters or `sudo`. Codex runs without its own sandbox (read-only for plan sessions), so it can commit, push and deploy when asked and nothing asks before it writes outside the workspace; Gemini
  CLI, Grok and Antigravity are started with every tool approved outside plan sessions, so they also commit, push and deploy when asked, and their commands run without this check or the project's tool rules.
  OpenCode tasks use an authenticated owned server for recoverable permission prompts,
  structured questions, exact-session continuation and child-session usage. Scope,
  native-output and provider-effort ablations retain matched permission policies and
  independent accounting; cross-platform installed acceptance and representative
  improvement claims remain open.
  Claude Code streams partial text into the terminal view, and a project can skip the
  person's own Claude Code settings, plugins, hooks and MCP servers. By default each
  live conversation keeps a warm Claude Code process with SDK hooks for edit checks,
  stop-time saved checks, context delivery, permission decisions and tool timing, and a
  pinned model gets a fallback model. The hook protocol, replies, deny-rule precedence
  and cost accounting were checked against installed Claude Code 2.1.312; full task
  acceptance and any speed or quality benefit remain unmeasured.
- Shared appearance, guided onboarding, task notifications, optional settings sync
  and opt-in learned-lesson sync.
  Project setup has three steps: project, agents and an optional first task. Theme editors open directly; existing saved app/project choices remain compatible.
- Skill Sync on the Skills page in Agents: it lists personal and project agent skills
  (folders with a `SKILL.md` in the Claude Code, Codex and shared `.agents` skill
  folders) and syncs the ones the person chooses through their account. It is off by
  default, needs settings sync, matches project skills by repository root commits instead
  of paths, never writes into tracked files and adds new project skills to the
  repository's local exclude file. Committed, oversized, binary or credential-like
  skills stay local. Edits on two computers become a conflict the person resolves. Synced
  skill text is not end-to-end encrypted. Two-desktop acceptance in the installed app is
  pending. There is no skills directory: **Export a copy** writes a folder to share, and
  Browse is marked Coming later. See [settings sync](SETTINGS-SYNC.md#skills).
- Review views save optional local usefulness ratings and reported review minutes with
  each task. These self-reported values do not establish product retention or quality gains.
- iOS projects on a Mac ([iOS development](IOS-DEVELOPMENT.md)): Jackalope resolves an
  installed Xcode when `xcode-select` names the Command Line Tools and gives it to agents,
  setup, checks, previews and terminals. Project setup recognises Xcode workspaces and
  projects, XcodeGen, Tuist, CocoaPods and Swift packages and suggests setup and
  `xcodebuild test` on the task's Simulator. Each iOS task workspace gets its own headless
  Simulator (reused by follow-ups, a bounded pool, shut down when idle and deleted with the
  workspace; only devices Jackalope created are touched). Agents read and drive apps there
  with `simulator_*` tools through a bundled XCUITest driver, and the Screen view shows the
  device. Preview builds, installs and launches the app on that Simulator with a live screen
  the person can tap, type into, rotate, switch to dark mode or larger text, open links in
  and select elements from for follow-up notes. Finished work that changes the app gets
  light, dark and large-text review screenshots before and after, and feature-map entries
  can name deep links. New worktrees reuse CocoaPods, Carthage and resolved Swift packages as
  copy-on-write clones, and projects can lengthen setup and check time limits.
  `project.pbxproj` files merge object by object, so concurrent file, target and package
  additions do not conflict. A person can attach a paired iPhone or iPad to a conversation
  for `device_app` and `device_logs` and Run on device, upload a task's app to TestFlight
  with a project App Store Connect key after confirming the build, and pair a Mac they own
  as a computer that iOS work is placed on. Project secrets can be files given to local
  agents as private per-attempt paths.

## Services and distribution

The website download page lists Windows, macOS and Linux downloads, prioritizes
the visitor's likely desktop platform and explains free signup with email
confirmation. The service's `OPEN_SIGNUP` switch is on in the tracked production
configuration: confirming the email approves the account and signs the person in.
With it off (waitlist mode), owner approval and friend passes apply instead.
Acceptance emails lead through explicit email confirmation on that page. A platform
without a configured download shows Coming soon; page visits never start a download.

In waitlist mode, verified waitlist members can connect the desktop to see their
queue position, referral progress and share link, with website and tour links before
approval. Connections persist across restarts and detect approval; offline progress
remains labeled and cannot authorize execution. Installed and deployed acceptance of
waitlist mode remain open.

The Jackalope account is optional: local work runs without one in every desktop build,
and only account features such as settings, lesson and skill sync, invitations and the
Store beta program need it. Previously verified accounts keep those features for a
bounded offline period. Feedback, reporting and settings sync have separate controls. See
[account connection](DESKTOP-ACCOUNT.md) and [service boundaries](BACKEND.md).

The website provides setup and workflow guides, compatibility tables, sample-workspace
media and account flows. Its content is shared with bundled native help through
`packages/knowledge`. Build and release tooling uses Windows Store MSIX and macOS/Linux Cloud candidates.
Store builds offer in-app update checks and user-initiated installation through
Microsoft Store; Store-managed background delivery remains independent. Other desktop builds
download a found update in the background unless that is turned off; installation still waits
for idle work and the title bar's Restart to update action. Store members can request
beta flight membership in the app; the operator applies it in Partner Center from
the admin console's request list. Branch-based
beta/stable publication is separate from master development and checks complete artifact sets, source checks, signing and
installed-acceptance configuration; live signing and installed upgrades remain
release acceptance work. See [release automation](RELEASE-AUTOMATION.md).

The private admin console groups access management, audience preferences, product-note
drafts, service setup, aggregate usage and feedback, with overview links for onboarding
and email follow-ups. Configuration and connection counts do not establish delivery,
installation or completed tasks.
Optional anonymous reporting separates view visits from native operation outcomes,
observed task states by agent/workflow and fixed diagnostic categories. Release,
channel and OS filters support aggregate triage; it does not establish unique-user
retention, complete task funnels or native crash coverage. See [monitoring](BETA-MONITORING.md).

Windows uses DPAPI; macOS uses Keychain; Linux uses Secret Service. Unix discovery,
process guardians, browser ownership, notifications and tray/Dock behavior have
platform-specific implementations. Native CI and device checks are described in
[platform contracts](CROSS-PLATFORM-RELEASES.md#platform-contracts).

Review supports saved line comments, batched correction drafts and an optional conversation
beside Changes or Preview. Visual selection opens a task-owned browser and captures the
selected element from its current page state, with a cropped screenshot and bounded
HTML/style context. Selection notes survive view changes; the browser closes with its preview.
GitHub, Linear and Jira Cloud issue browsers prepare editable task drafts and retain source
links. GitHub uses the installed CLI; Linear/Jira credentials use protected native storage.

Jackalope Swarm (beta) gives each live attempt on an Artifacts-linked project its own fork
through the person's own Worker (`apps/swarm`). Every 15 seconds the desktop pushes changed
snapshots as synthetic commits, and the Worker reports files and overlapping edits across
forks on Project → Swarm, which appears once a swarm Worker is connected. Its card in
Settings → Swarm appears once Artifacts is connected, or while a Worker is saved. Set up Swarm deploys the
Worker bundled with the app to the connected account (bound to the connected namespace, with
a generated token in protected storage), publishes it on workers.dev, checks it and connects
it, with per-step progress and retry; it shows Update Swarm Worker when the bundle or namespace
changes. Connect Cloudflare asks for Workers access only then; API tokens need Workers Scripts:
Edit. Use an existing Worker still accepts a URL and token. Disconnecting a Worker that setup
deployed offers to delete it from Cloudflare as well (on by default, through the Workers
script delete API with the saved connection); a missing script counts as deleted, and a
refusal still forgets the Worker and links to it in the dashboard. A Worker entered by hand is
only forgotten. Artifacts repositories are never touched. The page opens on a map
of the project's tasks by stage, the files several agents share and their conflicts. Forks are
deleted when attempts finish; merging is local, and projects that merge automatically push
the merged branch back to Artifacts. Deploys and one-click setup are not yet accepted against a
live Cloudflare account.
See [the Worker guide](../apps/swarm/README.md).

Cloudflare Artifacts (beta) connects a user's own Cloudflare account and namespace from
Settings → Cloudflare. Connect Cloudflare signs in through the browser with Jackalope's
public OAuth client (PKCE, loopback redirect on 127.0.0.1 ports 47851–47853) and lists the
accounts the person shared, finishing on its own when only one account was shared. Namespace
(default `jackalope`) and data location sit under one optional disclosure. An API token
remains an alternative: Jackalope lists the accounts the token covers and uses the only one
or asks which, falling back to an Account ID field (which accepts a pasted dashboard link)
when Cloudflare does not list them. Project settings connect inline. A project folder that is
a repository without commits offers Create first commit, which shows the file count and
asks first, commits every non-ignored file as the configured Git identity with the message
"Initial commit" and no trailers, and refuses until a Git name and email are set. Tokens stay in protected
native storage, OAuth access refreshes before expiry and disconnecting revokes it. Setup can
create a new project backed by an Artifacts repository, and Project settings can move an
existing repository there through a new `artifacts` remote, leaving other remotes and local
`jackalope/*` task branches untouched. Pushes use short-lived repo tokens scoped to the
Artifacts host and never written to remotes or Git config. A read-only review snapshot
returns an expiring clone command shown once. Tasks still run in local worktrees; Jackalope
Swarm mirrors their snapshots to per-attempt forks, but hosted Artifacts, work running in
those forks and push-triggered automation are not implemented. Live
Cloudflare account and installed acceptance remain open.

Cloud resources (beta) set up R2, D1, KV, Queues, Hyperdrive and Turnstile in the connected
Cloudflare account for a project, and declare Durable Objects and a Worker name, from Project
settings or Project → Swarm. Each resource is found by name before it is created, with per-step
progress and retry; the result is `.jackalope/cloudflare.json` (names, IDs and a wrangler
bindings snippet, no secrets), which every task agent receives in its workspace and launch
summary automatically. See [cloud resources](ORCHESTRATION-CAPABILITIES.md#cloud-resources).
Which product scopes Connect Cloudflare grants, and provisioning against a live account, are
not yet accepted.

Trusted hosts and a responsive phone companion are implemented for native validation.
Devices opens on Let devices use this one, which leads with Pair your phone and lists what
is paired; Use other computers and Cloud machines are the tabs beside it.
Devices → Let devices use this one scopes paired devices to selected projects. Before it is on, every
project starts selected and Pair a phone turns access on and creates the code in one step. A separate loopback
API supports task status, questions, follow-ups, new isolated sessions and change review.
Desktop connections use verified SSH forwarding or HTTPS; phones use HTTPS, from any HTTPS
address or private Tailscale Serve, which Remote access sets up through detected steps.
Pairing shows a ten-character code (or a QR link for phones) that works once, expires after
five minutes and allows ten attempts; a phone paired under a generic model name takes the
computer owner's first name. Work continues through client disconnection. Shared projects
reach phones with their sidebar icon and, when names clash, the parent folders that tell them
apart (never a full path). With "Let paired computers invite phones" turned on in Devices → Let
devices use this one (off by default), a paired computer can show that host's one-time phone code
from Use from your phone; the phone then pairs with the host directly over its HTTPS address,
is listed as invited by that computer and is revoked with it. Replies that aren't Jackalope's,
such as a Tailscale Serve 502 when nothing listens behind it, name the status instead of a
generic error, and the Tailscale steps warn when Serve points at a different port than Remote
access listens on. Live multi-device, provider, Tailscale and cross-platform acceptance remain
open.

Jackalope Relay (`apps/relay`) is an end-to-end-encrypted relay Worker for reaching a host
with no network setup: each host keeps one outbound connection to its own hibernating
Durable Object, clients connect to the same object, and a Noise NK channel keyed to the
host's key from the pairing link means the relay sees sizes and timing only. The same
Worker holds a push gateway that sends fixed texts and sealed payloads. Its protocol is
the shared contract `packages/contracts/src/relay.ts`, implemented natively by
`crates/jackalope-relay`. With a relay address configured, the desktop host attaches,
serves pairing, requests and photo attachments through the channel with the checks its
HTTP routes apply, shows the relay's state on the Devices page behind a Pair without
network setup switch, and puts a relay offer in the pairing QR code with the direct
address as the other option. The phone companion pairs from that code, shows the same
six-digit verification code as the computer, and reaches each computer directly or
through the relay. Both ends pass a test against a local relay and against the deployed relay at
`relay.jackalope.dev`, whose address release builds carry. Relay pairing has not run
on a phone or in an installed desktop app, and push notifications are not wired. See
[the relay guide](../apps/relay/README.md).

## Known limits

Gemini CLI
tasks run through its headless stream; installed-profile execution is not yet validated.
Antigravity named accounts use Gemini API keys; isolated subscription accounts are
unsupported. Discovery and fixture responses do not establish real account execution.

Desktop control supports Windows and has macOS, X11, GNOME 46 Wayland and XDG
desktop portal backends for native validation. Windows and macOS offer window, app
and desktop grants with accessibility actions; the macOS helper is compiled and
self-tested only in CI. X11 and the GNOME extension keep one-window grants with
coordinate fallback for element refs. Other Wayland desktops that implement the
RemoteDesktop portal (KDE Plasma 5.27+, GNOME 44+) offer app and desktop grants with
AT-SPI element actions, portal input and Screenshot-portal captures; physical input
does not pause control there, and wlroots desktops without RemoteDesktop remain
unavailable. The portal client compiles only in Linux CI and has no real-portal
fixture. XWayland alone is insufficient. A person can attach a window to a conversation, or
to new work before Send, by dragging its agent onto it (Windows and macOS) or picking it
from a list, choosing see-only or see-and-control; the agent's window requests use it without asking
for the rest of the conversation, until it is detached. On Windows and macOS the window wears a badge and edge while it waits (on Windows they hide while another window covers it), and a
turn that ends while its grant is paused leaves a Resume button there that continues the
conversation. Pointer and keyboard input reach a granted window in the background on
Windows and macOS, except Safari, Firefox-family and UWP/WinUI windows and, on Windows,
key chords. The cross-app drag, badge and background control have unit and
browser-fixture coverage, plus an opt-in macOS native trial of background input; the
Windows background path has no native run yet. Worktrees separate Git changes; agent processes and
configured tools still run with local OS privileges.

iOS support has unit coverage and opt-in native tests that create, boot, drive and delete
real Simulators, archive a generic iOS build and merge real XcodeGen projects; no agent task
has run it end to end in the installed app. Install, launch and console capture on a
physical device, signed device builds, a TestFlight upload and App Store Connect
processing, a LaunchAgent-installed Mac computer behind HTTPS, simulators for agents on a
computer are unverified or unsupported. Builds of packages with Swift macros or plugins
need them trusted once in Xcode; Jackalope explains how and never skips the check. Mac computers have no desktop control or browser tools.

Bot computers have unit coverage and an opt-in Docker trial; no image build, container,
viewer or cloud machine has been accepted in an installed app on any platform. A bot's
or task's cloud machine reaches desktop control and commands but not the browser tools,
and the in-sandbox agent has no accessibility actions. The idle stop, start on demand and quit
stop are covered by unit tests only. Agents on a computer are covered by unit tests, the
agent's POSIX run, relay and runner tests and the opt-in Docker trial with a stand-in agent;
attempts on this device and on a computer share one runner path, which a unit test drives
with a real local agent process and a stand-in computer runner;
real Claude Code or Codex runs there (including through Keep API keys on this device,
which is covered by unit and runner tests with a stand-in provider only), bridge, desktop
and browser tools used by a real agent, the runner's local bridge and agent-browser in a built image, planning there, lost-contact
recovery against a real computer, Git-synced workspaces and artifacts against a built
image from Windows and macOS hosts, the template build and instances on a live Agent37
account, and gVisor support for the image's desktop are unverified, and Agent37
computers have no viewer. The image workflow has not run, so no image is published yet.
Boat sign-in, the Codespaces scope check and Sprites token connection are covered by unit
tests and a browser fixture only, and have not been accepted in an installed app. Boat
computers are covered by unit tests, a local stand-in for the hosted port and a browser
fixture; no Boat sandbox has yet been created, resumed or reached by this code on a live
account, and the in-sandbox image build, the viewer through Boat's port cookie and
Docker's restart after a resume are unverified. Sprites computers are covered by unit
tests, the install script on an Ubuntu 26.04 container and a browser fixture; no Sprite has
been created yet (the test organization has no payment method), so the install on a real
Sprite, the service route, waking and the bind address are unverified, and Sprites
computers have no viewer.
Codespaces computers passed a live create, agent call, stop, start and delete from the unit
test against a real codespace, but have not been accepted in an installed app.
Placing swarm forks across hosts is covered by unit tests of the placer, the dispatcher and
the lost-host retry; no swarm has yet run across this device and real computers, and host
health is learned only from runs and resets when the app restarts.

Conversations from outside Jackalope cover Claude Code and Codex session stores as
their current versions write them, with fixture tests only; Gemini CLI, OpenCode, Kimi
Code and Grok stores are not read. Continuing one has not been accepted against a real
CLI session in an installed app, and attempts that retention archived are not excluded
by session ID.

Installed provider, accessibility, recovery, performance, signed installation and
update acceptance remain platform-specific requirements. Real-model quality and
lesson/routing improvements require matched trials and independent review. Automated
checks do not establish service delivery or installed-app acceptance.

Managed remote hosting (including hosted Artifacts), enforced monetary budgets and team collaboration remain future work. An Android and iOS companion app (apps/mobile) pairs with each host by scanning the QR code Remote access shows (or a pasted link or address and code). It is laid out as an iOS app with Inbox, Projects and Settings tabs. Inbox lists work from every paired computer together: what needs the person, what waits for review and what is running lead, with recent work and accounts near a limit under them. Projects lists each computer's shared projects with search, and a project's page shows its own work and starts work in it. Settings lists paired computers, each with its own page for status and removal, alongside usage limits and appearance. It opens each conversation on the computer that runs it and starts new work on a chosen computer; hosts do not relay work to each other. Each computer's last list is kept on the phone and shown at launch until the computer answers, a conversation opens from the list and content the phone already holds while it refreshes, and a sent message shows in the thread before the computer confirms it. A conversation shows its full exchange with earlier messages loaded on demand and live activity, and the companion answers every question shape, reviews changes file by file, merges or opens a pull request behind a confirmation sheet, retries work, chooses the agent and model, attaches photos, shows each computer's usage limits, has its own settings, refreshes on pull and polls only for what changed. Work waiting for review shows the files and lines it changed, counted by the host (`changes` on a task row), and a one-tap answer waits four seconds with Undo before it is sent. A desktop host from before these additions refuses the new fields, so the companion keeps the earlier requests and hides those controls for it. It runs on the Android emulator and has paired with a desktop host in the iOS simulator through the tracked Xcode project. The newer screens have not run on a device; iOS and Android device runs still need acceptance, and push notifications, signed device builds, CI builds and store distribution are not implemented. Use
the [documentation index](README.md), [contribution guide](../CONTRIBUTING.md) and
[licensing guide](LICENSING.md) for development and redistribution.
