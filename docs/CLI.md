# Terminal command

The `jackalope` command opens a conversation with Jackalope from a terminal. You
describe the work, Jackalope routes it to an agent, and the terminal shows the
exchange, the assigned agent and the step the work is on. It uses the same live
sessions, routing and Git safeguards as the desktop app, and needs no Jackalope account.

## Host and clients

A profile has one owner: `TaskRuntime` and `Coordinator` take exclusive locks on
`task-runs-v1/runtime.lock` and `coordination/owner.lock`. The command therefore
never opens a profile. It connects to the process that owns it, called the host,
which runs work with or without a connected Jackalope account.

- The desktop binary is the host. `jackalope-desktop --headless` runs the same
  services without a window; on macOS it has no Dock icon until a window opens.
- The host writes `task-runs-v1/preferences/host.json` with its process id,
  protocol version, endpoint and whether a window is showing. Clients confirm the
  host answers before trusting the file.
- Launching the desktop app while a host runs raises that host's window instead
  of starting a second process. A headless host becomes a normal windowed app.
- With no host running, the command asks whether to open the app or run in the
  background, and remembers the answer in `preferences/cli.json`. `--open` and
  `--background` skip the question. A non-interactive invocation starts a
  background host without recording a preference.

The endpoint is a Unix domain socket in a private `0700` directory under `/tmp`
(macOS limits socket paths to about 104 bytes, which profile paths can exceed),
or a named pipe on Windows. Messages are newline-delimited JSON defined in
`apps/desktop/src-tauri/src/cli/protocol.rs`, which both binaries compile. The
`jackalope` binary does not link `jackalope_lib`; bump `VERSION` in that file
when a request or response changes incompatibly. Clients ignore response fields
they do not know, so adding an optional field is compatible.

In the command's source, `main.rs` dispatches what `args.rs` parses; `host.rs`
finds or starts the host and `connection.rs` keeps a reconnecting connection to
it. `subcommands.rs`, `once.rs` and `doctor.rs` hold the commands that print and exit,
and `notify.rs` picks the terminal's notification sequence. The
interactive view lives in `ui/`: `mod.rs` holds its state, and `events`,
`refresh`, `keys`, `commands`, `pickers`, `conversation`, `feed`, `selection`,
`find`, `peek`, `tools` and `editor` each add one concern, with drawing under `ui/render/`.
`ui/harness.rs` tests the view without a terminal or the app: a fake host on a
private socket serves fixture conversations and records requests, tests press keys,
type commands and click, and frames render to text. Run
`JACKALOPE_TUI_PRINT=1 cargo test --bin jackalope ui::harness -- --nocapture` to see
the frames; add a case there when changing the layout or interaction.

## Projects and sessions

The command works in the current directory. Inside a Git repository it uses that
repository's root, and each conversation works where the project's workspace setting
says: an isolated worktree by default, or a new branch in the checkout, the current
branch, or a question when the conversation starts. The host's `projects` answer
carries each project's `autoApprove`, `workspaceMode`, `learnAutomatically`,
`learningCadence`, `syncLessons`, `agentReflection` and `exportLessons` (newer fields
are optional, and older hosts omit them), and `set-project-settings` changes them for
the app and every terminal. `learnings`, `learning` and `set-learning-archived` list a project's
learned lessons, show one with its recent history, and archive or restore it. When the
directory is not a repository yet, an interactive session asks before creating
one. Saying no, or running non-interactively without `--init`, edits files in
that folder directly. There is no worktree, patch or merge for that folder.
`--init` creates the repository without asking. The new repository gets an initial
commit of the current files, and a `.gitignore` for dependency and secret files
when the directory does not already have one, so an isolated worktree contains
the project. The initial commit is unsigned, so setup does not wait on a signing
prompt. Home directories and drive roots are refused. A `.git` entry that is not
a usable repository is left for Git to repair.

The desktop app mirrors its project list to `preferences/projects.json` and merges it
back on load, so a repository gets the same project id in the app and the
terminal. A repository first used from a terminal is registered with default
settings and an open app window adds it immediately; otherwise it appears on the
app's next launch.

Conversations use the project's default task agent, or automatic routing when no
project default is set. An explicit `/agent` or `/model` choice applies to the next
conversation; `--agent <id>` and `--model <id>` make the same choice for the first new
conversation when the command starts, and for `-p`. Several
terminals can show different sessions at once, and one session can be open in a
terminal and the app together. Leaving a terminal does not stop work.

| Command | Behavior |
| --- | --- |
| `jackalope` | Starts a conversation in this directory |
| `jackalope -p "<message>"` | Runs one message and prints the reply; `run` is an alias |
| `jackalope --continue`, `-c` | Rejoins this directory's latest conversation |
| `jackalope --resume [id]`, `-r` | Opens the conversation picker, or rejoins by id |
| `jackalope attach <id>` | Rejoins a conversation; any unambiguous id prefix works |
| `jackalope board` | Opens the conversation view on the board of every open conversation; `agents` is an alias |
| `jackalope ls` | Lists open conversations with their project, state and age |
| `jackalope logs <id>` | Prints a conversation's transcript: each message under who wrote it, then what the agent is writing or asking |
| `jackalope rm <id>` | Archives a conversation after you confirm, as Finish does: it leaves the open list and keeps its history. Running work is refused until stopped; `--yes` skips the question |
| `jackalope stop <id>` | Stops the work a conversation is running |
| `jackalope answer <id> [reply]` | Shows the question a conversation is waiting on, or answers it by text or option number |
| `jackalope diff <id>` | Prints a conversation's changes since its worktree left the project's commit, uncommitted edits included; `--stat` summarizes them. New untracked files are listed on stderr |
| `jackalope merge <id>` | Pauses the conversation, prepares a merge of its latest reviewed attempt into the project's target branch through the app's merge review, lists the files and asks before applying. `-m` sets the commit message; conflicts are reported for the app's merge review. Work that ran on a new branch or the current branch in the checkout has nothing to merge, and the command says what to do instead; when nothing is prepared, the pause it added is undone |
| `jackalope pr <id>` | Commits remaining changes with the project's commit settings, pushes the branch and opens a draft pull request after you confirm, through the project's code host (GitHub CLI, GitLab CLI as a merge request, or the Bitbucket API). `--title` replaces the conversation title; `--ready` opens it ready for review |
| `jackalope plan "<goal>"` | Plans before any code changes: a read-only interview whose questions are asked on the terminal (exit status 2 when there is none), then prints the plan. See [plan mode](#plan-mode) |
| `jackalope plans` | Lists this project's plans; `--json` |
| `jackalope plan show <id>` | Prints a plan and its progress; `--json` |
| `jackalope plan approve <id> [single\|subtasks\|swarm]` | Shows the assumptions, asks, and approves the latest revision; `--yes` skips the question |
| `jackalope plan rounds <id> [pause\|resume\|stop\|approve]` | Prints a swarm's (beta) round line and any proposed next round, or acts on its rounds. `approve` lists the proposal and asks before starting it; `--yes` skips the question. Editing a proposal happens in the app |
| `jackalope status` | Shows the host, its endpoint and profile, and this project's running swarms with their round line and whether one needs you; `--json` adds `swarms` |
| `jackalope doctor` | Checks the app, protocol version, profile folder, each agent's install and sign-in state, Git, the command on `PATH`, colour, modified keys, notifications and the editor, with a fix under each problem. Exit status 1 when a check fails |

`ls`, `status`, `plans` and `plan` accept `--json`. Options take a value as `--agent codex` or
`--agent=codex`; `--` ends options, and an argument containing a space is
always message text. Unknown or misplaced options are refused with exit status 64.
`-p --name <title>` titles the conversation the message starts.

Inside a conversation, typing `/` opens an interactive command menu, and `/help`
lists commands: `/new`, `/bg`, `/sharpen`, `/init`, `/sessions`, `/close`, `/tabs`, `/projects`, `/agents`, `/settings`,
`/status`, `/board`, `/agent`, `/model`, `/usage`, `/theme`, `/learn`, `/learnings`, `/files`, `/review` (or `/diff`), `/merge`, `/pr`, `/stop`, `/retry`, `/answer`, `/finish`, `/resume`, `/pause`,
`/unpause`, `/unqueue`, `/copy`, `/history`, `/kill`, `/clear`, `/plan`, `/plans`, `/revise`,
`/approve`, `/replan`, `/export`, `/deviation`, `/rounds`, `/browser`, `/computer`, `/context`, `/rename`,
`/find`, `/expand`, `/attach`, `/rewind`, `/undo`, `/next`, `/mcp`, `/skills`, `/permissions`, `/login`,
`/doctor`, `/upgrade`, `/feedback`, `/open` and `/quit`. Pickers
filter as you type. `/new <message>` starts
and shows a conversation; `/bg <message>` starts one and stays on the current one.
`/board` replaces the conversation with one row per open conversation, those that
need you first, then working ones, each with its state, agent and current step;
typing filters it, Enter opens the chosen one and Esc returns. A row ends with the
conversation's branch. Space peeks at the highlighted conversation under the rows: the
question it asks with numbered options, or the end of its latest reply, and an input.
A digit answers with that option, typed text and Enter answer the question or send the
conversation its next message, Enter on an empty input opens it, Up and Down peek at
another row and Esc returns to the board. Alt+0 or `/next` shows the next conversation
that needs you from anywhere, the board included.
`/status` prints the project and branch, the open work's state, agent and model, its
context use and tokens, the conversations that need you and each agent's state, without
leaving the conversation. `/context` (or `/tokens`) prints how full the context is,
tokens in, out, cached and written to the cache across the conversation's turns, and
the estimated cost when every turn reported one. `/rename <title>` retitles the
conversation in every terminal and the app.
`/find <text>` (or Ctrl+F on an empty input) scrolls to the newest message containing
the text, ignoring case; `n` and `N` step to newer and older matches while the input is
empty, the status line counts them, and Esc ends the search. `/expand [n]` prints a step
of the current turn in full, the newest by default.
`/attach <path>` adds a file or image to the message being written as the line the
app's composer writes (`Attached image: <path>`); pasting or dropping an image file's
path does the same, and Alt+V attaches the image on the clipboard (PowerShell on
Windows, `pngpaste` or AppleScript on macOS, `wl-paste` or `xclip` on Linux), which the
app copies into the project's `.jackalope/attachments`.
`/rewind` lists the conversation's earlier turns, newest first, with how many turns
each choice undoes. Choosing one asks first, then rewinds as **Edit from here** does in
the app: later turns and their file changes are undone and the turn's message returns
to the input. `/undo`, or the list's last row, reverses the latest rewind while the app
still keeps it. Running work must be stopped first.
`/mcp`, `/skills` and `/permissions` list the project's tool connections with scope and
transport, the skills agents can use in it, and whether routine requests are
auto-approved along with the commands always allowed here. The lists are read-only;
their last row opens the app, and the auto-approve row opens `/settings`.
`/login` prints each agent's account or sign-in state and how to connect one,
`/doctor` runs the checks of `jackalope doctor` for this terminal, `/upgrade` prints
the version and where updates come from, and `/feedback` opens the app for feedback.
`/merge [message]` prepares a merge of the latest attempt as `jackalope merge` does,
lists its files and asks. It pauses the conversation first, since the host prepares
merges only for paused conversations; declining, or a merge that fails, resumes it. `/pr [title]` asks whether to open a draft or ready pull
request, then commits what is left, pushes and opens it. `/unqueue` takes back your
newest message that has not reached an agent and puts it in the input to edit.
`/sharpen <draft>` asks a helper agent, on its own connection so the terminal stays usable,
to rewrite the draft into a deeper version of the same task and puts the result in the
input to edit; it never sends. If you typed something meanwhile, the rewrite is printed in
the feed instead. Clearing the input with Esc and running `/sharpen undo` brings back the
draft. The call counts toward helper usage like Sharpen in the app.
What you type in a conversation is its draft, shared with the app's composer. Opening the conversation in either place brings it back, and sending clears it. Clickable parts of the header and status line highlight under the pointer.
`/retry` relaunches work that failed to start; to try finished or stopped work again,
send a follow-up. Another conversation that starts needing you is announced in the feed.
`/learn` inspects conversation history since the previous learn command (or session
start) and sends the preferences, corrections, answers and passing check commands it
finds through the same promotion gate as background learning; it lists what was
added, already known or skipped. `/learnings` (or `/lessons`) lists the project's
learned lessons with their status (new, active or archived) and use count; choosing
one shows its text and recent history in the feed, or archives or restores it.
`/settings` changes the project's **Auto-approve agent requests**, **Where tasks
work**, **Learn automatically**, **Reflect with an agent** (uses the default agent's
quota), **Sync learned lessons** (when lesson sync is on in the app), **Write
lessons to AGENTS.md**, **Planning questions** (steps through 0, 3, 5, 8, 10 and 12) and **Planning agent** for the
app and every terminal; editing and
deleting lessons happen in the app. See [project knowledge](PROJECT-KNOWLEDGE.md#learned-lessons). Messages sent while an agent works queue behind it; `/pause` holds
the queue and `/unpause` sends it. `/clear` starts a fresh conversation like `/new`,
`/resume` opens the conversation picker, and Ctrl+L clears notes and finished `!` output.
`/close` closes the open conversation's tab and shows its neighbour; `/close <n>`,
`/close others` and `/close all` close tabs by number or in bulk. Closing only hides a
tab: the work keeps running, `/sessions` reopens it, and it returns when it starts
needing you. `/tabs` or Ctrl+T hides the top bar for more room and remembers that for
later sessions; while it is hidden, the status line counts other conversations that
need you. Notes and `!` output belong to the conversation they were added in and stay
at that point in its history; short hints, such as how to use a command, show briefly in
the status line instead.
`/model` picks from the models configured for the next conversation's agent, or
`/model <name>` sets one directly. `/usage` (or `/cost`) lists account quota
windows and resets. `/theme <colour>` takes orange, red, pink, purple, blue,
teal, green, yellow or any `#rrggbb` and sets the project's accent in every
terminal and the app. A project with its own app theme changes alone; otherwise
the app-wide accent changes. `/init` asks an agent to write or refresh `AGENTS.md`.
`/computer` shows the conversation's [bot or task computer](BOT-COMPUTERS.md) and
`/computer start` or `/computer stop` changes it; computers are created in the app.

A line starting with `!` runs in the user's shell (`cmd` on Windows) in the
conversation's worktree, or the project when it has none. Output streams below the
conversation and never reaches an agent; stdin is closed and pagers are disabled.
`/kill` stops running commands and their children (the process group on Unix,
`taskkill /T` on Windows), and leaving the terminal stops them too.

`@` opens completion over the agents that are set up, then the workspace's files that
Git does not ignore. Outside a repository the file list is a walk of the directory,
skipping dependency and build folders; it is read in the background and again after
15 seconds, so new files appear. A message may name any number of files and agents.
Naming an agent (`@codex fix the flaky test`) starts the message with that agent,
without the name in the text; naming several starts one conversation per agent and
shows the first. An agent named while a conversation is open starts a new one, since
a conversation keeps its agent. A line range after a file (`@src/main.rs#L10-40`) is
sent as written; completion stops at the `#`.

### Plan mode

`/plan <goal>` starts a read-only planning interview for the current project (with the
agent chosen by `/agent`, or the project's planning agent) and pins the plan panel where
the changes panel goes; `/plan` alone hides or shows it. Typing `/plan ` or `/revise `
turns the input green with a plan hint. The planner's questions use the question card,
which shows a question's header and recommended option; answer by typing, with
`/answer`, or choose **Use your recommendations for the rest** or **Done, draft the
plan**. The question picker marks the recommended option `(recommended)` and starts on
it. A question that takes several answers shows checkboxes: Space ticks an option and
the send row answers with every ticked option; typing numbers such as `1,3` works too.
A question answered in the app closes its picker here, and the next waiting question
replaces it; a plan deviation decided in the app closes its picker the same way. A typed
answer may be an option's number or name. Questions that take only their options, such
as a permission request, refuse other text instead of reading it as a denial, and
confirmations offer **Yes, proceed** and **No, adjust**, as in the app. When the agent
stopped before you answered, the card says so and your answer continues the
conversation with the question and your answer, as the app does. The panel shows the status and revision, the recommended shape and its reason,
highlighted assumptions, the task graph with dependencies and parallel tasks, which tasks
cover each acceptance criterion, how approval will verify the work (the project's check,
the plan's test criteria, or "No automatic check: results are reviewed but not
test-verified" with a hint to add a check command in the app), sections changed since
the previous revision, pending deviations and progress once the plan runs. `/revise <comments>` asks the planner for a
new revision, Ctrl+G opens the plan in `$VISUAL` or `$EDITOR` (Notepad or `vi` when
neither is set) and saves a changed file as a new revision (with text in the input, or
no plan open, Ctrl+G edits the draft instead), `/approve [single|subtasks|swarm]`
approves the revision shown (default: the recommendation), `/export [path]` saves it into
the repository without committing, `/replan [why]` revises a running plan from what is
done, and `/deviation` opens a picker to accept and amend, redo or re-plan a pending
deviation (`/deviation accept|redo|replan` decides directly). A swarm's (beta) progress
line shows its round, state and, with several orchestrators, each area's state; when the
next round waits for approval the panel lists its assignments and `/rounds approve`
starts it (`/rounds pause|resume|stop` act on the rounds too). While a deviation waits,
the conversation needs you: its tab dot and window title turn amber, and the banner
above the input states the deviation and its proposed amendment; Enter on an empty input
opens the same picker. `/plans` opens a picker of the project's plans with status,
revision and when each last changed; Enter opens the chosen plan in the panel. `/settings`
also changes the project's planning question limit and planning agent; approving from a
terminal uses the project's check as the app mirrors it.

The host answers `plan-start`, `plans`, `plan-detail` and `plan-action` (`keep`, `replan`,
`approve` with the exact `revision` and `hash`, `save`, `export`, `accept`, `redo`,
`replan-deviation`, and `rounds` with `pause`, `resume`, `stop` or `approve` in `text`)
with `plan`, `plans` or `exported` responses. Questions carry optional
`header`, `recommended`, `multiSelect`, `rationale` and `whyAsk`; a question listed while
agents may decide carries why it was sent to the person on its `rationale` line, and a
human action (sign-in, payment, account or secret) carries its steps there with `Done`
and `Declined` as options. Questions an agent is deciding or answered are not listed. Plan views carry `verification`
(`project`, `criteria` or `review`), `check` and `nextRound` (a proposed round's
assignment titles); plan summaries carry `needsYou`, which a proposed round also sets;
deviations carry `amendment`; projects carry `verifyCommand`, `autoVerify`,
`questionCap` and `plannerAgent`; and `set-project-settings` accepts `question_cap` and
`planner_agent` (empty plans with the task's agent). Session views carry `run` (stages,
duration, step counts, the check and the newest typed steps) and session summaries carry
`agent`, `step` and `branch`. Older hosts omit them and the
protocol version is unchanged. See [plan mode](PLAN-MODE.md) for the document format.

The host also answers `context` (`context`: `used`, `window`, token totals, `costUsd`,
`turns`, `unreported`), `rename`, `rewind-turns` (`turns` and the attempt whose rewind
can be undone), `rewind` (`rewound` with the turn's prompt), `undo-rewind`,
`capabilities` (`connections`, `skills`, `rules`), `attach` (`attached` with the saved
path) and `open-page`. A host that predates one answers with an error, and the terminal
says the app needs updating or falls back: `/feedback` opens the window and a clipboard
image is attached from its temporary file.

A leading `/`, `!` or `@` is the input's mode: the prompt at the left of the input
shows it (violet for commands, or teal when the project's accent is violet; amber for
`!`; blue for `@`; green for `/plan`) and the text hides it. Backspace on the empty
input leaves the mode; the cursor never moves in front of it.

### Layout

Terminals at least 60 columns wide and 16 rows tall draw a darker shell around one
rounded content card, following the app's surfaces:

- The header line shows the project's name, then the conversation's title, or tabs
  once more than one conversation is open, and on the right the agent and model and
  the branch. Tabs cover conversations that need you, the open one and those opened
  in this terminal; `/sessions` lists the rest. Each tab shows its number, a dot for its state (amber when it needs
  you, a spinner while working, hollow when idle), its title and `×` to close it;
  titles shorten to fit, and what still does not fit is counted. Alt+1 to Alt+9 show a tab, and
  Ctrl+N and Ctrl+P step through the tabs across projects.
- The card holds the conversation, the changes panel and the input. While work runs,
  a band of light travels along the card's top edge.
- The status line shows the state as a coloured dot and label, elapsed time, the
  current step, a warning once running work has reported nothing new for 45 seconds,
  queued messages, changed files, running commands and brief confirmations. Key
  hints sit on its right.

The project name (which opens `/projects`), tabs, agent, model, open-conversation
count and key hints can be clicked, as can menu and picker rows, `/board` rows, the run
card's commands and files, changed files in the panel, the start screen's agents and
`/sessions`, a pinned question, a failure's `/retry` and a tip's command. What would
be clicked is tinted under the pointer. A start screen shows the JACKALOPE wordmark (a two-row version in narrow
windows), which light sweeps across once when the screen appears and which breaks into noise and resolves back a few seconds later, then every 12 to 18 seconds while the terminal has focus, and the agents that are set up. When work finishes cleanly, the status line says how long it took and what usually comes next. An empty input has a tip beneath it,
which changes each time you send something and gives way to typing and menus. Smaller
terminals drop the shell for a compact header, a status line and a tip that rotates.

Your messages and pending work read as tinted blocks with a bar down their left edge.
When a conversation is blocked, an amber "Needs you" banner above the input says why
and how to carry on. A question with options docks in the input's place with its full
text, the reason it matters and its options, so the conversation above stays readable;
the mouse wheel, Page Up/Down and dragging still act on the conversation. Esc leaves the
dock to type an answer instead, the question stays pinned above the input, and
`/answer` brings the options back.

The latest run is a run card: its state, agent, model and duration on the top edge,
the reply, then what the host recorded about the work and, along the bottom edge, the
commands that move it on (`/review`, `/merge` and `/pr` once it is ready, `/retry`
after a failure). The record is a gauge of the run's stages (route, prepare, work and
check), each as long as it took; counts of reads, searches, commands and failures; the
check's result; and the changed files with their line counts, unless the changes
panel already shows them. Counts come from the run's recorded activity, which keeps
its newest entries, so a long run marks them with `+`. While work runs the card lists
its newest steps by kind, the running stage shimmers and each new step resolves out of
noise as it arrives; a result decodes into place once when it arrives. Older hosts
send no run summary and keep the plain transcript. `jackalope -p` prints the steps
to standard error. `JACKALOPE_REDUCED_MOTION=1` keeps the band, spinners, shimmer,
decoding and wordmark sweep and glitch still.

The changes panel lists files the conversation's checkout changed since it left
the project's checked-out commit, committed or not, including untracked files, with
line counts and the selected file's diff. It opens by itself the first time work
changes a file and stays hidden for that conversation once closed. Ctrl+O or
`/files` toggles it and Alt+Up/Down (or Shift) selects a file. It sits beside the
conversation from 100 columns and below it on narrower terminals; with no room the
status line shows the count.

### Colour

With 24-bit colour the interface paints the app's surface tones, tinted with the
project's accent, and checks text and accent contrast against them. Windows consoles,
Windows Terminal, WezTerm, kitty, iTerm, Ghostty, VS Code and the app's own terminal
window count as 24-bit even without `COLORTERM=truecolor`. `JACKALOPE_THEME` takes
`dark`, `light` or `terminal` (keep the terminal's background); otherwise a terminal
that reports a light background through `COLORFGBG` gets the light surfaces. The
terminal follows its project's saved accent, including theme changes while it is open
and the project of an attached conversation. 256-colour terminals use the nearest
palette match and the terminal's own background. Success, attention and failure use
fixed green, amber and red tones. `NO_COLOR` disables colour, and `JACKALOPE_ASCII=1`
replaces Unicode marks and borders with plain characters. Frames are drawn with
synchronized output where the terminal supports it, so they appear whole.

### Keys

The input soft-wraps and grows to a third of the screen. Shift+Enter (where the
terminal supports the keyboard protocol), Alt+Enter, Ctrl+J or a trailing `\` adds a
line. Up and Down move between rows, then recall input; history persists in
`preferences/cli-history.json` (1000 entries) and Ctrl+R searches it. Esc clears the
draft (Ctrl+Y restores it), returns to the latest output when scrolled back, and
pressed twice stops running work. Readline keys work: Ctrl+A/E, Ctrl+W, Alt or Ctrl
with Backspace, Left and Right, Ctrl+U/K and Ctrl+Y. A line starting with a space
is not saved to history. Page Up and Page Down scroll a screen at a time; while
scrolled back the view stays put as output arrives, the status line counts new
messages below, and End on an empty input (or Esc) returns to the latest. Alt+Up and
Alt+Down scroll to your previous and next message while the changes panel is closed.
Ctrl+G opens the draft in `$VISUAL` or `$EDITOR` and puts the saved text back in the
input. Ctrl+L clears notes and finished
`!` output. Ctrl+Z suspends to the shell on macOS and Linux. The window title shows
the conversation's state, and the bell rings when work finishes or needs you
(`JACKALOPE_BELL=0` silences it). While the terminal is unfocused, the same moments
also send a desktop notification where the terminal has one: OSC 99 in kitty, OSC 9 in
iTerm, Ghostty and WezTerm, OSC 777 in foot and rxvt. Other terminals, tmux and screen
get the bell only, and `JACKALOPE_NOTIFY=0` turns notifications off. Switches such as these read `1`, `true`, `yes` or
`on` as on and `0`, `false`, `no` or `off` as off. Dragging selects and copies text
through the platform clipboard tool, or OSC 52 over SSH; Shift or Option while
dragging uses the terminal's own selection. Ctrl+C clears the input, then stops
running commands, then leaves and prints how to rejoin.

`--init` creates a Git repository in the current directory when it does not
have one, so the conversation can use a worktree. Without it, a folder that is
not a repository is edited directly. `JACKALOPE_PROFILE_DIR` or `--profile=<dir>`
selects a non-default profile.

`jackalope -p "<message>"` (or `jackalope run`) starts a conversation, waits for it
to settle and prints the reply; piped stdin is appended to the message, `--json`
prints a JSON object, `--agent <id>` skips routing and `--model <id>` picks its model. The run settles when its work
finishes, fails, is stopped or interrupted, or the conversation is paused.
`--agents <a,b>` sends the same message to two to four agents, each in its own
conversation and workspace like the app's agent comparison; the command waits for all
of them and prints each reply under its agent with the id to rejoin it. With `--json`
it prints `{"results": [...]}`, one object per agent. Its exit status is the most
serious single outcome: failure, then a question, then a timeout.
`--stream-json` follows a single run for scripts and CI: stdout gets one JSON object
per line, `started` with the session id, `step` when the work moves to a new step,
`output` with text the agent added (`replace: true` when it rewrote its output rather
than extending it), and finally `result`, the object `--json` prints, with the same
exit status. It does not combine with `--agents`.
`--timeout <seconds>` stops waiting (checked at least every 25 seconds) and leaves
the work running. Progress goes to stderr when it is a terminal. Exit status is 0
when done, 1 on failure or when the work was stopped, 2 when an agent asks a
question, which can be answered after `jackalope attach <id>`, and 3 on timeout.

Agent questions open a picker of their options once; choosing one, or typing a
reply and pressing Enter, answers the oldest open question. The
transcript shows the conversation's messages with each reply; when work was
retried, every attempt's output appears in order under an attempt label. Errors
raised before an agent starts, such as a missing agent, update the view
without further input.

The terminal re-reads the conversation in the background when the host reports a
change, so typing never waits on it. Every request times out after 40 seconds. If
the host stops, the status line says contact was lost; when a host is running
again the terminal finds its new endpoint and reconnects. Requests that only read
are retried on the new connection; sending, stopping and other changes are not,
since the first attempt may have landed.

## In the app

The status bar's Terminal action, the Open terminal command and Cmd/Ctrl+J open a
window running the command in the active local project. The action is hidden for
remote hosts. The window uses the shared task-terminal output buffer and polling
commands. Closing it ends that terminal's process; work continues.

Open in Terminal starts the user's terminal attached to the same conversation and
closes the in-app window. The command reports its conversation to the host under
the window's key. macOS opens a self-deleting `.command` file with its default
handler; Linux tries `$TERMINAL`, `x-terminal-emulator` and common emulators;
Windows uses Windows Terminal when available, otherwise a console window.

## Installation

Both binaries ship in each package, and the command finds the app beside itself.

- macOS and Linux: each launch of a release build with the default profile keeps
  `~/.local/bin/jackalope` linked to the bundled command. Only a link is replaced;
  an existing regular file is reported and left alone. An AppImage copies the
  command to `~/.local/share/jackalope/` because its mount point changes, and
  records how to relaunch itself in `preferences/host-launcher`. Development
  builds and isolated profiles skip this step.
- macOS: the default shell PATH does not include `~/.local/bin`, so when the
  login shell's PATH lacks it the same launch also links
  `/usr/local/bin/jackalope` if that folder is on PATH and writable without a
  password (Homebrew on Intel Macs). Otherwise it appends a marked
  `export PATH="$HOME/.local/bin:$PATH"` line to the zsh `.zprofile` (under
  `ZDOTDIR` when set) or the bash login profile bash already reads, creating
  `.bash_profile` only when none exists. Other shells are left alone. The edit
  happens only once, recorded in `preferences/cli-login-profile`, so a
  removed line stays removed; new terminals find the command, already-open ones
  do not. Settings and the terminal window still offer Install command, which
  links `/usr/local/bin/jackalope` after an administrator prompt.
- Windows: the EXE installer adds its folder to the user's PATH and the
  uninstaller removes it; see `apps/desktop/src-tauri/installer/README.md`. The
  Store package declares a console `jackalope.exe` execution alias.
- macOS release builds sign the command with the hardened runtime before bundling.

## Verification

`pnpm verify` runs the command's tests with the native suite. For a native trial,
follow [native development](SELF-DEVELOPMENT.md) with a stable isolated profile,
then:

1. Start a conversation from a terminal and confirm routing names an agent, output
   streams, Stop works and the same session appears live in the app.
2. Run two terminals on different conversations, and one conversation in both the
   app and a terminal; confirm the second command attaches rather than starting a
   host.
3. With no host, confirm both cold-start answers and that the answer is
   remembered. Launch the app while a headless host runs and confirm one process
   and one window. Quit the host during a conversation, confirm the status line
   reports lost contact, then start it again and confirm the view reconnects.
4. Open the app terminal, move it to the system terminal and confirm the same
   conversation continues.
5. On installed packages for each platform, confirm the command resolves from a
   new terminal, survives an update and is removed or left harmless on uninstall.
6. In an empty temporary directory, confirm the command asks before creating a
   repository, declining edits the folder directly, `--init` creates one with an
   initial commit, and creating one in a home directory or drive root refuses.
