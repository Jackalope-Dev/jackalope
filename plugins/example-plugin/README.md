# Example plugin

A template with one of every part a plugin in this directory can have. Copy the folder,
keep the parts you need and delete the rest. Most plugins need only a skill.

The formats are Claude Code's; this page says what each file is for and how Jackalope
treats it. JSON files cannot hold comments, so the notes for them are here.

## Files

| File | What it is | Who gets it |
| --- | --- | --- |
| `.claude-plugin/plugin.json` | The manifest: `name`, `version`, `description`, `author.name`, `license`. | Read at install |
| `skills/example-skill/SKILL.md` | A skill: instructions an agent loads when its `description` matches the task. | Every agent that reads skills |
| `commands/example.md` | A slash command, typed as `/example-plugin:example`. | Claude Code |
| `agents/example-reviewer.md` | A subagent with its own context and tool list. | Claude Code |
| `hooks/hooks.json` | A hook: a command that runs on a session event. | Claude Code |
| `.mcp.json` | An MCP server that gives the agent tools. | Claude Code, and other agents as a connection |
| `marketplace-entry.json` | The marketplace entry for this template, kept here because the template is not listed. | Nobody; see below |

[docs/PLUGINS.md](../../docs/PLUGINS.md#what-each-agent-gets) is the reference for which
parts reach which agent.

### The manifest

`name` is the folder name and the prefix of everything the plugin adds
(`/example-plugin:example`, `example-plugin:example-reviewer`). `version` is three
numbers; raise it in every change, or people who installed the plugin are not offered
the update. `description` is the line shown when browsing.

### The skill

The `description` in the front matter is the only part an agent sees until it decides
to use the skill, so it carries the trigger: start with "Use when" and name the
situation. `name` must equal the folder name. Keep both on one line each. The body is
the instructions: steps, what to check, what not to do.

A skill can keep longer reference material in other files beside `SKILL.md` and link to
them with a relative path. Links must stay inside the plugin.

### The command

A command is a prompt the person runs by name. Its front matter takes a `description`
and an optional `argument-hint`; `$ARGUMENTS` in the body is replaced with what was
typed after the command. A command usually just points at the plugin's skill, so the
instructions live in one place and reach agents that have no slash commands.

### The agent

The front matter names the subagent and says when Claude Code should hand work to it;
the body is its system prompt. `tools` limits what it can use. This one can only read.

### The hook

`hooks/hooks.json` holds an event map under a top-level `"hooks"` key. The example
prints one line when a session starts and does nothing else. A hook runs without being
asked, on every matching event, for as long as the plugin is on, so add one only when
an instruction in a skill cannot do the job. Hooks here must be `command` hooks and may
not reach the network.

### The MCP server

`.mcp.json` maps a server name to the command that starts it. The command here,
`replace-with-your-server-command`, is a placeholder that does not exist: replace it
with your server's real command, or delete the file. Until then the server fails to
start and adds no tools.

## What the person sees before installing

Jackalope's consent sheet lists where the plugin comes from, then everything it adds by
name and one full line for everything it can run. For this template that is:

- skill `example-skill`, command `example`, agent `example-reviewer`;
- the hook's command, `echo "example-plugin is loaded. Replace this hook or delete hooks/hooks.json."`, on session start;
- the MCP server `example` with its command, `replace-with-your-server-command --stdio`.

Approval covers exactly those lines. When an update changes one, the sheet shows what
was added and removed and asks again.

The same lines appear under `runs` in the marketplace entry, in the form
`node scripts/check-plugins.mjs` prints (`hook <event>: <command>`,
`mcp <name>: <command>`, `script <path>`). A plugin with only skills, commands and
agents has no `runs`.

## Make it yours

1. Copy this folder to `plugins/<your-plugin>` and rename the plugin in `plugin.json`.
2. Delete the parts you do not need, and this README or its contents.
3. Move the contents of `marketplace-entry.json` into the `plugins` list of
   [`../.claude-plugin/marketplace.json`](../.claude-plugin/marketplace.json), change
   `name`, `source` and `description`, set `author` to you, and delete
   `marketplace-entry.json`. Remove `runs` lines for parts you deleted.
4. Run `node scripts/check-plugins.mjs` from the repository root until it prints
   `The plugin directory is valid.`

## Try it

- **In Claude Code.** `claude plugin validate plugins/<your-plugin>` checks the
  formats, and `claude --plugin-dir plugins/<your-plugin>` loads the plugin for one
  session without installing it.
- **In Jackalope.** Add this repository's `plugins` folder as a local marketplace
  (Agents → Plugins → Add marketplace → Choose folder…). Open your plugin to see its
  consent sheet, install it and start a conversation. See
  [Testing in Jackalope](../CONTRIBUTING.md#testing-in-jackalope).

See [CONTRIBUTING.md](../CONTRIBUTING.md) for the rules and the review.
