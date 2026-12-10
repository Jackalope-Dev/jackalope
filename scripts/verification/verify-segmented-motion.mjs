import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import path from 'node:path';
import { chromium, webkit } from 'playwright-core';
import { createServer } from 'vite';

// Records the segmented controls' sliding highlight every animation frame while switching,
// interrupting, resizing, swapping fonts and blocking the main thread, and checks that it
// travels to the selected item without snapping. WebKit runs first because the desktop app
// renders in WKWebView, then Chrome. A screencast measures what was painted while the main
// thread was busy, which frame sampling cannot see.
//   UI_MOTION_ENGINES=webkit,chrome (default) picks the engines; WebKit needs
//   `node scripts/run-bin.mjs playwright-core install webkit` once.
const output = 'output/playwright/segmented-motion';
mkdirSync(output, { recursive: true });
const gallery = path.resolve('packages/ui/gallery');
const entry = path.join(gallery, '__segmented-motion.js');
const engines = (process.env.UI_MOTION_ENGINES ?? 'webkit,chrome').split(',');

const fixture = `
import { createElement as h, Fragment, lazy, StrictMode, Suspense, useEffect, useLayoutEffect, useState } from 'react';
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
  .page { display: grid; grid-template-columns: repeat(4, max-content); gap: 2px 12px; max-height: 120px; overflow: hidden; font-size: 12px; }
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

// A workspace page as the desktop shell renders one: lazy, loaded on first visit, with a
// heavy first frame (window.motion.firstFrame ms of layout work in the frame after it
// mounts) and optional busy work while the highlight travels (window.motion.block).
function PageBody({ view }) {
  useLayoutEffect(() => {
    const cost = window.motion.firstFrame;
    if (cost) requestAnimationFrame(() => busy(cost));
  }, []);
  useEffect(() => {
    const block = window.motion.block;
    if (!block) return;
    const timer = setTimeout(() => {
      window.motion.blocked = { start: performance.now() };
      busy(block.ms);
      window.motion.blocked.end = performance.now();
    }, block.delay);
    return () => clearTimeout(timer);
  }, []);
  return h('div', { className: 'page' }, Array.from({ length: 400 }, (_, i) => h('span', { key: i }, view + ' row ' + i)));
}
const pages = Object.fromEntries(
  navItems.map((item) => [
    item.id,
    lazy(() => new Promise((resolve) => setTimeout(() => resolve({ default: PageBody }), 30))),
  ]),
);

function App() {
  const [view, setView] = useState('bots');
  const [filter, setFilter] = useState('all');
  const [late, setLate] = useState(false);
  window.motion.mountLate = () => setLate(true);
  const Page = pages[view];
  return h('main', { className: 'fixture' },
    // As in the desktop shell: the subnavigation sits beside a page boundary keyed by the
    // open view, so switching views remounts the page under a Suspense fallback but keeps
    // the subnavigation (and its highlight) mounted.
    h('div', { id: 'nav' }, h(SegmentedNav, { label: 'Bots views', items: navItems, value: view, onChange: setView })),
    h(Fragment, { key: view }, h(Suspense, { fallback: h('p', null, 'Opening…') }, h(Page, { view }))),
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
  return { time, ...(visual(id) ?? { l: null, r: null, t: null, b: null }), active: active(id), track: track(id) === window.motion.node };
}

// Runs the steps against the frame clock and samples every frame. Each sample is read just
// after its frame, so it shows what that frame painted, including a slide the frame started;
// then the steps that are due run in the same task, as a click or key press would.
function run(id, steps, duration) {
  window.motion.node = track(id);
  return new Promise((resolve) => {
    const samples = [];
    const pending = [...steps].sort((a, b) => a.at - b.at);
    let start = null;
    function frame(now) {
      if (start === null) start = now;
      const elapsed = now - start;
      const done = elapsed >= duration;
      if (!done) requestAnimationFrame(frame);
      setTimeout(() => {
        samples.push(sample(id, elapsed));
        while (pending.length && pending[0].at <= elapsed) {
          const step = pending.shift();
          step.ranAt = performance.now() - start;
          step.run();
        }
        if (done) resolve({ samples, steps: steps.map((step) => step.ranAt ?? null) });
      });
    }
    requestAnimationFrame(frame);
  });
}

window.motion = {
  block: null,
  firstFrame: 0,
  run,
  select: (id, index) => () => items(id)[index].click(),
  resize: (id, width) => () => { document.getElementById(id).style.width = width + 'px'; },
  font: (on) => () => document.body.classList.toggle('late-font', on),
  visual,
  active,
  animations(id) {
    return track(id).querySelector(':scope > .ui-segmented-indicator').getAnimations({ subtree: true });
  },
  animated(id) {
    const names = new Set();
    for (const animation of window.motion.animations(id)) {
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
function round(value) {
  return Math.round(value * 100) / 100;
}

// One switch from the frames sampled around it: how long it took to settle after the click,
// how many distinct positions it passed through, whether either edge ever moved backwards or
// past its destination, the largest step between frames, and the first visible step as a
// share of the whole distance (a snap is one step of nearly all of it).
function travel(samples, clickAt) {
  const frames = samples.filter((s) => s.l !== null);
  const before = frames.filter((s) => s.time <= clickAt).at(-1) ?? frames[0];
  const after = frames.filter((s) => s.time > clickAt);
  const last = frames.at(-1);
  const edges = ['l', 'r'].map((key) => {
    const from = before[key];
    const to = last[key];
    const dir = Math.sign(to - from);
    let backwards = 0;
    let overshoot = 0;
    let previous = from;
    for (const s of after) {
      if (Math.abs(to - from) > 0.5) backwards = Math.max(backwards, -dir * (s[key] - previous));
      overshoot = Math.max(overshoot, dir * (s[key] - to));
      previous = s[key];
    }
    return { key, distance: Math.abs(to - from), backwards, overshoot };
  });
  const main = edges[0].distance >= edges[1].distance ? edges[0] : edges[1];
  const between = after.filter(
    (s) =>
      Math.abs(s[main.key] - before[main.key]) > 0.5 &&
      Math.abs(s[main.key] - last[main.key]) > 0.5,
  );
  const off = (s) => Math.max(Math.abs(s.l - last.l), Math.abs(s.r - last.r));
  const unsettled = after.filter((s) => off(s) > 0.5).at(-1);
  const settledFrame = unsettled ? after[after.indexOf(unsettled) + 1] : after[0];
  let step = 0;
  let heightStep = 0;
  let longestFrame = 0;
  for (let i = 1; i < after.length; i++) {
    step = Math.max(
      step,
      Math.abs(after[i].l - after[i - 1].l),
      Math.abs(after[i].r - after[i - 1].r),
    );
    heightStep = Math.max(
      heightStep,
      Math.abs(after[i].b - after[i].t - (after[i - 1].b - after[i - 1].t)),
    );
    longestFrame = Math.max(longestFrame, after[i].time - after[i - 1].time);
  }
  const intervals = after.slice(1).map((s, i) => s.time - after[i].time);
  intervals.sort((a, b) => a - b);
  const firstMove = after.find((s) => Math.abs(s[main.key] - before[main.key]) > 0.05);
  const error = (s) => Math.max(Math.abs(s.l - s.active.l), Math.abs(s.r - s.active.r));
  return {
    distance: round(main.distance),
    settledMs: settledFrame ? round(settledFrame.time - clickAt) : null,
    firstMoveMs: firstMove ? round(firstMove.time - clickAt) : null,
    firstStep: firstMove
      ? round(Math.abs(firstMove[main.key] - before[main.key]) / main.distance)
      : null,
    positions: new Set(between.map((s) => round(s[main.key]))).size,
    backwards: round(Math.max(...edges.map((e) => e.backwards))),
    overshoot: round(Math.max(...edges.map((e) => e.overshoot))),
    maxStep: round(step),
    maxHeightStep: round(heightStep),
    longestFrameMs: round(longestFrame),
    frameMs: round(intervals[Math.floor(intervals.length / 2)] ?? 0),
    finalError: last.active ? round(error(last)) : null,
    sameTrack: frames.every((s) => s.track),
  };
}

// Largest error between the highlight and the selected item over a stretch of frames.
function alignment(samples, from = 0) {
  const frames = samples.filter((s) => s.time >= from && s.l !== null && s.active);
  return {
    maxError: round(
      Math.max(
        0,
        ...frames.map((s) => Math.max(Math.abs(s.l - s.active.l), Math.abs(s.r - s.active.r))),
      ),
    ),
    moving: frames.filter((s, i) => i > 0 && Math.abs(s.l - frames[i - 1].l) > 0.05).length,
  };
}

// Eight positions at 60 frames a second. Chrome drops to 30 on a low battery, which halves
// the frames a slide of the same length can show.
function smooth(mode, name, result) {
  const minPositions = Math.round(8 * Math.min(1, 1000 / 60 / Math.max(result.frameMs, 1)));
  check(mode, result.sameTrack, `${name}: the control stays mounted`);
  check(
    mode,
    result.positions >= minPositions,
    `${name}: travels through ${result.positions} positions (≥ ${minPositions} at ${result.frameMs}ms a frame)`,
  );
  check(
    mode,
    result.firstStep !== null && result.firstStep <= 0.35,
    `${name}: first frame moves ${round((result.firstStep ?? 1) * 100)}% of the way (≤ 35%)`,
  );
  check(mode, result.backwards <= 0.5, `${name}: never moves backwards (${result.backwards}px)`);
  check(mode, result.overshoot <= 2, `${name}: overshoots ${result.overshoot}px (≤ 2)`);
  check(
    mode,
    result.maxHeightStep <= 0.5,
    `${name}: keeps its height (${result.maxHeightStep}px per frame)`,
  );
  check(
    mode,
    result.finalError !== null && result.finalError <= 0.25,
    `${name}: lands on the item (${result.finalError}px)`,
  );
}

async function suite(browser, page, mode, result) {
  await page.goto(url + (mode.includes('plain') ? '?plain' : ''));
  await page.waitForFunction(() => window.motion?.visual('nav'));
  await page.evaluate(() => document.fonts.ready);
  await page.waitForTimeout(300);
  const switchTo = (id, index, duration = 700, extra = {}) =>
    page.evaluate(
      async ({ id, index, duration, extra }) => {
        Object.assign(window.motion, extra);
        const run = await window.motion.run(
          id,
          [{ at: 40, run: window.motion.select(id, index) }],
          duration,
        );
        Object.assign(window.motion, { firstFrame: 0, block: null });
        return run;
      },
      { id, index, duration, extra },
    );
  const settle = () => page.waitForTimeout(500);

  // First paint: the highlight is under the selected item from the first frame, including a
  // control that mounts later.
  const mount = await page.evaluate(() => {
    const run = window.motion.run('late', [], 400);
    window.motion.mountLate();
    return run;
  });
  result.mount = alignment(mount.samples);
  check(
    mode,
    (mount.samples.find((s) => s.active)?.l ?? null) !== null,
    'late control shows its highlight on its first frame',
  );
  check(
    mode,
    result.mount.maxError <= 0.5,
    `late control starts on its item (${result.mount.maxError}px)`,
  );
  check(mode, result.mount.moving === 0, 'late control does not slide in');

  // Ordinary switches between the views of a page, which reopen a lazy page each time.
  // The first visit to each page also loads it.
  result.switches = {};
  for (const [name, index] of [
    ['bots → schedules', 1],
    ['schedules → bots', 0],
    ['bots → history', 2],
    ['history → schedules', 1],
    ['schedules → bots (cached)', 0],
  ]) {
    const run = await switchTo('nav', index);
    const outcome = travel(run.samples, run.steps[0]);
    result.switches[name] = outcome;
    smooth(mode, name, outcome);
    check(
      mode,
      outcome.settledMs >= 180 && outcome.settledMs <= 320,
      `${name}: settles ${outcome.settledMs}ms after the click (180–320)`,
    );
    await settle();
  }
  result.animated = await page.evaluate(async () => {
    window.motion.select('nav', 2)();
    for (let i = 0; i < 4; i++) await new Promise((resolve) => requestAnimationFrame(resolve));
    return window.motion.animated('nav');
  });
  check(
    mode,
    result.animated.length > 0 && result.animated.every((name) => name === 'transform'),
    `only transforms animate (${result.animated.join(', ')})`,
  );
  await settle();

  // Selecting makes a label heavier; the other labels stay where they are.
  result.labelShift = await page.evaluate(async () => {
    const lefts = () =>
      [...document.querySelectorAll('#nav .ui-segment')].map(
        (item) => item.getBoundingClientRect().left,
      );
    window.motion.select('nav', 0)();
    await new Promise((resolve) => setTimeout(resolve, 400));
    const before = lefts();
    window.motion.select('nav', 1)();
    await new Promise((resolve) => setTimeout(resolve, 400));
    const after = lefts();
    return Math.max(...after.map((left, index) => Math.abs(left - before[index])));
  });
  await settle();

  // The page the click opens spends 200ms laying out its first frame. WebKit dates an
  // animation from the frame it was created in, so a slide started in that frame used to be
  // over before anything was painted and the highlight appeared at its destination.
  await switchTo('nav', 0);
  await settle();
  const heavy = await switchTo('nav', 2, 900, { firstFrame: 200 });
  result.heavyFirstFrame = travel(heavy.samples, heavy.steps[0]);
  smooth(mode, 'after a 200ms first frame', result.heavyFirstFrame);
  check(
    mode,
    result.heavyFirstFrame.longestFrameMs >= 180,
    `the first frame was actually slow (${result.heavyFirstFrame.longestFrameMs}ms)`,
  );
  await settle();

  // Rapid switching, each change landing mid-flight: the highlight turns from where it is,
  // never jumps further in a frame than an ordinary switch across the track does, and lands.
  await switchTo('nav', 0);
  await settle();
  const longest = await switchTo('nav', 2);
  const reference = travel(longest.samples, longest.steps[0]).maxStep;
  await switchTo('nav', 0);
  await settle();
  const rapid = await page.evaluate(() =>
    window.motion.run(
      'nav',
      [
        { at: 30, run: window.motion.select('nav', 2) },
        { at: 130, run: window.motion.select('nav', 1) },
        { at: 200, run: window.motion.select('nav', 0) },
        { at: 260, run: window.motion.select('nav', 2) },
        { at: 340, run: window.motion.select('nav', 1) },
      ],
      1000,
    ),
  );
  const rapidFrames = rapid.samples.filter((s) => s.l !== null);
  let rapidStep = 0;
  for (let i = 1; i < rapidFrames.length; i++)
    rapidStep = Math.max(
      rapidStep,
      Math.abs(rapidFrames[i].l - rapidFrames[i - 1].l),
      Math.abs(rapidFrames[i].r - rapidFrames[i - 1].r),
    );
  const rapidLast = rapidFrames.at(-1);
  result.rapid = {
    maxStep: round(rapidStep),
    referenceStep: reference,
    finalError: round(
      Math.max(
        Math.abs(rapidLast.l - rapidLast.active.l),
        Math.abs(rapidLast.r - rapidLast.active.r),
      ),
    ),
  };
  check(
    mode,
    result.rapid.finalError <= 0.25,
    `rapid switching lands (${result.rapid.finalError}px)`,
  );
  check(
    mode,
    result.rapid.maxStep <= reference * 1.1 + 1,
    `rapid switching turns without jumping (${result.rapid.maxStep}px per frame, an ordinary switch ${reference}px)`,
  );
  await settle();

  // Item widths change without a selection change: resizing a shared-width track every
  // frame, then a font swap after mount. The highlight stays on the item every frame.
  const resize = await page.evaluate(() => {
    const steps = [];
    for (let i = 0; i < 30; i++)
      steps.push({ at: 20 + i * 16, run: window.motion.resize('flex', 301.5 + i * 7.3) });
    return window.motion.run('flex', steps, 700);
  });
  result.resize = alignment(resize.samples, 40);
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
        { at: 400, run: window.motion.font(false) },
      ],
      700,
    ),
  );
  result.fonts = alignment(fonts.samples, 50);
  check(mode, result.fonts.maxError <= 0.5, `follows a font swap (${result.fonts.maxError}px)`);

  // Fractional item widths line up to the subpixel.
  const fraction = await page.evaluate(async () => {
    window.motion.select('flex', 1)();
    await new Promise((resolve) => setTimeout(resolve, 600));
    return { visual: window.motion.visual('flex'), active: window.motion.active('flex') };
  });
  result.fraction = round(
    Math.max(
      Math.abs(fraction.visual.l - fraction.active.l),
      Math.abs(fraction.visual.r - fraction.active.r),
    ),
  );
  check(mode, result.fraction <= 0.1, `subpixel alignment (${result.fraction}px)`);

  // Keyboard: arrow keys move between tabs and the highlight follows the focused tab.
  await page.getByRole('tab', { name: 'Overview' }).focus();
  await page.keyboard.press('ArrowRight');
  await page.waitForTimeout(100);
  await page.keyboard.press('ArrowRight');
  await page.waitForTimeout(600);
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

  // Mid-flight, magnified, for checking the joins between the highlight's parts.
  for (const [name, at] of [
    ['early', 40],
    ['late', 140],
  ]) {
    await page.evaluate(() => window.motion.select('nav', 0)());
    await settle();
    await page.evaluate(async (time) => {
      window.motion.select('nav', 2)();
      for (let i = 0; i < 4; i++) await new Promise((resolve) => requestAnimationFrame(resolve));
      for (const animation of window.motion.animations('nav')) {
        animation.pause();
        animation.currentTime = time;
      }
    }, at);
    await page
      .locator('#nav')
      .screenshot({ path: `${output}/${mode}-${name}.png`, scale: 'device' });
    await page.evaluate(() => {
      for (const animation of window.motion.animations('nav')) animation.finish();
    });
  }

  // A busy main thread mid-flight: what was painted, read from a screencast. The page blocks
  // for 200ms shortly after the slide starts; a slide run by the compositor keeps moving.
  await page.evaluate(() => document.getElementById('nav').classList.add('probe'));
  await page.evaluate(() => window.motion.select('nav', 0)());
  await settle();
  const row = await page.evaluate(() => {
    const rest = window.motion.active('nav');
    const box = document.querySelector('#nav .ui-segmented').getBoundingClientRect();
    return { y: rest.t + 6, x0: box.left, x1: box.right, width: innerWidth };
  });
  const viewport = page.viewportSize();
  const frames = [];
  await page.screencast.start({
    size: viewport,
    quality: 90,
    onFrame: (frame) =>
      frames.push({ data: frame.data.toString('base64'), timestamp: frame.timestamp }),
  });
  await page.waitForTimeout(300);
  const busy = await page.evaluate(async () => {
    window.motion.block = { delay: 70, ms: 200 };
    window.motion.blocked = null;
    window.motion.select('nav', 2)();
    let started = null;
    for (let i = 0; i < 10 && started === null; i++) {
      await new Promise((resolve) => requestAnimationFrame(resolve));
      started = window.motion.animations('nav')[0]?.startTime ?? null;
    }
    await new Promise((resolve) => setTimeout(resolve, 600));
    window.motion.block = null;
    return { started, blocked: window.motion.blocked, origin: performance.timeOrigin };
  });
  await page.waitForTimeout(200);
  await page.screencast.stop();
  await page.evaluate(() => document.getElementById('nav').classList.remove('probe'));
  const decoder = await browser.newPage();
  const extents = await decoder.evaluate(
    async ({ frames, row }) => {
      const result = [];
      for (const frame of frames) {
        const image = new Image();
        image.src = `data:image/jpeg;base64,${frame.data}`;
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
          if (r > 190 && g < 110 && b > 60 && b < 200) {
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
  // Screencast timestamps are wall-clock milliseconds, so the block maps onto them. WebKit's
  // screencast runs at about 20 frames a second and Chrome's at 60.
  const seen = extents.filter((f) => f.left !== null).sort((a, b) => a.timestamp - b.timestamp);
  const blockStart = busy.blocked ? busy.origin + busy.blocked.start : 0;
  const blockEnd = busy.blocked ? busy.origin + busy.blocked.end : 0;
  const during = seen.filter((f) => f.timestamp >= blockStart + 17 && f.timestamp <= blockEnd);
  let backwards = 0;
  for (let i = 1; i < seen.length; i++)
    backwards = Math.max(backwards, seen[i - 1].left - seen[i].left);
  result.paintedBusy = {
    captured: extents.length,
    painted: seen
      .map((f) => `${Math.round(f.timestamp - blockStart)}:${Math.round(f.left)}`)
      .join(' '),
    framesWhileBusy: during.length,
    positionsWhileBusy: new Set(during.map((f) => Math.round(f.left))).size,
    backwards: round(backwards),
    blockStartsAfterSlideMs:
      busy.blocked && busy.started !== null ? round(busy.blocked.start - busy.started) : null,
    blockMs: busy.blocked ? round(busy.blocked.end - busy.blocked.start) : null,
  };
  check(
    mode,
    result.paintedBusy.blockStartsAfterSlideMs !== null &&
      result.paintedBusy.blockStartsAfterSlideMs >= 0 &&
      result.paintedBusy.blockStartsAfterSlideMs <= 120,
    `the main thread blocked mid-slide (${result.paintedBusy.blockStartsAfterSlideMs}ms after it started)`,
  );
  check(
    mode,
    result.paintedBusy.positionsWhileBusy >= 3 && result.paintedBusy.backwards <= 1,
    `keeps moving while the main thread is busy (${result.paintedBusy.positionsWhileBusy} positions painted in ${result.paintedBusy.framesWhileBusy} frames during the ${result.paintedBusy.blockMs}ms block)`,
  );

  // Reduced motion: the highlight jumps straight to the new item.
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const reduced = await switchTo('nav', 1, 300);
  result.reduced = alignment(reduced.samples, reduced.steps[0] + 20);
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
  samples[mode] = { heavy: heavy.samples, rapid: rapid.samples };
}

let url;
const errors = [];
try {
  await server.listen();
  const address = server.httpServer.address();
  assert(address && typeof address === 'object');
  url = `http://127.0.0.1:${address.port}/motion.html`;
  for (const engine of engines) {
    const browser =
      engine === 'webkit'
        ? await webkit.launch({ headless: true })
        : await chromium.launch({
            channel:
              process.env.UI_BROWSER_CHANNEL ||
              (process.platform === 'win32' ? 'msedge' : 'chrome'),
            headless: true,
          });
    try {
      // StrictMode at 1x, as the desktop develops; plain React at 2x, as it ships on Retina.
      for (const variant of ['strict', 'plain']) {
        const mode = `${engine}-${variant}`;
        const result = {};
        report[mode] = result;
        const page = await browser.newPage({
          viewport: { width: 1000, height: 640 },
          deviceScaleFactor: variant === 'plain' ? 2 : 1,
        });
        page.setDefaultTimeout(20_000);
        page.on('pageerror', (error) => errors.push(`${mode}: ${error.message}`));
        page.on('console', (message) => {
          if (message.type() === 'error') errors.push(`${mode}: ${message.text()}`);
        });
        await suite(browser, page, mode, result);
        await page.close();
      }
    } finally {
      await browser.close();
    }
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
  await server.close();
}
