# Bot computers

A bot computer is a persistent machine an agent controls instead of the person's own
desktop: a Linux desktop with a window manager, Chromium and the usual command-line
tools, or a Mac the person pairs for iOS work (see [a Mac](#a-mac)). Use this guide to set one up, to run a cloud machine, to run a project's task
agents on a computer, or to change the providers, the image or the in-sandbox agent. [Desktop control](DESKTOP-CONTROL.md) covers the
person's own desktop and [browser automation](BROWSER-AUTOMATION.md) the task browser.

## What owns a computer

Each bot has at most one computer, chosen in its settings under **Computer** from a list:
None, **Local sandbox** (Docker on this device), **Your cloud machine** (a machine the
person paired), then each [compute provider](#compute-providers) with its list price. A
task gets one
only when its agent calls `computer_request` and the person answers **Allow a sandbox
computer** or **Allow, and share this project read-only**; the computer then belongs to
that task and is reused by its later attempts. A project can have one too, chosen in
Project settings → Integrations under **Agents run on**; its task agents then run there (see
[agents on a computer](#agents-on-a-computer)). Settings → Computers lists every
computer with its provider and this month's spend, the compute providers, agent sign-ins
for computers and Docker's readiness;
cloud machines are paired, tested and removed in Devices → Cloud machines.

When a run's agent runs on a computer (see [agents on a computer](#agents-on-a-computer)),
belongs to a bot with a computer, or belongs to a task that was given one, in that order:

- `desktop_control` acts on the computer's whole screen. `request_access` answers
  `active` at once with no question, indicator or desktop lease, because the computer is
  the bot's own machine. Snapshots, snapshot IDs, element refs (resolved to coordinates),
  key validation, the action log and after-action captures work as on the person's
  desktop. `select` is unavailable; `invoke` and element `focus` click the element.
- Browser tools drive the computer's Chromium through its DevTools endpoint when the
  computer is a local sandbox with networking on. Otherwise they keep the task's own
  local browser, except for an agent running on the computer, which uses its runner's
  browser on every computer type or, on an image before runs protocol 4, has none (see
  [agents on a computer](#agents-on-a-computer)).
- Every website the agent reaches in the computer, through either tool, asks the person
  once per task: allow for this task, always allow, decline, or never allow. Saved
  decisions use the bot's key (`bot:<id>`, shared with the bot's browser profile) or the
  task's project, and are listed in the bot's or project's settings.
- `computer_exec` runs one `bash -lc` command inside the computer as its unprivileged
  user, bounded by a 1 to 600 second limit and 64 KB of output per stream.

A stopped computer starts when anything needs it: `computer_request`, `desktop_control`,
`computer_exec`, the browser tools or a viewer. The call waits up to 90 seconds for the
start; past that (a first image build takes minutes) the agent is told the computer is
starting and to call again. Agents are never given the person's sign-ins. Sign-in pages
pause the browser tools and ask the person to sign in through **Watch / take over**.

The bot's settings, the task's Screen view and Settings → Computers show the computer's
state with its idle time and when it stops (`Running · idle 3 min · stops in 7 min`,
`in use`, or `Stopped (idle)`), start and stop it, and offer **Watch** (view only) and
**Take over** (the person's mouse and keyboard reach the computer while the agent may
also act). Watch on a stopped computer starts it first. Deleting a local computer removes
its container, its home volume (files and browser sign-ins) and its saved viewer
password; deleting a cloud computer only forgets the pairing. The terminal's `/computer`
shows the conversation's computer with the same status and `/computer start` or
`/computer stop` changes it.

## Idle stop and quit

Every use records activity: agent requests through the computer's connection, browser
attaches, commands, starts and viewer opens. A computer is held, and never stopped by
Jackalope's idle stop, while an active run routes to it (its bot's conversation or its
task's attempt) or an embedded viewer is open; the viewer renews its hold every 30
seconds and the hold lapses 90 seconds after the viewer closes or the app stops renewing
it. A run's hold counts as use, so idle time starts when the run ends.

One background sweep runs every 30 seconds. It closes the cached connection of any
computer unused for five minutes, and stops a local sandbox that is unheld and idle past
its **Stop when idle** time: 5, 10 (the default), 30 or 60 minutes, or Never, set in the
bot's settings or per computer in Settings → Computers. The setting applies at once and
never recreates the container. Stopping is `docker stop`, so the container and its home
volume stay. It first closes the computer's agent connection and any task browser
attached to its Chromium, so their next use reconnects and starts the computer again.
The status then reads **Stopped (idle)** with "Stopped after N minutes idle". A use that
arrives during an idle stop waits for it and starts the computer again.

When Jackalope quits it closes every computer connection and, unless **Keep computers
running when Jackalope quits** is on in Settings → Computers (off by default), runs one
detached `docker stop --time 5` for every local sandbox without waiting for it, so quit
is not delayed. The global setting is stored in `computers/preferences.json`. A sandbox
found running at the next launch, for example after a crash or with the setting on, is
adopted: its idle time starts when Jackalope first sees it.

Jackalope never stops a paired cloud machine. It only drops idle connections to it; the
machine's own schedule (or the person) decides when it runs. Agent37 computers sleep
through Agent37's own auto sleep (see [Agent37](#agent37)) and Sprites sleep by themselves
(see [Fly.io Sprites](#flyio-sprites)). Boat and GitHub Codespaces computers are stopped by
the same idle sweep as local sandboxes, with Boat's auto-stop or GitHub's idle timeout
behind it (see [Boat](#boat) and [GitHub Codespaces](#github-codespaces)); quitting does
not stop them. A Jackalope-hosted
provider would stop its machines on the server side.

## Local sandboxes

Local sandboxes need Docker with Linux containers: Docker Desktop on Windows (WSL 2
backend) and macOS, Colima on macOS, or Docker Engine on Linux. Jackalope runs the
`docker` command on PATH with the active context and never installs Docker. Settings →
Computers reports the engine, version and architecture, or what to do: install Docker,
start it, run `colima start`, or switch Docker Desktop from Windows containers.

The first start pulls this version's [published image](#the-image) and tags it
`jackalope-computer:<hash>`; when it cannot (no published image for this version and
definition, no network, or an arm64 host, since only amd64 is published) it builds the
image from `apps/desktop/src-tauri/resources/computer` (bundled with the app) with
`docker build`. The status shows the latest pull or build line. The tag follows the
content of `Dockerfile`, `start.sh`, `agent.py` and `protocol.json`, so a changed definition builds a new
image. A local build is for the host's architecture, so Apple Silicon gets an arm64
image.

Each computer is the container `jackalope-computer-<id>` with the named volume
`jackalope-computer-<id>-home` at `/home/bot`, labelled `dev.jackalope.computer`. It is
created with:

| Setting | Value |
| --- | --- |
| User | `bot` (UID 1000); no root process after start |
| Privileges | `--cap-drop ALL`, `no-new-privileges`, `--init` |
| Limits | 2 CPUs and 4 GB memory by default (0.5–16 CPUs, 1–64 GB), no swap beyond memory, 2,048 processes, 1 GB shared memory |
| Host folders | None. A task given its project read-only gets `/workspace/project` (read-only bind mount) |
| Network | On by default. Off uses `--network none` |
| Ports | With networking on, noVNC (6080) and Chromium DevTools (9223) are published to `127.0.0.1` on random host ports only |

Changed resources apply at the next start: a stopped container whose image or settings
differ is recreated over the same home volume. With networking off there are no ports,
so **Watch / take over** and the browser tools are unavailable and the computer is
followed through the agent's screenshots.

Jackalope reaches the agent with `docker exec -i … agent.py serve`, a resident JSON-lines
process owned like the desktop helpers (reused, killed on timeout or cancellation, never
replayed). It needs no port or secret. The viewer password is random, kept in protected
storage (`computers/secrets/<id>.bin` through the account credential store) and passed
to `docker create` through the CLI's environment rather than its arguments. VNC uses
only eight password characters; the loopback binding is the boundary. The viewer URL
carries the password in its fragment and is embedded in the app (`frame-src
http://127.0.0.1:*`).

Chromium runs with `--no-sandbox` because Docker's default seccomp profile withholds the
namespaces its sandbox needs; the container is the isolation boundary. CDP has no
authentication, so any program on this device can reach a running computer's browser
through its loopback port, as with other local agent tooling. Do not give a computer
secrets it should not hold; anything signed in inside it is available to its agents.

## Cloud machines

A cloud machine is any machine the person runs (a VM from any provider, a home server)
that serves the same image's agent over HTTPS. Jackalope never creates, starts, stops or
deletes it. On the machine:

~~~sh
docker run -d --name jackalope-computer --init --restart unless-stopped \
  --cap-drop ALL --security-opt no-new-privileges --shm-size 1g \
  -e JACKALOPE_COMPUTER_TOKEN -e JACKALOPE_VNC_PASSWORD \
  -v jackalope-home:/home/bot \
  -p 127.0.0.1:8765:8765 -p 127.0.0.1:6080:6080 \
  ghcr.io/jackalope-dev/jackalope-computer:<version>-<hash>
~~~

The image is this app version's [published image](#the-image) (amd64 only). On an arm64
machine, or for a build without a published image, build it there with
`docker build -t jackalope-computer path/to/resources/computer` and run
`jackalope-computer` instead.

`JACKALOPE_COMPUTER_TOKEN` is the pairing secret, at least 32 characters (for example
`openssl rand -hex 32`). Put an HTTPS reverse proxy such as Caddy in front of port 8765,
and optionally of 6080 for the viewer; never publish 8765, 6080 or 9223 directly to the
internet. The agent answers only `GET /v1/health` and `POST /v1/call` (one JSON-lines
request per body, at most 1 MB) with `Authorization: Bearer <token>`, compared in
constant time.

In Devices → Cloud machines, or from a bot's Computer settings when nothing is paired yet,
**Pair a machine** generates a 64-character secret in the app and shows the `docker run`
command above with it and this version's image filled in (`PairMachineForm` keeps that
command in step with this guide; it falls back to `jackalope-computer` when the app
cannot read its image definition). It takes the HTTPS address (plain HTTP only for a `127.0.0.1` tunnel), a name that
defaults to one the app picks, the secret, which can be replaced, and an optional noVNC
page address. Pairing checks the agent first. The secret is stored in protected storage
(`computers/machines/<id>.bin`), never in `machines.json`. **Test connection** repeats the
check. A paired machine belongs to at most one bot, and cannot be removed while a bot
uses it. Its viewer opens in the person's browser and asks for its VNC password. A
bot's or task's browser tools stay on the task's local browser for cloud machines (an
agent running on the machine uses its runner's); `desktop_control` and
`computer_exec` reach the machine. Anyone holding the secret can run commands there.

The machine record (`machines.json`) keeps the system its agent last reported in
`hello`: `os` (`linux` or `macos`), `arch` and, on a Mac, `xcode` (version, build and
available simulator runtimes). It is saved when the machine is paired and updated when
**Test connection**, a start or a state check gets a different answer; a record from
before agents reported it reads as Linux. Devices → Cloud machines shows it beside the
address (`macOS · arm64 · Xcode 27.2 · iOS 27.2, iOS 27.0`, `macOS · no Xcode` or
`Linux`), and **Test connection** says it after `Connected`. Local sandboxes and Agent37
computers run the Linux image.

### A Mac

A Mac the person owns (a Mac mini, or a cloud Mac such as MacStadium, AWS EC2 Mac or
Scaleway) pairs as a cloud machine without Docker, so iOS builds, tests, simulators and
agents can run there. **Pair a machine** → **Mac** offers **Save setup script**, which
writes `jackalope-mac-computer.sh` to `computers/mac-setup/` in Jackalope's data and
shows it in Finder, and the command to run it on the Mac with the generated secret:

~~~sh
JACKALOPE_COMPUTER_TOKEN=<secret> sh jackalope-mac-computer.sh [port]
tailscale serve --bg 8765
~~~

The script (`computers/mac.rs`) carries this app version's own `agent.py` and
`protocol.json`, so the Mac runs the agent and protocol this desktop speaks whether or
not an image was published. It holds no secret. It needs `/usr/bin/python3` 3.9 or
later (Xcode or the Command Line Tools provide it), installs both files in
`~/.jackalope-computer` (mode 700), writes the secret to `~/.jackalope-computer/token`
(mode 600), and starts `run.sh` under the LaunchAgent `dev.jackalope.computer`
(`~/Library/LaunchAgents/dev.jackalope.computer.plist`, `RunAtLoad` and `KeepAlive`,
logging to `~/.jackalope-computer/agent.log`). `run.sh` reads the secret into
`JACKALOPE_COMPUTER_TOKEN`, puts `~/.local/bin`, `/opt/homebrew/bin` and
`/usr/local/bin` ahead of the system `PATH` and runs `python3 agent.py http
127.0.0.1:<port>` (8765 by default). The script waits up to 20 seconds for
`/v1/health` and says where the log is if the agent does not answer. Running it again
updates the agent or the secret. HTTPS in front of the port is the person's, as for
any cloud machine: `tailscale serve --bg 8765` gives the Mac an `https://<mac>.<tailnet>.ts.net`
address inside the tailnet, or Caddy can proxy it. To remove it, run `launchctl bootout
gui/$(id -u)/dev.jackalope.computer` and delete `~/.jackalope-computer` and the plist.
From a checkout, `JACKALOPE_COMPUTER_TOKEN=<secret> python3
apps/desktop/src-tauri/resources/computer/agent.py http 127.0.0.1:8765` runs the same
agent in the foreground.

A LaunchAgent runs in the person's login session, so a headless Mac needs automatic
login to start the agent after a restart; simulators need that session too. Agent CLIs
come from npm (`claude` and `codex` are installed into `~/.local` on first use), so the
Mac needs Node. On a Mac the agent has no display, desktop control, viewer or managed
Chromium: `hello` reports no `screen`, `browser` is never among its capabilities (the
browser tools stay on the task's local browser), desktop actions answer `unsupported`,
and `exec` (`computer_exec`) and every run action work as on Linux. When `xcode-select`
names the Command Line Tools and no `DEVELOPER_DIR` is set, the agent resolves an
installed Xcode as this device does (`Xcode.app`, then the newest other `Xcode*.app` in
`/Applications` or `~/Applications`) and sets `DEVELOPER_DIR` for everything it starts,
so `xcodebuild` and `xcrun simctl` work in runs, checks and commands without changing
the system selection. See [iOS development](IOS-DEVELOPMENT.md#remote-macs) for how iOS
work is placed.

## Agents on a computer

Running a project's agents on a computer, Agent37 computers and agent sign-ins for
computers are beta and marked **Beta** wherever the app shows them. A project whose
**Agents run on** names a computer runs its Claude Code and Codex task agents there,
including read-only planning attempts (plan mode's planner and a swarm round's
orchestrator). Other agents run on this device and say so in the attempt's activity,
except for swarm forks of a project whose swarms run only on computers. An attempt of a
project that builds with Xcode fails with the reason, in its error and its `Placement:`
activity, when its computer is not a Mac with Xcode, rather than running where nothing
builds.
Planned and swarm work can also spread to other computers and this device (see
[swarms across hosts](#swarms-across-hosts)). Workspace preparation, checks, the checkpoint, review and integration stay on
this device and are unchanged, so the coordinator, execution guard and runtime lock
order, reservations and Git safeguards apply as for a local attempt:

1. The local workspace is prepared as usual. If an earlier run of the same workspace
   left changes on the computer (contact was lost, or Jackalope restarted), they are
   brought back and applied first; a patch that does not apply is saved as
   `<attempt>.recovered.patch` beside the attempt's history. Changes an attempt left
   after losing contact are applied only by a continuation of that attempt; any other
   attempt of the workspace saves them for the lost attempt instead and removes them
   from the computer before its upload (see
   [changes left on a lost computer](#changes-left-on-a-lost-computer)). The workspace's tracked
   files and untracked files Git does not ignore (or, for a folder that is not a
   repository, the files its ignore files allow) are sent with the project's copied
   setup files such as `.env.local` (regular files of at most 1 MiB each, 8 MB in all)
   and the [Jackalope context](CORE-WORKFLOW.md#jackalope-context) placed in the
   workspace: the project's `.jackalope/cloudflare.json` and the newest pasted images
   under `.jackalope/attachments` (at most 16, 64 MB in all), which the prompt names by
   workspace-relative path. Other ignored files are not sent. They travel one of two
   ways (see [how workspaces travel](#how-workspaces-travel)): as a Git bundle of only
   what the computer lacks when its runner supports it, or as a tar in 512 KB chunks,
   at most 512 MB.
2. The computer starts if needed, waiting up to 20 minutes (a first image build is slow).
   The agent CLI starts in the uploaded copy with the task's prompt on standard input.
3. Its output is read about once a second and fed to the same event parsers as a local
   process; stop, quota handoff and the six-hour limit stop it on the computer. When
   reads fail, the attempt keeps trying for 30 minutes, reconnecting every five failed
   reads and starting the computer again if it stopped, then carries on where it left
   off. A stopped attempt gives up after 30 seconds without contact. Past the window the
   attempt ends as lost contact and its changes stay on the computer until the attempt
   is continued, or until they are recovered once another attempt has replaced it.
4. When it ends, its changes since the upload come back as a binary Git patch, checked
   by SHA-256 (from a bundle, the patch is rebuilt on this device from the result
   bundle), and are applied to the local workspace with `git apply`, which changes
   nothing unless the whole patch applies. Changes to the Jackalope context are left
   out (`--exclude`), so an agent cannot alter it; new files it saved, such as
   screenshots under `.jackalope/artifacts`, come back and stay ignored by Git, like
   the same files from a local agent. A patch that does not apply is saved as
   `<attempt>.remote.patch` (with a bundle's saved output in `<attempt>.remote.artifacts`)
   and the attempt reports where. An agent
   stopped because nobody read it for ten minutes, or by a computer restart, ends the
   attempt unsuccessfully, but its changes still come back. Then the attempt completes
   like a local one.

The command is the local one translated: the program is the CLI on the computer's PATH,
local paths and profile directories are dropped, and the computer is the sandbox, so
Claude Code runs with `--permission-mode bypassPermissions` and Codex with
`sandbox_mode="danger-full-access"`. Persistent Claude Code sessions are not used
remotely. The agent CLI does not need to be installed on this device. For a project with
a computer, launch checks only the agent's adapter and model settings, and this device's
account profiles are neither required nor checked. Automatic routing still chooses among
agents installed here; for a fork that must stay on a computer (see
[swarms across hosts](#swarms-across-hosts)) it offers only Claude Code and Codex. The copy lives at `~/.jackalope-runs/w<hash>/workspace`, named
from the local workspace path, so a continuation reuses the path and the agent's own
session resumes; the run's folder is removed after its changes come back (for a bundle,
with its worktree, branch and refs; the project's repository keeps the commits).

### The runner

Every attempt has a runner, the execution host that owns its workspace: the local runner
(`tasks/runner/local.rs`) for an agent on this device and the remote runner
(`tasks/runner/remote.rs`) for one on the project's computer. The task runtime builds the
agent's command and prompt once, then takes either runner through the same steps
(`TaskRuntime::run_attempt` in `tasks/runner.rs`): prepare the workspace (the local
worktree as it is, or the upload described above), start the agent, follow its events
until it ends (with stop and quota handoffs, and reconnection on a computer), and collect
its result (nothing on this device; the patch or bundle from a computer). The attempt then
completes on this device in both cases.

The local runner reports the `device` capability with every workspace capability, so the
[placement table](#agents-on-a-computer) offers it every tool and adds nothing to its
instructions; a computer's runner cannot claim `device`. A running attempt's placement is
attached while its agent runs, and the bridge leaves the tools it makes unavailable out of
`tools/list` for either runner. What workspace tools did (pages visited, screenshots,
browser interactions and tab changes, accessibility audits and, on a computer, the saved
check's outcome) is recorded by one function (`tasks/runner/record.rs`), which names the
computer in the activity and lists a computer's screenshots once they come back with the
agent's changes.

The command itself still differs where the hosts do: an agent on this device uses its
account profiles, project secrets for this device, directly delivered connections and,
for Claude Code, a persistent session; one on a computer uses the sign-ins and connections
described in this section.

### Swarms across hosts

Planned and swarm work (each assignment of an approved plan or automatic subtasks, its
combined review and a swarm round's work) is placed across a capacity pool: this device
and the computers that support runs (local sandboxes, cloud machines and Agent37
computers). The pool holds the project's own computer, which the project pins, and any
other computers the person adds under **Swarms run on** in Project settings → Integrations (saved per
project in `computers/pool.json`). **Swarms run on** chooses **Anywhere**, **Computers
only** or **This device only**; a project that never chose runs anywhere, which without
added computers places every fork where it ran before the pool existed: on the project's
computer when it has one, otherwise on this device. The choice is offered once there is
a computer to run on.

Each host has a concurrency limit. This device keeps the queue's limit (Automatic by
default, or 1 to 16);
computers together keep the queue's limit on agents on computers (8 by default). The
project's computer may take up to that shared limit whatever its runner reports. An
added computer takes the `slots` (1 to 32) its runner reports in `hello` or
`run_status`, or two when it reports none. The image's runner reports one run per two CPUs and per 4 GiB of
memory (rounded to whole GiB), whichever allows fewer, from 1 to 8, counting the
container's cgroup CPU and memory limits. A run is an agent CLI plus the builds, tests,
dev servers and Chromium it starts, so an added 4-CPU, 8 GB machine takes two and an
added local sandbox at its default 2 CPUs and 4 GB takes one; give the sandbox more CPUs
and memory in its settings for more. A whole number from 1 to 32 in `JACKALOPE_RUNNER_SLOTS` in the
agent's environment replaces the derived value, for example `-e JACKALOPE_RUNNER_SLOTS=4`
on a cloud machine's `docker run`; any other value is ignored. Jackalope sets no such
variable on the computers it creates. Runners from earlier images report no `slots`.
Health comes
from runs: a computer is last seen when a run's status or output read succeeds, and lost
when it cannot be started or reached or contact is lost. A lost computer gets no new work
for ten minutes unless it is reached again first. When each computer was last reached
and when and why contact was lost are saved, atomically, in `computers/host-health.json`
beside `pool.json` (at most 64 computers; reaching a computer is written at most every
five minutes, losing or regaining contact at once). It is loaded at startup, so a
computer lost less than ten minutes before a restart stays skipped for the rest of that
time; an unreadable file, or an entry whose time cannot be read, counts as never lost.
What runners reported (`browser`, `slots`) is not saved and is learned again from runs.

When the queue reserves a fork, the placer (`computers::pool::place`) decides, the same
way every time for the same hosts, loads and needs:

1. Hard boundaries come first. The project's choice limits the hosts. A fork that can only
   run on this device never goes to a computer: its agent is not Claude Code or Codex, its
   instructions name a [project secret](AGENT-ACCOUNTS.md#project-secrets) available only
   to this device, or a connection selected for its plan cannot reach a computer (see the
   connection rules above). A fork that names a secret available only to computers never
   runs here. A fork with a browser-checked criterion needs the browser tools: this device,
   a computer whose runner reported `browser`, or the project's computer until a run shows
   it lacks them. A fork of a project that builds with Xcode (see
   [iOS development](IOS-DEVELOPMENT.md#remote-macs)) needs a host with Xcode: this
   device when it resolves one, or a paired Mac whose agent reported Xcode; it never goes
   to a computer without Xcode, and when no host it may use has Xcode it runs on this
   device as before, saying it cannot build there (under **Computers only** it is refused
   instead). A fork no host can take stops with the reason, like any dispatch error,
   and pauses the project's queue.
2. Computers out of contact are skipped; if that leaves none, the fork waits.
3. The fork's home host takes it while it has a free slot: the project's computer when it
   pins one, otherwise this device.
4. Otherwise the host with the most free slots takes it (then the fewest running, this
   device, the name and the id). A project that pins a computer keeps forks off this
   device while that computer is in contact, so adding computers is what spreads its work.
5. With no free slot anywhere, the fork waits.

The chosen host and the reason are saved on the attempt (`host`) and its activity says
`Placement: …`. Other queued tasks keep to their project's computer or this device under
the same limits. Plan-mode planners, swarm orchestrators and deciders stay where the
project's agents run, except that **This device only** keeps them here too. A continuation
returns to its earlier attempt's host, where its agent session and anything left behind
are.

Under **Computers only**, a fork placed on a computer (and a continuation of an attempt
that ran on one) never runs on this device. With the `auto` agent, routing offers only
agents that run on a computer (Claude Code and Codex); if none of them has an enabled
account with quota, the attempt fails with that reason instead of choosing another
agent. An attempt whose agent cannot run there fails the same way at launch. Under
**Anywhere** and **This device only**, such an agent still runs on this device and the
placement says why.

A fork whose attempt failed because its host was lost (the computer could not be started
or reached before the agent ran, contact was lost for the whole 30-minute window, or the
computer no longer exists) is retried once while its plan's dispatch runs, as a new
attempt on another host it may use, this device included. The failed attempt's activity
says where the retry went, or why there was none; a retry that loses its host too is not
retried again. The retry starts fresh; it does not bring back changes the lost run left
on that computer. An agent that fails on a host that answered is an agent failure and is
not retried.

The swarm board, its map and a plan's round view name each fork's host and show a line
per host with its running attempts against its limit, or lost contact. Task details show
the host and why it was chosen, and the phone companion shows the host in task details.

#### Changes left on a lost computer

An attempt that loses contact mid-run records that its changes stayed on the computer
(`host.left` on the attempt). The run's folder there, its Git-sync worktree, its
`jackalope/<run>` branch and its `refs/jackalope/incoming/<run>/` and
`refs/jackalope/result/<run>` refs are all keyed by the run name, which follows the local
workspace path; only `refs/jackalope/base/<commit>` is shared by the project's runs.

Once another attempt has replaced the lost one (a host retry, or any retry of it) and
the computer answers again, a background sweep (`tasks/runner/recovery.rs`, every 30
seconds, asking each computer at most once a minute) recovers them. It asks a computer
once the pool no longer skips it (a run has reached it since, or its ten minutes have
passed) and its provider reports it running, and recovers when it answers; a stopped
computer is never started for this. The changes
are collected the way a finished run's are and saved beside the lost attempt's history as
`<attempt>.remote.patch`, with saved output in `<attempt>.remote.artifacts`, as a patch
that does not apply is saved. They are never applied to the workspace, because the retry
may have moved on. The run is then removed from the computer, folder, worktree, branch and
refs together, so no later run of the workspace there can bring them back. The lost
attempt's activity records the recovery, and its task details show **Changes recovered
from** the computer with a button to copy the patch path (and the output path).

Until then, a continuation of the lost attempt still brings its changes back. Any other
attempt of that workspace placed on the computer saves them for the lost attempt first,
with a line in its own activity; if they cannot be fetched then, they are discarded so
they cannot mix into its run. The sweep gives up after three failed fetches and leaves
the changes on the computer, saying so in the activity. Changes on a computer that was
removed are reported as lost.

### How workspaces travel

A computer's runner reports its runs protocol and capabilities in `hello` and
`run_status` (`runs: 4`, `capabilities`). The workspace goes as a Git bundle when the
runner reports both `git-sync` and `artifacts` (bundles travel as artifacts) and the
workspace is a Git repository of its own; otherwise it goes as a tar and comes back as a
patch exactly as described above.

- **Up.** The computer keeps one bare repository per project,
  `~/.jackalope-runs/.repos/p<hash>.git`, named from the local repository's common Git
  directory, so every task worktree of a project shares it. `sync_status` lists the base
  commits it holds (the newest 64). Jackalope records the workspace's tracked files and
  untracked files Git does not ignore as a synthetic snapshot commit whose parent is
  `HEAD`, and bundles it without the listed commits this repository also has, so a
  retry, a continuation or a later attempt after a checkpoint sends only what changed.
  The snapshot is built in a temporary repository that reads the workspace's objects
  through `objects/info/alternates` and writes only its own, with its own index and ref,
  so no commit, object, ref, reflog or index entry is added to the person's repository.
  Git safeguards are untouched: the person's repository is only read.
- **On the computer.** `sync_checkout` verifies the bundle, fetches it into the
  project's repository and checks the run's workspace out as a worktree of it: `HEAD`
  at the task's base commit on the branch `jackalope/<run>`, the person's uncommitted
  changes uncommitted, so the agent sees the project's history and `git status` as on
  this device. Copied setup files and Jackalope context are ignored by Git, so a bundle
  cannot carry them; they go beside it as a small side tar (an artifact, unpacked with
  the same path checks as an uploaded tar) and the repository ignores `.jackalope/`.
- **Back.** `sync_result` commits the working tree as a synthetic result commit on top of
  whatever the agent committed, leaving out the side tar's files, and bundles it with the
  uploaded snapshot against the base. Jackalope rebuilds the patch from snapshot to
  result in a temporary repository and applies it as above, so the agent's commits are
  flattened into the attempt's own checkpoint as for a tar upload. Files under
  `.jackalope/artifacts` come back as artifacts (at most 2,000 files, 256 MB), written
  only after the patch applied and skipped when an identical file is there. Changes the
  agent made to copied setup files stay on the computer.
- **Size.** The first bundle of a project carries its history; when the repository's
  stored history is above 512 MB, or a bundle would be, the workspace goes as a tar
  instead, as it would have. The returned bundle is limited to 256 MB, like the patch.

A workspace that a bundle cannot represent faithfully goes as a tar, and the activity
says why: a folder that is not a repository or sits inside another one, a repository
with no commits, a shallow or partial clone, a SHA-256 repository, or one whose
attributes assign a Git filter such as LFS (a bundle holds the filtered pointers, not
the files). A bundle that fails to send falls back to the tar as well. Git runs on this
device through the same isolated, time-limited Git command as other workspace
operations, with forward-slash paths in the alternates file so Windows and macOS hosts
behave alike.

Artifacts are content-addressed (SHA-256) files sent in 512 KB chunks, so no request
nears the 1 MB body limit whatever their size. `artifact_stat` reports whether the
computer holds one or how much of it arrived: a stored one is not sent again and an
interrupted one resumes at its last byte (up to four tries). Downloads append to a
`.part` file and resume the same way. The computer checks the hash when the last chunk
arrives and this device checks it before using a download; a mismatch discards the
partial file and fails the transfer. The computer keeps artifacts in
`~/.jackalope-runs/.artifacts`, at most 1 GB each, and removes those unused for a day.
They also carry large bridge answers (see the relay below).

Agents on a computer never use this device's account profiles. They use **Agent sign-ins
for computers** in Settings → Computers: a Claude Code token from `claude setup-token`
(`CLAUDE_CODE_OAUTH_TOKEN`), an Anthropic API key (`ANTHROPIC_API_KEY`) or an OpenAI
API key (`CODEX_API_KEY` and `OPENAI_API_KEY`). They are stored in protected storage
(`computers/secrets/agent-credentials.bin`), shown only as saved or not, and passed to
the run's environment only. A missing sign-in fails the attempt with where to add it,
and an Anthropic API key saved as the Claude Code token (or the reverse) is refused.

With **Keep API keys on this device** on (Settings → Computers, beta, off by default), an
agent whose sign-in for computers is an Anthropic or OpenAI API key never receives the
key. The run gets a random per-attempt token in its place (`ANTHROPIC_API_KEY`, or
`CODEX_API_KEY` and `OPENAI_API_KEY`) and a base URL on its runner's relay
(`ANTHROPIC_BASE_URL`, or Codex's `openai_base_url` and `OPENAI_BASE_URL`), set after
project secrets so none of them can point the agent elsewhere. The relay queues each
request under `/provider/<provider>/` like a bridge call, without the bridge secret.
This device (`computers/provider_proxy.rs`) checks the token in constant time and accepts
only `GET /v1/models`, Anthropic's `POST /v1/messages` and `/v1/messages/count_tokens`,
and OpenAI's `POST /v1/responses`, `/v1/responses/compact` and `/v1/chat/completions`,
up to 16 MB and uncompressed. Routes must be plain: percent escapes, backslashes, dot or
empty segments and fragments are refused, and the parsed URL must keep the provider's
host and exactly the checked route and query. Only listed request headers are
forwarded, and `anthropic-beta` keeps only the families Claude Code sends
(`providerProxy.anthropicBetas`: `claude-code`, `interleaved-thinking`,
`fine-grained-tool-streaming`, `context-1m`, `context-management`,
`token-efficient-tools`, `prompt-caching`, `extended-cache-ttl`, `output-128k`,
`effort`, `structured-outputs`, `tool-search-tool` and `advanced-tool-use`), so betas
such as the MCP connector, code execution, the Files API, Skills and web fetch are
dropped; a request that needs a dropped beta fails at the provider, and a family a new
Claude Code version needs is added to that list. OpenAI Responses requests with
`background: true` (which would keep running and billing after the token is revoked)
or hosted `mcp` or `code_interpreter` tools are refused, and the provider receives the
checked request serialized again, so a duplicate key cannot carry a different value past
the check. The saved key is the only
credential the provider receives, and the answer streams back in `run_answer` pieces of
up to 256 KB at byte offsets, the first carrying the listed response headers; the runner
writes each piece once, in order, and streams it to the agent as it arrives. At most
1 MB of one stream waits for the runner: the provider's answer is read further only as
the runner takes pieces, and an attempt streams at most 16 requests at once (others
get 429 with `retry-after: 1`). A piece the runner refuses ends that stream only. An error answer is read
whole and sent without the key or token. The token stops working when the attempt ends
(at most seven hours), a stream stops when the agent hangs up or the run ends, the key
and token are redacted from the attempt's record, and the attempt's activity counts the
requests. Whoever holds the token during an attempt, the agent or anything else on the
computer, can spend on the key through these routes without a cap until the attempt
ends; the key itself cannot be read back. The run's variables and the grant come from
one read of the saved credential, and with the setting on a failed read fails the
attempt. A Claude Code sign-in token still goes to the computer, as the activity says,
and a computer whose runner lacks `provider-proxy` fails the attempt instead of
receiving the key.

[Project secrets](AGENT-ACCOUNTS.md#project-secrets) whose **Available to** includes agents on computers
are added to the run's environment as well. They replace a variable of the same name
from the translated command and are kept even when the value looks like a local path,
but never replace a sign-in variable or one of Jackalope's own `JACKALOPE_*` variables.
The attempt's activity names the secrets the agent received, never their values.

This device is the control plane of an agent on a computer: it keeps the sign-ins and
credentials, approvals and policy (including autonomy deciders), orchestration, history
and review, and the final Git integration. The computer's agent (`agent.py`) is the
run's runner, which owns the uploaded workspace and the tools that touch it. The run
protocol is versioned (`runs` in `hello` and `run_status`). From protocol 4 the runner
also reports `capabilities`, and `computers/runner.rs` turns them into
`RunnerCapabilities`; each behaviour below that needs one is used only when it is
listed, so a computer on an older image keeps the protocol 3 behaviour exactly:

| Capability | What the runner does |
| --- | --- |
| `local-bridge` | Serves the agent's Jackalope MCP server and bridge routes on the computer's loopback, answering the tools placed with the workspace itself |
| `workspace-tools` | Runs `computer_verify`, `verification_output` and `read_context` in the computer's workspace |
| `browser` | Runs the browser tools through agent-browser on the computer's Chromium; left out when the image has no agent-browser |
| `policy-callbacks` | Asks this device before opening a website, and sends the approval hook's questions to `POST /v1/policy` |
| `artifacts` | Stores and serves content-addressed, resumable transfers, and receives bridge answers above 512 KB from one (see [how workspaces travel](#how-workspaces-travel)) |
| `git-sync` | Keeps a repository per project and takes workspaces as Git bundles, returning results the same way; used only together with `artifacts` |
| `provider-proxy` | Relays model provider requests under `/provider/` and streams their answers, for **Keep API keys on this device** |

The bridge reaches the agent through a relay (`computers/relay.rs` and the run's
supervisor in `agent.py`). The supervisor serves the bridge on a free `127.0.0.1` port
inside the computer with a random secret of its own, which replace
`JACKALOPE_BRIDGE_URL`, `JACKALOPE_BRIDGE_TOKEN` and the bridge address in the agent's
MCP configuration; requests without that secret or carrying an `Origin` header are
refused, and the attempt's real bridge credential never leaves this device. When the
runner has `local-bridge`, `run_start` names the tools it serves (`local`, with the
attempt's saved check) and the runner answers their MCP calls and REST routes itself.
Every other request (at most 64 KB, 32 waiting) is queued, handed to Jackalope by the
next output read, which then returns early, and forwarded to the local bridge with the
attempt's credential on its own thread, so a long call such as `ask_user` does not
stall output. Answers go back through `run_answer`, at most 512 KB each, or up to 16 MB
when the runner has `artifacts`: a larger answer is uploaded as an artifact first and
`run_answer` names it. A call unanswered for 40 minutes gets a timeout. A larger MCP
tool call, or an answer above that limit, comes back to the agent as a tool error that says nothing ran (for a request) or
that the call ran and to ask for less (for an answer), not as a timeout or transport
failure. Answers of tools the runner serves do not pass through the relay, so its limits
do not apply to them.

Each bridge tool declares in the bridge's one tool table (`bridge::tools`) whether it
executes with the workspace or on the control plane. With the runner's capabilities it gives the agent's tool list, what the relay
refuses, the agent's instructions and the attempt's activity line, which names the
runner's protocol and capabilities, the tools that run on the computer and those that
are unavailable there. Unavailable tools are left out of the tool list and refused when
called; a workspace tool that should have run on the computer and reaches this device
is refused rather than run against this device's copy:

| Tool | Placement | Protocol 4 runner with the capability | Older runner |
| --- | --- | --- | --- |
| `computer_verify`, `verification_output`, `read_context` | Workspace (`workspace-tools`) | Writing attempts: on the computer. Read-only attempts: this device's identical copy | Read-only attempts only; otherwise unavailable |
| Browser tools | Workspace (`browser`, with `policy-callbacks`) | On the computer, every computer type | The computer's Chromium from this device on a local sandbox with networking; otherwise unavailable |
| `browser_open_profile`, `peer_adopt`, `permission_prompt` | This device only | Unavailable | Unavailable |
| `desktop_control`, `computer_exec`, `computer_request` | Control | Act on the agent's computer, as for a bot's computer | Same |
| Peers, messages, `ask_user` and `user_response`, `request_human_action`, `report_problem`, `propose_subtask`, plan deviations, agreements, validation steps, decisions, Jev questions, bot tools | Control | This device, as for a local agent | Same |
| On-demand connections over HTTP | Control | `search_tools`, `read_tool`, `read_tool_result` and `execute_tool` reach them on this device | Same |
| On-demand stdio connections | Not bridge tools | Writing attempts: run on the computer as the agent's own MCP servers; read-only attempts: on this device through on-demand tools | Same |
| Directly delivered connections | Not bridge tools | Withheld | Withheld |

A read-only attempt (a planner, a swarm orchestrator) keeps the workspace tools on this
device. It changes nothing, so this device's copy is what it reads, and the plan's check
result is recorded where the planning round reads it. `peer_adopt` applies another
attempt's changes to this device's copy while the agent edits the computer's, which
would break the single writer of each workspace and be overwritten or conflict when the
agent's patch comes back; `browser_open_profile` opens profiles holding this device's
sign-ins.

On the computer, `computer_verify` runs the project's saved check, the same command
Project settings saves for the attempt, with `/bin/sh -c` in the workspace without the
bridge variables, under the same limits as a check here (30 minutes, stopped after 10
minutes without output, 128,000 bytes kept per stream). Only `{}` or the exact saved
command is accepted. A passing result is reused while the workspace's Git tree is
unchanged. Its answer has the same shape as on this device, and the stored result,
which `verification_output` pages by character, stays in the run folder outside the
workspace. The attempt's activity records each check's outcome. The saved check still
runs on this device after the changes come back, as for every attempt. `read_context`
reads source blocks with the same path rules, limits and block hashes as here. Its
repository search ranks the computer's copy the way this device ranks its symbol map:
BM25 over each file's path and declared names with the same word splitting, stop words,
scoring and tie order, at most 12 locations in 16,000 bytes, over the same files (Git's
non-ignored files without `.git`, `.worktrees`, `node_modules`, `target`, `vendor`,
`dist`, `build`, `coverage`, `output`, `.next`, `.venv` or `__pycache__` folders, at
most 6,000 files, 32 MiB of source read and 20 seconds, then marked `scanTruncated`).
The runner has no parser: line patterns find functions, methods, classes, interfaces,
types, enums, structs and bindings (up to 64 per file) in Rust, TypeScript and
JavaScript, and also in Python and Go, which this device does not analyze. Declarations
split over several lines or written inside strings can be missed or extra, and
locations carry no `related` imports. Locations the ranking finds come first; when there
is room, files that only contain the query's words follow with `match: "text"`, their
first matching line and a preview, which this device does not add. It is offered only
when source context reads are enabled.

The browser tools on the computer start agent-browser (installed in the image at the
version this app bundles) on the computer's own Chromium, so a server the agent starts
there is reachable at `localhost`. The runner looks for agent-browser's program in the
package npm installs for the processor (`@agent-browser/cli-linux-<arch>-gnu`, inside
agent-browser or beside it) and then in agent-browser's own `bin`, where versions before
0.45 kept it, so one `agent.py` serves either image. The tools take the requests the
[task browser](BROWSER-AUTOMATION.md) takes here: one action or `steps`, targets by
selector, `@e` reference or `role` and `name`, `expect`, the `wait_url`, `wait_load`,
`back`, `forward`, `reload` and `upload` actions, snapshot `full`, `depth` and
`max_chars`, screenshot `selector`, `full_page` and `annotate`, and a `network`
inspection. An action answers with `ok`, the address, `changed` and the lines that changed
(or the controls of a new page), `done` for steps, and failed requests and page errors.
These fields are additions: a call with only the fields an older Jackalope sends runs as
before, and no capability or protocol number changed. Three answers differ from this
device's. A snapshot without `interactive` returns the whole tree, as it always has on a
computer. Changed lines are listed as removed then added, not in page order. A click on a
control that pays, sends or deletes is not held for the person; the per-site question below
is the computer's gate. Before opening a site, and on the page each command ends on, the runner asks
this device through `POST /v1/policy` with kind `site`; the computer's own pages
(the protocol's loopback hosts) and non-web addresses are not asked about. This device
answers with the computer's per-site questions and saved decisions (allow for this task,
always allow, decline, never allow, saved under the project), and a page with a visible
password field asks the person to sign in through **Watch / take over** instead; while a
question waits the tool returns that it asked and to call again, and page content is
withheld until the site is allowed. `browser_screenshot` saves its capture as
`.jackalope/artifacts/screenshots/<id>.png` in the computer's workspace and returns that
path, so the agent can open the image. Captures come back with the agent's changes
(added even when the project's ignore files cover `.jackalope`) and are then listed with
the attempt and its review, with the name and address the runner reported.
`browser_navigate` records local pages for review, interactions and tab changes are
recorded in the activity, and an accessibility inspection adds its validation step, as
here.

Policy callbacks have explicit kinds. `tool` decides a tool of a stdio connection that
runs on the computer exactly as `POST /v1/tools/approve` does (see below), and `secret`
answers whether a named [project secret](AGENT-ACCOUNTS.md#project-secrets) is
available to agents on computers, never returning its value. The answer is
`{"behavior":"allow"}` or a denial with a message; the runner treats anything else, an
unknown kind, an error, a device that cannot be reached or no answer within 1,900
seconds, as a denial. What the runner's tools did reaches this device as
`POST /v1/runner/event`, which only adds to the attempt's activity, screenshots and
validation steps.

Connections selected for the task, project and managed all-project ones such as
Composio alike, reach an agent on a computer only when they are on-demand. Before
launch, `mcp::remote_delivery` decides for each:

- every directly delivered connection is withheld: its command, environment references
  and CLI sign-ins exist only on this device. As a second check, the translated command
  keeps only the `jackalope` entry of Claude Code's `--mcp-config` or Codex's
  `mcp_servers` override; a configuration it cannot read stops the launch;
- on-demand HTTP connections, and every on-demand connection of a read-only attempt,
  stay with the broker on this device and reach the agent through the bridge relay, so
  their credentials, OAuth and processes never go to the computer. A read-only attempt
  changes nothing, so this device's copy of the workspace is what its agent reads;
- on-demand stdio connections of a writing attempt run on the computer, in the workspace
  the agent edits, as entries of the agent's own MCP configuration (see below);
- a stdio connection that cannot run there falls back to the broker on this device only
  when it does not use the workspace, and is withheld otherwise.

A stdio connection runs on the computer when its command is a runtime the image has or
installs: `npx`, `node`, `npm`, `python3`, `python` (run as `python3`), `uvx` and `uv`
(installed into `~/.local` on first use), `git`, `sh` or `bash`; a Windows extension such
as `npx.cmd` is dropped. Docker, Podman, Windows shells, paths to programs and other
programs installed on this device cannot run there. Its arguments and environment are
resolved on this device: a value naming the attempt's workspace or the project folder, or
a path inside them, becomes the same path relative to the computer's workspace (the
server's working directory); `${NAME}` is replaced with the project secret of that name
when the secret is available to computers; a value naming another file on this device,
or a `${NAME}` without such a secret, keeps the connection off the computer. A
connection uses the workspace when an argument or value names it or a relative path
(`.`, `./…`, `${workspaceFolder}`, `$PWD`), or when its command or arguments contain a
word such as `filesystem`, `file`, `git`, `repo`, `workspace`, `lsp`, `serena` or
`shell`; such a connection is withheld rather than run against this device's stale copy.

The resolved command, arguments and environment are treated like project secrets
available to computers: they go to the computer only in the run's `run_start` request,
never in the agent's command line, its MCP configuration, logs or activity. The
computer's agent writes each connection to a private file in the run folder, outside the
workspace and so outside the patch, and removes the files when the run ends. The agent's
MCP configuration starts each server through `agent.py mcp-launch <file>`, which runs the
command in the workspace with the connection's environment and without the bridge
variables: Claude Code gets the entries in its `--mcp-config`, Codex gets
`mcp_servers.<name>` overrides after the bridge's own table (with a two-minute startup
timeout for first downloads). Entry names are the connection IDs with only letters,
digits, `-` and `_`. A connection whose program is still missing on the computer (an
unknown command, or uv that cannot be downloaded) is left out and named, with its
reason, in the activity and in the agent's input. A computer whose agent predates these
connections (`run_status` without `runs` of 3 or more) runs without them and the activity says to
update its image.

Activity names every connection that runs on the computer, falls back to this device or
is withheld, with its reason and never its values, and the agent's instructions say the
same. An agent that keeps on-demand connections is told the size limits, once the run
knows its computer's runner. With `artifacts`, results arrive whole up to the broker's
1 MB limit, as on this device. Without it, results above about 480 KB are captured on
this device and returned as a 2,000-character
preview with a `resultHandle` for `read_tool_result`, so they fit the relay's answer limit;
a result that cannot be previewed (an error or non-text content) returns a tool error
asking for a smaller result. A `read_tool_result` page above the limit is refused with
the same advice.

Claude Code on a computer runs with `bypassPermissions` and without Jackalope's
permission prompt tool, so for those attempts the bridge asks before `execute_tool`
runs, over MCP or `POST /v1/tools/execute`, exactly as the local prompt would for
`mcp__jackalope__execute_tool`: a project's "always allow" rule approves it unless the
risk check classes the request as a plain risk, otherwise
auto-approval decides as locally and records `Auto-approved` in the activity, and
anything else becomes the same Allow once / Always allow / Deny question. A denial is
returned as a tool error. `read_tool` and `search_tools` are not asked about, as
locally. Codex keeps its own noninteractive approval policy on a computer, as on this
device.

Tools of stdio connections that run on the computer are not behind the bridge, so for
Claude Code the computer's agent adds a `PreToolUse` hook for them (`--settings`,
matching `mcp__<entry>__.*`). The hook (`agent.py mcp-approve`) sends the tool name and
input through the relay to `POST /v1/tools/approve`, or to `POST /v1/policy` with kind
`tool` when the run has the runner's local bridge, which decides with the same project
rules, auto-approval and question as Claude Code's permission prompt for that tool on
this device and records the outcome in the activity. Anything but an explicit allow,
including a bridge that cannot be reached, denies the call. An input above the relay's
64 KB limit is judged from a 4,000-character preview. Without the bridge relay these
connections do not start for Claude Code. `mcp__jackalope__*` tools and other names are
refused by that route.

A read-only attempt runs with the same read-only CLI settings as locally (Claude Code
without edit tools and without its permission prompt, so tools needing approval are
refused; Codex with `sandbox_mode="read-only"`). It uploads to a run folder of its own
(`~/.jackalope-runs/r<hash>`), so it never shares one with a writing attempt of the same
workspace, and nothing comes back from it: if it changed files on the computer anyway,
the attempt reports how many and they are discarded with its run folder. A read-only
run left behind by lost contact is discarded the same way when planning continues. A computer whose agent predates the relay (a cloud
machine on an old image) runs the agent without the bridge and says so.

Agents on project computers have their own concurrency limit (8 by default, up to 32),
separate from this device's one to six, shared by every computer in the
[capacity pool](#swarms-across-hosts). The project's queue shows it as **On
computers** beside **Concurrent tasks** when the project has a computer, and sets it
through `queue_dispatch`'s `remoteConcurrency`. A run holds its computer against the
idle stop, and the attempt's details show the computer it ran on. On the computer, a run
is owned by a detached supervisor that survives reconnects; if nobody reads it for ten
minutes, for example because Jackalope closed, it is stopped. After a restart the
attempt is interrupted like a local one and is not rerun; continuing it brings back what
its run left on the computer.

## Compute providers

A compute provider runs computers on the person's own account with that provider, which
bills them directly. Several can be connected and used at once. Settings → Computers →
**Compute providers** shows one card per provider with its list price, regions, the
account or organization connected, this month's spend where the provider reports it, how
many computers use it, and its one way to connect; Disconnect is in the card's options
menu and is refused while a computer uses the provider. The computer chooser lists the
same providers: choosing one that is not connected shows its connect action in place,
and a connected one shows its sizes with their price per running hour. Prices are static
list prices kept with each provider; only spend comes from the provider.

| Provider | Connects with | Saved on this device | Computers |
| --- | --- | --- | --- |
| Agent37 (`agent37`) | An API key, checked with Agent37 | `computers/secrets/agent37.bin` | Yes (see [Agent37](#agent37)) |
| Boat (`boat`) | **Sign in with Boat** in the browser | The OAuth grant and login, `computers/secrets/boat.bin` | Yes (see [Boat](#boat)) |
| GitHub Codespaces (`github-codespaces`) | The GitHub CLI's own sign-in | Nothing for the account | Yes (see [GitHub Codespaces](#github-codespaces)) |
| Fly.io Sprites (`fly-sprites`) | A Sprites token for an organization | The token and organization name, `computers/secrets/fly-sprites.bin` | Yes (see [Fly.io Sprites](#flyio-sprites)) |

Every saved connection is a protected record. A provider that cannot create computers yet
keeps its connection and refuses a new computer with "<Provider> computers are not
available in this version of Jackalope yet."; a disconnected one answers "Connect
<Provider> in Settings → Computers.".

**Boat** signs in through Jackalope's public OAuth client (`boatapp_F6js7P2CTdxWFVtic9MRgJ4C`,
authorization code with PKCE S256 and no secret). The browser returns to
`http://localhost:<port>/boat/callback` on any free loopback port, which Boat matches
without the port; the card shows "Waiting for Boat…" with Cancel until it does, for up to
five minutes. Boat may grant fewer scopes than asked (`account.read sandbox.read
sandbox.create sandbox.resume sandbox.stop sandbox.delete-own exec host`); a grant missing
one is revoked and refused with the scopes it lacks. The account name comes from `GET
/api/v1/me`. Access tokens last an hour and each refresh returns a new refresh token that
replaces the old one, so every Boat request takes its token from one function that
refreshes under a lock and saves the new grant before using it; a grant Boat no longer
accepts is forgotten. Disconnecting revokes the refresh token.

### Boat

Each Boat computer is one sandbox on the person's Boat account, in the wallet Boat has
active for that account. It is created with `POST /api/v1/sandboxes` and an
`Idempotency-Key` made from the computer id and kept in `computers/boat.json` until Boat
answers, so a start retried after a lost answer gets the same sandbox and a later
sandbox gets a new key. The body names it `jackalope-<computer name>`, labels it
`jackalope-computer=<id>`, sets `noEnv` so it holds none of the account's environment
secrets and cannot act on the account, and sets its type from the computer's size
(`small`, `default` or `large`; `default` for records without a size). Before creating
it Jackalope reads `GET /limits`: a size the account cannot create is refused with
Boat's reason, and a trial account gets the trial's auto-stop. The sandbox id is kept in
`computers/boat.json`; the pairing secret, viewer password and hosted port addresses in
`computers/secrets/boat-<id>.bin`.

Once the sandbox is `ready`, `idle` or `running`, one command (`POST
/sandboxes/{id}/commands`, its secrets passed in the command's environment, which Boat
keeps out of its command history) waits for Docker and runs the image in container
`jackalope-computer` with `--restart unless-stopped`, the home folder in the named volume
`jackalope-computer-home` (Boat saves named volumes with the disk), the agent on
`127.0.0.1:8765` and the viewer on `127.0.0.1:16080` (Boat uses 6080 itself). The
container is labelled with the image definition; a container from another definition is
replaced over the same volume. The image is the local `jackalope-computer:<definition>`
tag when the sandbox has it, else this version's [published image](#the-image); when
neither exists the build context is sent on the command's standard input and built in
the sandbox under the local tag, which names no registry, so Boat keeps it with the
disk. Then `POST /sandboxes/{id}/host` hosts 8765 and 16080 as private addresses with
`localhost: true`, which relays them to loopback. Jackalope reaches the agent at
`https://<subdomain>-8765.on.boat.dev` with the port's token as `Cookie:
_port_auth=<token>` and the pairing secret as `Authorization`, which Boat passes through;
it sends no `Origin`, which Boat checks on writes. A start waits up to five minutes for
the agent's `hello`.

**Stop** is `POST /sandboxes/{id}/stop`: Boat saves the disk and keeps it at least 14
days. Starting a stopped computer waits out a stop in progress, resumes the sandbox
(moving it to a changed size), runs the same setup, which starts the existing container
if Docker has not, and hosts the ports again. A sandbox whose stopped disk Boat deleted,
or that was cancelled, counts as missing, and the next start creates a new one. Deleting
the computer deletes the sandbox (`X-Ascii-Confirm-Delete`), its record and its secret.
`ready`, `idle` and `running` read as running; starting, stopping, stopped and `error`
as stopped.

Boat's auto-stop counts from each start or resume, not from the last use, and moving it
needs a permission the sign-in does not ask for, so Jackalope's own idle stop stops an
idle Boat computer, as for a local sandbox. Boat's auto-stop is set at each create and
resume only as a backstop for when Jackalope is not running: 8 hours, or off for
**Never**; on Boat's trial, which requires one, 2 hours.

**Watch** and **Take over** open noVNC on the hosted viewer port in the browser:
`/vnc_lite.html?_token=<token>`, which Boat answers by setting its cookie, with the
viewer's options and password in the fragment, which the redirect keeps and the browser
never sends.

The card's spend is this calendar month's machine time at list price: the `cost` of
every sandbox `GET /sandboxes?include=cost,deletedCost` lists plus `deletedCost`, and each
computer's from `GET /sandboxes/{id}/usage?since=<first of the month>`.

Boat's refusals read in plain words: a sign-in Boat no longer accepts and a missing
permission both ask to sign in again (keeping every permission ticked); a missing or
lapsed plan (402, `billing_required`, `subscription_required`) gives Boat's reason and
`https://boat.dev/dashboard?tab=billing`; the trial's limits (two sandboxes at once,
small and default sizes, 25 hours, start rate, 2-hour auto-stop) each say what the trial
allows.

**GitHub Codespaces** uses `gh auth token` when it is needed and never stores it. `GET
https://api.github.com/user` reports the token's scopes in `X-OAuth-Scopes`; without
`codespace` the card shows the exact command `gh auth refresh -h github.com -s codespace`
with a copy button and **Check again**, and without a GitHub CLI sign-in it shows `gh auth
login -h github.com -s codespace`. An answer is reused for ten minutes for the same token.
There is nothing to disconnect; `gh auth logout` signs the CLI out.

**Fly.io Sprites** takes a Sprites token, created at sprites.dev for an organization, and
checks it with `GET https://api.sprites.dev/v1/sprites?max_results=1`, which names the
organization. A Fly.io token (`FlyV1 …`, `fm2_`, `fo1_` or `fm1r_`) is refused as it is
pasted and again before any request: Sprites does not accept it.

### Fly.io Sprites

Each Sprites computer is one Sprite on the connected organization, named
`jackalope-<computer name>-<first 8 characters of its id>` (at most 40 characters, for its
URL's host name). Sprites have fixed resources (8 vCPUs, memory Sprites sizes and grows,
100 GB of disk), so there is no size to choose. The Sprite's name, id, URL and the key of
the agent installed there are kept in `computers/fly-sprites.json`; its pairing secret and
viewer password in `computers/secrets/fly-sprites-<computer id>.bin`.

The first start creates the Sprite (`POST /v1/sprites` with `url_settings.auth: public`;
a name already taken by an earlier interrupted start is adopted), then installs the agent
with the [Linux script](#compute-providers), since Sprites have no Docker. The script and a
small installer go to `/opt/jackalope` with `fs/write`; the secrets go to the root-only
`/etc/jackalope/install.env`, which the install reads and removes, so no secret is ever in
a request address. One `exec` starts the installer detached as root (`sudo -n`; Sprites
run commands as the `sprite` user). It holds the Sprite awake with a Tasks API task
(`jackalope-install`, 30 minutes) while it runs, since a Sprite pauses about 30 seconds
after its last request, and leaves its exit code in `/var/log/jackalope-install.exit`,
which Jackalope reads with `fs/read` every five seconds for up to 25 minutes; a failure
reports the last lines of `/var/log/jackalope-install.log`. Sprites run Ubuntu, whose
`chromium` package is a snap stub that cannot work without snapd, so the script installs
Google Chrome from Google's signed apt repository there and links it as `chromium`.

The agent then runs as the Sprites service `jackalope` (`/opt/jackalope/run.sh` as root,
which runs `start.sh` as `bot`) with `http_port` 8765. The Sprite's URL routes to that port,
and a request to a sleeping Sprite wakes it and starts the service first. The URL is public
because Sprites' URL authentication (`sprite`) takes the `Authorization` header, which the
agent's pairing secret needs; every request without that secret is refused by the agent,
as on a cloud machine. The Sprites proxy reaches the service over the Sprite's network, so
the agent listens on `0.0.0.0` there (`JACKALOPE_AGENT_HOST`, kept in
`/etc/jackalope/computer.env`); the URL routes only that one port to the Sprite. A start
of an installed Sprite only makes sure the service runs and the agent answers `hello`; a
new Jackalope version (a different script) installs again and restarts the service, and a
new Sprite under the same name (another id) is set up from the start.

A Sprite pauses by itself and then costs only its storage, so Sprites computers have no
Stop and no idle stop. Sprites' `running` and `warm` (paused with its processes kept,
resuming in under a second) count as running; `cold` and `suspended` (processes dropped)
count as stopped, and the next agent work starts it, which waits for the agent. A Sprite
that no longer exists (404 or `deleting`) is not created yet. Deleting the computer
deletes the Sprite and its files. There is no viewer: the URL serves only the agent's port.

This month's spend comes from `GET /v1/usage?group_by=sprite`, priced at Sprites' list
prices ($0.0385 per CPU-hour of CPU time used, $0.021875 per GB-hour of memory while
running, $0.000683 per GB-hour of hot storage and $0.000027 per GB-hour of retained
storage), so it is an estimate before plan allowances; per-computer spend matches each
bucket's `sprite_ref` to the Sprite's name. Sprites' errors are shown in plain words: a
refused token, a missing payment method (Sprites' own message with its link), the
organization's limit of running Sprites, creating Sprites too fast and a Sprite that could
not start, with when to try again where Sprites says.

Providers whose machines have no published image or no Docker run the agent through
`computers/linux.rs`: one root script for Debian or Ubuntu that writes the pairing secret
and viewer password to the root-only `/etc/jackalope/computer.env`, then either runs this
version's [published image](#the-image) with Docker, its agent and viewer ports bound to
`127.0.0.1` and restarted with the machine, or, when Docker or the image is unavailable,
installs what the image holds (its Dockerfile's Debian packages, npm tools and
environment, with Google Chrome from Google's signed repository where the `chromium`
package is missing or a snap stub, as on Ubuntu, read from the bundled Dockerfile so it stays the only list, plus this
version's `agent.py`, `protocol.json` and `start.sh` in `/opt/jackalope` and the `bot`
user) and starts `/opt/jackalope/run.sh` unless the provider's own service manager will.
Outside a container the agent listens on `127.0.0.1` (`JACKALOPE_AGENT_HOST`, unless the
provider sets another address, which the script keeps in the environment file), so only
the provider's own route or a forward reaches it. A restarted `run.sh` first ends the
previous start's agent and display. The script holds no secret.

### GitHub Codespaces

A codespace is made from a repository. A project's computer uses the project's `origin`
remote on github.com (HTTPS, SSH or `git@github.com:` forms); a project without one, or
with an origin on another host, is refused with that reason before anything is created.
A bot's computer uses the repository the person picks in the chooser: up to six of their
repositories, most recently pushed first (`GET /user/repos`), narrowed by a search, or
any `owner/name` typed there. The repository is saved in the computer's
`settings.repository` and cannot change afterwards; deleting the computer is the way to
use another. `Provider::prepare` fills it in and checks it when the computer is configured,
including that GitHub offers the chosen size for that repository
(`GET /repos/{owner}/{repo}/codespaces/machines`, which names the sizes it does offer).
The sizes are GitHub's machine types `basicLinux32gb` (2 cores, 8 GB, the default),
`standardLinux32gb` (4 cores, 16 GB) and `premiumLinux` (8 cores, 32 GB), shown at
GitHub's list price; GitHub bills them, and Jackalope reports no spend because GitHub's
billing API needs scopes the GitHub CLI does not ask for.

The first start creates the codespace with `POST /repos/{owner}/{repo}/codespaces`: the
machine type, `idle_timeout_minutes` from **Stop when idle** (5 to 240; Never becomes 240)
and a 30-day `retention_period_minutes`, the longest GitHub keeps a stopped codespace.
GitHub's idle timeout is fixed at creation; a later change to **Stop when idle** applies
only to Jackalope's own sweep. A codespace GitHub has removed is created again at the
next start, without the files the old one held. Its name is kept in
`computers/codespaces.json` and the computer's pairing secret and viewer password in
`computers/secrets/codespaces-<id>.bin`. Once GitHub reports it `Available`, one
`gh codespace ssh -c <name> -- bash -s` runs a setup script read from standard input, so
no secret appears in a process's arguments. It writes the secrets to
`~/.jackalope/computer.env` (mode 0600), waits up to 90 seconds for the codespace's
Docker, and keeps a `jackalope-computer` container that already runs this image with these
secrets (starting it when stopped). Otherwise it pulls this version's [published
image](#the-image) or, when the pull fails, unpacks the bundled build context it carries
and runs `docker build` under the same tag, then runs the container with
`--restart unless-stopped`, the agent and viewer ports bound to the codespace's
`127.0.0.1:8765` and `127.0.0.1:6080`, and the home folder in the
`jackalope-computer-home` volume. A codespace without Docker (a repository whose own dev
container lacks the docker-in-docker feature) is refused with that reason.

The codespace's `https://<name>-<port>.app.github.dev` addresses need a browser sign-in,
so Jackalope reaches both ports through `gh codespace ports forward 8765:<local>
6080:<local> -c <name>` on two free loopback ports. One forward runs per running computer
in its own process group, contained by a guardian that ends it if Jackalope exits without
cleaning up. A supervisor restarts it on the same ports when it exits, after 1, 2, 4 … up
to 30 seconds, and gives up after five exits within 20 seconds of starting; the next agent
request or viewer opens a new forward. `Provider::close` ends it before a stop, an idle
stop or a delete and at quit. The agent is `http://127.0.0.1:<local>` with the pairing
secret, and **Watch** and **Take over** embed noVNC from the other local port. A stopped
codespace starts again with `POST /user/codespaces/{name}/start`; GitHub's `Available`
reads as running, `Shutdown`, `ShuttingDown`, `Starting`, `Queued` and its other states
as stopped, and a codespace GitHub no longer has as not created. **Stop** is
`POST /user/codespaces/{name}/stop` and deleting the computer is
`DELETE /user/codespaces/{name}`.

GitHub's answers read plainly: a missing `codespace` scope gives `gh auth refresh -h
github.com -s codespace`, a missing or expired sign-in gives `gh auth login -h github.com
-s codespace`, and a missing GitHub CLI, Codespaces turned off for the repository or its
organization, a spending limit or used-up included hours, a machine type GitHub does not
allow, a repository the sign-in cannot see and too many codespaces each say so.

## Agent37

Agent37 computers run on the person's own Agent37 account and bill to its balance.
Settings → Computers (or the computer chooser) takes one API key (`sk_live_…`), checked
with Agent37 before it is saved in protected storage (`computers/secrets/agent37.bin`),
and shows this month's spend from `GET /v1/usage`. The key cannot be removed while an
Agent37 computer exists.

The first start creates a template named `jackalope-computer-<hash>` (the local image
tag's hash) in the workspace. It first registers this version's [published
image](#the-image) by registry import (`POST /v1/templates` with its `image_ref`), which
Agent37 copies once and pins by digest. When that import is refused (no published image
for this version and definition, or the package is not public) it falls back to
Agent37's template builds: the build context is uploaded, built on Agent37 and published
to the workspace. A changed image definition makes a new template. Each
computer is one instance from that template, created with its own pairing secret and
viewer password in its environment, the size chosen for it (2 vCPU with 4, 8 GB or 4 vCPU
with 8, 16 or 32 GB; Agent37's default 2 vCPU and 4 GB for records without a size), and
with auto sleep after its idle stop time
(Agent37 accepts 5 minutes to a day; Never turns auto sleep off). The instance id is
kept in `computers/agent37.json` and its secret in `computers/secrets/agent37-<id>.bin`.
Jackalope reaches the agent at `https://<instance>-8765.agent37.app` with
`X-Agent37-Key` for Agent37 and the pairing secret as `Authorization`. Any request
wakes a sleeping instance. **Stop** stops the instance; deleting the computer deletes the
instance and its files. There is no viewer for Agent37 computers yet.

**Jackalope-hosted** is listed as coming soon. Its provider exists so saved records and
settings have a stable name, and every operation reports that it is not available.

## Providers and the in-sandbox agent

`commands/computers.rs` owns the index (`task-runs-v1/computers/computers.json`, written
atomically; an unreadable file is preserved and blocks changes), secrets, background
starts and the bounded wait for them, cached connections, run routing,
`computer_request`, `computer_exec` and the app commands. `computers/usage.rs` owns
activity, run and viewer holds, the idle sweep, the quit stop and the quit preference.
`last_used_at` in the index is rewritten at most every five minutes; idle time itself is
kept in memory. Records from newer builds with unknown providers load and report
unavailable. A provider implements the `Provider` trait:

| Method | Contract |
| --- | --- |
| `label` | The provider's name as people see it, also in `/computer` |
| `capabilities` | `stop` (Stop is offered), `idle_stop` (Jackalope's idle sweep stops it; otherwise the provider's own schedule applies), `viewer` (Watch and Take over), and `resources`, its sizes with id, label, CPUs, memory and list price per running hour |
| `check` | Whether a new computer can be given to it before its record is saved: its account is connected, or its paired machine exists |
| `prepare` | Completes and checks the settings before the record is saved, such as the repository a codespace is made from (from a project's folder when none was chosen) |
| `platform` | The system it runs; the Linux image unless the provider knows otherwise |
| `close` | Ends anything this device keeps open for the computer, such as a local port forward, when its connection is released (stop, idle stop, delete) and at quit |
| `available` | Whether it can be used now, with the reason when not |
| `state` | Missing, stopped or running |
| `start` | Create the machine and its persistent home when missing, then start it; report progress |
| `stop`, `delete` | Stop it; remove it and everything it stored |
| `transport` | A `Transport` that sends one protocol request and returns its result |
| `viewer` | A noVNC address for watching or taking over, if one is reachable; the app embeds only `http://127.0.0.1` addresses and opens others in the browser |
| `devtools` | A DevTools endpoint reachable from this device, if any |

`computers/docker.rs` (`local-docker`), `computers/remote.rs` (`remote-machine`),
`computers/agent37.rs` (`agent37`), `computers/boat.rs` (`boat`),
`computers/codespaces.rs` (`github-codespaces`) and `computers/sprites.rs`
(`fly-sprites`) are the implementations, registered in `provider`. Shared code and the
app read a computer's provider only through these methods and the status they fill
(`providerLabel`, `canStop`, `idleStop`, `viewer`), never by name.
`ComputerSettings.size` holds the chosen size id; it is checked against the provider's
sizes when the computer is configured and is absent from records saved before sizes.

A provider with an account to connect also implements `Account`
(`computers/accounts.rs`): `info` (its id, label, connect kind `token`, `oauth` or
`github-cli`, pitch, list price, regions, sizes, default size, the token field with
prefixes it refuses, and whether this version creates its computers), `chooses_repository`
and `repositories` (whether each computer is made from a repository the person picks, and
their repositories), `view` (the
connection as saved, with account, a problem and a command that fixes it), `check` (asked
of the provider again), `disconnect`, `usage` (this month's total and per-computer spend,
or none without a billing API), `set_token`, `oauth` and `signed_in`. The app commands are
`computer_providers`, `computer_provider_check`, `computer_provider_usage`,
`computer_provider_repositories`,
`computer_provider_token`, `computer_provider_oauth_begin`,
`computer_provider_oauth_complete`, `computer_provider_oauth_cancel` and
`computer_provider_disconnect`; the older `computer_agent37*` commands still work.
`commands/oauth_loopback.rs` is the browser sign-in any provider's public OAuth client
uses: one waiting sign-in per client, the state checked on return, the granted scopes
read from the token answer, and `fresh`, which refreshes a rotating grant under the
client's lock and saves it before its access token is used. Cloudflare's sign-in shares
its helpers. `computers/runs.rs` is the run protocol client,
command translation and patch handling, `computers/relay.rs` the bridge relay,
`computers/runner.rs` runner capabilities and tool placement, `computers/pool.rs` the
capacity pool, host health and the placer (with `coordination/hosts.rs` refreshing it,
working out each fork's needs and retrying lost hosts), `computers/policy.rs` the
answers to the runner's policy callbacks and events, `computers/sync.rs` the Git bundles
of `git-sync`, `computers/artifacts.rs` the artifact transfers,
`computers/credentials.rs` the agent sign-ins for computers, `computers/platform.rs`
what each computer runs (`os`, `arch`, Xcode) and which projects need Xcode,
`computers/mac.rs` the Mac setup script,
`computers/provider_proxy.rs` the provider requests of runs that keep their API key here, and
`tasks/runner/remote.rs` the attempt side of an agent on a computer, one of the two
runners behind `tasks/runner.rs` (see [the runner](#the-runner)).
`desktop_control/computer.rs` runs desktop actions on a computer and
`computers/browser.rs` attaches the computer's browser to the task browser before the
bridge's browser tools first start it (`browser::route`), gated by the same site questions, which also answer a runner's
`site` callbacks.

`protocol.json` holds the values both sides of the protocol read: protocol numbers,
capability and run action names, transfer and relay limits, the runner-served tools and
routes, the Git identity, repository search bounds, the browser page probe and limits,
loopback hosts, the screenshot folder, named keys and the error codes a failed request
carries beside its message (`failed`, `unsupported`, `permanent`). The desktop reads it
from the bundled resources and `agent.py` from beside itself in the image.

`agent.py` uses only Debian's Python with Pillow, pyatspi, `xdotool`, `wmctrl`, `xclip`,
`scrot`, and agent-browser for the runner's browser tools; on a Mac it needs only the
system Python (3.9 or later) and Git (see [a Mac](#a-mac)). `hello` also reports `os`
and `arch`, and on a Mac `xcode` (`developerDir`, `version`, `build`, `source` and up to
32 available simulator `runtimes`, newest first, or `null`), resolved again at most
once a minute. It answers the helper protocol's `hello` (`protocol: 1`) and `list`,
`snapshot` (AT-SPI elements with screen bounds, at most 300, password text protected),
`screenshot` (base64 PNG, optional `thumb` width), `click`, `double_click`, `right_click`,
`drag`, `scroll`, `type`, `set_value`, `press` (`chord` with modifiers and key), `focus`,
`open_app`, `clipboard_read`, `clipboard_write`, `open_url` and `exec`. `hello` and
`run_status` also report `runs: 4` and `capabilities` (the `CAPABILITIES` list, one name per line, without
`browser` when agent-browser is missing) for the run actions, which need no display: `workspace_put` (one
base64 chunk at a byte offset; the final chunk carries the archive's SHA-256, unpacks
it rejecting absolute, `..`, `.git` and outside-pointing link entries, and commits it as
the base), `run_start` (a command with environment and standard input under a detached
`agent.py supervise` process, optionally with the bridge relay and with `mcp`, the
selected stdio connections, at most 16, and with `local`, the tools the runner serves and
the saved check; the specification holding credentials is deleted once read, and the
result lists connections that could not start and the tools the runner serves),
`run_read` (output after byte offsets and up
to eight waiting bridge requests, each handed over once unless `reclaim` asks again,
waiting up to five seconds, with the exit once both streams are read), `run_answer`
(one bridge answer, inline or as a named artifact, or one piece of a streamed provider
answer at a byte offset, reporting `delivered: false` once the agent stopped waiting), `run_status` (whether the run exists,
was uploaded, synced from a bundle and started, and its exit), `run_stop`,
`workspace_diff` and `workspace_get` (the binary patch from
the base, including anything the agent committed) and `run_remove` (for a synced run
also its worktree, branch and refs). With `artifacts`: `artifact_stat`, `artifact_put`
(one chunk at an offset, 0 restarting; the chunk that completes the announced size
checks the SHA-256 the artifact is named by) and `artifact_get` (a chunk from an
offset). With `git-sync`: `sync_status` (the base commits a project's repository holds),
`sync_checkout` (verify and fetch an uploaded bundle, check the snapshot's parent is the
named base, check the worktree out and unpack the side tar) and `sync_result` (the
result bundle with the snapshot, and the `.jackalope/artifacts` manifest). Runs of one
project take a lock on its repository while they change it. The supervisor
holds a lock on the run's `owner` file for its life; a started run whose lock is free and
which has no exit (its computer restarted) is recorded as `interrupted`. An agent from
before these actions reports `runs: 1` and answers `run_status` as unsupported; one from
before stdio connections reports `runs: 2` and no `runs` in `run_status`; one from before
the runner reports `runs: 3` and no capabilities, and keeps the tar and patch. Run
actions keep their state in files under `~/.jackalope-runs` and do not take the HTTP
agent's lock that serializes desktop actions. Snapshots and
screenshots report the active window and, when Chromium is in front, its current page
URL as `site`. `start.sh` starts Xvfb (1280 × 800 by default), a private D-Bus session,
the AT-SPI bus, Openbox, x11vnc with noVNC when a viewer password is set, Chromium with
remote debugging, and the HTTP agent when a pairing secret is set.

## The image

The image is Jackalope's own definition; it uses no Cua code. It installs Debian
packages, including Chromium, Xvfb, Openbox, x11vnc, noVNC and websockify, under their
own licenses, plus Git and Node with the Codex CLI and agent-browser (at the version the
desktop bundles, checked in `build.rs`) from npm for agents on a computer.
Claude Code's license does not allow redistributing it, so it is not in the image. The
first run that needs it installs `@anthropic-ai/claude-code` from npm into the home
volume (`~/.local`, first on `PATH`) within 100 seconds, which needs networking. The
first run with a connection that needs `uvx` or `uv` installs uv the same way, from the
uv release pinned in `agent.py` (`UV_VERSION`) for the computer's processor and system
(x86_64 or aarch64 Linux or macOS, at most 128 MB). The archive must match the SHA-256 recorded beside the
version (`UV_SHA256`, copied from that release's published `.sha256` assets and
`dist-manifest.json`); any other download is refused and nothing is installed. Moving to
a new uv release means updating the version and all four hashes together. The image has no
Docker.

The image's definition hash covers `Dockerfile`, `start.sh`, `agent.py` and
`protocol.json`, so any change to the runner or the image definition, including the uv
pin, gives a new
`<version>-<hash>` tag. A local sandbox pulls or builds the new image and is recreated
from it at its next start, Agent37 gets a new template (see each provider above), and a
cloud machine keeps its old image until its owner runs the new tag. A Mac keeps the
agent its setup script installed until the new version's script runs there.

`.github/workflows/computer-image.yml` publishes the image for linux/amd64 to
`ghcr.io/jackalope-dev/jackalope-computer` on every push to `beta` or `stable` and on
manual dispatch; it has no pull request trigger and pushes with the workflow's
`GITHUB_TOKEN` (`packages: write`). `scripts/release/computer-image.mjs` reads the
repository from `REPOSITORY` in `commands/computers/image.rs`, the version from the
desktop `Cargo.toml` and the definition hash from the same files as
`docker::image_tag`, and tags the image `<version>-<hash>`, `<version>` and
`sha-<commit>`; the run summary records the pushed digest. The app only uses
`<version>-<hash>`, so it never runs an image whose definition differs from its own.
Before pushing, the workflow checks that the image keeps
`/usr/share/doc/<package>/copyright` for its Debian packages (the slim base keeps them),
`/usr/share/common-licenses/Apache-2.0`, the Codex package, agent-browser's program and
`/usr/share/doc/jackalope-computer/NOTICE`, and does not contain Claude Code. Labels
record the source, revision, version and definition. The package must be public for
anonymous pulls and Agent37 imports; set that once in the package's settings.

## Checks

`cargo test --manifest-path apps/desktop/src-tauri/Cargo.toml --lib computers::` covers
records and compatibility, settings bounds, one machine per bot, the hosted refusal,
Docker detection messages, container arguments, loopback ports and viewer URLs, the
image tag, cloud address and secret validation, the idle stop choices and their
exclusion from the container configuration, idle decisions and status text, viewer
holds and the quit preference. `cargo test … --lib computers::runs computers::relay
tasks::runner` covers command translation with and without the bridge relay,
credentials, the workspace archive with copied setup files, chunked upload and patch
checks, line splitting, patch application, the read-only run name, and the relay's
refusals, the computer's browser and read-only access, and
forwarding with the attempt's credential; `tasks::runner::remote` also covers when stdio
connections start with a run and that activity and instructions carry no values;
`tasks::runner` runs one launch through the local runner (a real agent process) and the
remote runner (a stand-in protocol 4 runner) and checks that both record the same result,
deliver the same input apart from the placement instructions and place every tool from
the same table, and `tasks::runner::record` that both record the same tool events;
`mcp::tests` covers the connection policy for computers (where each connection runs,
command and path translation, `${NAME}` secrets, fallback and withheld reasons, values
kept out of `Debug`); `bridge::permission` covers which tools the approval route accepts; `computers::runner` covers capability
negotiation, including the protocol 3 fallback and reported `slots` and their bounds,
the device runner and attached placements,
and where each tool runs and which reach the
tool list for each capability set; `computers::relay` also covers forwarding only control
tools for a runner with the local bridge; `computers::policy` covers the policy kinds,
secrets answered without values, untrusted event text and finding returned screenshots;
`agent_context` covers the Jackalope context in the archive and its exclusion from
returned patches; `computers::sync` covers the bundle round trip against a stand-in
runner repository, deltas against the commits it holds, the snapshot staying out of the
person's repository, context edits left out, conflicts and bad bundles leaving the
workspace unchanged, the workspaces that go as files, artifact paths, a session that
syncs and brings back saved output, and older runners keeping the tar and patch;
`computers::provider_proxy` covers the token replacing the key in the run, the saved key
replacing every credential the computer sends, wrong, expired and revoked tokens, the
route allowlist against encoded, double-encoded, backslash, dot-segment, query and
fragment tricks, the size limit, error answers without the key and within the piece
limit (including invalid UTF-8), the forwarded betas, refused OpenAI background
responses and hosted tools, sign-ins from one credential read (a failed read and a
credential changed in between), Claude Code sign-in tokens staying on the current path,
streaming from a stand-in provider in order as events arrive, holding the provider back
while the runner is slow, and stopping when told; `computers::relay` also covers joining
stream pieces, abandoned streams leaving nothing behind, unsent pieces staying in order
and the limit on concurrent streams; `tasks::runner::remote` covers a refused piece
ending only its own stream;
`computers::artifacts` covers chunked uploads, resuming, skipping stored artifacts,
resumed downloads, hash mismatches and large bridge answers; `mcp_broker` covers
lifting the result limit;
`coordination::eligibility` covers the
separate concurrency for computer projects and planned work spread across the pool while
other queued work keeps its host; `computers::pool` covers placement by requirements,
secrets and connection boundaries, the project's choice, load balancing with a pinned
computer, per-host and shared limits, lost hosts and retries, the default matching the
placement from before the pool, saved choices and health, and saved health across a
restart (including unreadable files); `coordination::hosts` covers
which failed forks are retried after a lost host and where the retry goes; `tasks::runner`
also covers recording the chosen host once, continuations returning to their host, a
computer that does not answer becoming a lost host, **Computers only** keeping placed
forks off this device (at launch and in routing), and changes left on a lost computer
being saved, never applied, by the sweep or by a later attempt of the workspace, while a
continuation still brings them back; `computers::agent37` covers keys, instance
creation bodies (including sizes), states, errors and the template build context;
`computers::accounts` covers every provider's details and registration, computer counts,
refusing to disconnect a provider in use and the messages of a disconnected one;
`computers::boat` covers the sign-in address, refused scopes, `/me` and saved grants,
the create and resume bodies, sizes, the trial read from `/limits`, state mapping, error
messages, the create key, hosted port addresses, the viewer address, the setup script and
a transport sending the port cookie and pairing secret without `Origin` to a local
stand-in; its ignored `live_round_trip` (`JACKALOPE_BOAT_LIVE=1
JACKALOPE_BOAT_TOKEN=<token with the sign-in's scopes>`) creates, uses, stops, resumes and
deletes a real sandbox;
`computers::codespaces` covers the `codespace` scope and the exact commands, reading a
repository from every GitHub remote form and refusing others, the create body, sizes and
idle timeout, machine types GitHub does not offer, state mapping, GitHub's refusals, the
setup script and its failures, and the `gh` arguments; its ignored
`live_codespace_round_trip`, run with `JACKALOPE_CODESPACES_LIVE=1`, creates a real
codespace from `Ghosts/job-hunting-resources`, reaches the agent and viewer over the
forward, stops and starts it and always deletes it;
`computers::sprites` covers refusing Fly.io tokens before any request, reading the
organization, Sprite names, the create, install and service requests, the exec exit
frame, state mapping, plan and capacity errors and usage pricing, and has an ignored live
round trip (`JACKALOPE_SPRITES_LIVE=1 cargo test --lib sprites_live -- --ignored
--nocapture`, reading the token from `scratch/compute-providers/sprites-token`) that
creates, installs, calls, lets sleep, wakes and deletes a real Sprite; `computers::linux` covers the install script carrying this version's
agent and the Dockerfile's packages, the loopback ports and agent address, and valid
shell; `oauth_loopback` covers the consent address, PKCE, the state check, granted scopes,
per-client sign-ins and saving a rotated grant before it is used.
`node scripts/verification/verify-compute-providers.mjs` renders Settings → Computers and
a bot's computer chooser with a fake native bridge: each connect kind (a refused Fly.io
token, waiting for and cancelling Boat's browser sign-in, the Codespaces command), the
options menu from the keyboard, spend in the computers list, a size sent with a new
computer on Agent37 and on a connected Boat, a codespace's repository searched, typed and
chosen from the keyboard for a bot and read from the project (or refused) for a project,
light and dark at 1280, 960 and 680 pixels.
`computers::platform` covers reading `os`, `arch` and Xcode from `hello`, records
without them reading as Linux, and which projects need Xcode; `computers::tests` covers
a paired machine keeping what its agent reported; `computers::pool` also covers Xcode
work staying off computers without Xcode, its fallback to this device and its refusal
under **Computers only**; `tasks::runner` covers a project computer without Xcode
refusing an attempt of an Xcode project; `computers::mac` covers the setup script
carrying this version's agent and protocol without a secret and, on macOS, running its
installer against a scratch home with `launchctl` and `curl` stubbed.
`computers::image` covers the published reference and the definition hash shared with
`node --test scripts/release/computer-image.test.mjs`; `computers::agent37` also covers
the template import body and its fallback.
`python3 apps/desktop/scripts/computer-agent.test.py` (POSIX, for example in WSL) covers
the on-demand CLI install and the run actions: upload, run, read, stop, the orphan stop, committed changes, unsafe
uploads, the bridge relay's hand-over and answers, a run whose supervisor died, stdio
connections (private launch files, Claude Code and Codex configuration, values absent
from the command line, run files and patch, request validation, uv install, the pinned
uv download refusing an archive whose hash differs, and the `python` stand-in), the
approval hook, and the runner: capabilities, `slots` from the machine size, container
limits and the override, `local` validation,
workspace tools answered on the computer while control tools are relayed, the saved check
and its reuse, stall and stored output, source reads, declarations in each language and
repository search ranked like this device's with plain text matches after them, policy
callbacks that allow only an
explicit allow (including no answer), site questions skipped for the computer's own pages,
and screenshots saved in the workspace and returned even when ignored; the Mac mode
(`hello` with `os`, `arch` and Xcode, Xcode resolved past the Command Line Tools and
`DEVELOPER_DIR` set only then, desktop actions unsupported while `exec` runs, a Mac
without Xcode, the macOS uv download); provider requests
streamed through the relay (chunked request bodies, headers kept or dropped, pieces sent
again or out of order, a stream the agent left being forgotten, size and browser
refusals); artifact resume,
deduplication and hash checks, the git-sync round trip (checkout, history, context and
setup files kept out of the result, artifacts, deltas, cleanup), refused snapshots and
large answers delivered from an artifact. The
opt-in `local_docker_computer_round_trip -- --ignored --nocapture` builds the image,
starts a computer, takes a screenshot and snapshot, runs a command, checks the home
volume survives a restart, runs a stand-in agent on an uploaded workspace with a copied
setup file and one relayed bridge call, applies its changes, and deletes everything; it
needs Docker and network access. These do not establish installed-app acceptance on each
operating system, Docker variant or cloud provider, real Claude Code or Codex runs on a
computer, bridge tools used by a real agent there, stdio connections and their approval
hook in a real Claude Code or Codex run there, the runner's local bridge and agent-browser
in a built image, lost-contact recovery against a real computer, Git-synced workspaces
and artifact transfers against a built image from Windows and macOS hosts, a swarm spread
across this device and several real computers, a live Agent37 account, a Boat computer
created, resumed and deleted on a live account, a Sprites computer on a live organization,
or a real Boat sign-in, GitHub CLI scope check or Sprites token in the installed app.
