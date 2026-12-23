import assert from 'node:assert/strict';
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { pluginIssues, safeRelative } from './check-plugins.mjs';

const DESCRIPTION = 'A fixture plugin that exists for these tests.';

function directory(t, files, entries) {
  const root = mkdtempSync(join(tmpdir(), 'check-plugins-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const all = {
    '.claude-plugin/marketplace.json': JSON.stringify({
      name: 'jackalope',
      owner: { name: 'Jackalope' },
      plugins: entries ?? [
        { name: 'fixture', source: './fixture', description: DESCRIPTION, version: '1.0.0' },
      ],
    }),
    'fixture/.claude-plugin/plugin.json': JSON.stringify({
      name: 'fixture',
      version: '1.0.0',
      description: DESCRIPTION,
      author: { name: 'Fixture' },
      license: 'Apache-2.0',
    }),
    'fixture/skills/fixture/SKILL.md':
      '---\nname: fixture\ndescription: Use when a test needs a valid skill.\n---\n\nBody.\n',
    ...files,
  };
  for (const [file, text] of Object.entries(all)) {
    if (text === null) continue;
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), text);
  }
  return root;
}

const entry = (extra) => ({
  name: 'fixture',
  source: './fixture',
  description: DESCRIPTION,
  version: '1.0.0',
  ...extra,
});

test('the directory in this repository is valid', () => {
  const root = join(dirname(fileURLToPath(import.meta.url)), '..', 'plugins');
  assert.deepEqual(pluginIssues(root), []);
});

test('a well-formed plugin passes', (t) => {
  assert.deepEqual(pluginIssues(directory(t, {})), []);
});

test('paths that leave a folder are refused', () => {
  assert.equal(safeRelative('./skills/review'), 'skills/review');
  assert.equal(safeRelative('./'), '');
  for (const path of ['../x', 'a/../b', '/abs', 'C:/x', 'a\\b', 'a//b', 7])
    assert.equal(safeRelative(path), null, String(path));
});

test('a malformed marketplace or manifest is reported', (t) => {
  assert.match(
    pluginIssues(directory(t, { '.claude-plugin/marketplace.json': '{ not json' }))[0],
    /not valid JSON/,
  );
  assert.match(
    pluginIssues(directory(t, { 'fixture/.claude-plugin/plugin.json': '[]' })).join('\n'),
    /must be a JSON object/,
  );
  const issues = pluginIssues(
    directory(t, {
      'fixture/.claude-plugin/plugin.json': JSON.stringify({ name: 'other', version: '1' }),
    }),
  ).join('\n');
  assert.match(issues, /name must be "fixture"/);
  assert.match(issues, /needs a version/);
  assert.match(issues, /author\.name/);
  assert.match(issues, /license/);
});

test('binaries, hostile paths and unlisted folders are refused', (t) => {
  const issues = pluginIssues(
    directory(t, {
      'fixture/tool.exe': 'MZ',
      'fixture/notes.md': 'text\u0000binary',
      'fixture/.claude-plugin/plugin.json': JSON.stringify({
        name: 'fixture',
        version: '1.0.0',
        description: DESCRIPTION,
        author: { name: 'Fixture' },
        license: 'Apache-2.0',
        skills: ['../../outside'],
      }),
      'stray/README.md': 'Not listed.',
    }),
  ).join('\n');
  assert.match(issues, /tool\.exe: binaries/);
  assert.match(issues, /notes\.md: contains binary data/);
  assert.match(issues, /skills path "\.\.\/\.\.\/outside" leaves the plugin/);
  assert.match(issues, /plugins\/stray: is not listed/);
});

test('everything a plugin runs must be listed for review', (t) => {
  const files = {
    'fixture/hooks/hooks.json': JSON.stringify({
      hooks: { Stop: [{ hooks: [{ type: 'command', command: 'sh notify.sh' }] }] },
    }),
    'fixture/.mcp.json': JSON.stringify({
      mcpServers: { docs: { command: 'node', args: ['s.js'] } },
    }),
    'fixture/notify.sh': 'echo done\n',
  };
  const unlisted = pluginIssues(directory(t, files)).join('\n');
  assert.match(unlisted, /runs "hook Stop: sh notify\.sh"/);
  assert.match(unlisted, /runs "mcp docs: node s\.js"/);
  assert.match(unlisted, /runs "script notify\.sh"/);

  const runs = ['hook Stop: sh notify.sh', 'mcp docs: node s.js', 'script notify.sh'];
  assert.deepEqual(pluginIssues(directory(t, files, [entry({ runs })])), []);
  assert.match(
    pluginIssues(directory(t, {}, [entry({ runs: ['script gone.sh'] })])).join('\n'),
    /no longer has/,
  );
});

test('outside sources must be pinned to a commit', (t) => {
  const outside = (source) => [entry(), { name: 'outside', description: DESCRIPTION, source }];
  assert.match(
    pluginIssues(directory(t, {}, outside({ source: 'github', repo: 'acme/x', ref: 'main' }))).join(
      '\n',
    ),
    /must pin its source/,
  );
  assert.deepEqual(
    pluginIssues(
      directory(t, {}, outside({ source: 'github', repo: 'acme/x', sha: 'a'.repeat(40) })),
    ),
    [],
  );
  assert.match(
    pluginIssues(directory(t, {}, outside({ source: 'npm', package: 'x' }))).join('\n'),
    /does not accept/,
  );
});
