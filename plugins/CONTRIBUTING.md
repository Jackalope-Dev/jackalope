# Submitting a plugin

Open a pull request that adds your plugin to this folder, or lists a plugin kept in
your own repository.

## A plugin kept here

1. Add `plugins/<name>/` with `.claude-plugin/plugin.json` holding `name` (the folder
   name), `version` (`1.0.0` form), `description`, `author.name` and `license`.
2. Add at least one skill (`skills/<skill>/SKILL.md` with `name` and `description`
   front matter), command or agent.
3. Add an entry to `.claude-plugin/marketplace.json` with the same `name` and
   `version`, a `description` and `"source": "./<name>"`.

## A plugin kept in your repository

Add an entry whose `source` is a `github`, `url` or `git-subdir` object with a full
40-character commit in `sha`. An entry that follows a branch is not accepted: the
files people review must be the files they install. Send a new pull request to move
the pin.

## What the check enforces

`node scripts/check-plugins.mjs` runs on every submission and refuses:

- a marketplace or manifest that is not valid, or whose names and versions disagree;
- binaries, links, files over 256 KB, plugins over 2 MB or 200 files, and file types
  other than Markdown, JSON, text, YAML and scripts;
- declared paths that leave the plugin folder;
- anything a plugin runs that its marketplace entry does not list. Each hook, MCP
  server and script must appear under the entry's `runs` list exactly as the check
  prints it (`hook <event>: <command>`, `mcp <name>: <command>`, `script <path>`), so
  a reviewer reads every command and a later change to one shows in the diff;
- `dependencies`, `userConfig`, language servers and monitors, which this directory
  does not take yet;
- outside sources without a pinned commit, and `npm`, `archive` and `command` sources.

## Review

A maintainer reads every file. Plugins that run commands get a closer look: say in the
pull request what each hook, server and script does and why the plugin needs it.
Install scripts are never run, here or in Jackalope.
