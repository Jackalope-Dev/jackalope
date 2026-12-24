import assert from 'node:assert/strict';
import test from 'node:test';
import { diffTotals, parseDiff, reviewFiles, splitPath } from '../src/diff.ts';

const patch = [
  'diff --git a/reports/export.ts b/reports/export.ts',
  'index 1111111..2222222 100644',
  '--- a/reports/export.ts',
  '+++ b/reports/export.ts',
  '@@ -10,5 +10,6 @@ export async function exportReports() {',
  '   const rows = await readRows();',
  '-  const file = rows.join("\\n");',
  '-  out.write(file);',
  '+  for await (const row of rows) {',
  '+    out.write(row);',
  '+  }',
  '   out.end();',
  '\\ No newline at end of file',
  'diff --git a/new.ts b/new.ts',
  'new file mode 100644',
  '--- /dev/null',
  '+++ b/new.ts',
  '@@ -0,0 +1,2 @@',
  '+export const a = 1;',
  '+',
  'diff --git a/old name.ts b/src/new name.ts',
  'similarity index 90%',
  'rename from old name.ts',
  'rename to src/new name.ts',
  'diff --git a/logo.png b/logo.png',
  'Binary files a/logo.png and b/logo.png differ',
  '',
].join('\n');

test('a patch reads as files with counts, line numbers and what happened to each', () => {
  const [changed, added, renamed, binary] = parseDiff(patch);
  assert.deepEqual(
    [changed.path, changed.status, changed.additions, changed.deletions],
    ['reports/export.ts', 'modified', 3, 2],
  );
  assert.deepEqual(
    changed.hunks[0].lines.map((line) => [line.kind, line.old, line.new]),
    [
      ['ctx', 10, 10],
      ['del', 11, undefined],
      ['del', 12, undefined],
      ['add', undefined, 11],
      ['add', undefined, 12],
      ['add', undefined, 13],
      ['ctx', 13, 14],
    ],
  );
  assert.deepEqual([added.status, added.additions, added.hunks[0].lines[1].text], ['added', 2, '']);
  assert.deepEqual(
    [renamed.status, renamed.path, renamed.from, renamed.hunks.length],
    ['renamed', 'src/new name.ts', 'old name.ts', 0],
  );
  assert.deepEqual([binary.path, binary.binary], ['logo.png', true]);
});

test('a hunk header with the wrong counts, or a patch cut short, still shows its lines', () => {
  const cut = [
    'diff --git a/a.ts b/a.ts',
    '--- a/a.ts',
    '+++ b/a.ts',
    '@@ -10,7 +10,9 @@',
    ' keep',
    '-gone',
    '+here',
  ].join('\n');
  const [file] = parseDiff(cut);
  assert.equal(file.hunks[0].lines.length, 3);
  assert.deepEqual([file.additions, file.deletions], [1, 1]);
  assert.deepEqual(parseDiff(''), []);
  assert.deepEqual(parseDiff('not a patch\n+at all'), []);
});

test('files the host lists without a patch still appear, after those with one', () => {
  const files = reviewFiles(['docs/shot.png', 'reports/export.ts'], patch);
  assert.deepEqual(
    files.map((file) => file.path),
    ['reports/export.ts', 'new.ts', 'src/new name.ts', 'logo.png', 'docs/shot.png'],
  );
  assert.deepEqual(diffTotals(files), { files: 5, additions: 5, deletions: 2 });
  assert.deepEqual(splitPath('a/b/c.ts'), { name: 'c.ts', folder: 'a/b' });
  assert.deepEqual(splitPath('c.ts'), { name: 'c.ts', folder: '' });
});
