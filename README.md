<p align="center">
  <img src="apps/desktop/public/app-icon.png" alt="Jackalope logo" width="96" height="96" />
</p>

# Jackalope

Run Codex, Claude Code, Gemini CLI and other coding agents side by side, each in its
own Git worktree, and review every change in one desktop app before it merges.

[![GitHub stars](https://img.shields.io/github/stars/Jackalope-Dev/jackalope?style=flat&logo=github&label=Stars)](https://github.com/Jackalope-Dev/jackalope/stargazers)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache--2.0-blue)](LICENSE)
[![Get it from Microsoft Store](https://img.shields.io/badge/Microsoft_Store-Get_Jackalope-0078D4)](https://apps.microsoft.com/detail/9NM89QFJQ244)
[![Platforms: macOS, Windows and Linux](https://img.shields.io/badge/Platforms-macOS_%7C_Windows_%7C_Linux-555)](https://jackalope.dev/download/)
[![Verify platforms](https://github.com/Jackalope-Dev/jackalope/actions/workflows/verify.yml/badge.svg?branch=master)](https://github.com/Jackalope-Dev/jackalope/actions/workflows/verify.yml)
[![Security checks](https://github.com/Jackalope-Dev/jackalope/actions/workflows/security.yml/badge.svg?branch=master)](https://github.com/Jackalope-Dev/jackalope/actions/workflows/security.yml)
[![Join the Jackalope Discord](https://img.shields.io/badge/Discord-Join_the_community-5865F2?logo=discord&logoColor=white)](https://discord.gg/pDfJTGFunC)
[![Sponsor Jackalope on GitHub](https://img.shields.io/badge/GitHub-Sponsor_Jackalope-EA4AAA?logo=githubsponsors&logoColor=white)](https://github.com/sponsors/Jackalope-Dev)
[![Support Jackalope on Ko-fi](https://img.shields.io/badge/Ko--fi-Support_Jackalope-FF6433?logo=kofi&logoColor=white)](https://ko-fi.com/jackalope_digital)

<a href="https://jackalope.dev/tour/"><img src=".github/assets/work.png" alt="Jackalope Work view listing a project's tasks grouped by what needs you, what agents are working on and drafts" width="1440" /></a>

*Work view. [Watch the 64-second tour](https://jackalope.dev/tour/).*

Jackalope uses the agents you already have installed and their existing sign-ins.

[Website](https://jackalope.dev/) · [App tour](https://jackalope.dev/tour/) ·
[User guides](https://jackalope.dev/knowledge/) · [Documentation](docs/README.md) ·
[Contributing](CONTRIBUTING.md) · [Apache-2.0](LICENSE)

## Install

| Platform | Install |
| --- | --- |
| Windows 10 or later (x64) | [Get it from Microsoft Store](https://apps.microsoft.com/detail/9NM89QFJQ244) |
| macOS 11 or later | Download the DMG for [Apple silicon](https://cdn.crabnebula.app/download/jackalope-digital/jackalope/latest/platform/dmg-aarch64?channel=stable) or [Intel](https://cdn.crabnebula.app/download/jackalope-digital/jackalope/latest/platform/dmg-x86_64?channel=stable) |
| Linux (x64) | Download the [AppImage](https://cdn.crabnebula.app/download/jackalope-digital/jackalope/latest/platform/appimage-x86_64?channel=stable) |

On macOS you can also install with [Homebrew](https://github.com/Jackalope-Dev/homebrew-tap), which adds the `jackalope` command too
(Homebrew 7 and later asks you to trust the tap once):

```sh
brew tap jackalope-dev/tap
brew trust jackalope-dev/tap
brew install --cask jackalope
```

These are the same builds as the [download page](https://jackalope.dev/download/), or you
can [build from source](#run-from-source). A free Jackalope account is optional: tasks,
conversations and terminals run with your own agents without one, and connecting adds
settings, lesson and skill sync across computers, invitations and the Windows beta program,
which delivers Beta builds through Microsoft Store. The Microsoft Store download itself needs no account.
See [current status](docs/STATUS.md) and [release requirements](docs/CROSS-PLATFORM-RELEASES.md)
for what is still being validated on each platform.

If Jackalope is useful to you, please [star the repo](https://github.com/Jackalope-Dev/jackalope)
so other developers can find it.

## What you can do

- Work with Codex, Claude Code, Gemini CLI, Grok Build, OpenCode, Kimi Code and
  Antigravity, or add another ACP agent, with
  [provider-specific capabilities and limits](docs/AGENT-SUPPORT.md). The Agents page
  installs, signs in and updates them and shows what each one gets.
- Start from Inbox: answer agent questions on their cards, see what is running and how
  each project stands, and jump to the next work that needs you.
- Organize projects, tasks and saved ideas, then run parallel queues in isolated worktrees.
- Send one prompt to up to four agents and compare their results side by side.
- Plan larger work with an agent first, then run the approved plan as one task, subtasks
  or a swarm.
- Inspect results and review readiness, checks and the patch on one page before integration.
- Start and rejoin conversations from the [`jackalope` terminal command](docs/CLI.md).
- Connect MCP tools and task-owned browser sessions, and schedule recurring local work.
  Agents ask you before a click that pays, sends or deletes.
- Install [plugins](#plugins) from Claude Code marketplaces or a local folder, starting
  with the eleven the app ships with.
- Keep project guidance, codebase context, reported usage and recoverable task history together.
- Choose accounts and models, with capacity-aware routing and bounded quota handoff.

Agents use your own provider accounts and may incur provider charges. Worktrees
isolate Git changes, not the operating-system privileges of agents or tools.
Remote execution, monetary budgets and team collaboration remain future work;
see the [roadmap](docs/ROADMAP.md).

## Plugins

Jackalope installs standard Claude Code plugins and gives each agent the parts it can
use. The [plugins](plugins/README.md) folder is the directory the app ships with:
review, debugging, testing, verification, security and documentation skills that run
nothing on install. To add your own:

1. Copy [`plugins/example-plugin`](plugins/example-plugin/README.md) to `plugins/<your-plugin>` and edit its skill.
2. Add an entry to `plugins/.claude-plugin/marketplace.json`.
3. Run `node scripts/check-plugins.mjs` and open a pull request.

The [plugin contributor guide](plugins/CONTRIBUTING.md) has the rules, and
[plugins and marketplaces](docs/PLUGINS.md) explains installs and consent.

## Run from source

Install Node 26.9+ within Node 26 and pnpm 10.11.0. Native development also needs
Rust 1.98.1 and your platform's [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).
On Windows, install the MSVC C++ build tools and WebView2. Install and sign in to
the supported agent CLI you want to use.

```sh
git clone https://github.com/Jackalope-Dev/jackalope.git
cd jackalope
pnpm install --frozen-lockfile
pnpm tauri dev
```

For interface development, run `pnpm dev` for the desktop browser preview or
`pnpm dev:website` for the website. Run them in separate terminals on ports 5173
and 5180. The desktop browser preview cannot execute native tasks.

Building the source and running automated tests do not require a Jackalope cloud
account, deployment secrets or a reporting endpoint, and neither does running native
tasks. See [privacy and reporting](docs/BETA-MONITORING.md).

Run `pnpm verify` before submitting changes. [CONTRIBUTING.md](CONTRIBUTING.md)
covers the toolchain, focused tests, secret checks and pull-request workflow.

## Find your way around

| Location | What lives here |
| --- | --- |
| [apps/desktop](apps/desktop) | React interface and Tauri/Rust task runtime |
| [apps/website](apps/website) | Product website, guides and sample media |
| [apps/server](apps/server) | Optional accounts, feedback and update services |
| [packages](packages) | Shared branding, knowledge and packages |
| [plugins](plugins/README.md) | The plugin directory the app ships with, and the template for new plugins |
| [docs](docs/README.md) | User workflows, architecture and contributor reference |
| [scripts](scripts) | Verification, dependency notices and release tooling |

Start with [your first task](docs/GETTING-STARTED.md),
[the architecture](docs/ARCHITECTURE.md), or [contributor priorities](docs/TODO.md).
Fork operators should read [deployment and source boundaries](docs/DEPLOYMENT-AND-SOURCE.md)
before enabling signups or publishing a build.

## Get involved

[Report a bug, request a feature or flag a documentation issue](https://github.com/Jackalope-Dev/jackalope/issues/new/choose),
ask a question in [GitHub Discussions](https://github.com/Jackalope-Dev/jackalope/discussions),
or send a focused pull request. For quick questions and to share workflows, join us on
[Discord](https://discord.gg/pDfJTGFunC) or in the
[Reddit community](https://www.reddit.com/r/JackalopeDev/).
Please follow our [community guidelines](CODE_OF_CONDUCT.md).
For private support, email [contact@jackalope.dev](mailto:contact@jackalope.dev).
Report vulnerabilities privately to [security@jackalope.dev](mailto:security@jackalope.dev);
see [SECURITY.md](SECURITY.md).

## License and privacy

Project-authored code, documentation and included media use [Apache-2.0](LICENSE),
except where a separate notice applies. Third-party packages and fonts retain
their own licenses. The copyright license does not grant trademark rights or
imply endorsement. See [licensing and redistribution](docs/LICENSING.md) and
the [dependency inventory](docs/DEPENDENCIES.md).

The [Privacy Policy](https://jackalope.dev/privacy/) and
[Terms of Service](https://jackalope.dev/terms/) cover Jackalope's hosted services.
Those terms do not replace or restrict the software's open-source license.
