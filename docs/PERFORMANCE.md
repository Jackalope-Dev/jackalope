# Desktop performance

This guide describes persistence and rendering contracts and repeatable checks.
Keep benchmark results and machine-specific receipts outside tracked source.

## Repeatable checks

Run the native fixture with:

```powershell
cargo test --locked --manifest-path apps/desktop/src-tauri/Cargo.toml --lib --no-default-features performance_baseline -- --ignored --nocapture
```

The fixture uses a disposable directory and no provider calls. It measures current
summary reads, durable output saves and history reload. The ordinary native tests
cover journal recovery, failed-save retry, admission barriers and detail selection.

For rendered browser checks, use the existing desktop development server and set
`JACKALOPE_PREVIEW_URL`, or build and serve the isolated production fixture:

```powershell
node scripts/verification/performance.mjs --production
```

The production fixture applies the desktop CSP, retains all 1,000 searchable task
rows, activates the final row by keyboard, checks list/board views, middle edits in
highlighted code, safe links, light/dark appearance, reduced motion and 1280×840 /
960×640 layouts. It also checks split/wrapped 10,000-line patches and original-patch
access. Receipts and screenshots go under `output/playwright/`. Browser long-task
measurements include fixture actions and remain diagnostic; wrapped large patches
can still incur substantial DOM/layout work.

Diff timings separate controls, first readable text, syntax highlighting and view
switches. Production checks require a successful worker highlight, bounded rendered
line counts and keyboard access to the final line; a main-thread fallback cannot
silently satisfy worker acceptance. The isolated preview selects an available port.

Run `node scripts/verification/verify-transcript.mjs` for a 2,000-message conversation
fixture. It starts its own Vite server, reports DOM size, initial render time and frame
timings while scrolling and streaming (`--measure-only` skips the behavior checks), and
checks following, Jump to latest, sending, find across unrendered rows, selection
retention, rewound-turn groups, Edit from here on virtualized rows, reduced motion and light/dark at three widths. Metrics go under
`output/playwright/transcript/`; they are diagnostic, not installed-app acceptance.

Run `node scripts/verification/performance.mjs --streaming` against the desktop development
server (`JACKALOPE_PREVIEW_URL`) to measure how much of the shell renders while a reply
streams. It mounts the shell with a 300-message conversation open and sixty others in the
sidebar, appends text 50 times a second and reports React commits, render time, frame
intervals, long tasks and renders per component (`rendersPerUpdate` should stay near one
or two for `WorkRow`, `SessionMessageRow` and `Block`). `--through-refresh` sends the
updates through the refresh observer, as native change events arrive; `--messages`,
`--updates-per-second` and `--seconds` set the load. It needs development React, so its
timings compare runs on one machine and are not installed-app figures.

After a desktop build, `node scripts/check-startup-budget.mjs [dist]` walks the static
imports of the page's entry script and fails when they exceed the byte or file budget or
include a chunk that must load lazily (the graph views, terminal, diff, Markdown,
onboarding and settings). `--json` lists every startup script with its size. Raise the
budget in that script only with a measured reason; its unit test is
`node --test scripts/check-startup-budget.test.mjs`.

Run `node scripts/verification/verify-workbench.mjs` for isolated browser checks of
the workspace sidebar, terminal focus and reconnect, topic selection in large conversations,
detached-window drafts and feedback recovery. It starts its own Vite server and uses
mock native commands; it does not prove installed shell or window behavior.

## Startup contracts

- The entry imports only what the first paint of Work needs. Pages, the conversation
  view, Markdown, diff, terminal, graph views, onboarding and settings load on demand.
  The build keeps React and the store library in their own chunk (`vite.config.ts`), so
  the graph library's chunk is not pulled into the first paint by the code it shares.
- Dialog hosts that open from a command (`DeferredHost`) load when first asked for, and
  an event that arrives while one loads is repeated for it. Hosts that also act on their
  own, such as the history import offer and release notes, mount once the page is idle.
- Observers the first paint does not need (sync, feedback activity, bots, pull requests,
  conversations from other CLIs) start through `useIdleEffect`, one per idle period,
  with a one-second bound on each wait.

## Runtime contracts

- Native change notifications are coalesced to one event per 100 ms, and the renderer
  reads at most one snapshot per event burst, so a streaming reply commits well under
  once per frame however fast output arrives.
- The work list every surface reads (`useWorkspaceWork`) is computed once per change of
  its inputs and shared by its readers. Items whose fields are unchanged keep their
  objects, and merged runs keep theirs, so memoized rows such as the sidebar's render
  only for the work that changed. The shell selects counts and ids from the session
  store, never its whole lists.
- A transcript row (`SessionMessageRow`) renders again only when its message, reply or
  state changes. Handlers reach rows through a ref. Markdown components keep their
  identity, so a growing reply parses only its last block, and finished replies keep
  their parsed and highlighted output. Message times are formatted once per timestamp
  and day.
- Polling that only refreshes what is on screen uses `visibleInterval`: it rests while
  the window is hidden and runs once when it is shown again. Background work the person
  expects to continue (sync, worktree retention, pull request checks at their hidden
  cadence) keeps its own timers.
- Resting the pointer on, or focusing, a conversation in the sidebar loads the
  conversation view's code and the newest replies the snapshot left out.

- Live-session clients send bounded content revisions. Native snapshots return only
  changed sessions and attempts plus the complete current revision inventory. The
  renderer removes missing records and retains unchanged object identities. Legacy
  full snapshots remain supported. Native loading and hashing still inspect history;
  this does not implement a separate on-disk history index.
  Requests carry at most 20,000 known revisions. Larger inventories stay intact;
  records omitted from the request are transferred again rather than dropped.
- Hidden windows coalesce native notifications until visible, retaining their periodic
  fallback. Session lookups use indexes, and only the latest 20 replies format richly
  by default; earlier replies format as they near the viewport.
- Conversation transcripts, including Jackalope conversations, the tasks they own and
  read-only conversations from other CLIs, render only rows near the viewport
  (`components/sessions/Transcript.tsx`, TanStack Virtual). Rows measure as they render.
  While reading back, the first row starting inside the view is the anchor: rows before
  it that render, measure, format or load move the offset by their change in size, in
  either scroll direction, so the text being read holds still. A disclosure opened or
  closed in a row, such as a group of rewound turns (one row, its open state kept while
  it scrolls away), holds that row in place instead, also at the end. A selection, a
  focused control or a dialog opened from a row keeps its rows rendered. Replies in one transcript share one code-highlighting
  worker, and each transcript registers its own find highlight names.
- A transcript follows new content only while the person is at its end. Scrolling up
  stops following and shows Jump to latest with a count of new messages and replies;
  reaching the end, jumping or sending follows again.
- Find in conversation (Mod+F, configurable) searches the message and reply data, so
  unrendered and unformatted rows match, then scrolls to the match and highlights
  rendered matches with the CSS highlight API. Matches stop counting at 5,000. It stays
  out of hidden conversations, dialogs and the terminal, and leaves out rewound turns. Replies that are not loaded
  are counted natively (`live_session_search`).
- The renderer asks for the open conversation with `replies: 40`; older finished replies
  arrive with `resultOmitted` and `resultChars` instead of `result`, load in pages of at
  most 500 replies and about 512K characters (`live_session_results`) as their rows
  render, and Copy as Markdown loads every reply first. A failed load offers Retry on
  the row and in the conversation's notice, and tries again when the row next renders.
  Runs outside the window (older runs of the open conversation and all but the newest
  run of every other one) arrive in `compactRuns`, trimmed to the fields transcript
  rows, status, cost and attention read; the store fills them out with empty lists and
  marks them `summaryOmitted`, and merged run lists use the task list's full summary for
  them. Callers that omit `replies`, such as the terminal-command host, still receive
  every run and reply in full. Active runs always stay whole, and the omission never
  reaches saved history. Revision fingerprints are 64 bits, so an idle refresh costs
  about 48 bytes per record. The budget test in `live_sessions/changes.rs` holds the
  first open of a 2,000-message conversation under 1.6 MB, most of it the messages.
- Usage & quota offers opt-in timing capture for the current window. At most 2,000
  samples stay in memory; exports contain metric names and aggregate timings, never
  command arguments or content. Event Timing covers events at least 16 ms, and long-task
  entries at least 50 ms, where supported. Unsupported metrics remain absent. Compare
  matched journeys, hardware, provider settings, costs and review/correction effort;
  timings alone do not establish superior outcomes or human time saved.

- A single ordered writer owns task persistence. Output changes append sequenced
  field updates to a journal and flush before acknowledgment. Checkpoints atomically
  replace the full legacy-compatible JSON snapshot; journals compact after 1 MB.
  Sequence numbers prevent replaying already checkpointed updates after a crash.
- Output readers release the runtime lock while waiting for disk writes. Admission
  barriers wait for queued writes and reject unsaved history. Questions, lifecycle
  transitions and integration still use synchronous durable checkpoints.
- Streaming saves project only adapter output and verification progress fields;
  they do not clone or serialize immutable task context on each event. A failed
  checkpoint forces the next save to retry the complete record. Size limits,
  ordered acknowledgments and full snapshots at checkpoints remain enforced.
- Recovery retains complete journal entries before a damaged tail and preserves
  the original damaged file. It never silently replays a task. Legacy snapshots,
  archive retention, recovery exports and failed-save warnings remain supported.
- History reads use at most four readers. Full native records remain available to
  execution and recovery; a separate lazy history index has not been introduced.
- The renderer requests revised records and keeps unchanged object identities.
  Native notifications are coalesced, with periodic/focus reconciliation and the
  previous polling cadence if event subscription fails.
- Ask context changes synchronize promptly. An idle heartbeat preserves the native
  15-second freshness boundary; working or connected helpers retain fast polling.
- Lists retain every row, including keyboard and browser-search access. Offscreen
  layout is deferred and date formatters are reused.
- Highlighting retains all bundled languages and the existing GitHub light/dark
  code colors. Workers have view-owned lifetimes and bounded renderer caches.
  Diff workers are bundled as worker entry points, preserving their message handlers
  despite package side-effect metadata. Original-patch switches retain the worker
  pool and parsed-patch cache identity until the diff view closes or content changes.
  The pinned diff-library patch avoids anchoring an empty file and preserves the
  top scroll position during initial rendering, highlighting and keyboard Home.
  The JavaScript regex engine works under the existing CSP without eval or WASM
  permissions. Original patches remain accessible if rendering fails.

## Task command capacity

Task preparation and saved checks share a bounded native command pool. Its default
capacity is one slot per four available logical CPUs, with a minimum of one and a
maximum of four. `JACKALOPE_CHECK_CONCURRENCY=1..8` overrides that capacity for the
Jackalope process; invalid values use the CPU-based default. Tune against real
command CPU/memory use and queue timings, since commands may start their own workers.
Workspace reservations, cancellation and command timeouts remain enforced.
See [task speed measurements](AGENT-QUALITY.md#task-speed-and-delivery-measurements)
for queue, command, reuse and accepted-delivery measurements.

## Remaining acceptance

Measure cold/warm installed startup, idle and active process-tree CPU/RSS, memory
after repeated task switching, IPC bytes, and p50/p95 input latency under sustained
parallel execution. Repeat on supported native platforms. The Codex disposable
lifecycle trial covers editing, usage, continuation, account binding, cancellation
and restart; it does not replace installed-window or cross-platform acceptance.
