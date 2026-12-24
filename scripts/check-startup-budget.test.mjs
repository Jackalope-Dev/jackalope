import assert from 'node:assert/strict';
import test from 'node:test';
import { checkStartup, chunkName, staticImports } from './check-startup-budget.mjs';

const html = '<script type="module" crossorigin src="/assets/app-AbC123.js"></script>';
const files = {
  'assets/app-AbC123.js':
    'const __vite__mapDeps=(i,m=__vite__mapDeps,d=(m.f||(m.f=["assets/lazy-Zz9.js"])))=>i.map(i=>d[i]);\n' +
    'import{a}from"./shared-Q1w2.js";/* empty css */import"./side-effect-Xy.js";' +
    'const page=()=>import("./lazy-Zz9.js");',
  'assets/shared-Q1w2.js': 'import{b}from"./leaf-00.js";export const a=b;',
  'assets/side-effect-Xy.js': 'globalThis.ready=true;',
  'assets/leaf-00.js': 'export const b=1;',
  'assets/lazy-Zz9.js': 'import"./vendor-xyflow-DKy.js";export default 1;',
  'assets/vendor-xyflow-DKy.js': 'export const flow=1;',
};
const read = (file) => files[file];
const roomy = { maxScriptBytes: 10_000, maxScriptFiles: 10, forbidden: ['vendor-xyflow'] };

test('reads the imports hoisted to the top of a chunk, past the preload table', () => {
  assert.deepEqual(staticImports(files['assets/app-AbC123.js']), [
    './shared-Q1w2.js',
    './side-effect-Xy.js',
  ]);
  assert.equal(chunkName('assets/vendor-xyflow-DKy.js'), 'vendor-xyflow');
});

test('follows static imports only, so lazy chunks stay out of the startup set', () => {
  const { closure, failures } = checkStartup(html, read, roomy);
  assert.deepEqual([...closure.keys()].sort(), [
    'assets/app-AbC123.js',
    'assets/leaf-00.js',
    'assets/shared-Q1w2.js',
    'assets/side-effect-Xy.js',
  ]);
  assert.deepEqual(failures, []);
});

test('fails over the byte budget and when a lazy-only chunk is imported statically', () => {
  assert.match(
    checkStartup(html, read, { ...roomy, maxScriptBytes: 50 }).failures[0],
    /over the 50 byte budget/,
  );
  const eager = {
    ...files,
    'assets/leaf-00.js': 'import"./vendor-xyflow-DKy.js";export const b=1;',
  };
  assert.match(
    checkStartup(html, (file) => eager[file], roomy).failures[0],
    /vendor-xyflow must load lazily/,
  );
});
