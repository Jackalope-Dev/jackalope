# Jackalope plugin directory

This folder is a plugin marketplace in Claude Code's format. Jackalope ships with it
added, so its plugins appear under Agents → Plugins → Browse. Each one is a standard
Claude Code plugin and also works in Claude Code without Jackalope.

## Catalogue

Every plugin here holds instructions only: skills and commands, with no hooks, servers
or scripts. Skills reach every agent that reads skills; commands are typed in Claude
Code as `/<plugin>:<command>`.

| Plugin | What it does | Parts |
| --- | --- | --- |
| [review-checklist](review-checklist) | Checks a finished change against its request, its tests and its risk. | Skill |
| [pr-ready](pr-ready) | Runs the checks, reads the diff, and drafts the commit message and pull request description. | Skill, `/pr-ready:pr-ready` |
| [bug-hunt](bug-hunt) | Reproduce, isolate, fix the cause, leave a regression test. | Skill |
| [test-writer](test-writer) | Writes focused tests in the project's own framework and shows each can fail. | Skill |
| [browser-verify](browser-verify) | Exercises a web change with the browser tools in few calls, audits it and captures it. | Skill |
| [desktop-verify](desktop-verify) | Checks a native app change in its real window with desktop control. | Skill |
| [security-review](security-review) | Traces untrusted input to sinks in a diff and reports findings with evidence. | Skill, `/security-review:security-review` |
| [dependency-update](dependency-update) | Upgrades one dependency at a time with the changelog read and checks run. | Skill |
| [docs-sync](docs-sync) | Finds every document a code change makes false and corrects it. | Skill |
| [release-notes](release-notes) | Drafts release notes from merged work for the people who read them. | Skill, `/release-notes:release-notes` |
| [onboarding-map](onboarding-map) | Produces a one-page map of an unfamiliar repository. | Skill, `/onboarding-map:map` |

`browser-verify` and `desktop-verify` name Jackalope's browser and desktop tools
([browser automation](../docs/BROWSER-AUTOMATION.md),
[desktop control](../docs/DESKTOP-CONTROL.md)) and say what to do with another tool.
The rest need nothing beyond the agent's usual tools.

## Write your own

[example-plugin](example-plugin/README.md) is a template with one of every part: a
skill, a command, an agent, a hook and an MCP server. It is not listed in the
marketplace, because its hook and server are placeholders.

1. Copy `plugins/example-plugin` to `plugins/<your-plugin>` and delete the parts you do not need.
2. Add an entry for it to `.claude-plugin/marketplace.json`.
3. Run `node scripts/check-plugins.mjs` and open a pull request.

[CONTRIBUTING.md](CONTRIBUTING.md) has each step, the rules the check enforces and what
review looks for.

## Layout

- `.claude-plugin/marketplace.json` lists every plugin with its name, description,
  version and source.
- Each plugin is a folder named after it, with `.claude-plugin/plugin.json` and the
  standard plugin folders (`skills/<name>/SKILL.md`, `commands/`, `agents/`,
  `hooks/hooks.json`, `.mcp.json`).

See [docs/PLUGINS.md](../docs/PLUGINS.md) for how Jackalope installs plugins, what its
consent sheet shows and which parts reach each agent.
