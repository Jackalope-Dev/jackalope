import { mkdir, rm } from 'node:fs/promises';
import path from 'node:path';
import { chromium } from 'playwright-core';

// Walks the phone companion screen by screen against fixture computers and saves a
// screenshot of each. It asserts nothing: the native layer (pairing, the camera, requests
// to a computer) is replaced by a stand-in, so this shows layout and flow only.
// The full walk runs on a 393 by 852 phone; a shorter walk then repeats on a narrow phone
// (320 wide), a short one, a tall one and at 120% text size, each under its own prefix.
// Needs the companion dev server (`pnpm --filter @jackalope/mobile dev`, port 5174).
//   node scripts/verification/capture-mobile.mjs [--theme light] [--empty] [--only narrow]
const url = process.env.JACKALOPE_MOBILE_URL ?? 'http://127.0.0.1:5174';
const flag = (name) => process.argv.includes(`--${name}`);
const option = (name, fallback) => {
  const index = process.argv.indexOf(`--${name}`);
  return index > 0 ? process.argv[index + 1] : fallback;
};
const theme = option('theme', 'dark');
const output = `output/playwright/mobile/${theme}${flag('empty') ? '-empty' : ''}`;
await rm(output, { recursive: true, force: true });
await mkdir(output, { recursive: true });

/** Runs in the page before the app: answers the companion's native commands from fixtures. */
function standIn(empty) {
  const ago = (minutes) => new Date(Date.now() - minutes * 60000).toISOString();
  const hosts = empty
    ? []
    : [
        // Paired from a relay code that also carried its direct address.
        { id: 'studio', origin: 'https://studio.example.ts.net', label: 'Studio PC', relay: true },
        { id: 'laptop', origin: 'https://laptop.example.ts.net', label: 'Laptop' },
      ];
  const ask = (id, runId, question, fields = {}) => ({
    id,
    runId,
    question,
    inputType: 'choice',
    options: [],
    status: 'pending',
    createdAt: ago(4),
    ...fields,
  });
  const prompt = ask('q1', 'rename', 'Keep the old import path as an alias?', {
    options: ['Remove it now', 'Keep an alias for one release'],
    recommended: 'Keep an alias for one release',
    rationale: 'Three packages outside this repository import the old path.',
  });
  // One of each shape a question can take, so every answer control shows on one screen.
  const shapes = [
    ask('s1', 'deploy', 'Run "pnpm db:migrate" against staging?', {
      options: ['Allow once', 'Deny'],
    }),
    ask('s2', 'deploy', 'Replace the staging environment file with the new one?', {
      inputType: 'confirmation',
    }),
    ask('s3', 'deploy', 'Which checks should block a deploy?', {
      inputType: 'multiChoice',
      options: ['Type check', 'Unit tests', 'End-to-end tests', 'Bundle size'],
      recommended: 'Unit tests',
    }),
    ask('s4', 'deploy', 'Connect the staging project to its host', {
      inputType: 'humanAction',
      humanAction: {
        kind: 'sign_in',
        instructions:
          '1. Open the dashboard\n2. Sign in with the team account\n3. Approve the Jackalope deploy key',
        url: 'https://example.com/dashboard',
      },
    }),
    ask('s5', 'deploy', 'What should the staging subdomain be called?', { inputType: 'text' }),
    ask('s6', 'deploy', 'Which region should staging run in?', {
      status: 'answered',
      answer: 'Frankfurt',
      answeredBy: {
        kind: 'agent',
        agent: 'Claude',
        answer: 'Frankfurt',
        rationale: '',
        confidence: 0.9,
      },
    }),
  ];
  const task = (id, title, status, extra = {}) => ({
    id,
    taskId: id,
    sessionId: null,
    projectId: 'atlas',
    projectName: 'Atlas',
    agent: 'codex',
    title,
    status,
    result: '',
    error: null,
    startedAt: ago(30),
    prompts: [],
    activity: [],
    ...extra,
  });
  const result = [
    'Exports now stream as CSV instead of building the file in memory.',
    '',
    '- `reports/export.ts` writes rows as they are read',
    '- Added a test for 50,000 rows',
    '',
    'The project check passes.',
  ].join('\n');
  const turn = (id, kind, text, minutes, extra = {}) => ({
    id,
    kind,
    text,
    at: ago(minutes),
    ...extra,
  });
  const reply = (id, text, minutes, extra = {}) =>
    turn(id, 'reply', text, minutes, { agent: 'claude', status: 'review', error: null, ...extra });
  // What a detail adds to its list row, per run.
  const details = {
    export: {
      endedAt: ago(2),
      olderTurns: 'export:ask',
      turns: [
        turn(
          'export:ask',
          'you',
          'Export reports as CSV\n\nThe download times out on large accounts.',
          42,
        ),
        reply(
          'export:reply',
          'The export builds the whole file in memory first. I can stream rows instead.',
          40,
        ),
        turn('m2', 'you', 'Yes, stream it. Keep the column order.', 20),
        reply('export2:reply', result, 2),
        reply(
          'export3:reply',
          [
            'The writer now looks like this:',
            '',
            '```ts',
            'for await (const row of rows) {',
            // biome-ignore lint/suspicious/noTemplateCurlyInString: source text inside a fixture reply
            '  out.write(`${toCsv(row)}\\n`); // one row at a time, so memory stays flat however large the account is',
            '}',
            '```',
            '',
            '| Rows | Before | After |',
            '| --- | --- | --- |',
            '| 50,000 | 41 s, 1.9 GB | 6 s, 80 MB |',
          ].join('\n'),
          2,
        ),
        turn('m3', 'you', 'Also add a header row.', 1, { queued: true }),
      ],
    },
    migrate: {
      streaming:
        'The price table has two readers that still expect cents as integers. I am updating the ledger reader first, then the invoice preview, and will run both suites again before touching the migration itself.',
      turns: [turn('migrate:ask', 'you', 'Migrate the price table', 3)],
    },
    search: {
      endedAt: ago(110),
      turns: [
        turn('search:ask', 'you', 'Make search easier with a keyboard', 120),
        reply('search:reply', '', 110, {
          agent: 'codex',
          status: 'failed',
          error: 'The agent stopped: usage limit reached.',
        }),
      ],
    },
    deploy: { turns: [turn('deploy:ask', 'you', 'Set up the staging deploy', 9)] },
    rename: { turns: [turn('rename:ask', 'you', 'Rename the billing module', 6)] },
  };
  const earlier = [
    turn('e1', 'you', 'Why is the reports export slow?', 300),
    reply(
      'e1:reply',
      'Most of the time goes to building one large string before anything is written.',
      298,
    ),
    turn('e2', 'note', 'Retried', 200),
  ];
  const agents = [
    { id: 'codex', name: 'Codex', ready: true, models: true },
    { id: 'claude', name: 'Claude Code', ready: true, models: true },
    { id: 'gemini', name: 'Gemini', ready: false, models: false },
  ];
  const snapshots = {
    studio: {
      api: 2,
      revision: 'studio.1',
      agents,
      projects: [
        { id: 'atlas', name: 'Atlas', icon: 'rocket', agent: 'codex' },
        { id: 'orbit', name: 'Orbit', icon: 'website', agent: 'claude' },
      ],
      tasks: [
        task('rename', 'Rename the billing module', 'running', {
          prompts: [prompt],
          startedAt: ago(6),
        }),
        task('deploy', 'Set up the staging deploy', 'running', {
          prompts: shapes,
          agent: 'claude',
          startedAt: ago(9),
        }),
        task('export', 'Export reports as CSV', 'review', {
          result,
          changes: { files: 3, added: 9, removed: 2 },
          agent: 'claude',
          startedAt: ago(42),
        }),
        task('migrate', 'Migrate the price table', 'running', {
          activity: [
            'Read the price table schema',
            'Updated the ledger reader',
            'Updated the invoice preview',
            'Running the migration tests',
          ],
          startedAt: ago(3),
        }),
        task('cart', 'Fix the cart total', 'reviewed', { result: 'Fixed.', startedAt: ago(600) }),
        ...[
          'Add an empty state to the invoices list',
          'Speed up the nightly report job',
          'Explain how the ledger rounds half cents and where that is tested',
          'Tidy the onboarding copy',
          'Upgrade the date library',
          'Cache the exchange rates',
          'Fix the flaky checkout test',
          'Document the export format',
        ].map((title, index) =>
          task(`done${index}`, title, index === 6 ? 'stopped' : 'reviewed', {
            result: 'Done.',
            agent: index % 2 ? 'claude' : 'codex',
            projectId: index % 3 ? 'atlas' : 'orbit',
            projectName: index % 3 ? 'Atlas' : 'Orbit',
            startedAt: ago(900 + index * 700),
          }),
        ),
        task('stale', 'Choose a queue for the webhook retries', 'review', {
          result: 'Two options are written up.',
          // The host counted nothing, so this result offers no review.
          changes: { files: 0, added: 0, removed: 0 },
          agent: 'claude',
          startedAt: ago(60 * 24 * 9),
        }),
        task('search', 'Make search easier with a keyboard', 'failed', {
          error: 'The agent stopped: usage limit reached.',
          limit: { resetsAt: Math.floor(Date.now() / 1000) + 3 * 3600 },
          projectId: 'orbit',
          projectName: 'Orbit',
          startedAt: ago(120),
        }),
      ],
      sessions: [],
    },
    laptop: {
      // No api: an older host, which gets the original requests and none of the new controls.
      projects: [{ id: 'notes', name: 'Field notes' }],
      tasks: [
        task('draft', 'Draft the release notes', 'running', {
          projectId: 'notes',
          projectName: 'Field notes',
          agent: 'gemini',
          activity: ['Reading merged pull requests'],
          startedAt: ago(1),
        }),
      ],
      sessions: [],
    },
  };
  const usage = [
    {
      agent: 'claude',
      name: 'Claude Code',
      status: 'ok',
      windows: [
        {
          name: 'Session',
          window: '5 hour window',
          usedPercent: 82,
          resetsAt: Math.floor(Date.now() / 1000) + 5400,
        },
        {
          name: 'Week',
          window: 'Weekly',
          usedPercent: 41,
          resetsAt: Math.floor(Date.now() / 1000) + 4 * 86400,
        },
      ],
    },
    {
      agent: 'codex',
      name: 'Codex',
      status: 'limited',
      windows: [
        {
          name: 'Session',
          window: '5 hour window',
          usedPercent: 100,
          resetsAt: Math.floor(Date.now() / 1000) + 3 * 3600,
        },
      ],
    },
  ];
  const diff = [
    'diff --git a/reports/export.ts b/reports/export.ts',
    '--- a/reports/export.ts',
    '+++ b/reports/export.ts',
    '@@ -10,5 +10,6 @@ export async function exportReports(out: Writable) {',
    '   const rows = await readRows();',
    '-  const file = rows.map(toCsv).join("\\n");',
    '-  out.write(file);',
    '+  for await (const row of rows) {',
    // biome-ignore lint/suspicious/noTemplateCurlyInString: source text inside a fixture diff
    '+    out.write(`${toCsv(row)}\\n`); // one row at a time, so memory stays flat however large the account is',
    '+  }',
    '   out.end();',
    ' }',
    'diff --git a/packages/reports/src/__tests__/export-large-accounts.test.ts b/packages/reports/src/__tests__/export-large-accounts.test.ts',
    'new file mode 100644',
    '--- /dev/null',
    '+++ b/packages/reports/src/__tests__/export-large-accounts.test.ts',
    '@@ -0,0 +1,6 @@',
    '+import { exportReports } from "../export";',
    '+',
    '+test("streams 50,000 rows", async () => {',
    '+  const out = collect();',
    '+  await exportReports(out);',
    '+});',
    '',
  ].join('\n');
  const files = [
    'reports/export.ts',
    'packages/reports/src/__tests__/export-large-accounts.test.ts',
    'docs/exports.png',
  ];
  // Requests the app sent, so a capture can show what an older host was (not) asked.
  window.__requests = [];
  // Computers a capture has switched off; they fail the way an unreachable one does.
  window.__offline = new Set();
  const answer = (host, action) => {
    const snapshot = snapshots[host];
    if (!snapshot) throw new Error('That computer is not paired.');
    if (window.__offline.has(host))
      throw new Error(
        'The host is unreachable. Work continues there; reconnect to check whether your last action completed.',
      );
    window.__requests.push({ host, ...action, data: action.data ? '…' : undefined });
    if (
      !snapshot.api &&
      Object.keys(action).some((key) =>
        ['since', 'agent', 'model', 'attachments', 'before'].includes(key),
      )
    )
      throw new Error('An older computer was sent a field it refuses.');
    switch (action.action) {
      case 'snapshot':
        return snapshot.api && action.since === snapshot.revision
          ? { unchanged: true, revision: snapshot.revision }
          : snapshot;
      case 'detail': {
        const run = snapshot.tasks.find((item) => item.id === action.runId);
        if (!run) return null;
        if (!snapshot.api) return run;
        const revision = `${snapshot.revision}:${run.id}`;
        return action.since === revision
          ? { unchanged: true, revision }
          : { ...run, revision, olderTurns: null, ...details[run.id] };
      }
      case 'turns':
        return { turns: earlier, olderTurns: null };
      case 'review':
        return { files, diff, note: '' };
      case 'mergePrepare':
        return {
          planId: 'plan-1',
          targetBranch: 'main',
          files,
          conflicts: [],
          commitMessage: 'Stream report exports as CSV',
          cleanup: true,
          pausedHere: false,
        };
      case 'mergeApply':
        return { merged: true, targetBranch: 'main', files: files.length, cleanupErrors: [] };
      case 'pullRequest':
        return { url: 'https://example.com/atlas/pull/128' };
      case 'models':
        return {
          models: [
            { id: 'fast', name: 'Fast', isDefault: true },
            { id: 'thorough', name: 'Thorough', isDefault: false },
          ],
        };
      case 'usage':
        return { usage };
      case 'attach':
        return { attachment: '0b9f6a52-6d0c-4d6e-9d0a-3f1f1c2a7b10.jpg' };
      default:
        return {};
    }
  };
  window.__TAURI_INTERNALS__ = {
    transformCallback: () => 0,
    invoke: async (command, args) => {
      if (command === 'companion_hosts') return hosts;
      if (command === 'companion_request') return answer(args.host, args.action);
      if (command === 'companion_forget') {
        const index = hosts.findIndex((host) => host.id === args.host);
        if (index >= 0) hosts.splice(index, 1);
        return null;
      }
      if (command === 'companion_pair') {
        const host = hosts[0] ?? { id: 'studio', origin: '', label: 'Studio PC' };
        // A relay offer pairs through the relay and comes back with the code to compare.
        if (!/(?:^|[#&?])p=/.test(args.link)) return host;
        const paired = { ...host, origin: '', relay: true };
        if (!hosts.length) hosts.push(paired);
        return { ...paired, verification: '943266' };
      }
      return null;
    },
  };
}

const browser = await chromium.launch({
  channel: process.env.UI_BROWSER_CHANNEL ?? (process.platform === 'win32' ? 'msedge' : 'chrome'),
  headless: true,
});
const shots = [];
const skipped = [];
const relayLink = `jackalope://pair#p=${'A'.repeat(40)}`;

/**
 * One walk through the app at a viewport and text size. `prefix` names its files; the
 * full walk visits every state, a short one the screens whose layout depends on size.
 */
async function walk({ prefix = '', viewport, fontScale = 1, short = false }) {
  const context = await browser.newContext({
    viewport,
    deviceScaleFactor: 2,
    hasTouch: true,
    isMobile: true,
    colorScheme: theme === 'light' ? 'light' : 'dark',
    reducedMotion: 'reduce',
    permissions: ['clipboard-read', 'clipboard-write'],
  });
  const page = await context.newPage();
  page.setDefaultTimeout(6000);
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.addInitScript(standIn, flag('empty'));
  if (fontScale !== 1)
    await page.addInitScript((scale) => {
      document.addEventListener('DOMContentLoaded', () => {
        document.documentElement.style.fontSize = `${scale * 100}%`;
      });
    }, fontScale);
  await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 120000 });
  await page.locator('.mobile-screen').waitFor({ timeout: 60000 });
  await page.waitForTimeout(800);

  let count = 0;
  const shot = async (name, options = {}) => {
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(400);
    count += 1;
    const file = `${prefix}${String(count).padStart(2, '0')}-${name}.png`;
    await page.screenshot({ path: path.join(output, file), ...options });
    shots.push(file);
    // A page wider than its viewport means something pushed the layout sideways.
    const wide = await page.evaluate(
      () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
    );
    if (wide > 1) skipped.push(`${file}: the page scrolls sideways by ${wide}px`);
  };
  const step = async (name, action, options) => {
    try {
      await action();
      await shot(name, options);
    } catch (error) {
      skipped.push(`${prefix}${name}: ${String(error.message).split('\n')[0]}`);
    }
  };
  const back = () => page.getByRole('button', { name: 'Back' }).first().click();
  const open = (title) => page.getByText(title).first().click();
  const button = (name) => page.getByRole('button', { name }).first();
  const full = { fullPage: true };

  if (flag('empty')) {
    await shot('pairing');
    await step('pairing-paste-other', async () => {
      await page.evaluate(() => navigator.clipboard.writeText('not a pairing link'));
      await button('Paste pairing link').click();
    });
    await step('pairing-relay-link', () => page.getByLabel("Computer's address").fill(relayLink));
    await step('pairing-verify', () =>
      page.getByRole('button', { name: 'Connect', exact: true }).click(),
    );
    if (!short) {
      await step('pairing-mismatch', () => button('They don’t match').click());
      await step('pairing-paste-link', async () => {
        await page.evaluate((link) => navigator.clipboard.writeText(link), relayLink);
        await button('Paste pairing link').click();
      });
    }
    await step('pairing-verified', () => button('They match').click());
  } else if (short) {
    await shot('work');
    await shot('work-full', full);
    await step('question', () => open('Rename the billing module'));
    await step('question-held', () => button(/Keep an alias/).click());
    await step('question-back', async () => {
      await button('Undo').click();
      await back();
    });
    await step('question-shapes', () => open('Set up the staging deploy'), full);
    await back();
    await step('conversation', () => open('Export reports as CSV'));
    await step('conversation-typing', () =>
      page
        .getByRole('textbox', { name: 'Reply' })
        .fill(
          'The header row is missing in this export.\nPlease add one, keep the column order,\nand say which test covers it.',
        ),
    );
    await step('review', () => button(/^Review (changes|and merge)$/).click());
    await step('review-open', () => button('Expand all').click(), full);
    await step('merge-confirm', () => button('Merge').click());
    await page.keyboard.press('Escape');
    await back();
    await back();
    await step('working', () => open('Migrate the price table'));
    await step('working-steps', () => page.locator('.mobile-strip-main').click());
    await back();
    await step('failed', () => open('Make search easier with a keyboard'));
    await back();
    await step('new-work', () => button('New work').click());
    await back();
    await step('offline', async () => {
      await page.evaluate(() => {
        window.__offline.add('laptop');
        document.dispatchEvent(new Event('visibilitychange'));
      });
      await page.locator('.mobile-offline').waitFor();
    });
    await step('computers', () => button('Manage computers').click());
    await step('pair-another', () => button(/Pair/).click());
  } else {
    await shot('work');
    await shot('work-full', full);
    await step('work-scrolled', () => page.evaluate(() => window.scrollTo(0, 420)));
    await step(
      'work-project-unfolded',
      async () => {
        await button(/^Show \d+ more$/).click();
        await page.evaluate(() => window.scrollTo(0, 0));
      },
      full,
    );
    const touch = (type, y) =>
      page.evaluate(
        ([kind, clientY]) =>
          window.dispatchEvent(
            new TouchEvent(kind, {
              touches:
                kind === 'touchend'
                  ? []
                  : [new Touch({ identifier: 1, target: document.body, clientY })],
            }),
          ),
        [type, y],
      );
    await step('pull-to-refresh', async () => {
      await touch('touchstart', 80);
      await touch('touchmove', 300);
    });
    await touch('touchend', 300);
    await page.waitForTimeout(700);
    await step('settings', () => button('Settings').click());
    await step('settings-closed', () => button('Done').click());

    await step('question', () => open('Rename the billing module'));
    await step('question-held', () => button(/Keep an alias/).click());
    await step('question-undone', () => button('Undo').click());
    await step('question-sent', async () => {
      await button(/Keep an alias/).click();
      await page.locator('.mobile-question[data-answered]').waitFor({ timeout: 8000 });
    });
    await step('question-back', back);
    await step('question-shapes', () => open('Set up the staging deploy'), full);
    await step('question-shapes-back', back);

    await step('conversation', () => open('Export reports as CSV'));
    await step(
      'conversation-earlier',
      async () => {
        await page.evaluate(() => window.scrollTo(0, 0));
        await button('Load earlier messages').click();
      },
      full,
    );
    await step('attach-photo', async () => {
      await page.locator('input[type=file]').setInputFiles({
        name: 'screenshot.png',
        mimeType: 'image/png',
        buffer: Buffer.from(
          'iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==',
          'base64',
        ),
      });
      await page
        .getByRole('textbox', { name: 'Reply' })
        .fill('The header row is missing in this export.');
      await page.locator('.mobile-photo').waitFor();
    });
    await step('composer-grown', () =>
      page
        .getByRole('textbox', { name: 'Reply' })
        .fill(
          Array.from({ length: 12 }, (_, line) => `Line ${line + 1} of a long reply.`).join('\n'),
        ),
    );
    await step('review', () => button(/^Review (changes|and merge)$/).click());
    await step('review-file-open', () => page.locator('.mobile-diff-head').first().click());
    await step('review-all-open', () => button('Expand all').click(), full);
    await step('merge-confirm', () => button('Merge').click());
    await step('merge-done', () => button(/^Merge into/).click());
    await step('merge-closed', () => button('Done').click());
    await step('review-again', () => button(/^Review (changes|and merge)$/).click());
    await step('pull-request-confirm', () => button('Pull request').click());
    await step('pull-request-opened', () => button('Create pull request').click());
    await step('review-back', async () => {
      await button('Done').click();
      await back();
      await back();
    });

    await step('working', () => open('Migrate the price table'));
    await step('working-steps', () => page.locator('.mobile-strip-main').click());
    await step('working-back', back);
    await step('failed', () => open('Make search easier with a keyboard'));
    await step('failed-options', () => button('Options').click());
    await page.keyboard.press('Escape');
    await step('failed-back', back);

    // A project's own button starts work with that project already chosen.
    await step('new-work-in-project', () => button('New work in Orbit').click());
    await back();
    await step('new-work', () => button('New work').click());
    await step('new-work-agent', async () => {
      await page.getByRole('combobox', { name: 'Agent' }).click();
      await page.getByRole('option', { name: 'Claude Code' }).click();
      await page.getByRole('combobox', { name: 'Model' }).waitFor();
      await page
        .getByRole('textbox')
        .fill('Add a header row to the CSV export and keep the column order.');
    });
    await step('new-work-back', back);
    await step('one-computer', () => button(/^Laptop/).click());
    await step('older-host', () => open('Draft the release notes'));
    await step('older-host-offline', async () => {
      await page.evaluate(() => window.__offline.add('laptop'));
      await page.locator('.mobile-dock .inline-notice').waitFor({ timeout: 9000 });
    });
    await step('older-host-back', back);
    await step('offline', async () => {
      await button('All').click();
      await page.locator('.mobile-offline').waitFor({ timeout: 9000 });
    });
    await step('computers', () => button('Manage computers').click());
    await step('computer-remove', () => button(/^Remove Laptop/).click());
    await page.keyboard.press('Escape');
    await step('pair-another', () => button(/Pair/).click());
    const refused = await page.evaluate(
      () =>
        window.__requests.filter(
          (item) =>
            item.host === 'laptop' &&
            Object.keys(item).some((key) =>
              ['since', 'before', 'agent', 'model', 'attachments'].includes(key),
            ),
        ).length,
    );
    process.stdout.write(`Requests to the older host carrying new fields: ${refused}\n`);
  }
  if (errors.length) skipped.push(...errors.map((message) => `${prefix}page error: ${message}`));
  await context.close();
}

const walks = [
  { viewport: { width: 393, height: 852 } },
  { prefix: 'narrow-', viewport: { width: 320, height: 568 }, short: true },
  { prefix: 'short-', viewport: { width: 393, height: 520 }, short: true },
  { prefix: 'tall-', viewport: { width: 430, height: 932 }, short: true },
  { prefix: 'large-text-', viewport: { width: 393, height: 852 }, fontScale: 1.2, short: true },
];
const only = option('only', '');
try {
  for (const each of walks) if (!only || (each.prefix ?? 'full-') === `${only}-`) await walk(each);
} finally {
  await browser.close();
}
process.stdout.write(`${shots.length} screens in ${output}\n`);
if (skipped.length)
  process.stdout.write(`Not reached:\n${skipped.map((line) => `  ${line}`).join('\n')}\n`);
