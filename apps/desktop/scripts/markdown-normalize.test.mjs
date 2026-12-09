import assert from 'node:assert/strict';
import test from 'node:test';
import { normalizeAgentMarkdown, plainMarkdown } from '../src/lib/markdown-normalize.ts';

test('a whole answer fenced as markdown renders as markdown', () => {
  assert.equal(
    normalizeAgentMarkdown('```markdown\n## Jev\n\n- Routes tasks\n```'),
    '## Jev\n\n- Routes tasks',
  );
  assert.equal(normalizeAgentMarkdown('```md\n**Bold**\n```\n'), '**Bold**');
  assert.equal(
    normalizeAgentMarkdown('```\n## Summary\n- One\n- Two\n```'),
    '## Summary\n- One\n- Two',
  );
});

test('indented answers are dedented', () => {
  assert.equal(normalizeAgentMarkdown('    ## Title\n\n    - item'), '## Title\n\n- item');
});

test('real code and mixed answers are left alone', () => {
  for (const content of [
    '```ts\nconst a = 1;\n```',
    '```\nconst a = 1;\n```',
    'Here is code:\n\n```ts\nconst a = 1;\n```',
    '## Title\n\n    indented example',
    'plain sentence',
  ])
    assert.equal(normalizeAgentMarkdown(content), content, content);
});

test('leading front matter becomes a readable list instead of a heading', () => {
  const plan =
    'recommendedShape: subtasks\nshapeReason: One shared module lands first.\nworkers: 3\n---\n\n# One growth queue';
  const expected =
    '- **Recommended shape:** subtasks\n- **Shape reason:** One shared module lands first.\n- **Workers:** 3\n\n# One growth queue';
  assert.equal(normalizeAgentMarkdown(plan), expected);
  assert.equal(normalizeAgentMarkdown(`---\n${plan}`), expected);
  assert.equal(
    normalizeAgentMarkdown('---\ntitle: "Plan"\nempty:\n---\nBody'),
    '- **Title:** Plan\n\nBody',
  );
});

test('prose that merely contains a colon before a rule is left alone', () => {
  for (const content of ['Note: read this\n\n---\n\nMore', 'Summary\n---\nBody'])
    assert.equal(normalizeAgentMarkdown(content), content, content);
});

test('a long metadata-like block without a closing rule renders without stalling', () => {
  const content = `${'Key: value\r\n'.repeat(2000)}No closing rule`;
  const started = performance.now();
  assert.equal(normalizeAgentMarkdown(content), content);
  assert.ok(performance.now() - started < 500, 'front matter matching stays linear');
});

test('plain previews keep the words of Markdown and drop its symbols', () => {
  assert.equal(
    plainMarkdown(
      'Five updates are held back.\n\n- **Biome 2.6.5 → 2.6.10**: turns on `noDescendingSpecificity`.\n- **Vite 8**: see the [migration guide](https://vite.dev).',
    ),
    'Five updates are held back. Biome 2.6.5 → 2.6.10: turns on noDescendingSpecificity. Vite 8: see the migration guide.',
  );
  assert.equal(
    plainMarkdown('## Found it\n> *Quoted* ~~old~~ text\n1. first'),
    'Found it Quoted old text first',
  );
  assert.equal(plainMarkdown('Before\n```ts\nconst a = **1**;\n```\nAfter'), 'Before After');
  assert.equal(plainMarkdown('Unclosed\n```\ncode'), 'Unclosed');
});

test('plain previews keep symbols that are not Markdown formatting', () => {
  for (const text of ['snake_case and a*b*c', '2 * 3 * 4', 'Lone ` tick', 'Plain question?'])
    assert.equal(plainMarkdown(text), text);
  assert.equal(plainMarkdown('Run ``a `b` c`` now'), 'Run a `b` c now');
});
