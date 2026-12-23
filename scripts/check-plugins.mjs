// Validates the plugin directory in plugins/: the marketplace file, each listed
// plugin's manifest and files, and that everything a plugin can run is declared
// for review. It only reads files; nothing from a plugin is executed.
//   node scripts/check-plugins.mjs [directory]
import { lstatSync, readdirSync, readFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

const NAME = /^[a-z0-9][a-z0-9-]{0,63}$/;
const SHA = /^[0-9a-f]{40}$/;
const VERSION = /^\d+\.\d+\.\d+$/;
const MAX_FILES = 200;
const MAX_FILE_BYTES = 256_000;
const MAX_PLUGIN_BYTES = 2_000_000;
/** Text a plugin is made of. Anything else is treated as a binary. */
const TEXT_TYPES = new Set(['md', 'json', 'txt', 'sh', 'mjs', 'js', 'ts', 'py', 'yml', 'yaml']);
const SCRIPT_TYPES = new Set(['sh', 'mjs', 'js', 'ts', 'py']);
const RESERVED = new Set(['inline', 'builtin', 'skills-dir', 'synced', 'claude-plugin-test']);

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

/** The commands a hooks or MCP declaration runs, as review lines. */
function declaredRuns(manifest, read) {
  const runs = [];
  const hooks = [read('hooks/hooks.json'), manifest.hooks].filter(
    (value) => value && typeof value === 'object',
  );
  for (const source of hooks) {
    const events = source.hooks && typeof source.hooks === 'object' ? source.hooks : source;
    for (const [event, groups] of Object.entries(events)) {
      for (const group of Array.isArray(groups) ? groups : []) {
        for (const hook of Array.isArray(group?.hooks) ? group.hooks : [group]) {
          runs.push(`hook ${event}: ${hook?.command ?? hook?.url ?? hook?.prompt ?? ''}`.trim());
        }
      }
    }
  }
  const servers = [read('.mcp.json'), manifest.mcpServers].filter(
    (value) => value && typeof value === 'object',
  );
  for (const source of servers) {
    const map =
      source.mcpServers && typeof source.mcpServers === 'object' ? source.mcpServers : source;
    for (const [name, spec] of Object.entries(map)) {
      const line = [spec?.command, ...(Array.isArray(spec?.args) ? spec.args : [])]
        .filter((part) => typeof part === 'string')
        .join(' ');
      runs.push(`mcp ${name}: ${line || spec?.url || ''}`.trim());
    }
  }
  return runs;
}

function checkPlugin(root, entry, issues) {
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
  for (const { file, size } of files) {
    const type = file.includes('.') ? file.split('.').pop().toLowerCase() : '';
    if (!TEXT_TYPES.has(type))
      issues.push(`${label}/${file}: binaries and unknown file types are not allowed.`);
    else if (size > MAX_FILE_BYTES)
      issues.push(`${label}/${file}: larger than ${MAX_FILE_BYTES / 1000} KB.`);
    else if (readFileSync(join(directory, file)).includes(0))
      issues.push(`${label}/${file}: contains binary data.`);
  }

  const manifest = readJson(
    join(directory, '.claude-plugin', 'plugin.json'),
    issues,
    `${label}/.claude-plugin/plugin.json`,
  );
  if (!manifest) return;
  if (manifest.name !== entry.name)
    issues.push(`${label}: plugin.json name must be "${entry.name}".`);
  if (!VERSION.test(manifest.version ?? ''))
    issues.push(`${label}: plugin.json needs a version such as 1.0.0.`);
  else if (entry.version !== manifest.version)
    issues.push(`${label}: the marketplace entry and plugin.json versions differ.`);
  if (typeof manifest.description !== 'string' || manifest.description.trim().length < 20)
    issues.push(`${label}: plugin.json needs a description of at least 20 characters.`);
  if (typeof manifest.author?.name !== 'string' || !manifest.author.name.trim())
    issues.push(`${label}: plugin.json needs author.name.`);
  if (typeof manifest.license !== 'string' || !manifest.license.trim())
    issues.push(`${label}: plugin.json needs a license.`);
  for (const key of ['skills', 'commands', 'agents', 'hooks', 'mcpServers', 'lspServers']) {
    const declared = [manifest[key]].flat().filter((value) => typeof value === 'string');
    for (const path of declared)
      if (safeRelative(path) === null)
        issues.push(`${label}: ${key} path "${path}" leaves the plugin.`);
  }
  if (manifest.dependencies)
    issues.push(`${label}: dependencies are not supported in this directory.`);
  if (manifest.userConfig) issues.push(`${label}: userConfig is not supported in this directory.`);
  if (manifest.lspServers || manifest.experimental || names.has('.lsp.json'))
    issues.push(`${label}: language servers and monitors are not accepted in this directory.`);

  for (const file of names) {
    const skill = /^skills\/([^/]+)\/SKILL\.md$/.exec(file);
    if (!skill) continue;
    const text = readFileSync(join(directory, file), 'utf8');
    const front = /^---\r?\n([\s\S]*?)\r?\n---/.exec(text)?.[1] ?? '';
    if (!NAME.test(skill[1])) issues.push(`${label}/${file}: the skill folder name is not valid.`);
    if (!new RegExp(`^name:\\s*${skill[1]}\\s*$`, 'm').test(front))
      issues.push(`${label}/${file}: front matter name must be "${skill[1]}".`);
    if (!/^description:\s*\S.{19,}$/m.test(front))
      issues.push(`${label}/${file}: front matter needs a description.`);
  }
  if (
    ![...names].some((file) =>
      /^(skills\/[^/]+\/SKILL\.md|commands\/.+\.md|agents\/.+\.md)$/.test(file),
    )
  )
    issues.push(`${label}: adds no skill, command or agent.`);

  const read = (file) => {
    if (!names.has(file)) return null;
    try {
      return JSON.parse(readFileSync(join(directory, file), 'utf8'));
    } catch {
      issues.push(`${label}/${file}: is not valid JSON.`);
      return null;
    }
  };
  const runs = [
    ...declaredRuns(manifest, read),
    ...[...names]
      .filter(
        (file) => SCRIPT_TYPES.has(file.split('.').pop().toLowerCase()) || file.startsWith('bin/'),
      )
      .map((file) => `script ${file}`),
  ].sort();
  const reviewed = Array.isArray(entry.runs) ? [...entry.runs].sort() : [];
  const missing = runs.filter((line) => !reviewed.includes(line));
  const stale = reviewed.filter((line) => !runs.includes(line));
  for (const line of missing)
    issues.push(
      `${label}: runs "${line}", which its marketplace entry does not list under "runs".`,
    );
  for (const line of stale)
    issues.push(
      `${label}: the marketplace entry lists "${line}" under "runs", which the plugin no longer has.`,
    );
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
  for (const entry of catalog.plugins) {
    const name = entry?.name;
    if (typeof name !== 'string' || !NAME.test(name) || RESERVED.has(name)) {
      issues.push(`marketplace.json: "${name}" is not a valid plugin name.`);
      continue;
    }
    if (seen.has(name)) {
      issues.push(`marketplace.json: ${name} is listed twice.`);
      continue;
    }
    seen.add(name);
    if (typeof entry.description !== 'string' || entry.description.trim().length < 20)
      issues.push(`marketplace.json: ${name} needs a description of at least 20 characters.`);
    const source = entry.source;
    if (typeof source === 'string') {
      if (source !== `./${name}`)
        issues.push(`marketplace.json: ${name} source must be "./${name}".`);
      else checkPlugin(root, entry, issues);
    } else if (['github', 'url', 'git-subdir'].includes(source?.source)) {
      if (!SHA.test(source.sha ?? ''))
        issues.push(`marketplace.json: ${name} must pin its source to a full commit in "sha".`);
    } else {
      issues.push(`marketplace.json: ${name} has a source type this directory does not accept.`);
    }
  }
  let folders = [];
  try {
    folders = readdirSync(root, { withFileTypes: true });
  } catch {}
  for (const folder of folders)
    if (folder.isDirectory() && !folder.name.startsWith('.') && !seen.has(folder.name))
      issues.push(`plugins/${folder.name}: is not listed in marketplace.json.`);
  return issues;
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const root = process.argv[2] ?? join(fileURLToPath(new URL('..', import.meta.url)), 'plugins');
  const issues = pluginIssues(root);
  for (const issue of issues) console.error(issue);
  if (issues.length) process.exit(1);
  console.log('The plugin directory is valid.');
}
