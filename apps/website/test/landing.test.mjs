import assert from 'node:assert/strict';
import { test } from 'node:test';
import { landingCommits, reviewTasks, roster } from '../src/landing-content.ts';
import {
  easeToward,
  hexToRgb,
  laneOpen,
  laneX,
  mergedLaneX,
  scrollEnergy,
} from '../src/landing-motion.ts';

const field = {
  center: 0.3,
  spread: 0.6,
  rootY: 0.1,
  forkEnd: 0.9,
};
const main = { x: -0.5, bend: 0.1 };
const lanes = roster.length;
const positions = (y, time = 0) =>
  Array.from({ length: lanes }, (_, index) => laneX(index, lanes, y, time, field));

test('the lanes start as one line at the root', () => {
  assert.equal(laneOpen(field, field.rootY), 0);
  assert.deepEqual(positions(field.rootY, 7), Array(lanes).fill(field.center));
});

test('the lanes run parallel, in order and inside the bundle, once the fork ends', () => {
  assert.equal(laneOpen(field, field.forkEnd), 1);
  for (const time of [0, 3, 11]) {
    const xs = positions(4, time);
    const gap = field.spread / (lanes - 1);
    for (let index = 1; index < lanes; index++) assert.ok(xs[index] - xs[index - 1] > gap * 0.75);
    assert.ok(xs[0] > field.center - field.spread / 2 - 0.02);
    assert.ok(xs.at(-1) < field.center + field.spread / 2 + 0.02);
  }
});

test('a waiting lane keeps to itself, and a merged one meets main at its row', () => {
  const rowY = 6;
  for (const index of [0, 3, lanes - 1]) {
    const own = laneX(index, lanes, rowY, 2, field);
    const waiting = { rowY, merged: 0 };
    const merged = { rowY, merged: 1 };
    assert.equal(mergedLaneX(index, lanes, rowY, 2, field, waiting, main), own);
    assert.equal(mergedLaneX(index, lanes, rowY, 2, field, merged, main), main.x);
    // Above the bend a merged lane still runs on its own lane.
    const above = rowY - main.bend - 0.01;
    assert.equal(
      mergedLaneX(index, lanes, above, 2, field, merged, main),
      laneX(index, lanes, above, 2, field),
    );
  }
});

test('easing reaches its target and stops there', () => {
  let value = 0;
  for (let frame = 0; frame < 200; frame++) value = easeToward(value, 1, 0.09);
  assert.equal(value, 1);
});

test('every agent has one sample task in the review queue', () => {
  assert.equal(reviewTasks.length, roster.length);
  assert.equal(new Set(reviewTasks.map((task) => task.branch)).size, reviewTasks.length);
});

test('the last commit names each platform once', () => {
  const local = landingCommits('Windows, macOS and Linux').at(-1);
  assert.match(local.summary, /For Windows, macOS and Linux,/);
});

test('colors convert to the 0..1 components the shader reads', () => {
  assert.deepEqual(hexToRgb('#ff0000'), [1, 0, 0]);
  assert.throws(() => hexToRgb('red'));
});

test('scroll energy rises with scrolling and settles when it stops', () => {
  const stirred = scrollEnergy(0, 0.2);
  assert.ok(stirred > 0.9);
  let energy = stirred;
  for (let frame = 0; frame < 120; frame++) energy = scrollEnergy(energy, 0);
  assert.ok(energy < 0.01);
});
