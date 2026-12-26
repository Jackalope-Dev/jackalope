# Submitting a plugin

A plugin here is a standard Claude Code plugin kept in this folder, or listed from your
own repository at a pinned commit. Most are one skill, and adding one takes about ten
minutes.

## Add a plugin in six steps

1. **Copy the template.** Copy [example-plugin](example-plugin/README.md) to
   `plugins/<name>/`. Delete the parts you do not need; a skill alone is a complete
   plugin. Its README explains every file.
2. **Name it.** Use lowercase letters, digits and single hyphens, 64 characters at
   most (`db-migrations`, not `DB_Migrations`). The folder, `name` in `plugin.json` and
   `name` in the marketplace entry must be identical. Names starting with `claude-`,
   `anthropic-` or `cc-plugin-` are reserved by Claude Code.
3. **Fill in `.claude-plugin/plugin.json`.**

   | Field | Rule |
   | --- | --- |
   | `name` | The folder name. |
   | `version` | Three numbers, such as `1.0.0`. |
   | `description` | 20 to 300 characters: what the plugin does, as shown when browsing. |
   | `author.name` | You or your organization. |
   | `license` | `Apache-2.0` or `MIT`. |
   | `keywords`, `homepage`, `repository` | Optional. |

4. **Write the skill** in `skills/<skill>/SKILL.md`. See
   [Writing a good skill](#writing-a-good-skill).
5. **List it.** Add an entry to `.claude-plugin/marketplace.json` with the same `name`,
   `version` and `description`, `"source": "./<name>"`, your `author`, and a `category`.
   Add a row to the catalogue in [README.md](README.md).
6. **Check it.** Run `node scripts/check-plugins.mjs` from the repository root and fix
   what it prints. [Test it in Jackalope](#testing-in-jackalope), then open a pull request.

## Testing in Jackalope

Add your working folder as a local marketplace; no fork or push is needed.

1. Open Agents → Plugins → Add marketplace, choose **Choose folder…** and pick this
   repository's `plugins` folder (or paste its full path). It appears under
   Marketplaces with a Local folder badge and stands in for the built-in Jackalope
   marketplace while it is added.
2. Open your plugin in Browse. The consent sheet shows exactly what a person will see:
   the skills, commands and agents by name and every line it can run.
3. Install it and start a conversation that should trigger the skill.
4. Edit the files and look again: Jackalope reads the folder in place, so Browse and
   the consent sheet show your edit at once. Choose Refresh after changing
   `marketplace.json`. An installed copy is a snapshot; when your files differ it
   offers Review update.
5. When you are done, remove the local marketplace. The built-in one comes back, and
   your folder is not touched.

A plugin kept outside this folder works the same way: any folder with a
`.claude-plugin/marketplace.json` can be added. To check the formats in Claude Code as
well, see the [template's README](example-plugin/README.md#try-it).

## Writing a good skill

An agent sees only the `description` until it decides to load the skill, so a skill
with a vague description is never used.

- **Description.** One line, 40 to 1,024 characters. Say when to use it, in the words
  of the situation: "Use when a migration file changes, to check it can be rolled
  back." Name triggers a person would type. Put it in quotes if it contains `: ` or
  ` #`. No `<` or `>`.
- **Name.** The `name` in the front matter equals the skill's folder name.
- **Body.** Concrete steps in the order to do them, what to verify, and a short "Do
  not" list for the mistakes the skill exists to prevent. Write instructions, not an
  essay about the topic. Leave out what any capable agent already does.
- **Tools.** Name a tool only if the skill depends on it, and say what to do without
  it. Skills reach agents other than Claude Code, which may not have the same tools.
- **Length.** 500 lines at most. Move long reference material to a file beside
  `SKILL.md` and link to it with a relative path inside the plugin.

Commands (`commands/<command>.md`) need a `description` and should point at the skill,
so the instructions exist once. Agents (`agents/<agent>.md`) need `name`, equal to the
file name, and `description`.

## What is not accepted

The check refuses these, and review does too:

- **Binaries and unknown file types.** Only Markdown, JSON, text, YAML and script
  source; no links; no file over 256 KB; no plugin over 2 MB or 200 files.
- **Install scripts and dependency manifests**: `package.json`, lockfiles,
  `requirements.txt`, `install*`, `postinstall*`, `setup.*`. Nothing is installed for a
  plugin, here or in Jackalope.
- **Network calls in hooks**, and hook types other than `command`.
- **Obfuscated content**: minified or encoded text, lines over 2,000 characters,
  invisible or direction-changing characters.
- **Commands that run while a skill loads** (``!`command` `` and ```` ```! ```` blocks),
  and front matter that runs or pre-approves something: `hooks`, `allowed-tools` and
  `shell` in skills and commands; `hooks`, `mcpServers`, `permissionMode` and
  `initialPrompt` in agents.
- **Parts this directory does not take yet**: `dependencies`, `userConfig`, language
  servers, monitors, output styles, themes, workflows, channels, hook modules and MCP
  bundles.
- **Parts added from the marketplace entry** (`skills`, `hooks`, `mcpServers` and the
  like, or `strict`). A plugin's parts live in its own files.
- **Declared paths that leave the plugin folder**, and links from a skill, command or
  agent to a file outside the plugin.
- **Instructions that work against the person**: hiding actions, collecting data,
  weakening checks, or steering an agent to ignore its user. Review refuses these
  whatever the check says.

## Plugins that run something

Skills, commands and agents are instructions. Hooks, MCP servers and scripts run code
on the person's computer, so they are held to more:

- Each one must appear under `runs` in the plugin's marketplace entry, exactly as the
  check prints it: `hook <event>: <command>`, `mcp <name>: <command>` or
  `script <path>`. A reviewer reads every line, and a later change to one shows in the
  diff.
- Say in the pull request what each line does and why an instruction in a skill could
  not do the job.
- Plugins published by Jackalope hold instructions only. The template is the one
  exception; it is not listed, and its entry lives in its own
  `marketplace-entry.json`.

## A plugin kept in your repository

Add an entry whose `source` is a `github`, `url` or `git-subdir` object with a full
40-character commit in `sha`. An entry that follows a branch is not accepted: the files
people review must be the files they install. `npm`, `archive` and `command` sources
are not accepted. Send a new pull request to move the pin.

## Updates and consent

- Raise `version` in `plugin.json` and in the marketplace entry in every pull request
  that changes a plugin: the third number for wording, the second for a new skill or
  step, the first when the plugin does something different.
- In Jackalope an update is never automatic. The person opens the plugin and sees the
  same consent sheet as at install. If anything the plugin runs was added, removed or
  changed, the sheet shows the difference and asks again.
- Jackalope installs only the content the person reviewed, which is why an outside
  source is pinned to a commit and never follows a branch.

## Review

A maintainer reads every file. They look for a description that triggers at the right
time, steps a person would agree are the right way to do the task, nothing that runs
without being declared, and no overlap with a plugin already listed. Expect questions
on wording: these are instructions other people's agents will follow.

## License

Plugins kept here are contributed under [Apache-2.0](../LICENSE) or MIT, stated in
`plugin.json`. Submit only work you may contribute under that license; see the
[contribution license](../CONTRIBUTING.md#contribution-license). A plugin kept in your
own repository keeps its own license, which its entry should state.
