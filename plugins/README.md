# Jackalope plugin directory

This folder is a plugin marketplace in Claude Code's format. Jackalope ships with it
added, so its plugins appear under Agents → Plugins → Browse.

| Plugin | Adds |
| --- | --- |
| [review-checklist](review-checklist) | A skill that checks a change against its request, tests and risk. |
| [browser-verify](browser-verify) | A skill that checks a web change with the browser tools and captures it. |
| [release-notes](release-notes) | A skill and a command that draft release notes from merged work. |

## Layout

- `.claude-plugin/marketplace.json` lists every plugin with its name, description,
  version and source.
- Each plugin is a folder named after it, with `.claude-plugin/plugin.json` and the
  standard plugin folders (`skills/<name>/SKILL.md`, `commands/`, `agents/`,
  `hooks/hooks.json`, `.mcp.json`).

Plugins here use only what Claude Code plugins define, so they work in Claude Code
without Jackalope. See [docs/PLUGINS.md](../docs/PLUGINS.md) for how Jackalope installs
them and which parts reach each agent, and [CONTRIBUTING.md](CONTRIBUTING.md) to submit one.

Check the directory with `node scripts/check-plugins.mjs`.
