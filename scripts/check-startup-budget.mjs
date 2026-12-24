#!/usr/bin/env node
// Fails when the desktop entry's static import closure grows past a byte budget or pulls in
// a chunk that must stay lazy. Reads a built dist; it never builds one.
import { existsSync, readFileSync } from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

export const DEFAULT_BUDGET = {
  // Uncompressed bytes of every script the entry imports statically, with headroom.
  maxScriptBytes: 1_300_000,
  maxScriptFiles: 60,
  // Chunk name prefixes (the part before the content hash) that only lazy views may load.
  forbidden: [
    'vendor-xyflow',
    'xterm',
    'RichDiff',
    'TaskMarkdown',
    'OnboardingFlow',
    'WorkspaceTransition',
    'SettingsPage',
    'CodebaseExplorer',
    'worker',
  ],
};

const HEAD_IMPORT = /^import\s*(?:[^"'();]+?\bfrom\s*)?["']([^"']+)["']\s*;?/;

/** Drops leading whitespace and block comments, one at a time, without backtracking. */
function skipComments(source) {
  let rest = source.trimStart();
  while (rest.startsWith('/*')) {
    const end = rest.indexOf('*/', 2);
    if (end < 0) return '';
    rest = rest.slice(end + 2).trimStart();
  }
  return rest;
}
// Vite puts its lazy-preload table ahead of the imports in chunks that import lazily.
const PRELOAD_TABLE = /^\s*const __vite__mapDeps=[\s\S]*?=>i\.map\(i=>d\[i\]\);/;

/** Static imports of a built chunk: rolldown hoists them to the top, before any other code. */
export function staticImports(source) {
  const found = [];
  let rest = source.replace(PRELOAD_TABLE, '');
  for (;;) {
    rest = skipComments(rest);
    const match = HEAD_IMPORT.exec(rest);
    if (!match) return found;
    found.push(match[1]);
    rest = rest.slice(match[0].length);
  }
}

export function entryScripts(html) {
  return [...html.matchAll(/<script\b[^>]*\btype="module"[^>]*\bsrc="([^"]+)"/g)].map(
    (match) => match[1],
  );
}

/** Chunk name without the hash and extension: `vendor-xyflow-DKytPPpx.js` is `vendor-xyflow`. */
export function chunkName(file) {
  const base = path.posix.basename(file).replace(/\.[cm]?js$/, '');
  const dash = base.lastIndexOf('-');
  return dash > 0 ? base.slice(0, dash) : base;
}

/**
 * Walks static imports from the page's module scripts.
 * `read(file)` returns a chunk's source for a path relative to the dist root.
 */
export function startupClosure(html, read) {
  const seen = new Map();
  const queue = entryScripts(html).map((src) => src.replace(/^\//, ''));
  while (queue.length) {
    const file = queue.pop();
    if (seen.has(file)) continue;
    const source = read(file);
    seen.set(file, Buffer.byteLength(source));
    for (const specifier of staticImports(source)) {
      if (!specifier.startsWith('.') && !specifier.startsWith('/')) continue;
      queue.push(
        specifier.startsWith('/')
          ? specifier.slice(1)
          : path.posix.join(path.posix.dirname(file), specifier),
      );
    }
  }
  return seen;
}

export function checkStartup(html, read, budget = DEFAULT_BUDGET) {
  const closure = startupClosure(html, read);
  const scriptBytes = [...closure.values()].reduce((sum, size) => sum + size, 0);
  const failures = [];
  if (!closure.size) failures.push('index.html has no module script');
  if (scriptBytes > budget.maxScriptBytes)
    failures.push(
      `startup scripts are ${scriptBytes} bytes, over the ${budget.maxScriptBytes} byte budget`,
    );
  if (closure.size > budget.maxScriptFiles)
    failures.push(
      `startup loads ${closure.size} scripts, over the ${budget.maxScriptFiles} file budget`,
    );
  for (const file of closure.keys())
    if (budget.forbidden.includes(chunkName(file)))
      failures.push(`${file} is in the startup graph; ${chunkName(file)} must load lazily`);
  return { closure, scriptBytes, failures };
}

function main() {
  const dist = path.resolve(
    process.argv.slice(2).find((arg) => !arg.startsWith('--')) ?? 'apps/desktop/dist',
  );
  const index = path.join(dist, 'index.html');
  if (!existsSync(index)) {
    console.error(`No built desktop app at ${dist}. Run pnpm --filter @jackalope/desktop build.`);
    process.exit(2);
  }
  const { closure, scriptBytes, failures } = checkStartup(readFileSync(index, 'utf8'), (file) =>
    readFileSync(path.join(dist, file), 'utf8'),
  );
  const largest = [...closure].sort((a, b) => b[1] - a[1]).slice(0, 8);
  console.log(`Startup scripts: ${closure.size} files, ${scriptBytes} bytes`);
  for (const [file, size] of largest) console.log(`  ${String(size).padStart(8)}  ${file}`);
  if (process.argv.includes('--json'))
    console.log(JSON.stringify({ files: Object.fromEntries(closure), scriptBytes }, null, 2));
  for (const failure of failures) console.error(`FAIL ${failure}`);
  if (failures.length) process.exit(1);
}

if (process.argv[1] && fileURLToPath(import.meta.url) === path.resolve(process.argv[1])) main();
