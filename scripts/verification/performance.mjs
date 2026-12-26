import assert from 'node:assert/strict';
import { mkdir, readFile, writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { chromium } from 'playwright-core';

let url = process.env.JACKALOPE_PREVIEW_URL ?? 'http://127.0.0.1:5197';
const production = process.argv.includes('--production');
const output = production
  ? 'output/playwright/performance-production'
  : 'output/playwright/performance';
await mkdir(output, { recursive: true });
// A shell with one long conversation open and sixty others in the sidebar.
const streamingFixture = `
import React from 'react';
import { createRoot } from 'react-dom/client';
import { MotionConfig } from 'motion/react';
import { applyThemeTokens, DEFAULT_THEME } from '@jackalope/brand/theme';
import { Shell } from '../src/components/layout/Shell';
import { observeRefresh } from '../src/lib/observe-refresh';
import { useLiveSessionStore } from '../src/stores/liveSessionStore';
import { useExecutionStore } from '../src/stores/executionStore';
import { useOnboardingStore } from '../src/stores/onboardingStore';
import { useProjectStore } from '../src/stores/projectStore';
import '../src/index.css';
import '../src/components/tasks/task-workspace.css';
import '@jackalope/ui/styles.css';
const count = Number(new URLSearchParams(location.search).get('count') ?? 300);
const line = String.fromCharCode(10);
const fence = String.fromCharCode(96).repeat(3);
const lorem = 'The change keeps keyboard focus on the trigger, narrows the retry window and records the outcome so the next attempt can resume where this one stopped.';
const reply = (i) => ['## Reply ' + i, ...Array.from({ length: (i % 4) + 1 }, (_, p) => lorem + ' Paragraph ' + p + ' of reply ' + i + '.'), ...(i % 3 === 0 ? [fence + 'ts' + line + 'export const value' + i + ' = ' + i + ';' + line + fence] : []), ...(i % 5 === 0 ? ['- First point for ' + i + line + '- Second point'] : [])].join(line + line);
const at = (i) => new Date(Date.UTC(2026, 8, 1) + i * 60000).toISOString();
const project = (p) => ({ id: 'p' + p, name: 'Project ' + p, path: '/fixture/p' + p, gitBranch: 'main', worktrees: [], preferences: {}, agentProvider: 'codex' });
const base = (session, p) => ({ taskId: 'task-' + session, liveSessionId: session, projectId: 'p' + p, projectName: 'Project ' + p, projectPath: '/fixture/p' + p, workspace: '/fixture/p' + p + '-' + session, branch: 'session/' + session, targetBranch: 'main', baseHead: 'base', agent: 'codex', account: 'Personal', prompt: 'Fixture', sessionId: 'provider', activity: [], diagnostics: [], prompts: [], error: null, persistenceError: null, exitCode: 0, usage: { input: 0, output: 0, cacheRead: 0, cacheWrite: 0, reported: false } });
function conversation(id, p, turns, title) {
  const runs = Array.from({ length: turns }, (_, i) => ({ ...base(id, p), id: id + '-r' + i, status: 'review', startedAt: at(i), endedAt: at(i), result: reply(i) }));
  const messages = runs.map((run, i) => ({ id: id + '-m' + i, text: 'Message ' + i + ': please look at item ' + i + '.', createdAt: at(i), runId: run.id, canceled: false }));
  const batches = runs.map((run, i) => ({ runId: run.id, messageIds: [messages[i].id], previousRunId: i ? runs[i - 1].id : null, error: null, settled: true }));
  return { runs, session: { id, title, request: { projectId: 'p' + p, projectName: 'Project ' + p, projectPath: '/fixture/p' + p, agent: 'codex' }, createdAt: at(0), updatedAt: at(turns), paused: false, closed: false, pinned: false, draft: { text: '', revision: 0 }, error: null, messages, batches } };
}
const open = conversation('open', 0, count, 'Streaming conversation');
const others = Array.from({ length: 60 }, (_, i) => conversation('s' + i, i % 5, 1 + (i % 3), 'Conversation ' + i));
const f = (window.streamingFixture = { longTasks: [], commits: [] });
new PerformanceObserver((list) => f.longTasks.push(...list.getEntries().map((entry) => entry.duration))).observe({ type: 'longtask', buffered: true });
const store = useLiveSessionStore;
f.startReply = () => {
  const id = 'open-r' + count;
  store.setState((s) => ({
    sessions: s.sessions.map((item) => item.id === 'open' ? { ...item, messages: [...item.messages, { id: 'open-m' + count, text: 'Stream a reply.', createdAt: at(count), runId: id, canceled: false }], batches: [...item.batches, { runId: id, messageIds: ['open-m' + count], previousRunId: null, error: null, settled: false }] } : item),
    runs: [...s.runs, { ...base('open', 0), id, status: 'running', startedAt: at(count), endedAt: null, result: 'Starting' }],
  }));
  return id;
};
f.append = (id, text) => store.setState((s) => ({ runs: s.runs.map((run) => (run.id === id ? { ...run, result: run.result + text } : run)) }));
// As the app receives output: change events wake the refresh observer, which reads once.
let waiting = '';
f.observe = (id) => observeRefresh({
  refresh: async () => { const text = waiting; waiting = ''; if (text) f.append(id, text); },
  interval: () => 1500,
  subscribe: async (changed) => { f.changed = changed; return () => {}; },
});
f.buffer = (text) => { waiting += text; f.changed?.(); };
useOnboardingStore.setState({ status: 'complete' });
useProjectStore.setState({ projects: [0, 1, 2, 3, 4].map(project), activeProjectId: 'p0' });
useExecutionStore.setState({ runs: [], loading: false });
store.setState({ sessions: [open.session, ...others.map((item) => item.session)], runs: [...open.runs, ...others.flatMap((item) => item.runs)], selectedId: 'open', loading: false, refresh: async () => {} });
applyThemeTokens({ ...DEFAULT_THEME, isDark: true });
createRoot(document.getElementById('root')).render(
  <React.Profiler id="shell" onRender={(_id, _phase, actual) => f.commits.push(actual)}>
    <MotionConfig reducedMotion="user"><Shell /></MotionConfig>
  </React.Profiler>,
);
`;

// --streaming measures only how much of the shell renders while a reply streams.
if (process.argv.includes('--streaming')) {
  await measureStreaming();
  process.exit(0);
}

/**
 * Mounts the shell with a long conversation open and other conversations in the sidebar,
 * streams text into the open one and counts React commits, component renders, frame
 * intervals and long tasks. Development React only: it needs the Profiler and fiber flags.
 * --updates-per-second=50 --seconds=6 --messages=300 set the load; --through-refresh sends
 * the updates through the store's refresh observer, as native change events arrive.
 */
async function measureStreaming() {
  const option = (name, fallback) =>
    Number(process.argv.find((arg) => arg.startsWith(`--${name}=`))?.split('=')[1] ?? fallback);
  const rate = option('updates-per-second', 50);
  const seconds = option('seconds', 6);
  const messages = option('messages', 300);
  const throughRefresh = process.argv.includes('--through-refresh');
  const directory = join(
    process.env.JACKALOPE_SOURCE_ROOT ?? process.cwd(),
    'apps/desktop/scratch',
  );
  await mkdir(directory, { recursive: true });
  await writeFile(join(directory, 'streaming-fixture.tsx'), streamingFixture);
  const browser = await chromium.launch({ channel: 'msedge', headless: true });
  try {
    const page = await browser.newPage({ viewport: { width: 1280, height: 840 } });
    const errors = [];
    page.on('pageerror', (error) => errors.push(error.message));
    // Counts renders per component from the fibers each commit worked on.
    await page.addInitScript(() => {
      const counts = {};
      window.renderCounts = counts;
      const nameOf = (fiber) => {
        const type = fiber.type;
        if (typeof type === 'function') return type.displayName || type.name || null;
        const inner = type && typeof type === 'object' ? type.render || type.type : null;
        return inner?.displayName || inner?.name || type?.displayName || null;
      };
      const walk = (fiber) => {
        for (let node = fiber; node; node = node.sibling) {
          if ([0, 1, 11, 14, 15].includes(node.tag) && node.flags & 1) {
            const name = nameOf(node);
            if (name) counts[name] = (counts[name] || 0) + 1;
          }
          // A subtree that did no work keeps its previous fiber.
          if (node.child && (!node.alternate || node.child !== node.alternate.child))
            walk(node.child);
        }
      };
      window.__REACT_DEVTOOLS_GLOBAL_HOOK__ = {
        renderers: new Map(),
        supportsFiber: true,
        inject: () => 1,
        onScheduleFiberRoot() {},
        onCommitFiberUnmount() {},
        onPostCommitFiberRoot() {},
        onCommitFiberRoot(_id, root) {
          if (window.countRenders) walk(root.current.child);
        },
      };
    });
    await page.route('**/src/main.tsx*', (route) =>
      route.fulfill({
        contentType: 'text/javascript',
        body: 'import "/scratch/streaming-fixture.tsx";',
      }),
    );
    await page.goto(`${url}?count=${messages}`);
    await page
      .locator('.live-transcript')
      .waitFor({ timeout: 120_000 })
      .catch(async (cause) => {
        console.error(errors.join('\n'), (await page.locator('body').innerText()).slice(0, 2000));
        throw cause;
      });
    await page.waitForTimeout(3000);
    const result = await page.evaluate(
      ({ rate, seconds, throughRefresh }) =>
        new Promise((resolve) => {
          const f = window.streamingFixture;
          const id = f.startReply();
          if (throughRefresh) f.observe(id);
          setTimeout(() => {
            f.commits = [];
            f.longTasks = [];
            for (const name in window.renderCounts) delete window.renderCounts[name];
            window.countRenders = true;
            const intervals = [];
            let last = performance.now();
            let done = false;
            const frame = (now) => {
              intervals.push(now - last);
              last = now;
              if (!done) requestAnimationFrame(frame);
            };
            requestAnimationFrame(frame);
            let chunks = 0;
            const began = performance.now();
            const timer = setInterval(() => {
              const text =
                chunks % 12 === 11
                  ? String.fromCharCode(10, 10)
                  : ` streamed words ${chunks} keep arriving in this reply.`;
              if (throughRefresh) f.buffer(text);
              else f.append(id, text);
              if (++chunks < rate * seconds) return;
              clearInterval(timer);
              setTimeout(() => {
                done = true;
                window.countRenders = false;
                resolve({
                  elapsed: performance.now() - began,
                  chunks,
                  intervals: intervals.slice(1),
                  commits: f.commits,
                  longTasks: f.longTasks,
                  counts: { ...window.renderCounts },
                });
              }, 400);
            }, 1000 / rate);
          }, 500);
        }),
      { rate, seconds, throughRefresh },
    );
    const quantile = (values, q) => {
      const sorted = [...values].sort((a, b) => a - b);
      return sorted.length ? sorted[Math.min(sorted.length - 1, Math.floor(q * sorted.length))] : 0;
    };
    const renders = Object.entries(result.counts).sort((a, b) => b[1] - a[1]);
    const receipt = {
      kind: 'Browser fixture with development React; no native execution or installed acceptance',
      path: throughRefresh ? 'refresh observer' : 'direct store updates',
      messages,
      updates: result.chunks,
      seconds: Number((result.elapsed / 1000).toFixed(2)),
      commits: result.commits.length,
      commitsPerSecond: Number((result.commits.length / (result.elapsed / 1000)).toFixed(1)),
      renderMs: Math.round(result.commits.reduce((sum, commit) => sum + commit, 0)),
      renderMsP95: Number(quantile(result.commits, 0.95).toFixed(1)),
      frameMsP50: Number(quantile(result.intervals, 0.5).toFixed(1)),
      frameMsP95: Number(quantile(result.intervals, 0.95).toFixed(1)),
      longTasks: result.longTasks.length,
      longTaskMs: Math.round(result.longTasks.reduce((sum, task) => sum + task, 0)),
      componentRenders: renders.reduce((sum, [, count]) => sum + count, 0),
      rendersPerUpdate: Object.fromEntries(
        ['WorkRow', 'SessionMessageRow', 'Block', 'TaskMarkdown', 'MessageTime', 'ProjectMark']
          .filter((name) => result.counts[name])
          .map((name) => [name, Number((result.counts[name] / result.chunks).toFixed(2))]),
      ),
      mostRendered: Object.fromEntries(renders.slice(0, 25)),
      errors,
    };
    await writeFile(`${output}/streaming.json`, JSON.stringify(receipt, null, 2));
    console.log(JSON.stringify(receipt, null, 2));
    assert.deepEqual(errors, []);
  } finally {
    await browser.close();
  }
}
const fixture = `
import React from 'react';
import ReactDOM from 'react-dom/client';
import { TaskCollection } from '/src/components/tasks/TaskCollection.tsx';
import TaskMarkdown from '/src/components/tasks/TaskMarkdown.tsx';
import RichDiff from '/src/components/tasks/RichDiff.tsx';
import { applyThemeTokens, DEFAULT_THEME } from '/node_modules/@jackalope/brand/src/theme.ts';
import '/src/index.css';
import '/src/components/tasks/task-workspace.css';
const items = Array.from({ length: 1000 }, (_, index) => ({
  id: 'idea-' + index, title: 'Example task ' + index, stage: 'ideas', date: '2026-01-01T12:00:00Z',
  idea: { id: 'idea-' + index, title: 'Example task ' + index, rawPrompt: 'Searchable history ' + index, status: 'backlog' },
}));
const patch = 'diff --git a/large.ts b/large.ts\\nnew file mode 100644\\n--- /dev/null\\n+++ b/large.ts\\n@@ -0,0 +1,10000 @@\\n' + Array.from({ length: 10000 }, (_, i) => '+export const value' + i + ' = ' + i + ';').join('\\n') + '\\n';
const code = '// ' + 'a'.repeat(110) + '\\nconst value = 1;\\n// ' + 'z'.repeat(110);
const markdown = (text, language) => '# Result\\n\\n[Open link](https://example.com)\\n\\n<script data-injected>bad()</script>\\n\\n' + String.fromCharCode(96).repeat(3) + language + '\\n' + text + '\\n' + String.fromCharCode(96).repeat(3);
window.performanceFixture = { code, patch, theme: appearance => applyThemeTokens({ ...DEFAULT_THEME, isDark: appearance === 'dark' }), opened: null, longTasks: [] };
const f = window.performanceFixture;
new PerformanceObserver(list => f.longTasks.push(...list.getEntries().map(entry => entry.duration))).observe({ type: 'longtask', buffered: true });
f.theme('dark');
function Fixture() {
  const [mode, setMode] = React.useState('list');
  const [text, setText] = React.useState(code);
  const [language, setLanguage] = React.useState('typescript');
  const [view, setView] = React.useState({ filter: 'all', layout: 'list', query: '' });
  f.mode = setMode; f.text = setText; f.language = setLanguage;
  return React.createElement('main', { className: 'p-8', style: { maxWidth: '100%', overflow: 'auto', height: '100vh' } },
    React.createElement('p', null, 'Browser fixture only; no native tasks launched.'),
    mode === 'list' ? React.createElement(TaskCollection, { items, runners: [], view, onViewChange: setView, onOpen: item => f.opened = item.id }) :
    mode === 'markdown' ? React.createElement(TaskMarkdown, { content: markdown(text, language), active: true, onOpenLink: url => f.link = url }) :
    React.createElement(RichDiff, { patch }));
}
(window.fixtureRoot ??= ReactDOM.createRoot(document.getElementById('root'))).render(React.createElement(React.StrictMode, null, React.createElement(Fixture)));
`;

const fixtureDirectory = join(
  process.env.JACKALOPE_SOURCE_ROOT ?? process.cwd(),
  'apps/desktop/scratch',
);
await mkdir(fixtureDirectory, { recursive: true });
await writeFile(join(fixtureDirectory, 'performance-fixture.tsx'), fixture);
let preview;
if (production) {
  const desktop = resolve(fixtureDirectory, '..');
  const require = createRequire(join(desktop, 'package.json'));
  const { build, preview: startPreview } = await import(
    pathToFileURL(require.resolve('vite')).href
  );
  const html = join(fixtureDirectory, 'performance-fixture.html');
  await writeFile(
    html,
    '<!doctype html><html lang="en"><head><title>Jackalope performance fixture</title><meta name="viewport" content="width=device-width, initial-scale=1"></head><body><div id="root"></div><script type="module" src="/scratch/performance-fixture.tsx"></script></body></html>',
  );
  const outDir = resolve(output, 'dist');
  await build({
    root: desktop,
    configFile: join(desktop, 'vite.config.ts'),
    logLevel: 'warn',
    build: { outDir, emptyOutDir: true, rollupOptions: { input: html } },
  });
  const config = JSON.parse(await readFile(join(desktop, 'src-tauri/tauri.conf.json'), 'utf8'));
  preview = await startPreview({
    root: desktop,
    configFile: join(desktop, 'vite.config.ts'),
    build: { outDir },
    preview: {
      port: 0,
      host: '127.0.0.1',
      strictPort: true,
      headers: { 'Content-Security-Policy': config.app.security.csp },
    },
  });
  url = `http://127.0.0.1:${preview.httpServer.address().port}/scratch/performance-fixture.html`;
}
const browser = await chromium.launch({ channel: 'msedge', headless: true });
const errors = [];
let page;
try {
  page = await browser.newPage({ viewport: { width: 1280, height: 840 } });
  await page.addInitScript(() => {
    window.diffWorkerResponses = [];
    const NativeWorker = window.Worker;
    window.Worker = class extends NativeWorker {
      constructor(...args) {
        super(...args);
        this.addEventListener('message', ({ data }) => {
          if (data?.requestType)
            window.diffWorkerResponses.push({ type: data.type, requestType: data.requestType });
        });
      }
    };
  });
  page.setDefaultTimeout(30_000);
  page.on('pageerror', (error) => {
    errors.push(error.message);
    console.error(error.message);
  });
  page.on('console', (message) => {
    if (message.type() === 'error') console.error(message.text());
  });
  await page.route('**/src/main.tsx', (route) =>
    route.fulfill({
      contentType: 'text/javascript',
      body: 'import "/scratch/performance-fixture.tsx";',
    }),
  );
  const start = performance.now();
  await page.goto(url);
  await page.locator('#work-item-idea-999').waitFor({ state: 'attached' });
  const listReadyMs = performance.now() - start;
  console.log('Task list loaded');
  await page.locator('#work-item-idea-999').focus();
  await page.keyboard.press('Enter');
  assert.equal(await page.evaluate(() => window.performanceFixture.opened), 'idea-999');
  await page.getByRole('searchbox', { name: 'Search tasks' }).fill('Searchable history 999');
  assert.equal(await page.locator('.work-item').count(), 1);
  await page.getByRole('button', { name: 'Clear filters' }).click();
  await page.getByRole('button', { name: 'Board', exact: true }).click();
  assert.equal(await page.locator('.work-item').count(), 1000);
  console.log('Task search and board passed');
  await page.evaluate(() => window.performanceFixture.mode('markdown'));
  await page.waitForFunction(() =>
    document.querySelector('code')?.textContent?.includes('const value = 1;'),
  );
  await page.waitForFunction(() => document.querySelectorAll('code span[style]').length > 0);
  assert.equal(await page.locator('[data-injected]').count(), 0);
  await page.evaluate(() =>
    window.performanceFixture.text(
      window.performanceFixture.code.replace('value = 1', 'value = 2'),
    ),
  );
  await page.waitForFunction(() =>
    document.querySelector('code')?.textContent?.includes('const value = 2;'),
  );
  await page.getByRole('button', { name: 'Open link', exact: true }).click();
  assert.equal(await page.evaluate(() => window.performanceFixture.link), 'https://example.com/');
  for (const language of ['rust', 'cpp', 'tsx', 'python', 'emacs-lisp', 'vue', 'typescript']) {
    await page.evaluate((language) => window.performanceFixture.language(language), language);
    await page.getByText(language, { exact: true }).first().waitFor();
    await page.waitForFunction(() => document.querySelectorAll('code span[style]').length > 0);
    assert.match(await page.locator('code').innerText(), /const value = 2;/);
  }
  for (const width of [1280, 960]) {
    await page.setViewportSize({ width, height: width === 1280 ? 840 : 640 });
    if (width === 960) {
      const code = page.getByRole('region', { name: 'typescript code', exact: true });
      await code.focus();
      await page.keyboard.press('ArrowRight');
      await page.waitForFunction(
        () => document.querySelector('[data-streamdown="code-block-body"]').scrollLeft > 0,
      );
      await code.evaluate((element) => (element.scrollLeft = 0));
    }
    for (const theme of ['light', 'dark']) {
      await page.emulateMedia({ reducedMotion: theme === 'light' ? 'reduce' : 'no-preference' });
      await page.evaluate((theme) => window.performanceFixture.theme(theme), theme);
      await page.screenshot({ path: `${output}/markdown-${width}-${theme}.png` });
    }
  }
  const diffStart = performance.now();
  await page.evaluate(() => window.performanceFixture.mode('diff'));
  await page.getByRole('region', { name: 'Code changes' }).waitFor();
  const diffControlsReadyMs = performance.now() - diffStart;
  console.log('Diff controls ready');
  const waitForDiff = (highlighted = false, text = 'value0') =>
    page.waitForFunction(
      ({ highlighted, text }) =>
        [...document.querySelectorAll('diffs-container')].some((element) => {
          const code = element.shadowRoot?.querySelector('code');
          return (
            code?.textContent?.includes(text) &&
            (!highlighted || code.querySelector('[style*="--diffs-token-light"]'))
          );
        }),
      { highlighted, text },
      { timeout: 30_000 },
    );
  await waitForDiff();
  const diffFirstTextMs = performance.now() - diffStart;
  console.log(`Diff text ready: ${Math.round(diffFirstTextMs)}ms`);
  await waitForDiff(true);
  const diffHighlightedMs = performance.now() - diffStart;
  console.log(`Diff highlighted: ${Math.round(diffHighlightedMs)}ms`);
  assert.ok(
    await page.evaluate(() =>
      window.diffWorkerResponses.some(
        (response) => response.type === 'success' && response.requestType === 'diff',
      ),
    ),
    'Production diff highlighting must complete in a worker',
  );
  const diffInteractionsStart = performance.now();
  await page.getByRole('button', { name: 'Unified view' }).click();
  await page.getByRole('button', { name: 'Wrap lines' }).click();
  await page.getByRole('button', { name: 'Original patch' }).click();
  assert.match(await page.locator('.rich-diff-raw').innerText(), /value9999 = 9999/);
  const diffReturnStart = performance.now();
  await page.getByRole('button', { name: 'Original patch' }).click();
  await waitForDiff(true);
  const diffReturnMs = performance.now() - diffReturnStart;
  console.log(`Diff restored: ${Math.round(diffReturnMs)}ms`);
  const diffInteractionsMs = performance.now() - diffInteractionsStart;
  const renderedDiffLines = await page.evaluate(() =>
    [...document.querySelectorAll('diffs-container')].reduce(
      (sum, element) => sum + (element.shadowRoot?.querySelectorAll('[data-line]').length ?? 0),
      0,
    ),
  );
  assert.ok(
    renderedDiffLines > 0 && renderedDiffLines < 1000,
    'Large diffs must keep the rendered viewport bounded',
  );
  await page.locator('.rich-diff-scroll').focus();
  await page.keyboard.press('Control+End');
  await waitForDiff(true, 'value9999');
  for (const width of [1280, 960]) {
    await page.setViewportSize({ width, height: width === 1280 ? 840 : 640 });
    for (const theme of ['light', 'dark']) {
      await page.emulateMedia({ reducedMotion: theme === 'light' ? 'reduce' : 'no-preference' });
      await page.evaluate((theme) => window.performanceFixture.theme(theme), theme);
      await page.evaluate(
        () => new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve))),
      );
      await page.locator('.rich-diff-scroll').focus();
      await page.keyboard.press('Control+Home');
      await waitForDiff(true);
      await page.screenshot({ path: `${output}/diff-${width}-${theme}.png` });
    }
  }

  const diffReopenMs = [];
  for (let attempt = 0; attempt < 2; attempt++) {
    await page.evaluate(() => window.performanceFixture.mode('markdown'));
    await page.getByRole('region', { name: 'typescript code', exact: true }).waitFor();
    const reopened = performance.now();
    await page.evaluate(() => window.performanceFixture.mode('diff'));
    await waitForDiff(true);
    assert.equal(
      await page.locator('.rich-diff-scroll').evaluate((element) => element.scrollTop),
      0,
      'Reopening a diff must keep its first line visible after highlighting',
    );
    diffReopenMs.push(performance.now() - reopened);
  }
  const longTasks = await page.evaluate(() => window.performanceFixture.longTasks);
  assert.deepEqual(errors, []);
  const receipt = {
    kind: 'Browser fixtures; no native execution or installed acceptance',
    listReadyMs,
    diffControlsReadyMs,
    diffFirstTextMs,
    diffHighlightedMs,
    diffReturnMs,
    diffInteractionsMs,
    diffReopenMs,
    renderedDiffLines,
    diffWorkerResponses: await page.evaluate(() => window.diffWorkerResponses),
    longTasks,
    errors,
  };
  await writeFile(`${output}/receipt.json`, JSON.stringify(receipt, null, 2));
  console.log(JSON.stringify(receipt, null, 2));
} catch (error) {
  console.error(
    'Diff failure state',
    await page?.evaluate(() => ({
      workers: window.diffWorkerResponses,
      viewport: document.querySelector('.rich-diff-scroll')?.scrollTop,
      content: [...document.querySelectorAll('diffs-container')].map((element) =>
        element.shadowRoot?.querySelector('code')?.textContent?.slice(0, 160),
      ),
    })),
  );
  console.error(await page?.locator('body').innerText());
  await page?.screenshot({ path: `${output}/failure.png` });
  throw error;
} finally {
  await browser.close();
  await new Promise((resolve) => (preview ? preview.httpServer.close(resolve) : resolve()));
}
