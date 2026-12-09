import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { chromium } from 'playwright-core';
import { createServer } from 'vite';

// Records the segmented controls' sliding highlight every animation frame while switching,
// interrupting, resizing, swapping fonts and blocking the main thread, and checks that it
// moves continuously and lands on the selected item. A screencast measures what the
// compositor painted while the main thread was busy, which frame sampling cannot see.
const output = 'output/playwright/segmented-motion';
mkdirSync(output, { recursive: true });
const gallery = path.resolve('packages/ui/gallery');
const entry = path.join(gallery, '__segmented-motion.js');

const fixture = `
import { createElement as h, StrictMode, useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { applyThemeTokens, DEFAULT_THEME } from '@jackalope/brand/theme';
import '@jackalope/brand/fonts.css';
import { SegmentedControl, SegmentedNav, Tabs } from '../src';

// The desktop's base styles: border-box sizing and the brand font, without the gallery's
// button reset (which would drop the selected label's heavier weight).
const css = document.createElement('style');
css.textContent = \`
  *, ::before, ::after { box-sizing: border-box; }
  body { margin: 0; padding: 24px; background: var(--color-bg); color: var(--color-text-primary); font: 14px / 1.6 'Plus Jakarta Sans Variable', system-ui, sans-serif; }
  .fixture { display: grid; gap: 20px; justify-items: start; }
  .flex { --ui-segment-flex: 1; display: block; }
  .flex > .ui-segmented { width: 100%; }
  .late-font .ui-segment { font-family: Georgia, serif; letter-spacing: 0.06em; }
  .probe { --color-surface-elevated: rgb(255 0 128); }
\`;
document.head.append(css);

const navItems = [
  { id: 'bots', label: 'Bots' },
  { id: 'schedules', label: 'Schedules' },
  { id: 'history', label: 'Run history across every project' },
];
const filterItems = [
  { id: 'all', label: 'All' },
  { id: 'active', label: 'Active', count: 12 },
  { id: 'done', label: 'Done' },
];

function busy(ms) {
  const end = performance.now() + ms;
  while (performance.now() < end) {}
}

// Stands in for a workspace page that mounts after the subnavigation changes: a lazy page
// often renders a little after the click, while the highlight is still travelling.
function Page({ view }) {
  useEffect(() => {
    const block = window.motion.block;
    if (!block || view === 'bots') return;
    const timer = setTimeout(() => busy(block.ms), block.delay);
    return () => clearTimeout(timer);
  }, [view]);
  return h('p', null, 'Showing ' + view);
}

function App() {
  const [view, setView] = useState('bots');
  const [filter, setFilter] = useState('all');
  const [late, setLate] = useState(false);
  window.motion.mountLate = () => setLate(true);
  return h('main', { className: 'fixture' },
    h('div', { id: 'nav' }, h(SegmentedNav, { label: 'Bots views', items: navItems, value: view, onChange: setView })),
    h(Page, { view }),
    h('div', { id: 'flex', className: 'flex', style: { width: '301.5px' } },
      h(SegmentedControl, { label: 'Status filter', items: filterItems, value: filter, onChange: setFilter })),
    h('div', { id: 'tabs' },
      h(Tabs.Root, { defaultValue: 'overview' },
        h(Tabs.List, { appearance: 'segmented', 'aria-label': 'Project sections' },
          h(Tabs.Trigger, { value: 'overview' }, 'Overview'),
          h(Tabs.Trigger, { value: 'activity' }, 'Activity'),
          h(Tabs.Trigger, { value: 'checks' }, 'Checks'),
          h(Tabs.Trigger, { value: 'settings' }, 'Project settings')),
        h(Tabs.Content, { value: 'overview' }, 'Overview panel'),
        h(Tabs.Content, { value: 'activity' }, 'Activity panel'),
        h(Tabs.Content, { value: 'checks' }, 'Checks panel'),
        h(Tabs.Content, { value: 'settings' }, 'Settings panel'))),
    late && h('div', { id: 'late' }, h(SegmentedNav, { label: 'Late views', items: navItems, value: 'schedules', onChange: () => {} })),
  );
}

function track(id) {
  return document.querySelector('#' + id + ' .ui-segmented');
}
function items(id) {
  return [...track(id).querySelectorAll(':scope > :is(.ui-segment, .ui-tabs-trigger)')];
}
// The painted highlight is the indicator and anything drawn inside it, transforms included.
function visual(id) {
  const indicator = track(id)?.querySelector(':scope > .ui-segmented-indicator');
  if (!indicator || getComputedStyle(indicator).display === 'none') return null;
  let l = Infinity, r = -Infinity, t = Infinity, b = -Infinity;
  for (const node of [indicator, ...indicator.querySelectorAll('*')]) {
    const rect = node.getBoundingClientRect();
    if (rect.width <= 0 || rect.height <= 0) continue;
    l = Math.min(l, rect.left); r = Math.max(r, rect.right);
    t = Math.min(t, rect.top); b = Math.max(b, rect.bottom);
  }
  return Number.isFinite(l) ? { l, r, t, b } : null;
}
function active(id) {
  if (!track(id)) return null;
  const item = items(id).find((node) => node.matches('[aria-pressed="true"], [aria-current="page"], [data-state="active"]'));
  if (!item) return null;
  const rect = item.getBoundingClientRect();
  return { l: rect.left, r: rect.right, t: rect.top, b: rect.bottom };
}
function sample(id, time) {
  return { time, ...(visual(id) ?? { l: null, r: null, t: null, b: null }), active: active(id) };
}

// Runs the steps against the frame clock and samples every frame before applying that
// frame's steps, so each sample shows what the previous frame left on screen.
function run(id, steps, duration) {
  return new Promise((resolve) => {
    const samples = [];
    const pending = [...steps].sort((a, b) => a.at - b.at);
    let start = null;
    function frame(now) {
      if (start === null) start = now;
      const elapsed = now - start;
      samples.push(sample(id, elapsed));
      while (pending.length && pending[0].at <= elapsed) pending.shift().run();
      if (elapsed < duration) requestAnimationFrame(frame);
      else resolve(samples);
    }
    requestAnimationFrame(frame);
  });
}

window.motion = {
  block: null,
  run,
  select: (id, index) => () => items(id)[index].click(),
  resize: (id, width) => () => { document.getElementById(id).style.width = width + 'px'; },
  font: (on) => () => document.body.classList.toggle('late-font', on),
  visual,
  active,
  animated(id) {
    const indicator = track(id).querySelector(':scope > .ui-segmented-indicator');
    const names = new Set();
    for (const animation of indicator.getAnimations({ subtree: true })) {
      if (animation.transitionProperty) names.add(animation.transitionProperty);
      for (const frame of animation.effect?.getKeyframes?.() ?? [])
        for (const key of Object.keys(frame))
          if (!['offset', 'easing', 'composite', 'computedOffset'].includes(key)) names.add(key);
    }
    return [...names].sort();
  },
  theme: (isDark) => applyThemeTokens({ ...DEFAULT_THEME, isDark }),
};
applyThemeTokens({ ...DEFAULT_THEME, isDark: location.search.includes('dark') });
// The desktop renders in StrictMode, which runs layout effects twice in development.
const strict = !location.search.includes('plain');
createRoot(document.getElementById('root')).render(strict ? h(StrictMode, null, h(App)) : h(App));
`;

const server = await createServer({
  configFile: false,
  root: gallery,
  logLevel: 'warn',
  server: { host: '127.0.0.1', port: 0 },
  plugins: [
    {
      name: 'segmented-motion-fixture',
      resolveId: (id) => (id === '/__segmented-motion.js' ? entry : null),
      load: (id) => (id === entry ? fixture : null),
      configureServer(vite) {
        vite.middlewares.use((request, response, next) => {
          if (!request.url?.startsWith('/motion.html')) return next();
          response.setHeader('content-type', 'text/html');
          response.end(
            '<!doctype html><html lang="en"><head><meta charset="UTF-8"><title>Segmented motion</title><link rel="icon" href="data:,"></head><body><div id="root"></div><script type="module" src="/__segmented-motion.js"></script></body></html>',
          );
        });
      },
    },
  ],
});

const report = {};
const samples = {};
const failures = [];
function check(mode, condition, message) {
  if (!condition) failures.push(`${mode}: ${message}`);
}

// Per-frame movement of each edge and of the height, the largest and final gap between the
// highlight and the selected item, and how many frames moved at all.
function analyse(samples, { from = 0, to = Infinity } = {}) {
  const frames = samples.filter((s) => s.time >= from && s.time <= to && s.l !== null);
  let step = 0;
  let heightStep = 0;
  let frameGap = 0;
  for (let i = 1; i < frames.length; i++) {
    const a = frames[i - 1];
    const b = frames[i];
    step = Math.max(step, Math.abs(b.l - a.l), Math.abs(b.r - a.r));
    heightStep = Math.max(heightStep, Math.abs(b.b - b.t - (a.b - a.t)));
    frameGap = Math.max(frameGap, b.time - a.time);
  }
  const last = frames.at(-1);
  const error = (s) => Math.max(Math.abs(s.l - s.active.l), Math.abs(s.r - s.active.r));
  return {
    frames: frames.length,
    maxEdgeStep: round(step),
    maxHeightStep: round(heightStep),
    longestFrameMs: round(frameGap),
    finalError: last?.active ? round(error(last)) : null,
    maxError: round(Math.max(0, ...frames.filter((s) => s.active).map(error))),
    moving: frames.filter((s, i) => i > 0 && Math.abs(s.l - frames[i - 1].l) > 0.05).length,
  };
}
function round(value) {
  return Math.round(value * 100) / 100;
}

// Steps between consecutive frames around an interruption: a continuous highlight changes
// course without moving further in one frame than it did in the frames just before.
function interruption(samples, at) {
  const index = samples.findIndex((s) => s.time >= at);
  const before = samples.slice(Math.max(1, index - 4), index + 1);
  const after = samples.slice(index + 1, index + 3);
  const steps = (list, offset) =>
    list.map((s, i) => {
      const prev = samples[offset + i - 1];
      return Math.max(Math.abs(s.l - prev.l), Math.abs(s.r - prev.r));
    });
  const height = (list, offset) =>
    list.map((s, i) => {
      const prev = samples[offset + i - 1];
      return Math.abs(s.b - s.t - (prev.b - prev.t));
    });
  return {
    stepBefore: round(Math.max(...steps(before, Math.max(1, index - 4)))),
    stepAfter: round(Math.max(...steps(after, index + 1))),
    heightStepBefore: round(Math.max(...height(before, Math.max(1, index - 4)))),
    heightStepAfter: round(Math.max(...height(after, index + 1))),
  };
}

async function suite(page, mode, result) {
  const open = async (query = '') => {
    await page.goto(url + query);
    await page.waitForFunction(() => window.motion?.visual('nav'));
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(300);
  };
  await open(mode === 'plain' ? '?plain' : '');

  // First paint: the highlight is under the selected item from the first frame, including a
  // control that mounts later.
  const mount = await page.evaluate(async () => {
    const run = window.motion.run('late', [], 400);
    window.motion.mountLate();
    return run;
  });
  result.mount = analyse(mount);
  result.mount.firstFrame = mount.find((s) => s.active);
  check(
    mode,
    result.mount.firstFrame?.l !== null && result.mount.firstFrame?.l !== undefined,
    'late control shows its highlight on its first frame',
  );
  check(
    mode,
    result.mount.maxError <= 0.5,
    `late control starts on its item (${result.mount.maxError}px)`,
  );
  check(mode, result.mount.moving === 0, 'late control does not slide in');

  // One switch across a long distance.
  const single = await page.evaluate(() =>
    window.motion.run('nav', [{ at: 50, run: window.motion.select('nav', 2) }], 900),
  );
  result.single = analyse(single);
  result.single.animated = await page.evaluate(async () => {
    const run = window.motion.run('nav', [{ at: 0, run: window.motion.select('nav', 0) }], 60);
    await run;
    return window.motion.animated('nav');
  });
  await page.waitForTimeout(900);
  check(mode, result.single.moving >= 8, `switch animates (${result.single.moving} moving frames)`);
  check(
    mode,
    result.single.finalError <= 0.25,
    `switch lands on the item (${result.single.finalError}px)`,
  );
  check(
    mode,
    result.single.maxHeightStep <= 1.5,
    `height changes gradually (${result.single.maxHeightStep}px per frame)`,
  );
  check(
    mode,
    result.single.animated.every((name) => name === 'transform'),
    `only transforms animate (${result.single.animated.join(', ')})`,
  );

  // Selecting makes a label heavier; the other labels stay where they are.
  result.labelShift = await page.evaluate(async () => {
    const lefts = () =>
      [...document.querySelectorAll('#nav .ui-segment')].map(
        (item) => item.getBoundingClientRect().left,
      );
    window.motion.select('nav', 0)();
    await new Promise((resolve) => setTimeout(resolve, 50));
    const before = lefts();
    window.motion.select('nav', 1)();
    await new Promise((resolve) => setTimeout(resolve, 50));
    const after = lefts();
    return Math.max(...after.map((left, index) => Math.abs(left - before[index])));
  });
  await page.waitForTimeout(900);

  // Rapid switching, each change landing mid-flight.
  const rapid = await page.evaluate(() =>
    window.motion.run(
      'nav',
      [
        { at: 30, run: window.motion.select('nav', 2) },
        { at: 130, run: window.motion.select('nav', 1) },
        { at: 210, run: window.motion.select('nav', 0) },
        { at: 260, run: window.motion.select('nav', 2) },
        { at: 330, run: window.motion.select('nav', 1) },
      ],
      1200,
    ),
  );
  result.rapid = analyse(rapid);
  result.rapid.interruptions = [130, 210, 260, 330].map((at) => interruption(rapid, at));
  check(
    mode,
    result.rapid.finalError <= 0.25,
    `rapid switching lands (${result.rapid.finalError}px)`,
  );
  for (const [index, cut] of result.rapid.interruptions.entries()) {
    check(
      mode,
      cut.heightStepAfter <= Math.max(1.5, cut.heightStepBefore * 1.5),
      `interruption ${index + 1} keeps the squash continuous (${cut.heightStepBefore} → ${cut.heightStepAfter}px)`,
    );
  }

  // Item widths change without a selection change: resizing a shared-width track every
  // frame, then a font swap after mount. The highlight stays on the item every frame.
  const resize = await page.evaluate(() => {
    const steps = [];
    for (let i = 0; i < 30; i++)
      steps.push({ at: 20 + i * 16, run: window.motion.resize('flex', 301.5 + i * 7.3) });
    return window.motion.run('flex', steps, 900);
  });
  result.resize = analyse(resize, { from: 40 });
  check(
    mode,
    result.resize.maxError <= 0.5,
    `follows a resizing track (${result.resize.maxError}px)`,
  );
  const fonts = await page.evaluate(() =>
    window.motion.run(
      'nav',
      [
        { at: 30, run: window.motion.font(true) },
        { at: 500, run: window.motion.font(false) },
      ],
      900,
    ),
  );
  result.fonts = analyse(fonts, { from: 50 });
  check(mode, result.fonts.maxError <= 0.5, `follows a font swap (${result.fonts.maxError}px)`);

  // Fractional item widths line up to the subpixel.
  const fraction = await page.evaluate(async () => {
    window.motion.select('flex', 1)();
    await new Promise((resolve) => setTimeout(resolve, 900));
    return { visual: window.motion.visual('flex'), active: window.motion.active('flex') };
  });
  result.fraction = {
    item: fraction.active,
    error: round(
      Math.max(
        Math.abs(fraction.visual.l - fraction.active.l),
        Math.abs(fraction.visual.r - fraction.active.r),
      ),
    ),
  };
  check(mode, result.fraction.error <= 0.1, `subpixel alignment (${result.fraction.error}px)`);

  // Keyboard: arrow keys move between tabs and the highlight follows the focused tab.
  await page.getByRole('tab', { name: 'Overview' }).focus();
  await page.keyboard.press('ArrowRight');
  await page.waitForTimeout(100);
  await page.keyboard.press('ArrowRight');
  await page.waitForTimeout(800);
  const keyboard = await page.evaluate(() => ({
    focused: document.activeElement?.textContent,
    visual: window.motion.visual('tabs'),
    active: window.motion.active('tabs'),
    outline: getComputedStyle(document.activeElement).outlineStyle,
  }));
  check(mode, keyboard.focused === 'Checks', `arrow keys move focus (${keyboard.focused})`);
  check(mode, keyboard.outline !== 'none', 'focused tab shows a focus ring');
  check(
    mode,
    Math.abs(keyboard.visual.l - keyboard.active.l) <= 0.25,
    'highlight follows keyboard selection',
  );
  await page.screenshot({ path: `${output}/${mode}-light.png` });

  // Mid-flight and at rest, magnified, for checking the joins between the highlight's parts.
  for (const [name, at] of [
    ['stretched', 70],
    ['settling', 260],
  ]) {
    await page.evaluate(() => window.motion.select('nav', 0)());
    await page.waitForTimeout(900);
    const paused = await page.evaluate(async (time) => {
      window.motion.select('nav', 2)();
      await new Promise((resolve) => requestAnimationFrame(resolve));
      const indicator = document.querySelector('#nav .ui-segmented-indicator');
      for (const animation of indicator.getAnimations({ subtree: true })) {
        animation.pause();
        animation.currentTime = time;
      }
      return window.motion.visual('nav');
    }, at);
    result[name] = paused;
    await page
      .locator('#nav')
      .screenshot({ path: `${output}/${mode}-${name}.png`, scale: 'device' });
    await page.evaluate(() => {
      const indicator = document.querySelector('#nav .ui-segmented-indicator');
      for (const animation of indicator.getAnimations({ subtree: true })) animation.finish();
    });
  }

  // A busy main thread mid-flight: what the compositor paints, captured by screencast.
  const cdp = await page.context().newCDPSession(page);
  const screencast = async (block) => {
    await page.evaluate((value) => {
      window.motion.block = value;
      document.getElementById('nav').classList.add('probe');
    }, block);
    await page.evaluate(() => window.motion.select('nav', 0)());
    await page.waitForTimeout(900);
    const row = await page.evaluate(() => {
      const rest = window.motion.active('nav');
      const trackRect = document.querySelector('#nav .ui-segmented').getBoundingClientRect();
      return { y: rest.t + 6, x0: trackRect.left, x1: trackRect.right, width: innerWidth };
    });
    const frames = [];
    cdp.on('Page.screencastFrame', (event) => {
      frames.push({ data: event.data, timestamp: event.metadata.timestamp });
      cdp.send('Page.screencastFrameAck', { sessionId: event.sessionId }).catch(() => {});
    });
    await cdp.send('Page.startScreencast', { format: 'png', everyNthFrame: 1 });
    await page.waitForTimeout(300);
    const clicked = await page.evaluate(() => {
      window.motion.select('nav', 2)();
      return Date.now() / 1000;
    });
    await page.waitForTimeout(1100);
    await cdp.send('Page.stopScreencast');
    cdp.removeAllListeners('Page.screencastFrame');
    await page.evaluate(() => {
      window.motion.block = null;
      document.getElementById('nav').classList.remove('probe');
    });
    const decoder = await browser.newPage();
    const extents = await decoder.evaluate(
      async ({ frames, row }) => {
        const result = [];
        for (const frame of frames) {
          const image = new Image();
          image.src = `data:image/png;base64,${frame.data}`;
          await image.decode();
          const canvas = new OffscreenCanvas(image.width, image.height);
          const context = canvas.getContext('2d');
          context.drawImage(image, 0, 0);
          const scale = image.width / row.width;
          const pixels = context.getImageData(0, Math.round(row.y * scale), image.width, 1).data;
          let left = null;
          let right = null;
          for (let x = Math.floor(row.x0 * scale); x < Math.ceil(row.x1 * scale); x++) {
            const [r, g, b] = pixels.slice(x * 4, x * 4 + 3);
            if (r > 200 && g < 90 && b > 80 && b < 180) {
              left ??= x / scale;
              right = x / scale;
            }
          }
          result.push({ timestamp: frame.timestamp, left, right });
        }
        return result;
      },
      { frames, row },
    );
    await decoder.close();
    const seen = extents.filter((f) => f.left !== null);
    const moving = seen.filter((f) => f.timestamp >= clicked - 0.05);
    let step = 0;
    for (let i = 1; i < moving.length; i++) {
      step = Math.max(
        step,
        Math.abs(moving[i].left - moving[i - 1].left),
        Math.abs(moving[i].right - moving[i - 1].right),
      );
    }
    // The window in which the page was (or, idle, would have been) blocking the main thread.
    const from = clicked + 0.06;
    const to = clicked + 0.24;
    const during = seen.filter((f) => f.timestamp >= from && f.timestamp <= to);
    return {
      captured: extents.length,
      frames: moving.length,
      distinctPositions: new Set(moving.map((f) => `${f.left}:${f.right}`)).size,
      maxEdgeStep: step,
      framesWhileBusy: during.length,
      positionsWhileBusy: new Set(during.map((f) => `${f.left}:${f.right}`)).size,
    };
  };
  result.paintedIdle = await screencast(null);
  result.paintedBusy = await screencast({ delay: 40, ms: 220 });
  check(
    mode,
    result.paintedBusy.positionsWhileBusy >= 4,
    `keeps moving while the main thread is busy (${result.paintedBusy.positionsWhileBusy} positions painted in 180ms)`,
  );

  // Reduced motion: the highlight jumps straight to the new item.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const reduced = await page.evaluate(() =>
    window.motion.run('nav', [{ at: 30, run: window.motion.select('nav', 1) }], 300),
  );
  result.reduced = analyse(reduced, { from: 40 });
  check(
    mode,
    result.reduced.moving <= 1,
    `reduced motion snaps (${result.reduced.moving} moving frames)`,
  );
  check(
    mode,
    result.reduced.maxError <= 0.25,
    `reduced motion lands (${result.reduced.maxError}px)`,
  );
  await page.emulateMedia({ reducedMotion: 'no-preference' });

  // Appearance and narrow layouts.
  for (const width of [1000, 420]) {
    await page.setViewportSize({ width, height: 640 });
    for (const dark of [false, true]) {
      await page.evaluate((value) => window.motion.theme(value), dark);
      await page.waitForTimeout(200);
      const aligned = await page.evaluate(() =>
        ['nav', 'flex', 'tabs'].map((id) => {
          const visual = window.motion.visual(id);
          const active = window.motion.active(id);
          return Math.max(Math.abs(visual.l - active.l), Math.abs(visual.r - active.r));
        }),
      );
      check(
        mode,
        aligned.every((error) => error <= 0.25),
        `aligned at ${width}px ${dark ? 'dark' : 'light'} (${aligned.map(round).join(', ')})`,
      );
      await page.screenshot({ path: `${output}/${mode}-${width}-${dark ? 'dark' : 'light'}.png` });
    }
  }
  samples[mode] = { mount, single, rapid, resize, fonts, reduced };
}

let browser;
let url;
try {
  await server.listen();
  const address = server.httpServer.address();
  assert(address && typeof address === 'object');
  url = `http://127.0.0.1:${address.port}/motion.html`;
  browser = await chromium.launch({
    channel: process.env.UI_BROWSER_CHANNEL || (process.platform === 'win32' ? 'msedge' : 'chrome'),
    headless: true,
  });
  const errors = [];
  for (const mode of ['strict', 'plain']) {
    const result = {};
    report[mode] = result;
    const page = await browser.newPage({
      viewport: { width: 1000, height: 640 },
      deviceScaleFactor: mode === 'plain' ? 2 : 1,
    });
    page.setDefaultTimeout(20_000);
    page.on('pageerror', (error) => errors.push(error.message));
    page.on('console', (message) => {
      if (message.type() === 'error') errors.push(message.text());
    });
    await suite(page, mode, result);
    await page.close();
  }
  check('page', errors.length === 0, `page errors: ${errors.join('; ')}`);
  writeFileSync(`${output}/report.json`, `${JSON.stringify(report, null, 2)}\n`);
  writeFileSync(`${output}/frames.json`, `${JSON.stringify(samples)}\n`);
  console.log(JSON.stringify(report, null, 2));
  if (failures.length) {
    console.error(`\n${failures.length} check(s) failed:\n- ${failures.join('\n- ')}`);
    process.exitCode = 1;
  } else {
    console.log(`Segmented motion fixture passed; frames and screenshots in ${output}`);
  }
} finally {
  await browser?.close();
  await server.close();
}
