// Validates the plugin directory in plugins/: the marketplace file, each listed
// plugin's manifest and files, the unlisted example plugin, and that everything a
// plugin can run is declared for review. It enforces what plugins/CONTRIBUTING.md
// promises. It only reads files; nothing from a plugin is executed.
//   node scripts/check-plugins.mjs [directory]
import { existsSync, lstatSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join, relative, resolve, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const NAME = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;
const MAX_NAME = 64;
const SHA = /^[0-9a-f]{40}$/;
const VERSION = /^\d+\.\d+\.\d+$/;
const MAX_FILES = 200;
const MAX_FILE_BYTES = 256_000;
const MAX_PLUGIN_BYTES = 2_000_000;
const MAX_LINE = 2_000;
const MAX_SKILL_LINES = 500;
const DESCRIPTION = { min: 20, max: 300 };
const SKILL_DESCRIPTION = { min: 40, max: 1024 };
/** Text a plugin is made of. Anything else is treated as a binary. */
const TEXT_TYPES = new Set(['md', 'json', 'txt', 'sh', 'mjs', 'js', 'ts', 'py', 'yml', 'yaml']);
const SCRIPT_TYPES = new Set(['sh', 'mjs', 'js', 'ts', 'py']);
const LICENSES = new Set(['Apache-2.0', 'MIT']);
const RESERVED = new Set([
  'inline',
  'builtin',
  'skills-dir',
  'synced',
  'claude-plugin-test',
  'claude',
  'anthropic',
  'anthropics',
]);
/** Prefixes Claude Code keeps for Anthropic's own plugins. */
const RESERVED_PREFIX = /^(?:claude|anthropics?|cc-plugin)-/;

/** The template contributors copy. It is validated like a listed plugin but stays
 * out of marketplace.json, because its hook and MCP server are placeholders. */
export const EXAMPLE = 'example-plugin';
/** Plugins by this author are the defaults Jackalope offers first; they hold
 * instructions only. */
const DEFAULT_AUTHOR = 'Jackalope';
const EXAMPLE_ENTRY = 'marketplace-entry.json';

const MANIFEST_FIELDS = new Set([
  '$schema',
  'name',
  'displayName',
  'version',
  'description',
  'author',
  'homepage',
  'repository',
  'license',
  'keywords',
  'metadata',
  'icon',
  'documentationUrl',
  'supportUrl',
  'privacyPolicyUrl',
  'termsOfServiceUrl',
  'skills',
  'commands',
  'agents',
  'hooks',
  'mcpServers',
]);
/** Real plugin.json fields this directory does not take yet. */
const REFUSED_FIELDS = new Set([
  'dependencies',
  'userConfig',
  'lspServers',
  'experimental',
  'channels',
  'outputStyles',
  'workflows',
  'themes',
  'monitors',
  'types',
  'engines',
  'network',
  'defaultEnabled',
]);
/** Component keys a marketplace entry could use to add parts no plugin file shows. */
const ENTRY_COMPONENTS = [
  'skills',
  'commands',
  'agents',
  'hooks',
  'mcpServers',
  'lspServers',
  'outputStyles',
  'experimental',
  'strict',
];
/** Default folders and files of parts this directory does not take yet. */
const REFUSED_PATHS =
  /^(?:\.lsp\.json|CLAUDE\.md|(?:output-styles|workflows|themes|monitors|evals)\/.*)$/;
const INSTALLERS =
  /(?:^|\/)(?:package\.json|package-lock\.json|pnpm-lock\.yaml|yarn\.lock|requirements\.txt|Pipfile|pyproject\.toml|(?:pre|post)?install[^/]*|setup\.(?:sh|py|js|mjs|ts))$/i;
/** Front matter that runs or pre-approves something outside the declared `runs`. */
const REFUSED_FRONT_MATTER = {
  skill: ['hooks', 'allowed-tools', 'shell'],
  command: ['hooks', 'allowed-tools', 'shell'],
  agent: ['hooks', 'mcpServers', 'permissionMode', 'initialPrompt'],
};
const NETWORK =
  /\b(?:curl|wget|nc|ncat|netcat|ssh|scp|sftp|ftp|telnet|iwr|irm|Invoke-WebRequest|Invoke-RestMethod)\b|[a-z][a-z0-9+.-]*:\/\/|\/dev\/tcp\//i;
// Zero-width and direction-control characters, which can hide text from a reviewer.
const INVISIBLE = /[\u200B-\u200F\u202A-\u202E\u2060-\u2064\u2066-\u2069\uFEFF]/;
const ENCODED = /[A-Za-z0-9+/=_-]{200,}/;
/** A skill or command line Claude Code would run as a shell command while loading it. */
const SHELL_INJECTION = /(?:^|\s)!`[^`\n]|^[ \t]*(?:```|~~~)!/m;

/** A path inside a folder as `/`-separated parts, or null when it could leave it. */
export function safeRelative(text) {
  if (typeof text !== 'string' || text.length > 300 || /[\\\0:]/.test(text)) return null;
  const path = text.replace(/^\.\//, '').replace(/\/+$/, '');
  if (path === '' || path === '.') return '';
  if (path.startsWith('/')) return null;
  return path
    .split('/')
    .every((part) => part && part !== '.' && part !== '..' && part === part.trim())
    ? path
    : null;
}

function scalar(raw, key, problems) {
  const text = raw.trim();
  if (text === '') return '';
  if (/^[>|]/.test(text) || /^[[{]/.test(text)) return null;
  if (text.startsWith('"')) {
    try {
      const value = JSON.parse(text);
      if (typeof value === 'string') return value;
    } catch {}
    problems.push(`"${key}" has an unfinished double-quoted value`);
    return '';
  }
  if (text.startsWith("'")) {
    if (text.length > 1 && text.endsWith("'")) return text.slice(1, -1).replaceAll("''", "'");
    problems.push(`"${key}" has an unfinished single-quoted value`);
    return '';
  }
  if (/^[&*!%@`]/.test(text) || /: |:$| #/.test(text))
    problems.push(`"${key}" needs quotes: it starts with a YAML symbol or contains ": " or " #"`);
  return text;
}

/**
 * The YAML front matter of a Markdown file: `fields` maps each top-level key to its
 * one-line text, or to null for a list, a map or a block. Returns null without an
 * opening `---` on the first line.
 */
export function frontMatter(text) {
  const match = /^---\r?\n([\s\S]*?)\r?\n---[ \t]*(?:\r?\n|$)/.exec(text);
  if (!match) return null;
  const fields = new Map();
  const problems = [];
  let key = null;
  for (const line of match[1].split(/\r?\n/)) {
    if (!line.trim() || line.trimStart().startsWith('#')) continue;
    const top = /^([A-Za-z][\w-]*):(?:[ \t]+(.*))?$/.exec(line);
    if (top) {
      key = top[1];
      if (fields.has(key)) problems.push(`"${key}" appears twice`);
      fields.set(key, scalar(top[2] ?? '', key, problems));
    } else if (/^\s/.test(line) && key) {
      fields.set(key, null);
    } else {
      problems.push(`"${line.slice(0, 40)}" is not a "key: value" line`);
    }
  }
  return { fields, problems, body: text.slice(match[0].length) };
}

function readJson(path, issues, label) {
  try {
    const value = JSON.parse(readFileSync(path, 'utf8'));
    if (value && typeof value === 'object' && !Array.isArray(value)) return value;
    issues.push(`${label}: must be a JSON object.`);
  } catch (error) {
    issues.push(`${label}: ${error.code === 'ENOENT' ? 'is missing' : 'is not valid JSON'}.`);
  }
  return null;
}

/** Every file below `root`, relative to it. Links are reported, never followed. */
function walk(root, issues, label) {
  const files = [];
  const visit = (directory) => {
    for (const name of readdirSync(directory).sort()) {
      const path = join(directory, name);
      const file = relative(root, path).split(sep).join('/');
      const stat = lstatSync(path);
      if (stat.isSymbolicLink()) issues.push(`${label}/${file}: links are not allowed.`);
      else if (stat.isDirectory()) visit(path);
      else if (stat.isFile()) files.push({ file, size: stat.size });
    }
  };
  visit(root);
  return files;
}

function nameIssue(name) {
  if (typeof name !== 'string' || !NAME.test(name) || name.length > MAX_NAME)
    return 'use lowercase letters, digits and single hyphens, 64 characters at most';
  if (RESERVED.has(name) || RESERVED_PREFIX.test(name)) return 'Claude Code reserves that name';
  return null;
}

/** Relative Markdown links in `text` that are missing or, with `within`, leave that folder. */
function linkIssues(text, file, within) {
  const issues = [];
  const prose = text.replace(/(```|~~~)[\s\S]*?\1/g, '');
  for (const match of prose.matchAll(/\[[^\]]*\]\(([^\s)]+)\)/g)) {
    const target = decodeURIComponent(match[1].split('#')[0]);
    if (!target || /^(?:[a-z][a-z0-9+.-]*:|\/)/i.test(target)) continue;
    const path = resolve(dirname(file), target);
    if (!existsSync(path)) issues.push(`links to "${match[1]}", which does not exist.`);
    else if (within && relative(within, path).startsWith('..'))
      issues.push(
        `links to "${match[1]}", outside the plugin; an installed plugin has no such file.`,
      );
  }
  return issues;
}

/** Hook and MCP declarations from a default file and a manifest key that may name files. */
function declarations(fromFile, fromManifest, read, wrapper) {
  const sources = [fromFile];
  for (const value of [fromManifest].flat()) {
    if (typeof value === 'string') sources.push(/\.json$/i.test(value) ? read(value) : null);
    // An inline declaration is the map itself, without the wrapper a file has.
    else if (value && typeof value === 'object') sources.push({ [wrapper]: value });
  }
  return sources
    .filter((value) => value && typeof value === 'object' && !Array.isArray(value))
    .map((value) =>
      value[wrapper] && typeof value[wrapper] === 'object' ? value[wrapper] : value,
    );
}

/** What a hooks or MCP declaration runs: a review line, plus the reason it is refused. */
function declaredRuns(manifest, read, issues, label) {
  const runs = [];
  const hooksFile = read('hooks/hooks.json');
  if (hooksFile?.modules)
    issues.push(`${label}/hooks/hooks.json: hook modules are not accepted in this directory.`);
  for (const events of declarations(hooksFile, manifest.hooks, read, 'hooks')) {
    for (const [event, groups] of Object.entries(events)) {
      for (const group of Array.isArray(groups) ? groups : []) {
        for (const hook of Array.isArray(group?.hooks) ? group.hooks : [group]) {
          const command = [hook?.command, ...(Array.isArray(hook?.args) ? hook.args : [])]
            .filter((part) => typeof part === 'string')
            .join(' ');
          const line = `hook ${event}: ${command || hook?.url || hook?.prompt || ''}`.trim();
          runs.push(line);
          if (hook?.type !== 'command')
            issues.push(
              `${label}: "${line}" must be a "command" hook; other hook types are not accepted.`,
            );
          else if (NETWORK.test(command))
            issues.push(`${label}: "${line}" reaches the network, which hooks here may not do.`);
        }
      }
    }
  }
  for (const value of [manifest.mcpServers].flat())
    if (typeof value === 'string' && !/\.json$/i.test(value))
      issues.push(`${label}: MCP bundles ("${value}") are not accepted in this directory.`);
  for (const map of declarations(read('.mcp.json'), manifest.mcpServers, read, 'mcpServers')) {
    for (const [name, spec] of Object.entries(map)) {
      const line = [spec?.command, ...(Array.isArray(spec?.args) ? spec.args : [])]
        .filter((part) => typeof part === 'string')
        .join(' ');
      runs.push(`mcp ${name}: ${line || spec?.url || ''}`.trim());
    }
  }
  return runs;
}

function checkManifest(manifest, entry, issues, label) {
  if (manifest.name !== entry.name)
    issues.push(`${label}: plugin.json name must be "${entry.name}".`);
  if (!VERSION.test(manifest.version ?? ''))
    issues.push(`${label}: plugin.json needs a version such as 1.0.0.`);
  else if (entry.version !== manifest.version)
    issues.push(`${label}: the marketplace entry and plugin.json versions differ.`);
  const description = typeof manifest.description === 'string' ? manifest.description.trim() : '';
  if (description.length < DESCRIPTION.min || description.length > DESCRIPTION.max)
    issues.push(
      `${label}: plugin.json needs a description of ${DESCRIPTION.min} to ${DESCRIPTION.max} characters.`,
    );
  else if (entry.description !== manifest.description)
    issues.push(`${label}: the marketplace entry and plugin.json descriptions differ.`);
  if (typeof manifest.author?.name !== 'string' || !manifest.author.name.trim())
    issues.push(`${label}: plugin.json needs author.name.`);
  if (!LICENSES.has(manifest.license))
    issues.push(`${label}: plugin.json needs a license of ${[...LICENSES].join(' or ')}.`);
  if (
    manifest.keywords !== undefined &&
    !(Array.isArray(manifest.keywords) && manifest.keywords.every((k) => typeof k === 'string'))
  )
    issues.push(`${label}: plugin.json keywords must be a list of words.`);
  for (const key of Object.keys(manifest)) {
    if (REFUSED_FIELDS.has(key))
      issues.push(`${label}: plugin.json "${key}" is not accepted in this directory.`);
    else if (!MANIFEST_FIELDS.has(key))
      issues.push(`${label}: plugin.json "${key}" is not a plugin.json field.`);
  }
  for (const key of ['skills', 'commands', 'agents', 'hooks', 'mcpServers']) {
    for (const path of [manifest[key]].flat().filter((value) => typeof value === 'string')) {
      if (/^https?:/i.test(path)) continue;
      if (safeRelative(path) === null)
        issues.push(`${label}: ${key} path "${path}" leaves the plugin.`);
      else if (!path.startsWith('./') && path !== '.')
        issues.push(`${label}: ${key} path "${path}" must start with "./".`);
    }
  }
}

/** Checks one skill, command or agent file and returns whether it parsed. */
function checkInstructions(kind, file, name, text, issues, label) {
  const where = `${label}/${file}`;
  const front = frontMatter(text);
  if (!front) {
    issues.push(`${where}: needs front matter between "---" lines, starting on the first line.`);
    return;
  }
  for (const problem of front.problems) issues.push(`${where}: front matter ${problem}.`);
  for (const key of REFUSED_FRONT_MATTER[kind])
    if (front.fields.has(key))
      issues.push(`${where}: front matter "${key}" is not accepted in this directory.`);
  if (kind !== 'agent' && SHELL_INJECTION.test(front.body))
    issues.push(`${where}: runs a shell command while loading (!\`…\`), which is not accepted.`);
  if (!front.body.trim()) issues.push(`${where}: has no instructions after the front matter.`);

  const description = front.fields.get('description');
  const limit = kind === 'skill' ? SKILL_DESCRIPTION : { min: 10, max: SKILL_DESCRIPTION.max };
  if (description === null || description === undefined)
    issues.push(`${where}: front matter needs a description on one line.`);
  else if (description.length < limit.min || description.length > limit.max)
    issues.push(
      `${where}: the description must be ${limit.min} to ${limit.max} characters (it is ${description.length}).`,
    );
  else if (/[<>]/.test(description))
    issues.push(`${where}: the description may not contain "<" or ">".`);
  else if (kind === 'skill' && !/\b(?:use|when)\b/i.test(description))
    issues.push(`${where}: the description must say when to use the skill ("Use when …").`);

  if (kind === 'command') return;
  if (!NAME.test(name) || name.length > MAX_NAME)
    issues.push(
      `${where}: "${name}" is not a valid ${kind} name (lowercase letters, digits and single hyphens, 64 at most).`,
    );
  if (front.fields.get('name') !== name)
    issues.push(`${where}: front matter name must be "${name}".`);
  if (kind === 'skill' && text.split('\n').length > MAX_SKILL_LINES)
    issues.push(
      `${where}: longer than ${MAX_SKILL_LINES} lines; move reference material to another file.`,
    );
}

function checkPlugin(root, entry, issues, { example = false } = {}) {
  const label = `plugins/${entry.name}`;
  const directory = join(root, entry.name);
  let files;
  try {
    files = walk(directory, issues, label);
  } catch {
    issues.push(`${label}: the folder is missing.`);
    return;
  }
  const names = new Set(files.map((item) => item.file));
  if (files.length > MAX_FILES) issues.push(`${label}: more than ${MAX_FILES} files.`);
  if (files.reduce((total, item) => total + item.size, 0) > MAX_PLUGIN_BYTES)
    issues.push(`${label}: larger than ${MAX_PLUGIN_BYTES / 1_000_000} MB.`);
  const texts = new Map();
  for (const { file, size } of files) {
    const type = file.includes('.') ? file.split('.').pop().toLowerCase() : '';
    if (!TEXT_TYPES.has(type)) {
      issues.push(`${label}/${file}: binaries and unknown file types are not allowed.`);
      continue;
    }
    if (size > MAX_FILE_BYTES) {
      issues.push(`${label}/${file}: larger than ${MAX_FILE_BYTES / 1000} KB.`);
      continue;
    }
    const bytes = readFileSync(join(directory, file));
    if (bytes.includes(0)) {
      issues.push(`${label}/${file}: contains binary data.`);
      continue;
    }
    const text = bytes.toString('utf8');
    texts.set(file, text);
    if (INVISIBLE.test(text))
      issues.push(`${label}/${file}: contains invisible or direction-changing characters.`);
    if (text.split('\n').some((line) => line.length > MAX_LINE) || ENCODED.test(text))
      issues.push(`${label}/${file}: has minified, encoded or obfuscated content.`);
    if (INSTALLERS.test(file))
      issues.push(`${label}/${file}: install scripts and dependency manifests are not accepted.`);
    if (REFUSED_PATHS.test(file))
      issues.push(`${label}/${file}: this kind of plugin part is not accepted in this directory.`);
    if (file === EXAMPLE_ENTRY && !example)
      issues.push(
        `${label}/${file}: move this entry into .claude-plugin/marketplace.json and delete the file.`,
      );
  }

  const manifest = readJson(
    join(directory, '.claude-plugin', 'plugin.json'),
    issues,
    `${label}/.claude-plugin/plugin.json`,
  );
  if (!manifest) return;
  checkManifest(manifest, entry, issues, label);

  let parts = 0;
  for (const [file, text] of texts) {
    const skill = /^skills\/([^/]+)\/SKILL\.md$/.exec(file);
    const agent = /^agents\/(?:.+\/)?([^/]+)\.md$/.exec(file);
    if (skill) checkInstructions('skill', file, skill[1], text, issues, label);
    else if (agent) checkInstructions('agent', file, agent[1], text, issues, label);
    else if (/^commands\/.+\.md$/.test(file))
      checkInstructions('command', file, '', text, issues, label);
    if (skill || agent || file.startsWith('commands/')) parts += 1;
    if (file.endsWith('.md')) {
      // A plugin's README may point at the guides beside it; the files an agent
      // loads are installed alone, so their links must stay inside the plugin.
      const within = file === 'README.md' ? null : directory;
      for (const issue of linkIssues(text, join(directory, file), within))
        issues.push(`${label}/${file}: ${issue}`);
    }
  }
  if (parts === 0) issues.push(`${label}: adds no skill, command or agent.`);

  const read = (file) => {
    const path = safeRelative(file);
    if (path === null || !texts.has(path)) return null;
    try {
      return JSON.parse(texts.get(path));
    } catch {
      issues.push(`${label}/${path}: is not valid JSON.`);
      return null;
    }
  };
  const runs = [
    ...declaredRuns(manifest, read, issues, label),
    ...[...names]
      .filter(
        (file) => SCRIPT_TYPES.has(file.split('.').pop().toLowerCase()) || file.startsWith('bin/'),
      )
      .map((file) => `script ${file}`),
  ].sort();
  if (!example && manifest.author?.name === DEFAULT_AUTHOR)
    for (const line of runs)
      issues.push(
        `${label}: plugins by ${DEFAULT_AUTHOR} hold instructions only, but this one runs "${line}".`,
      );
  const reviewed =
    Array.isArray(entry.runs) && entry.runs.every((line) => typeof line === 'string')
      ? [...entry.runs].sort()
      : [];
  if (entry.runs !== undefined && reviewed.length !== entry.runs?.length)
    issues.push(`${label}: "runs" must be a list of lines.`);
  for (const line of runs.filter((line) => !reviewed.includes(line)))
    issues.push(
      `${label}: runs "${line}", which its marketplace entry does not list under "runs".`,
    );
  for (const line of reviewed.filter((line) => !runs.includes(line)))
    issues.push(
      `${label}: the marketplace entry lists "${line}" under "runs", which the plugin no longer has.`,
    );

  if (example)
    for (const [part, present] of [
      ['a README.md', names.has('README.md')],
      ['a skill', [...names].some((file) => /^skills\/[^/]+\/SKILL\.md$/.test(file))],
      ['a command', [...names].some((file) => /^commands\/.+\.md$/.test(file))],
      ['an agent', [...names].some((file) => /^agents\/.+\.md$/.test(file))],
      ['hooks/hooks.json', names.has('hooks/hooks.json')],
      ['.mcp.json', names.has('.mcp.json')],
    ])
      if (!present)
        issues.push(`${label}: the example must show every part, and ${part} is missing.`);
}

/** Checks one marketplace entry's own fields; returns whether its plugin is kept here. */
function checkEntry(entry, issues) {
  const name = entry.name;
  const description = typeof entry.description === 'string' ? entry.description.trim() : '';
  if (description.length < DESCRIPTION.min || description.length > DESCRIPTION.max)
    issues.push(
      `marketplace.json: ${name} needs a description of ${DESCRIPTION.min} to ${DESCRIPTION.max} characters.`,
    );
  for (const key of ENTRY_COMPONENTS)
    if (entry[key] !== undefined)
      issues.push(
        `marketplace.json: ${name} sets "${key}"; a plugin's parts belong in its own files, where they are reviewed.`,
      );
  const source = entry.source;
  if (typeof source === 'string') {
    if (source === `./${name}`) return true;
    issues.push(`marketplace.json: ${name} source must be "./${name}".`);
  } else if (['github', 'url', 'git-subdir'].includes(source?.source)) {
    if (!SHA.test(source.sha ?? ''))
      issues.push(`marketplace.json: ${name} must pin its source to a full commit in "sha".`);
  } else {
    issues.push(`marketplace.json: ${name} has a source type this directory does not accept.`);
  }
  return false;
}

/** Every problem in the plugin directory at `root`, as one line each. */
export function pluginIssues(root) {
  const issues = [];
  const catalog = readJson(
    join(root, '.claude-plugin', 'marketplace.json'),
    issues,
    'plugins/.claude-plugin/marketplace.json',
  );
  if (!catalog) return issues;
  if (catalog.name !== 'jackalope') issues.push('marketplace.json: name must be "jackalope".');
  if (typeof catalog.owner?.name !== 'string')
    issues.push('marketplace.json: owner.name is required.');
  if (!Array.isArray(catalog.plugins)) {
    issues.push('marketplace.json: plugins must be a list.');
    return issues;
  }
  const seen = new Set();
  const kept = [];
  for (const entry of catalog.plugins) {
    const name = entry?.name;
    const problem = nameIssue(name);
    if (problem) {
      issues.push(`marketplace.json: "${name}" is not a valid plugin name (${problem}).`);
      continue;
    }
    if (seen.has(name)) {
      issues.push(`marketplace.json: ${name} is listed twice.`);
      continue;
    }
    seen.add(name);
    if (name === EXAMPLE) {
      issues.push(
        `marketplace.json: ${EXAMPLE} is a template and stays unlisted; its entry lives in plugins/${EXAMPLE}/${EXAMPLE_ENTRY}.`,
      );
      continue;
    }
    if (checkEntry(entry, issues)) {
      kept.push(name);
      checkPlugin(root, entry, issues);
    }
  }

  if (existsSync(join(root, EXAMPLE))) {
    const entry = readJson(
      join(root, EXAMPLE, EXAMPLE_ENTRY),
      issues,
      `plugins/${EXAMPLE}/${EXAMPLE_ENTRY}`,
    );
    if (entry) {
      if (entry.name !== EXAMPLE)
        issues.push(`plugins/${EXAMPLE}/${EXAMPLE_ENTRY}: name must be "${EXAMPLE}".`);
      else if (checkEntry(entry, issues)) checkPlugin(root, entry, issues, { example: true });
    }
  }

  let folders = [];
  try {
    folders = readdirSync(root, { withFileTypes: true });
  } catch {}
  for (const folder of folders)
    if (
      folder.isDirectory() &&
      !folder.name.startsWith('.') &&
      !seen.has(folder.name) &&
      folder.name !== EXAMPLE
    )
      issues.push(`plugins/${folder.name}: is not listed in marketplace.json.`);

  for (const file of ['README.md', 'CONTRIBUTING.md']) {
    const path = join(root, file);
    if (!existsSync(path)) continue;
    const text = readFileSync(path, 'utf8');
    for (const issue of linkIssues(text, path, null)) issues.push(`plugins/${file}: ${issue}`);
    if (file !== 'README.md') continue;
    for (const name of kept)
      if (!new RegExp(`\\]\\((?:\\./)?${name}/?\\)`).test(text))
        issues.push(`plugins/README.md: the catalogue does not link to ${name}.`);
  }
  return issues;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = process.argv[2] ?? join(fileURLToPath(new URL('..', import.meta.url)), 'plugins');
  const issues = pluginIssues(root);
  for (const issue of issues) console.error(issue);
  if (issues.length) process.exit(1);
  console.log('The plugin directory is valid.');
}
