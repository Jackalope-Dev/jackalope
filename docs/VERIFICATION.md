# Verification tools

Use [CONTRIBUTING.md](../CONTRIBUTING.md) for the combined `pnpm verify` gate and
targeted Node tests. This guide maps opt-in fixtures that are not all part of that
gate. Run from the repository root. Keep test receipts in ignored output/scratch;
report the actual check and its limits in the task or PR.

## Browser fixtures

The Node scripts under `scripts/verification` launch isolated headless Edge contexts
through `playwright-core`. They intercept native/service responses or install explicit
sample state. Never point a fixture at an everyday app profile or a live service.
They establish renderer behavior, not provider authentication or native execution.

For scripts requiring a preview, start the indicated Vite server in another terminal:

```powershell
pnpm --filter @jackalope/desktop dev --host 127.0.0.1 --port 5191
node scripts/verification/verify-agent-accounts.mjs
```

| Script under scripts/verification | Preview prerequisite | Coverage |
| --- | --- | --- |
| verify-agent-accounts.mjs | Desktop 5191; JACKALOPE_PREVIEW_URL override | Account selection, deletion and recovery |
| verify-agent-sign-in.mjs | Desktop 5297; SIGN_IN_PREVIEW_URL override | Terminal links, cancellation and focus return |
| verify-desktop.mjs | Desktop 5177; create output/growth-redesign first | Task filters, Invitations and appearance |
| verify-learning.mjs | Desktop 5379; LEARNING_PREVIEW_URL override | Lessons, insights, source navigation and appearance |
| verify-orchestration.mjs | Desktop 5391; ORCHESTRATION_PREVIEW_URL override | Coordination UI and explicit capability states |
| verify-worktree-lifecycle.mjs | Desktop 5197; JACKALOPE_VERIFY_URL override | Project attribution, cleanup and merge review |
| verify-settings-sync.mjs | Desktop 5179 | Sync consent, conflicts and theme rollback |
| verify-connected-desktops.mjs | Starts its own website server on 5189 | Device metadata, legacy records and scoped revocation |
| verify-feedback.mjs | Desktop 5297 and website 5296, VITE_ACCESS_API=https://feedback-fixture.invalid | Feedback forms, delivery states and opt-out |
| verify-waitlist.mjs | Website 5198, VITE_ACCESS_API=https://api.jackalope.test | Waitlist, referrals, passes and email fixtures |
| verify-passes-desktop.mjs | Desktop 5199 | Pass view, clipboard and keyboard |
| verify-task-detail.mjs | Desktop 5188; JACKALOPE_PREVIEW_URL override | Task states, live step progress, preparation failure detail and retry dispatch |
| verify-pull-requests.mjs | Desktop 5192; JACKALOPE_PREVIEW_URL override | Followed pull request lanes, the Delivery card, fix drafts, merge confirmation and stop following |
| capture-walkthrough.mjs [--theme dark] [--width 960] | Desktop 5192; JACKALOPE_PREVIEW_URL override | Asserts nothing: saves a screenshot of every workspace page, tab, settings section and main menu plus contact sheets under output/playwright/walkthrough, for reviewing spacing, copy and flow |
| capture-mobile.mjs [--theme light] [--empty] [--only narrow] | Companion dev server 5174 (`pnpm --filter @jackalope/mobile dev`); JACKALOPE_MOBILE_URL override | Asserts nothing: walks the phone companion against fixture computers (one current, one older host) and saves each screen under output/playwright/mobile/<theme>: home with its projects, limits, settings, every question shape, a conversation with earlier turns and a photo, review, merge and pull request sheets, live activity, a usage limit, new work (from home and from a project) and pairing. The full walk runs at 393 by 852; a shorter walk repeats on a narrow (320 wide), a short and a tall phone and at 120% text size, saved with `narrow-`, `short-`, `tall-` and `large-text-` prefixes. `--only full`, `narrow`, `short`, `tall` or `large-text` runs one of them. The native layer is a stand-in, so it shows layout and flow only |
| verify-overview.mjs | Desktop 5291; JACKALOPE_PREVIEW_URL override | Inbox Running now (finished work not listed as running, aligned rail, the rest opening in place), project status, allowance alerts, equal card heights, focus, and the empty state |
| verify-core-flows.mjs | Desktop 5188; JACKALOPE_PREVIEW_URL override | Project scope, unified work, keyboard search, preview readiness and delivery drafts |
| verify-decisions.mjs | Desktop 5198; JACKALOPE_PREVIEW_URL override | Decision settings, project inheritance, key retry and removal |
| verify-external-sessions.mjs | Desktop 5193; JACKALOPE_PREVIEW_URL override | Outside Jackalope sidebar group, transcript, continue and unavailable states, keyboard and appearance |
| verify-optional-account.mjs | Desktop 5195; JACKALOPE_PREVIEW_URL override | Welcome actions, continuing without an account, gated Invitations, sidebar entry, one-time suggestion snooze and retirement, waitlist progress, themes, keyboard and narrow layouts |
| verify-history-import.mjs | Desktop 5194; JACKALOPE_PREVIEW_URL override | One-time import offer, project groups, select-all, date filter, folders added as projects on import, progress and cancel, Imported sidebar group, imported transcript and continue, narrow widths and appearance |
| verify-compute-providers.mjs | Own Vite server; JACKALOPE_PREVIEW_URL override | Settings → Computers compute providers (prices, regions, spend, computers using each; a refused Fly.io token, Boat browser sign-in waiting and cancel, the Codespaces scope command, disconnect from the options menu by keyboard and its refusal while in use), provider and spend in the computers list, the bot computer chooser with priced sizes and in-place connect, narrow widths and appearance |
| verify-project-discovery.mjs | Own Vite server; JACKALOPE_PREVIEW_URL override | Project setup repository step on first run and when adding a project (scanning, preselection, keyboard, Add another folder, choosing a folder instead, adding with detected commands), Find projects dialog, narrow widths and appearance |
| verify-segmented-motion.mjs | Own Vite server (shared UI gallery); Playwright WebKit (`node scripts/run-bin.mjs playwright-core install webkit`) and Chrome, UI_MOTION_ENGINES override | Segmented controls' sliding highlight sampled every frame in WebKit (as in WKWebView) and Chrome: switches that reopen a lazy page beside a mounted subnavigation travel without snapping, overshoot or backtracking and settle in 180–320 ms, a page whose first frame takes 200 ms, mid-flight interruptions, first paint, resizing, a font swap after mount, subpixel alignment, keyboard tabs, a busy main thread (screencast), reduced motion, narrow widths and appearance |
| verify-task-cleanup.mjs | Desktop 5199; JACKALOPE_PREVIEW_URL override | Bulk archive and restore, undo, saved ideas and focus |
| verify-keybindings.mjs | Desktop 5281; JACKALOPE_PREVIEW_URL override | Default shortcuts, terminal and text-field guards, rebinding without a reload, clashes and swap, chords, import, the ? sheet and command search, keyboard-operated composer pickers, narrow widths and appearance |
| performance.mjs --production | Builds and starts its own fixture | History lists, output, rich rendering and production CSP |

Some scripts create temporary entry files and remove them on completion. If one
stops unexpectedly, inspect the leftover fixture before rerunning; do not overwrite
another task's fixture. Keep preview ports isolated from concurrent work.

Give each fixture a preview it started. A preview left running across unrelated edits
serves modules a later update has already replaced, so a component can hold a different
copy of a store than the fixture writes to; the symptom is a control that never appears
even though its source is correct. A server bound by a different script fails the same
way. Start the indicated preview for the run, and stop it afterwards.

The website also has Playwright CLI callbacks for media, signup and rendered-route
checks; see its [README](../apps/website/README.md#verification). Desktop callbacks
under `apps/desktop/scripts` complement the regular `*.test.mjs` suites. Read their
fixture prerequisites before invoking them through a Playwright CLI session.

## Native and provider checks

- [Native development](SELF-DEVELOPMENT.md): disposable profiles, process ownership
  and actual window inspection.
- [Agent support](AGENT-SUPPORT.md#run-opt-in-validation): installed CLI lifecycle
  with the selected account/model, and the opt-in agent × model scenario matrix.
  Real providers may consume quota.
- [Quality evaluation](AGENT-QUALITY.md): matched native executables and frozen
  prompt fixtures. Retain all failures and missing usage.
- [Execution evaluation](EXECUTION-EVALUATION.md): single/serial/staged task trials.
- [Local setup](LOCAL-AI.md#verification-and-remaining-acceptance): OpenCode protocol
  probe against a fake loopback provider, separate from real Ollama/model acceptance.
- [Platform checks](CROSS-PLATFORM-RELEASES.md#native-checks-on-your-devices): browser
  cleanup, native keyrings, Linux X11 and macOS helper guards.
- [Release acceptance](RELEASE.md): signed artifacts, installed workflows and updates.

Keep automated fixture results, actual device behavior and release acceptance
distinct. An ignored test has not run merely because the surrounding suite passed.
