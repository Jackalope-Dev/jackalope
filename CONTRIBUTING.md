# Contributing to Jackalope

Bug reports, focused fixes and improvements to the documentation are welcome.
For a larger feature, open an issue describing the workflow and proposed behavior
before investing in an implementation. Please keep discussion respectful and
reviewable changes focused on one problem. Follow our [community guidelines](CODE_OF_CONDUCT.md).

## Your first contribution

1. Read the [current status](docs/STATUS.md) and [open priorities](docs/TODO.md).
2. Fork the repository, clone your fork and create a branch from current `master`.
3. Make a focused change with the relevant checks and documentation.
4. Open a pull request against `Jackalope-Dev/jackalope:master`, describing the
   problem, resulting behavior and what you verified.

Documentation fixes, reproducible bug reports, accessibility work and tests are
welcome alongside features. Maintainers review contributions before merging;
discuss larger changes before investing in an implementation. No hosted Jackalope
account, signing key or deployment credential is needed for source contributions,
and native tasks run without a Jackalope account. Automated tests use isolated
account fixtures.

A plugin is the quickest contribution: copy `plugins/example-plugin`, write a skill and
run `node scripts/check-plugins.mjs`. The [plugin guide](plugins/CONTRIBUTING.md) has
the steps and the rules, and needs no native toolchain.

## Development

Use Node 26.9 or later within Node 26, pnpm 10.11.0 (pinned in package.json),
and Rust 1.98.1 with rustfmt. CI tests that Rust toolchain; update its workflow
and this guide together when raising the baseline. The crate declares Rust 1.98.
Windows native development also needs the MSVC C++ build tools and WebView2.
macOS needs Xcode command-line tools; Linux needs Tauri's WebKitGTK/system packages
and `libdbus-1-dev`. See the [platform prerequisites and device checks](docs/CROSS-PLATFORM-RELEASES.md#native-checks-on-your-devices).
Git and an installed, signed-in supported agent CLI are needed to run real tasks.

```powershell
pnpm install --frozen-lockfile
pnpm dev
pnpm dev:website
pnpm tauri dev
```

Run each development server in its own terminal. The desktop preview uses port
5173 and the website uses 5180. `pnpm tauri dev` starts the desktop preview itself,
so run `pnpm dev` on its own only for a browser preview. Browser previews cannot execute native tasks;
the component lab at `/design-lab.html` contains explicitly fictional UI fixtures.
For a separate static lab build, use `pnpm --filter @jackalope/desktop build:lab`.
Ordinary desktop builds exclude that entry point.

Use `pnpm ui:dev` for the standalone shared component gallery on port 5190.
`pnpm ui:build` typechecks the shared library and builds its gallery.
`pnpm ui:test` runs browser regression checks against an isolated gallery server,
using installed Edge on Windows or Chrome elsewhere (override with
`UI_BROWSER_CHANNEL`). Screenshots go to ignored `output/ui-library/`.

The [architecture guide](docs/ARCHITECTURE.md) maps the code. Follow
[UI-GUIDELINES.md](docs/UI-GUIDELINES.md) for UI changes and [SELF-DEVELOPMENT.md](docs/SELF-DEVELOPMENT.md)
when testing the native app without disturbing an existing profile. Server
development is independent and requires no Cloudflare login; see its
[README](apps/server/README.md).

## Checks

Use `pnpm test` for every suite: `pnpm test:scripts` runs the repository script
tests (`scripts/*.test.mjs` and `scripts/release/*.test.mjs`), then each package
runs its own `test`. `pnpm verify` and CI run the same suites: every workspace
package with a `test` script is included, so a new package only needs that
script. Within a package, suites are discovered from their folders (for example
`apps/desktop/scripts/*.test.mjs` and `apps/website/test/*.test.mjs`), so a new
test file needs no script entry. `pnpm typecheck` checks every
package, including the server and the swarm Worker.

For a single suite or test name, pass Node test-runner arguments to `test:file`:

```powershell
pnpm --filter @jackalope/desktop test:file scripts/onboarding.test.mjs
pnpm --filter @jackalope/desktop test:file --test-name-pattern="first launch" scripts/onboarding.test.mjs
pnpm --filter @jackalope/server test
pnpm test:release
```

With the desktop development server running, exercise the project setup and Chat
review flows in an isolated Edge browser context:

```powershell
$env:JACKALOPE_PREVIEW_URL = 'http://127.0.0.1:5173'
node scripts/verification/verify-project-onboarding.mjs
node scripts/verification/verify-live-session.mjs
```

These scripts render actual components with explicit native-service fixtures.
They cover drafts, readiness races, guided setup, review, merge handoffs, limits,
keyboard access and responsive themes. Screenshots go to ignored `output/playwright/`;
they do not prove provider execution or installed-app acceptance.

`pnpm knip` reports unused files, exports and dependencies across the workspaces
(configured in `knip.jsonc`, part of `pnpm verify`). Delete dead code rather than
ignoring it; an ignore entry needs a comment naming what loads the file. Knip does
not see `import('./x').Type` type queries, so prefer `import type`.

Run the full verification gate before submitting changes:

```powershell
pnpm verify
pnpm check:secrets
```

`pnpm install` installs the pinned Lefthook Git hooks locally; run `pnpm hooks:install`
to reinstall them. CI and production-only installs skip hook installation. Existing
local pre-commit/pre-push hooks are preserved beside the installed hooks as
`.before-lefthook` and run first, including their original arguments and pre-push input.
An existing `core.hooksPath` requires manual integration instead of being overwritten.

Pre-commit checks staged whitespace and runs Biome on staged JavaScript, TypeScript,
JSON, CSS and GraphQL content. It reads the index, preserves partial staging, and
does not format, stage or stash files, then scans the staged changes for secrets. This
gate is intended to take seconds.
Pre-push runs `pnpm verify --changed`, then scans only the commits being pushed that the
remote does not have, plus the working files, for secrets. A secret on another local
branch is caught when that branch is pushed, so it does not block unrelated pushes.
`pnpm check:secrets` and CI scan every commit on every ref. `--changed`
compares the commits being pushed with their upstream (or `origin/master`): native
formatting and Rust tests run only when files the native build reads changed
(`apps/desktop/src-tauri/**`, its icons, the files it embeds, the vendored GLib patch,
Cargo settings and the JavaScript lockfiles), and the JavaScript and shared checks run
only when something outside `src-tauri` changed. `scripts/change-scope.mjs` holds these
path rules for both the hook and CI. When the comparison is unavailable it runs
everything; CI always runs the full gate. `--changed` also leaves the builds and the
website deploy dry-run to CI, which runs them on every push to master and every pull
request, and runs only the server tests that import a changed file, with at most four
Vitest workers. Allow many minutes when Rust tests run.
TypeScript runs early so type failures stop before native compilation. Check timings
are printed. Use `pnpm exec lefthook run pre-push` to exercise the checks without
publishing.

Verification runs at below-normal CPU priority so the machine stays usable; set
`JACKALOPE_VERIFY_PRIORITY=normal` to opt out. Run ad-hoc Rust tests with
`--no-default-features`, as `pnpm verify` does, so they reuse its build instead of
rebuilding Tauri with a different feature set. Dependencies build without debug info in
dev and test profiles to keep linking fast and `target/` small.

Each worktree has its own `target/`, so a first build compiles every dependency again.
Install [sccache](https://github.com/mozilla/sccache) to share those builds:
`pnpm verify` uses it whenever it is on `PATH`, and exporting
`RUSTC_WRAPPER=sccache` in your shell profile covers plain `cargo` commands too.
`sccache --show-stats` shows how much it saved.

Actual pushes require a clean checkout and refs pointing to its current commit,
so unstaged fixes cannot make a broken commit appear verified. No automatic stash
or commit is performed. The manual hook command can check work in progress.
Keep the CI checks required for integration. Local verification does not
include CI's Linux/macOS desktop, browser, keyring and packaging checks, and a
Windows pass cannot establish that those platform-specific checks pass.

CI splits the gate. The `shared` job runs `pnpm verify --shared-only` once on Linux:
repository, server, website, UI gallery, mobile and desktop JavaScript checks and the
builds. In parallel, Windows (`verify`), Linux and macOS run `pnpm verify --native-only`
for desktop JavaScript, Rust formatting and native unit tests, and Linux and macOS then
run their browser, credential-storage, desktop-control and packaging checks.
CI checks only what a change can affect. A pull request or merge queue entry is
compared with its base; a push to master is compared with master's last commit whose
Verify passed, so commits whose runs were replaced or failed are always covered. When
nothing the native build or the Linux and macOS trials read changed (for example only
the desktop frontend, shared packages, documentation, the website, the swarm Worker,
mobile or the server), only the `shared` job does real work: the Windows, Linux and
macOS checks report from a short Linux job without building. Native inputs are those listed
above plus `verify.yml`, the Linux trial scripts and `.node-version`; any of them runs
everything. Release branches, pull requests into them, manual runs and a master with no
green run always run everything. The Rust cache is keyed by the base branch's
lockfile, so pull requests restore master's dependency builds instead of uploading
their own. A new push to a pull request cancels its older run. Master runs one push at
a time without cancelling a run in progress; a newer push replaces only a run that has
not started.
The separate security workflow also runs weekly so new advisories are detected
without rebuilding every platform. Required check names stay consistent with the
release source checks and branch protection.

`verify` runs Biome, local documentation links, release-script tests, generated server bindings, server
typecheck/tests/dry-run build, shared UI typecheck/gallery build, desktop JavaScript tests, Rust formatting/native
unit tests, frontend production builds and the website Worker dry run. CI reads the
Node version from `.node-version`; use the same version locally. Install [Gitleaks 8.30.1](https://github.com/gitleaks/gitleaks/releases/tag/v8.30.1) to run the
separate secret check; it scans reachable history and current nonignored files.
CI runs both checks without deployment credentials. `pnpm licenses:generate` regenerates
the [dependency inventory](docs/DEPENDENCIES.md) after dependency changes.

CI also runs `pnpm check:dependencies` against current advisory databases. Pull
requests and merge queue entries run it only when they change a manifest, lockfile or
audit input (`scripts/change-scope.mjs`), so a new advisory against master does not
block unrelated pull requests; pushes and the weekly schedule always run it. To run
it locally, install `cargo-audit` 0.22.2 with
`cargo install cargo-audit --version 0.22.2 --locked`. The offline vendored-patch
integrity check is included in `pnpm verify`; the full advisory check needs network
access. See [dependency contracts](docs/DEPENDENCY-INTEGRATIONS.md).

After `pnpm build:website`, run `pnpm check:links:website` to check live HTTP(S)
destinations linked by the rendered pages. It writes statuses, redirects, headings,
anchors and referring labels to `scratch/website-link-audit.json`. This network
check is separate from `verify`; review source content as well, because a working
URL does not establish that a linked page supports a claim. The build checks local
routes, anchors and linked files, including Markdown guides and embedded media.
To audit an unpublished production preview, pass `--origin http://127.0.0.1:<port>`;
external sources are still checked live. See [knowledgebase content and media](docs/KNOWLEDGE-MEDIA.md)
for guide ownership, clip provenance and accessibility checks.

Reserve public changelog entries for notable features, meaningful improvements
and larger milestones readers would care about. Group related work into one
concise update; omit routine copy, spacing, icon and internal maintenance changes.
Add qualifying updates to the website's shared changelog source with:

```powershell
pnpm changelog:add -- --title "A clearer task review." --description "Review now keeps the task and evidence together." --item "The exact patch and checks appear in one view."
```

Repeat `--item` for additional bullets. Use optional `--note` only for useful
context or a specific limitation, without repeating a development-release disclaimer.
Optional `--id` and `--date`
flags override the generated ID and today's date; `--kind website` marks a change
to the website itself rather than the app. Do not write a
status: the website build reads it from release tags, so an entry reads Coming soon
once merged, In beta once a `beta-v*` tag contains it and Released once a
`stable-v*` tag does. The website changelog and LLM-readable discovery output both
consume the resulting JSON directly. `pnpm verify` rejects duplicate IDs, invalid
dates, hand-written statuses, unknown kinds, incorrect ordering, empty fields, and
em dashes.

Use targeted checks while iterating; finish with the combined check. For UI
changes, exercise keyboard/focus behavior, light/dark appearance, reduced motion,
960×640 and 1280×840 layouts, theme persistence and preview cancellation. Keep
fixtures separate from real execution and state which checks used fixtures.
Native execution changes need disposable-repository tests and relevant actual
app checks. Opt-in native trials are excluded from the ordinary suite.

Cargo defaults to two concurrent native tests through `.cargo/config.toml`.
The subprocess and Git fixtures share execution guards and write durable history;
CPU-count concurrency can exhaust their deadlines on busy Windows machines.
Set `RUST_TEST_THREADS` or pass `-- --test-threads=N` to override this for stress runs.

## Pull requests and reports

Follow the [documentation policy](docs/DOCUMENTATION.md). Tracked guides describe
current behavior and repeatable engineering workflows. Keep feature proposals,
decision records, experiment reports, dated test results and work summaries in
task/PR discussion or private storage. Update existing guides when their behavior
changes; new guides need a distinct purpose and a documentation-index entry.
Use the [behavior template](docs/templates/BEHAVIOR-GUIDE.md) only when useful.
Detailed local receipts belong in ignored scratch/output, not STATUS or TODO.

Explain the trigger, resulting behavior and verification. Include screenshots
for UI changes and identify any remaining limitations. Keep generated lockfiles
in sync using package tools. Add comments for non-obvious invariants rather than
narrating the code. Preserve saved-data compatibility, process ownership and the
coordinator → execution guard → runtime lock order.

Native release acceptance is platform-specific across Windows, macOS and Linux.
A passing frontend build alone does not establish native platform support. See [TODO.md](docs/TODO.md) for current priorities.

Use the [issue forms](https://github.com/Jackalope-Dev/jackalope/issues/new/choose)
for bugs, feature requests and documentation problems. Ask setup, workflow and
development questions in [GitHub Discussions](https://github.com/Jackalope-Dev/jackalope/discussions/categories/q-a).
Review support reports before sharing them; omit credentials, private prompts and
personal paths. Report vulnerabilities privately using [SECURITY.md](SECURITY.md).

## Contribution license

You retain ownership of your contributions. Unless explicitly stated otherwise,
work intentionally submitted for inclusion is contributed under the repository's
[Apache License 2.0](LICENSE), as described in section 5. Submit only work you
have permission to contribute under that license, including any employer-owned
or third-party material. Preserve applicable copyright and license notices.

If you use coding agents, review their output and verify its behavior and
provenance before submitting it. You remain responsible for the contribution.
See [licensing and redistribution](docs/LICENSING.md) for asset and dependency scope.
