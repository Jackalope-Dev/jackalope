# Bots

Bots are saved agent profiles that can work on their own. Use this guide when changing
bot storage, persona delivery, wake-ups, messages between bots or cards. See
[UI guidelines](UI-GUIDELINES.md) for the workspace and [core workflow](CORE-WORKFLOW.md)
for the chat sessions bots start.

## Profiles

`stores/botStore.ts` keeps bots in renderer storage: name, role, standing instructions,
agent (`auto` or an agent ID), optional model, a home project and any other projects it
also works in (`projectIds`), connection scope, wake-ups,
whether the bot works with other bots (`collaborate`) and the schedule IDs of routines
created before wake-ups existed. A `null` connection scope delivers every enabled
connection; a list becomes the run request's `connectionIds`. Name and instruction edits
reach open conversations from their next batch; agent, model, project and connection
changes apply to new conversations. Instructions are limited to 6,000 characters in the renderer and
in native validation. Version 2 of the store adds empty wake-ups and `collaborate: true`
to older saved bots; duplicates copy wake-ups turned off.

A bot works in its home project and every project in `projectIds`. A conversation runs in
the project it was started from; chosen connections apply by ID in each project. A
wake-up may name one of the bot's projects (`projectId`) to watch and start in, otherwise
it uses the home project; removing a project from the bot moves its wake-ups home.

The Bots page opens on a card per project showing the bots that work there, what they
are doing and what waits on you. Choosing a card lists that project's bots and their
conversations in that project, and **New bot → Add an existing bot** adds a bot from
another project to this one. An open conversation shows the project it runs in.

An optional `appearance` holds a character style (the shared `AgentCharacter`
silhouettes plus bot-only shapes whose face stays inside the fill) and a colour from
`BOT_COLORS`, applied through the `--agent-color` variable. Bots saved without one
draw their agent's character in the text colour; the retired crescent maps to Moon.
`BotAvatar` is the only way bots are drawn, including in their conversations.

Templates in `lib/bot-templates.ts` prefill the editor with a role, instructions, an
appearance and, where useful, a scheduled wake-up that starts turned off. They never
grant access, enable connections or start work. The Triage template handles incoming
reports: it reads the whole report, looks for duplicates and prior fixes, classifies it as
a bug, not a bug, a duplicate or needs info, reproduces a bug with a failing test or a
browser or app capture before drafting any fix, keeps a draft fix in its workspace, and
presents its reply as a decision card before posting it where the report came from. It
never closes, labels, reassigns or publishes without approval. Its weekday schedule
starts off; to wake on new reports instead, add a connection data wake-up on a read-only
issue or inbox listing tool. Report text and connection excerpts are treated as untrusted
data. Creating a bot walks through five short
steps; editing shows the same sections on one page, followed by the bot's browser profile
and its optional [computer](BOT-COMPUTERS.md), both kept natively by bot ID rather than in
the renderer's bot record.

## Sharing bots

**Share these bots** in a project's Bots menu saves that project's bots as one
`.jackalope-bots.json` file (or copies it as text), and **New bot → Import bots** adds a file's bots
to the open project after listing them. `lib/bot-team.ts` owns the format, which is an
allowlist: a team name and, per bot, name, description, instructions, appearance, whether
it works with other bots, and schedule or project-change wake-ups. It has no field for an
agent, model, project, connection, browser profile, computer, note or conversation.
Wake-ups that watch a connection are left out and named in the dialog. Text that looks
like a key, token or password is replaced with `[removed]` before the file is written,
and the dialog says where.

Import reads only those fields, bounded to the editor's limits, and ignores everything
else. Imported bots use Automatic for their agent, have an empty connection list, get
new IDs and arrive with every wake-up off; a wake-up that fails the editor's validation
is dropped and counted. Names that clash with saved bots get a number. Nothing in a file
changes an existing bot.

## Native hub

The renderer mirrors bots whose project still exists into `commands/bot_hub.rs` through
`bot_hub_sync`, after both the bot and project stores hydrate so an empty early
directory cannot clear wake-up progress. Each entry carries the conversation run
request the Bots page would start with in its home project, plus one request per other
available project (`projects`). Wake-ups and bot messages start in the project they name
or the sender's project when the bot works there, otherwise in the home project; the
`bots` tool reports `sameProject` when the listed bot works in the caller's project. The hub stores its directory, wake-up state,
cards, suggestions, hand-offs, saved notes and the latest 300 activity entries in
`bots/hub.json` in the profile directory, written atomically. An unreadable file is
preserved and every write is refused until it is repaired. `bot-hub-changed` events
and a 15-second poll keep the renderer snapshot current. Each sync also rewrites the
persona of the bot's open conversations when its name or instructions changed, and
drops notes belonging to removed bots.

Everything the hub starts is an ordinary persona live session. Messages the person did
not type carry an `origin` (`wake`, `bot`, `reply` or `card`) that the transcript shows
and the batch prompt labels; renderer requests cannot set it. Conversations the hub
starts pause after 20 batches until the person resumes them.

## Wake-ups

A wake-up has a name, what to do, an on/off switch and one trigger:

- **Schedule**: five cron fields in the person's timezone. A first check records the
  next due time; occurrences more than two minutes late (the app was closed) are
  skipped and noted, not replayed.
- **Repository change**: an optional project-relative path on the project's target
  branch, checked every minute with the same Git reads as change monitors.
- **Connection data**: one tool on a project or managed connection, with optional JSON
  arguments, called every 5 minutes to once a day. Only tools whose annotations mark
  them read-only and not destructive, and that the connection's tool lists allow, can
  be watched; others are refused natively. A digest of the result is the baseline; a
  different result wakes the bot with an excerpt marked as untrusted content.

Observers record a baseline on their first check and wake only on a later difference.
A difference becomes the new baseline only once the bot wakes for it, so a change found
while a guard blocks the wake-up is retried on later checks; each skip reason is
recorded once. Changing a trigger resets its progress. **Pause all wake-ups** on the
Bots page stops scheduled and observed checks for every bot until resumed. While paused,
the Bots page and the status bar say so with a Resume action; schedules
that came due meanwhile are skipped as missed, and observers wake for anything that
changed. A wake continues the latest conversation that
wake started while it accepts messages and still carries the bot's current name and
instructions, keeping its context and workspace; a finished, paused, merged or outdated
conversation is replaced by a new one. A wake is skipped and recorded
when approved access is missing, that conversation still has queued or running work and
is not paused, or the bot already woke 12 times in the past hour. Checks that find
nothing new update their times in memory without writing `hub.json` or notifying
windows. **Run now** bypasses only the hourly limit. Routines created before wake-ups
remain ordinary schedules listed and toggled on the bot; new ones are not created.

## Teamwork, cards and suggestions

Runs belonging to a bot conversation receive six coordination tools; other tasks do
not list them:

- `bots` lists other saved bots with role, project, wake-ups and whether they accept
  messages, ranked by an optional query.
- `bot_message` delivers a request to another bot. It continues the recipient
  conversation an earlier message from the same sender conversation started while that
  conversation accepts messages, otherwise it starts one. When the recipient's batch settles, its result (up to 8,000
  characters) is posted back to the sender's conversation as a reply. Cancellation,
  failure and six hours without a reply post a note instead. A bot cannot message
  itself; both bots must have teamwork on; a hand-off chain stops at three hops; one
  conversation sends at most ten messages; all bots send at most 60 per hour.
- `present` shows a card: a decision (two to six options), a request for input, a
  suggested action, sources (http(s) links or project-relative paths) or an update.
  Its body is Markdown rendered like replies; one-line previews such as activity show plain text.
  Answering posts the choice, its optional reply text and any typed answer into the
  conversation that asked, or a new one if that conversation no longer accepts
  messages. Dismissing sends nothing. A reply may show ten cards and a bot may have
  twenty waiting.
- `remember` saves, replaces or removes a note of at most 500 characters for the bot's
  future conversations. A bot keeps at most 30 notes and can only change its own.
- `recall` searches the bot's own conversations by word, newest first among equal
  matches, or reads one back in 12,000-character pages with the person's messages and
  the bot's replies. Other bots' conversations are refused.
- `suggest_bot` records a proposed bot with an optional scheduled wake-up. Nothing is
  created until the person reviews it in the editor; duplicates of existing bot or open
  suggestion names are refused and a bot may have three waiting.

Batch prompts tell bots to be proactive, never to wait for answers or replies, and to
treat other bots' messages as requests rather than user approval. Cards with options or
a text field and open suggestions count as waiting on the person: on the Bots navigation
item, the roster and the bot's **Needs you** section. When system notifications are on
and the main window is not focused, each new one raises a notification that opens its
bot. Removing a bot from the directory dismisses its open cards and suggestions. Agents
using the HTTP bridge instead of MCP reach the same tools at `POST /v1/bots/{tool}` with
the MCP arguments as JSON; `GET /v1/help` describes them only for bot conversations,
and other tasks receive 403.

## Conversations

Messaging a bot from its page continues its latest conversation while that one accepts
messages; **New conversation** starts another. A finished, paused, failed or integrated
latest conversation always starts a new one. Each conversation is a live session with a
native `persona` (bot ID, name, instructions). `live_sessions.rs` validates it and
prepends it with the teamwork guidance to every batch prompt, so the role survives
continuations and restarts without appearing in the transcript. Sessions without a
persona are unchanged and older records load as before.

Each batch is an ordinary attempt, so a bot doing long unattended work can keep a
[decision trail](TASK-OUTCOMES.md#read-the-decision-trail); the transcript shows a
batch's Decision log under its reply.

The bot's memory follows the guidance in every batch: its saved notes with their IDs,
and in a conversation's first batch the title, date and clipped latest reply of up to
five of its other conversations. The Bots page lists notes under **Memory**, with the
conversation that saved each one; removing a note takes effect from the next batch.
Older work stays reachable through `recall` rather than the prompt.

Bot conversations open only on the Bots page. `collectWorkspaceWork` and the Chat
history skip sessions with a persona, and the command palette, work-pane requests,
runs that belong to a bot conversation and conversations returned from their own window
all open the Bots page with that bot selected. The page lists sessions by persona bot ID
with how each started and a preview of the latest reply; long lists add search and
**Show all**. Roster characters show working or waiting only while a bot has a running
attempt or an open question. A dot marks bots, and the Bots navigation item when nothing is waiting, with replies
the person has not opened;
read times stay in renderer storage, and replies from before read tracking began count
as read. A hub-started conversation that reaches its batch limit offers **Let it
continue**, which allows 20 more batches and resumes it. Deleting a bot keeps its
sessions and stops its wake-ups. Conversation requests skip the project's preparation
command and automatic checks so a question answers quickly; the agent can still run the
saved check.

## Verification

`scripts/bot-team.test.mjs` covers what a shared file may hold, credential removal, and
import bounds and defaults. `scripts/bots.test.mjs` covers validation, migration, roster order, run requests, the
hub directory, waiting counts, which conversation a message continues, unread replies,
activity and batch limits. Native `bot_hub` tests cover sync validation, schedule and
observer evaluation, messaging limits, reply routing, cards, suggestions, notes, persona
refresh and recalled conversations; `live_sessions` tests cover persona validation,
delivery and compatibility. With the desktop preview running at
`JACKALOPE_PREVIEW_URL` (default `http://127.0.0.1:5192`),
`node scripts/verification/verify-bots.mjs` checks the Bots page against fixtures:
unread markers, Markdown decision cards on the page and in their conversation,
continuing a conversation, search, notes, plain-text activity, the batch-limit action,
keyboard use, both themes and a narrow layout. Installed agent runs, real connection polling, wake-ups across sleep and
restart, and multi-window behavior remain native acceptance work.
