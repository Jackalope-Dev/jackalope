# Plugins and marketplaces

Jackalope installs Claude Code plugins from Claude Code marketplaces and delivers each
one to every agent that can use it. It defines no package format of its own.

- A plugin is a folder with `.claude-plugin/plugin.json` and the standard plugin
  folders: skills, commands, agents, hooks and MCP servers.
- A marketplace is a `.claude-plugin/marketplace.json` in a Git repository, at an
  HTTPS link or in a folder on this computer.
- `.jackalope-plugin/plugin.json` is reserved for Jackalope-only additions to a
  plugin. Nothing reads it yet; do not use the name for anything else.

The page is Agents → Plugins, also listed in Settings and command search. The native
module is `apps/desktop/src-tauri/src/commands/plugins.rs`; the page is
`apps/desktop/src/components/plugins`.

## Marketplaces

A marketplace is added as `owner/repo`, a Git address (HTTPS or SSH) or an HTTPS link
to a `marketplace.json`, with an optional branch and folder. Jackalope's own directory,
the `plugins` folder of `Jackalope-Dev/jackalope`, is added from the start and can be
removed. Marketplaces recorded in Claude Code's `known_marketplaces.json` are offered
for adding; that file is only read.

Refreshing fetches one shallow revision with the system Git into the app data
directory, never into a project, and records the commit. A link is fetched once over
HTTPS without following redirects, up to 2 MB. A failed refresh keeps the last good
copy and shows the reason. The page refreshes marketplaces older than a day when it
opens. Names Claude Code reserves are refused, and Anthropic's names load only from
`github.com/anthropics`.

### Local folders

A marketplace can also be a folder on this computer: paste its full path (or `~/…`) in
Add marketplace, or use **Choose folder…**. The folder must hold
`.claude-plugin/marketplace.json`. Jackalope reads it where it is and copies nothing for
the listing; the marketplace shows a Local folder badge and its path, and Refresh reads
the catalog again. Plugins kept inside it are read on every look, so an edit shows in
Browse and in the consent sheet without a commit or a push, and an installed copy that
differs offers an update. Installing copies the plugin into the cache under its content
hash and goes through the same consent sheet, size limits and path checks as a fetched
plugin; a plugin folder that is a link out of the marketplace folder is refused, and
links inside a plugin are skipped. Removing the marketplace never touches the folder.

A local folder whose catalog is named `jackalope` stands in for Jackalope's own
marketplace while it is added, so the repository's `plugins` folder can be tested as it
is; removing it brings the built-in one back. Any other name that is already added is
refused. Saved state marks a local marketplace with a `folder` path; stores written
before it load unchanged.

## Untrusted content

Marketplace and plugin files are data. Browsing and inspecting only read them.

- Every declared path must stay inside its folder; links are skipped, never followed.
- A plugin is at most 2,000 files, 20 MB, 5 MB a file and 12 folders deep.
- Git runs without prompts, submodules, LFS downloads or checked-out links, and the
  fetched copy keeps no Git metadata. Only HTTPS and SSH remotes are accepted.
- Install scripts are never run. `npm`, `archive` and `command` sources are listed
  but cannot be installed.
- Hooks, servers and scripts run only inside an agent that supports them, after
  the person approved them.

## Install and consent

Opening a plugin shows where it comes from (marketplace, repository, commit), the
skills, commands and agents it adds by name, and one full line for everything it can
run: each hook command, each MCP server command with its environment, each language
server or monitor, and each script file with a digest of its content.

Installing sends the content hash that was shown. The native side refuses to install
different content, so approval always covers the installed files. The install records
the commit, the hash and the approved lines. An update is manual and goes through the
same sheet; when the lines differ it shows what was added and removed and asks again.

An install is for all projects or for one. The copy for all projects lives in the app
data directory under `plugins/cache`. A one-project copy lives in the project's
`.jackalope/plugins`, which Jackalope keeps out of commits through the repository's
local exclude file. Saved state is `plugins/state.json` in the app data directory.
Turning a plugin off withdraws it from every agent and keeps its files; uninstalling
removes both.

## What each agent gets

| Part | Claude Code | Other agents |
| --- | --- | --- |
| Skills | Loaded from the plugin | Copied to `~/.agents/skills` for agents that read it, from installs for all projects |
| MCP servers | Loaded from the plugin | Saved as connections under Tools, for agents that accept the transport directly |
| Commands, agents, hooks | Loaded from the plugin | Not delivered |

Claude Code receives each enabled plugin that covers the task's project as a
`--plugin-dir <folder>` launch argument (`plugins::claude_args`, called where
`tasks/runtime.rs` configures a Claude Code session). Claude Code loads the folder for
that session only, so the person's own Claude Code settings are untouched. A
one-project install wins over the same plugin installed for all projects. Tasks on
another computer do not receive plugins.

A copied skill folder carries a `.jackalope-plugin` marker naming its plugin. Jackalope
replaces or removes only folders with its own marker, and reports a skill it left out
because another skill has that name. A plugin's MCP connection is labelled with the
plugin and marketplace, and is removed with the plugin. Servers that need plugin
options (`${user_config.…}`) stay with Claude Code. Hooks and slash commands are not
translated for other agents.

## The directory in this repository

`plugins/` is the marketplace Jackalope ships with; its
[README](../plugins/README.md) is the catalogue. The default plugins hold instructions
only (skills, and commands that point at them), so installing one runs nothing:

| Plugin | Skill | Command |
| --- | --- | --- |
| `review-checklist` | Check a change against its request, tests and risk | |
| `pr-ready` | Checks, diff, commit message and pull request description | `/pr-ready:pr-ready` |
| `bug-hunt` | Reproduce, isolate, fix the cause, add a regression test | |
| `test-writer` | Focused tests in the project's framework, each shown to fail | |
| `browser-verify` | Exercise a web change with the [browser tools](BROWSER-AUTOMATION.md) | |
| `desktop-verify` | Check a native app with [desktop control](DESKTOP-CONTROL.md) | |
| `security-review` | Trace untrusted input to sinks in a diff | `/security-review:security-review` |
| `dependency-update` | One upgrade at a time, with the changelog read | |
| `docs-sync` | Correct documentation a code change makes false | |
| `release-notes` | Release notes from merged work | `/release-notes:release-notes` |
| `onboarding-map` | A one-page map of an unfamiliar repository | `/onboarding-map:map` |

`plugins/example-plugin` is a template with every part (skill, command, agent, hook,
MCP server). It is deliberately not listed in `marketplace.json`, because its hook and
server are placeholders; its entry lives in its own `marketplace-entry.json`.

[plugins/CONTRIBUTING.md](../plugins/CONTRIBUTING.md) covers submissions.
`node scripts/check-plugins.mjs` validates the folder and runs in `pnpm verify`
(`node --test scripts/check-plugins.test.mjs` covers the validator). It checks the
marketplace and each manifest against the plugin format, skill, command and agent
front matter, file types and sizes, relative links, and that every hook, MCP server
and script is declared under the entry's `runs`. It refuses install scripts, hooks
that reach the network, encoded or hidden text, commands a skill would run while
loading, and anything that runs in a plugin published by Jackalope.

## Verification

Native tests in `commands/plugins/tests.rs` cover marketplace and manifest parsing
(valid, malformed and hostile paths), the content hash, consent changes, launch
arguments, delivery planning and local-folder marketplaces (read in place, refresh,
the stand-in for the built-in name, links out of the folder, older saved state). The
browser preview has no native side and shows the eleven default plugins as samples.
