import assert from 'node:assert/strict';
import test from 'node:test';
import {
  conversationTurns,
  isModern,
  isUnchanged,
  mergeTurns,
  pollDelay,
} from '@jackalope/contracts/remote';
import {
  elapsed,
  nearBottom,
  PULL_THRESHOLD,
  pullDistance,
  resetLabel,
  turnRuns,
  turnTime,
  usageRows,
} from '../src/timing.ts';

const now = new Date(2026, 10, 1, 12, 0, 0).getTime();
const at = (hours) => Math.floor((now + hours * 3_600_000) / 1000);

test('elapsed time grows from seconds to hours', () => {
  const started = (seconds) => new Date(now - seconds * 1000).toISOString();
  assert.equal(elapsed(started(42), now), '42s');
  assert.equal(elapsed(started(192), now), '3m 12s');
  assert.equal(elapsed(started(3840), now), '1h 04m');
  assert.equal(elapsed(started(-5), now), '0s');
  assert.equal(elapsed('not a time', now), '');
});

test('a thread follows only while its end is in view', () => {
  assert.equal(nearBottom({ scrollTop: 1200, clientHeight: 800, scrollHeight: 2000 }), true);
  assert.equal(nearBottom({ scrollTop: 1110, clientHeight: 800, scrollHeight: 2000 }), true);
  assert.equal(nearBottom({ scrollTop: 600, clientHeight: 800, scrollHeight: 2000 }), false);
});

test('a limit says when it resets, by day', () => {
  assert.match(resetLabel(at(3), now, 'en-US'), /^Resets at 3:00\sPM$/);
  assert.match(resetLabel(at(21), now, 'en-US'), /^Resets tomorrow at 9:00\sAM$/);
  assert.match(resetLabel(at(72), now, 'en-US'), /^Resets Nov 4 at 12:00\sPM$/);
  assert.equal(resetLabel(at(-1), now, 'en-US'), 'The limit has reset');
  assert.equal(resetLabel(null, now), '');
  assert.match(turnTime(new Date(now - 3_600_000).toISOString(), now, 'en-US'), /^11:00\sAM$/);
  assert.match(turnTime(new Date(now - 30 * 3_600_000).toISOString(), now, 'en-US'), /^Oct 31, /);
  assert.equal(turnTime('', now), '');
});

test('a pull resists and stops a little past where it refreshes', () => {
  assert.equal(pullDistance(-20), 0);
  assert.equal(pullDistance(100), 50);
  assert.ok(pullDistance(PULL_THRESHOLD * 2) >= PULL_THRESHOLD);
  assert.equal(pullDistance(5000), PULL_THRESHOLD * 1.5);
});

test('usage shows the fullest window of each agent, fullest agent first', () => {
  const rows = usageRows([
    {
      name: 'Claude Code',
      windows: [
        { name: 'Session', window: '5 hour window', usedPercent: 82.4, resetsAt: 10 },
        { name: 'Week', window: 'Weekly', usedPercent: 41 },
      ],
    },
    { name: 'Codex', windows: [{ name: 'Session', window: '', usedPercent: 140 }] },
    { name: 'Gemini', windows: [{ name: 'Day', window: 'Daily', usedPercent: null }] },
  ]);
  assert.deepEqual(rows, [
    { name: 'Codex', window: 'Session', used: 100, resetsAt: null },
    { name: 'Claude Code', window: '5 hour window', used: 82, resetsAt: 10 },
  ]);
});

test('a host is asked often only when it can say nothing changed', () => {
  assert.equal(isModern(null), false);
  assert.equal(isModern({}), false);
  assert.equal(isModern({ api: 2 }), true);
  assert.equal(pollDelay({ modern: false, working: true, watching: true }), 4000);
  const watching = pollDelay({ modern: true, working: true, watching: true });
  const working = pollDelay({ modern: true, working: true });
  const idle = pollDelay({ modern: true, working: false });
  assert.ok(watching < working && working < 4000 && idle > 4000);
  assert.equal(isUnchanged({ unchanged: true, revision: 'a' }), true);
  assert.equal(isUnchanged({ projects: [], tasks: [], sessions: [] }), false);
  assert.equal(isUnchanged(null), false);
});

test('an older host’s detail reads as one message and one reply', () => {
  const detail = {
    id: 'run',
    taskId: 'task',
    sessionId: null,
    projectId: 'p',
    projectName: 'Site',
    agent: 'codex',
    title: 'Fix the footer',
    status: 'review',
    result: 'Fixed.',
    error: null,
    startedAt: '2026-11-01T10:00:00Z',
    prompts: [],
    activity: [],
  };
  assert.deepEqual(
    conversationTurns(detail).map((turn) => [turn.id, turn.kind, turn.text]),
    [
      ['run:ask', 'you', 'Fix the footer'],
      ['run:reply', 'reply', 'Fixed.'],
    ],
  );
  assert.equal(conversationTurns({ ...detail, result: '' }).length, 1);
  const turns = [{ id: 'a', kind: 'note', text: 'Retried', at: '' }];
  assert.equal(conversationTurns({ ...detail, turns }), turns);
});

test('earlier pages stay in front of a refreshed newest page without repeats', () => {
  const turn = (id, text = id) => ({ id, kind: 'you', text, at: '' });
  const merged = mergeTurns(
    [turn('a'), turn('b'), turn('c', 'old')],
    [turn('c', 'new'), turn('d')],
  );
  assert.deepEqual(
    merged.map((item) => [item.id, item.text]),
    [
      ['a', 'a'],
      ['b', 'b'],
      ['c', 'new'],
      ['d', 'd'],
    ],
  );
});

test('turns from one sender within minutes read as one run', () => {
  const at = (minute) => `2026-11-01T10:${String(minute).padStart(2, '0')}:00Z`;
  const runs = turnRuns([
    { kind: 'you', at: at(0) },
    { kind: 'you', at: at(1) },
    { kind: 'reply', agent: 'claude', at: at(2) },
    { kind: 'note', at: at(3) },
    { kind: 'reply', agent: 'claude', at: at(4) },
    { kind: 'reply', agent: 'codex', at: at(5) },
    { kind: 'you', at: at(6) },
    { kind: 'you', at: at(30) },
    { kind: 'you', at: at(31), queued: true },
  ]);
  assert.deepEqual(
    runs.map((run) => `${run.first ? 'F' : '-'}${run.last ? 'L' : '-'}`),
    ['F-', '-L', 'FL', 'FL', 'FL', 'FL', 'FL', 'FL', 'FL'],
  );
  assert.deepEqual(turnRuns([]), []);
});
