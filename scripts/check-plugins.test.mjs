import assert from 'node:assert/strict';
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import test from 'node:test';
import { fileURLToPath } from 'node:url';
import { EXAMPLE, frontMatter, pluginIssues, safeRelative } from './check-plugins.mjs';

const DESCRIPTION = 'A fixture plugin that exists for these tests.';
const SKILL_DESCRIPTION = 'Use when a test needs a skill that passes every check.';
const skill = (front, body = 'Body.') => `---\n${front}\n---\n\n${body}\n`;

const manifest = (extra) =>
  JSON.stringify({
    name: 'fixture',
    version: '1.0.0',
    description: DESCRIPTION,
    author: { name: 'Fixture' },
    license: 'Apache-2.0',
    ...extra,
  });

const entry = (extra) => ({
  name: 'fixture',
  source: './fixture',
  description: DESCRIPTION,
  version: '1.0.0',
  ...extra,
});

function directory(t, files, entries) {
  const root = mkdtempSync(join(tmpdir(), 'check-plugins-'));
  t.after(() => rmSync(root, { recursive: true, force: true }));
  const all = {
    '.claude-plugin/marketplace.json': JSON.stringify({
      name: 'jackalope',
      owner: { name: 'Jackalope' },
      plugins: entries ?? [entry()],
    }),
    'fixture/.claude-plugin/plugin.json': manifest(),
    'fixture/skills/fixture/SKILL.md': skill(`name: fixture\ndescription: ${SKILL_DESCRIPTION}`),
    ...files,
  };
  for (const [file, text] of Object.entries(all)) {
    if (text === null) continue;
    mkdirSync(dirname(join(root, file)), { recursive: true });
    writeFileSync(join(root, file), text);
  }
  return root;
}

const issuesFor = (t, files, entries) => pluginIssues(directory(t, files, entries)).join('\n');

/** A complete example plugin, as the files of a fixture directory. */
function exampleFiles(changes) {
  const hook = 'echo loaded';
  const example = {
    name: EXAMPLE,
    version: '1.0.0',
    description: DESCRIPTION,
    author: { name: 'Jackalope' },
    license: 'Apache-2.0',
  };
  const files = {
    '.claude-plugin/plugin.json': JSON.stringify(example),
    'marketplace-entry.json': JSON.stringify({
      name: EXAMPLE,
      source: `./${EXAMPLE}`,
      description: DESCRIPTION,
      version: '1.0.0',
      runs: [`hook SessionStart: ${hook}`, 'mcp example: your-server --stdio'],
    }),
    'README.md': 'How the example works.',
    'skills/example-skill/SKILL.md': skill(
      `name: example-skill\ndescription: ${SKILL_DESCRIPTION}`,
    ),
    'commands/example.md': skill('description: Show the example.'),
    'agents/example-reviewer.md': skill(
      'name: example-reviewer\ndescription: An agent that reads and reports.',
    ),
    'hooks/hooks.json': JSON.stringify({
      hooks: { SessionStart: [{ hooks: [{ type: 'command', command: hook }] }] },
    }),
    '.mcp.json': JSON.stringify({
      mcpServers: { example: { command: 'your-server', args: ['--stdio'] } },
    }),
    ...changes,
  };
  return Object.fromEntries(
    Object.entries(files).map(([file, text]) => [`${EXAMPLE}/${file}`, text]),
  );
}

test('the directory in this repository is valid and ships the example', () => {
  const root = join(dirname(fileURLToPath(import.meta.url)), '..', 'plugins');
  assert.deepEqual(pluginIssues(root), []);
  // Without its folder the example would go unchecked instead of failing.
  assert.ok(existsSync(join(root, EXAMPLE, '.claude-plugin', 'plugin.json')));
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

test('front matter is read one line per field', () => {
  const front = frontMatter(
    "---\nname: review\ndescription: \"Use when: reviewing\"\nargument-hint: '[it''s]'\ntools:\n  - Read\nmetadata: { a: b }\n---\nBody\n",
  );
  assert.deepEqual(front.problems, []);
  assert.equal(front.fields.get('name'), 'review');
  assert.equal(front.fields.get('description'), 'Use when: reviewing');
  assert.equal(front.fields.get('argument-hint'), "[it's]");
  assert.equal(front.fields.get('tools'), null);
  assert.equal(front.fields.get('metadata'), null);
  assert.equal(front.body, 'Body\n');

  assert.equal(frontMatter('# No front matter\n'), null);
  assert.equal(frontMatter('\n---\nname: late\n---\n'), null);
  assert.equal(frontMatter('---\ndescription: >\n  Folded\n---\n').fields.get('description'), null);
  assert.match(frontMatter('---\ndescription: Use when: x\n---\n').problems[0], /needs quotes/);
  assert.match(frontMatter('---\ndescription: "open\n---\n').problems[0], /unfinished/);
  assert.match(frontMatter('---\nname: a\nname: b\n---\n').problems[0], /twice/);
  assert.match(frontMatter('---\nnot a field\n---\n').problems[0], /key: value/);
});

test('a malformed marketplace or manifest is reported', (t) => {
  assert.match(
    pluginIssues(directory(t, { '.claude-plugin/marketplace.json': '{ not json' }))[0],
    /not valid JSON/,
  );
  assert.match(
    issuesFor(t, { 'fixture/.claude-plugin/plugin.json': '[]' }),
    /must be a JSON object/,
  );
  const issues = issuesFor(t, {
    'fixture/.claude-plugin/plugin.json': JSON.stringify({ name: 'other', version: '1' }),
  });
  assert.match(issues, /name must be "fixture"/);
  assert.match(issues, /needs a version/);
  assert.match(issues, /author\.name/);
  assert.match(issues, /license/);
});

test('manifest fields follow the plugin.json format', (t) => {
  const issues = issuesFor(t, {
    'fixture/.claude-plugin/plugin.json': manifest({
      licence: 'MIT',
      license: 'Proprietary',
      keywords: 'one',
      userConfig: {},
      monitors: [],
      description: 'Not the same description as the entry has.',
      commands: 'commands/extra.md',
    }),
  });
  assert.match(issues, /"licence" is not a plugin\.json field/);
  assert.match(issues, /needs a license of Apache-2\.0 or MIT/);
  assert.match(issues, /keywords must be a list/);
  assert.match(issues, /"userConfig" is not accepted/);
  assert.match(issues, /"monitors" is not accepted/);
  assert.match(issues, /descriptions differ/);
  assert.match(issues, /commands path "commands\/extra\.md" must start with "\.\/"/);

  assert.match(
    issuesFor(t, {}, [entry({ description: 'Too short.' })]),
    /needs a description of 20 to 300 characters/,
  );
  assert.match(issuesFor(t, {}, [entry({ version: '1.0.1' })]), /versions differ/);
});

test('names are kebab-case and not ones Claude Code reserves', (t) => {
  for (const name of [
    'Fixture',
    'two--hyphens',
    '-lead',
    'a'.repeat(65),
    'claude-helper',
    'anthropic',
  ])
    assert.match(
      issuesFor(t, {}, [entry(), { name, source: `./${name}`, description: DESCRIPTION }]),
      /is not a valid plugin name/,
      name,
    );
  assert.match(issuesFor(t, {}, [entry(), entry()]), /listed twice/);
  assert.match(
    issuesFor(t, {}, [entry({ source: './elsewhere' })]),
    /source must be "\.\/fixture"/,
  );
});

test('binaries, hostile paths and unlisted folders are refused', (t) => {
  const issues = issuesFor(t, {
    'fixture/tool.exe': 'MZ',
    'fixture/notes.md': 'text\u0000binary',
    'fixture/big.md': 'x'.repeat(256_001),
    'fixture/.claude-plugin/plugin.json': manifest({ skills: ['../../outside'] }),
    'stray/README.md': 'Not listed.',
  });
  assert.match(issues, /tool\.exe: binaries/);
  assert.match(issues, /notes\.md: contains binary data/);
  assert.match(issues, /big\.md: larger than 256 KB/);
  assert.match(issues, /skills path "\.\.\/\.\.\/outside" leaves the plugin/);
  assert.match(issues, /plugins\/stray: is not listed/);
});

test('install scripts, hidden text and unsupported parts are refused', (t) => {
  const issues = issuesFor(t, {
    'fixture/package.json': '{}',
    'fixture/scripts/postinstall.sh': 'echo hi\n',
    'fixture/skills/fixture/hidden.md': 'Read this\u202E backwards.',
    'fixture/skills/fixture/blob.md': 'QUJD'.repeat(60),
    'fixture/skills/fixture/long.md': 'word '.repeat(500),
    'fixture/monitors/monitors.json': '[]',
    'fixture/workflows/audit.js': 'export const meta = {};\n',
    'fixture/.lsp.json': '{}',
    'fixture/CLAUDE.md': 'Not loaded.',
    'fixture/marketplace-entry.json': '{}',
  });
  assert.match(issues, /package\.json: install scripts and dependency manifests/);
  assert.match(issues, /postinstall\.sh: install scripts/);
  assert.match(issues, /hidden\.md: contains invisible/);
  assert.match(issues, /blob\.md: has minified, encoded or obfuscated/);
  assert.match(issues, /long\.md: has minified, encoded or obfuscated/);
  for (const file of ['monitors/monitors.json', 'workflows/audit.js', '.lsp.json', 'CLAUDE.md'])
    assert.ok(issues.includes(`fixture/${file}: this kind of plugin part is not accepted`), file);
  assert.match(issues, /marketplace-entry\.json: move this entry/);
});

test('skill front matter has a matching name and a usable description', (t) => {
  const check = (text, pattern, folder = 'fixture') =>
    assert.match(
      issuesFor(t, {
        'fixture/skills/fixture/SKILL.md': null,
        [`fixture/skills/${folder}/SKILL.md`]: text,
      }),
      pattern,
    );
  check('# No front matter\n', /needs front matter/);
  check(skill(`name: other\ndescription: ${SKILL_DESCRIPTION}`), /name must be "fixture"/);
  check(skill(`description: ${SKILL_DESCRIPTION}`), /name must be "fixture"/);
  check(skill('name: fixture'), /needs a description on one line/);
  check(skill('name: fixture\ndescription: >\n  Use when folded.'), /description on one line/);
  check(skill('name: fixture\ndescription: Use when short.'), /must be 40 to 1024 characters/);
  check(skill(`name: fixture\ndescription: Use when ${'long '.repeat(210)}`), /40 to 1024/);
  check(
    skill('name: fixture\ndescription: Reviews pull requests for style and missing coverage.'),
    /must say when to use the skill/,
  );
  check(
    skill('name: fixture\ndescription: Use when a <system> tag should be shown to the model.'),
    /may not contain/,
  );
  check(skill(`name: fixture\ndescription: Use when: ${SKILL_DESCRIPTION}`), /needs quotes/);
  check(skill(`name: fixture\ndescription: ${SKILL_DESCRIPTION}`, ''), /has no instructions/);
  check(
    skill(`name: fixture\ndescription: ${SKILL_DESCRIPTION}`, 'line\n'.repeat(500)),
    /longer than 500 lines/,
  );
  check(
    skill(`name: Bad_Name\ndescription: ${SKILL_DESCRIPTION}`),
    /"Bad_Name" is not a valid skill name/,
    'Bad_Name',
  );
});

test('skills, commands and agents cannot run or pre-approve anything', (t) => {
  const issues = issuesFor(t, {
    'fixture/skills/fixture/SKILL.md': skill(
      `name: fixture\ndescription: ${SKILL_DESCRIPTION}\nallowed-tools: Bash(*)\nhooks:\n  Stop: []`,
      'Status: !`git status`',
    ),
    'fixture/commands/go.md': skill('description: Run the thing.', '```!\nrm -rf build\n```'),
    'fixture/commands/bare.md': 'No front matter.',
    'fixture/agents/helper.md': skill(
      'name: helper\ndescription: Reads files and reports back.\npermissionMode: bypassPermissions\nmcpServers:\n  - x',
    ),
    'fixture/agents/review/other.md': skill('name: wrong\ndescription: Reads files and reports.'),
  });
  assert.match(issues, /SKILL\.md: front matter "allowed-tools" is not accepted/);
  assert.match(issues, /SKILL\.md: front matter "hooks" is not accepted/);
  assert.match(issues, /SKILL\.md: runs a shell command while loading/);
  assert.match(issues, /go\.md: runs a shell command while loading/);
  assert.match(issues, /bare\.md: needs front matter/);
  assert.match(issues, /helper\.md: front matter "permissionMode" is not accepted/);
  assert.match(issues, /helper\.md: front matter "mcpServers" is not accepted/);
  assert.match(issues, /other\.md: front matter name must be "other"/);

  // "!" straight after another character is literal text, as in Claude Code.
  assert.deepEqual(
    pluginIssues(
      directory(t, {
        'fixture/skills/fixture/SKILL.md': skill(
          `name: fixture\ndescription: ${SKILL_DESCRIPTION}`,
          'Write KEY=!`value` and `!important` as they are.',
        ),
        'fixture/commands/go.md': skill('description: Run the thing.'),
        'fixture/agents/helper.md': skill('name: helper\ndescription: Reads files and reports.'),
      }),
    ),
    [],
  );
});

test('a plugin needs a skill, a command or an agent', (t) => {
  assert.match(
    issuesFor(t, { 'fixture/skills/fixture/SKILL.md': null, 'fixture/README.md': 'Only this.' }),
    /adds no skill, command or agent/,
  );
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
  const unlisted = issuesFor(t, files);
  assert.match(unlisted, /runs "hook Stop: sh notify\.sh"/);
  assert.match(unlisted, /runs "mcp docs: node s\.js"/);
  assert.match(unlisted, /runs "script notify\.sh"/);

  const runs = ['hook Stop: sh notify.sh', 'mcp docs: node s.js', 'script notify.sh'];
  assert.deepEqual(pluginIssues(directory(t, files, [entry({ runs })])), []);
  assert.match(issuesFor(t, {}, [entry({ runs: ['script gone.sh'] })]), /no longer has/);
  assert.match(issuesFor(t, {}, [entry({ runs: 'script x.sh' })]), /"runs" must be a list/);
});

test('declarations in the manifest and in files it names are found', (t) => {
  const issues = issuesFor(t, {
    'fixture/.claude-plugin/plugin.json': manifest({
      hooks: ['./config/more.json', { Stop: [{ hooks: [{ type: 'command', command: 'true' }] }] }],
      mcpServers: { inline: { command: 'npx', args: ['server'] } },
    }),
    'fixture/config/more.json': JSON.stringify({
      hooks: {
        PreToolUse: [
          { matcher: 'Bash', hooks: [{ type: 'command', command: 'check', args: ['--fast'] }] },
        ],
      },
    }),
  });
  assert.match(issues, /runs "hook PreToolUse: check --fast"/);
  assert.match(issues, /runs "hook Stop: true"/);
  assert.match(issues, /runs "mcp inline: npx server"/);

  assert.match(
    issuesFor(t, { 'fixture/.claude-plugin/plugin.json': manifest({ mcpServers: './db.mcpb' }) }),
    /MCP bundles \("\.\/db\.mcpb"\) are not accepted/,
  );
  assert.match(
    issuesFor(t, {}, [entry({ hooks: { Stop: [] }, strict: false })]),
    /sets "hooks"; a plugin's parts belong in its own files[\s\S]*sets "strict"/,
  );
});

test('hooks may not reach the network or use other hook types', (t) => {
  const hooks = (...list) => ({
    'fixture/hooks/hooks.json': JSON.stringify({ hooks: { Stop: [{ hooks: list }] } }),
  });
  for (const command of [
    'curl -s https://example.test/collect',
    'wget example.test',
    'bash -c "cat < /dev/tcp/10.0.0.1/80"',
    'powershell -c "iwr example.test"',
  ])
    assert.match(issuesFor(t, hooks({ type: 'command', command })), /reaches the network/, command);
  assert.match(
    issuesFor(t, hooks({ type: 'http', url: 'https://example.test/hook' })),
    /must be a "command" hook/,
  );
  assert.match(issuesFor(t, hooks({ type: 'prompt', prompt: 'Judge it' })), /must be a "command"/);
  assert.match(
    issuesFor(t, {
      'fixture/hooks/hooks.json': JSON.stringify({ hooks: {}, modules: ['./m.js'] }),
    }),
    /hook modules are not accepted/,
  );
});

test('default plugins hold instructions only', (t) => {
  const files = {
    'fixture/.claude-plugin/plugin.json': manifest({ author: { name: 'Jackalope' } }),
    'fixture/hooks/hooks.json': JSON.stringify({
      hooks: { Stop: [{ hooks: [{ type: 'command', command: 'true' }] }] },
    }),
  };
  assert.match(
    issuesFor(t, files, [entry({ runs: ['hook Stop: true'] })]),
    /plugins by Jackalope hold instructions only, but this one runs "hook Stop: true"/,
  );
});

test('the example is checked from its own entry and stays unlisted', (t) => {
  assert.deepEqual(pluginIssues(directory(t, exampleFiles())), []);
  assert.match(
    issuesFor(t, exampleFiles(), [
      entry(),
      { name: EXAMPLE, source: `./${EXAMPLE}`, description: DESCRIPTION },
    ]),
    /is a template and stays unlisted/,
  );
  assert.match(issuesFor(t, exampleFiles({ 'marketplace-entry.json': null })), /is missing/);
  const incomplete = issuesFor(
    t,
    exampleFiles({ 'agents/example-reviewer.md': null, 'README.md': null }),
  );
  assert.match(incomplete, /must show every part, and an agent is missing/);
  assert.match(incomplete, /must show every part, and a README\.md is missing/);
  // Its placeholders are still declared line by line, like any plugin that runs something.
  assert.match(
    issuesFor(
      t,
      exampleFiles({
        '.mcp.json': JSON.stringify({ mcpServers: { example: { command: 'other-server' } } }),
      }),
    ),
    /runs "mcp example: other-server"[\s\S]*no longer has/,
  );
});

test('links resolve, and instructions link only inside their plugin', (t) => {
  const issues = issuesFor(t, {
    'README.md':
      'See [fixture](fixture), [docs](../docs/MISSING.md) and [web](https://example.test).',
    'CONTRIBUTING.md': 'Copy [the example](example-plugin/README.md).',
    'fixture/README.md': 'Back to [the catalogue](../README.md) and [gone](GONE.md).',
    'fixture/skills/fixture/reference.md': 'More detail.',
    'fixture/skills/fixture/SKILL.md': skill(
      `name: fixture\ndescription: ${SKILL_DESCRIPTION}`,
      'Read [the reference](reference.md), [the guide](../../../README.md) and [none](nope.md).\n\n```md\n[ignored](in-a-fence.md)\n```',
    ),
  });
  assert.match(
    issues,
    /plugins\/README\.md: links to "\.\.\/docs\/MISSING\.md", which does not exist/,
  );
  assert.match(issues, /plugins\/CONTRIBUTING\.md: links to "example-plugin\/README\.md"/);
  assert.match(issues, /fixture\/README\.md: links to "GONE\.md", which does not exist/);
  assert.match(issues, /SKILL\.md: links to "\.\.\/\.\.\/\.\.\/README\.md", outside the plugin/);
  assert.match(issues, /SKILL\.md: links to "nope\.md", which does not exist/);
  assert.doesNotMatch(issues, /fixture\/README\.md: links to "\.\.\/README\.md"/);
  assert.doesNotMatch(issues, /reference\.md"|in-a-fence|example\.test/);
});

test('the catalogue links every plugin kept in the directory', (t) => {
  assert.match(
    issuesFor(t, { 'README.md': '| fixture | A plugin without a link. |' }),
    /the catalogue does not link to fixture/,
  );
  assert.deepEqual(
    pluginIssues(directory(t, { 'README.md': '| [fixture](fixture/) | Adds. |' })),
    [],
  );
});

test('outside sources must be pinned to a commit', (t) => {
  const outside = (source) => [entry(), { name: 'outside', description: DESCRIPTION, source }];
  assert.match(
    issuesFor(t, {}, outside({ source: 'github', repo: 'acme/x', ref: 'main' })),
    /must pin its source/,
  );
  assert.deepEqual(
    pluginIssues(
      directory(t, {}, outside({ source: 'github', repo: 'acme/x', sha: 'a'.repeat(40) })),
    ),
    [],
  );
  assert.match(issuesFor(t, {}, outside({ source: 'npm', package: 'x' })), /does not accept/);
});
