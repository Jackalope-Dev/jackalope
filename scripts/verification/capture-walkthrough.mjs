import { mkdir, readFile, rm, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { chromium } from 'playwright-core';

// Walks the workspace page by page and menu by menu against fixtures and saves a screenshot
// of each, plus contact sheets for reviewing spacing, copy and flow in one pass. It asserts
// nothing and runs no agent: the browser preview has no native side, so pages that need it
// show their unavailable state. Needs the desktop preview (JACKALOPE_PREVIEW_URL).
//   node scripts/verification/capture-walkthrough.mjs [--theme dark] [--width 960]
const url = process.env.JACKALOPE_PREVIEW_URL ?? 'http://127.0.0.1:5192';
const option = (name, fallback) => {
  const index = process.argv.indexOf(`--${name}`);
  return index > 0 ? process.argv[index + 1] : fallback;
};
const theme = option('theme', 'light');
const width = Number(option('width', '1280'));
const height = width >= 1280 ? 840 : 640;
const output = `output/playwright/walkthrough/${theme}-${width}`;
await rm(output, { recursive: true, force: true });
await mkdir(output, { recursive: true });

// The full-shell fixture the core flows check uses, so both show the same workspace.
const source = await readFile('scripts/verification/verify-core-flows.mjs', 'utf8');
// Added to it here: bots, followed pull requests and work in more states, so the walk
// reaches the screens an empty workspace never shows.
const extras = `
import {useBotStore} from '/src/stores/botStore.ts';
import {usePullRequestStore} from '/src/stores/pullRequestStore.ts';
const ago=h=>new Date(Date.now()-h*3600000).toISOString();
const bot=(id,name,role,style,color,agent)=>({id,name,role,instructions:role,agent,model:null,projectId:'atlas',connectionIds:null,routineIds:[],wakes:[],collaborate:true,pinned:false,createdAt:ago(90),updatedAt:ago(90),appearance:{style,color}});
useBotStore.setState({bots:[bot('scout','Scout','Keeps dependencies healthy','cat','teal','codex'),bot('reviewer','Reviewer','Reads every change before you do','ghost','violet','codex'),bot('scribe','Scribe','Writes release notes from merged work','gem','amber','codex')],selectedId:'scout',seen:{},seenFloor:ago(1000)});
const more=(id,prompt,extra={})=>({...base,id,taskId:id,prompt,...extra});
useExecutionStore.setState(state=>({runs:[...state.runs,more('pr-failing','Speed up the dashboard query'),more('pr-checking','Tidy the settings page'),more('pr-ready','Fix the cart total'),more('running','Migrate the price table',{status:'running',endedAt:null}),more('question','Rename the billing module',{status:'running',endedAt:null,prompts:[{id:'q1',runId:'question',question:'Keep the old import path as an alias?',inputType:'text',options:[],status:'pending'}]})]}));
const pr=(taskId,phase,number,extra={})=>({taskId,runId:taskId,url:'https://github.com/example/atlas/pull/'+number,number,phase,failing:[],pending:0,checks:4,checkedAt:new Date(Date.now()+3600000).toISOString(),...extra});
usePullRequestStore.setState({tracked:{'pr-failing':pr('pr-failing','failing',11,{failing:['build']}),'pr-checking':pr('pr-checking','checking',12,{pending:2}),'pr-ready':pr('pr-ready','ready',13)}});
// Thirty-two conversations with real-length titles: most finished, a few to review or
// running, and one waiting on a choice, so the sidebar and Inbox show how they hold up.
const topics=['Investigate why the nightly export times out for large tenants','Add keyboard shortcuts to the invoice table','Rewrite the onboarding checklist copy','Fix the flaky checkout test','Upgrade the charting library and adjust the dashboard tooltips','Trim the bundle','Plan the move from REST to typed endpoints for the billing service','Polish dark mode on the settings pages'];
const convo=i=>{const id='c'+i;const state=i<3?'review':i<5?'working':i<6?'question':'closed';const orbit=i%4===3;
 const run=state==='closed'?null:more('run-'+id,topics[i%topics.length],{liveSessionId:id,projectId:orbit?'orbit':'atlas',projectName:orbit?'Orbit':'Atlas',status:state==='review'?'review':'running',endedAt:state==='review'?ago(i+1):null,prompts:state==='question'?[{id:'q-'+id,runId:'run-'+id,question:'Which rollout should the export fix use?',inputType:'choice',options:['Ship behind a flag','Ship to everyone','Hold for the next release'],recommended:'Ship behind a flag',rationale:'The fix changes how large exports are split.',allowOther:true,createdAt:ago(1),status:'pending'}]:[]});
 return {run,session:{id,title:topics[i%topics.length]+(i>=topics.length?' ('+(Math.floor(i/topics.length)+1)+')':''),request:{projectId:orbit?'orbit':'atlas',projectName:orbit?'Orbit':'Atlas'},createdAt:ago(i*5+2),updatedAt:ago(i*5+1),paused:false,closed:state==='closed',pinned:false,messages:[],batches:run?[{runId:run.id}]:[],draft:{text:'',revision:0},error:null}};};
const convos=Array.from({length:32},(_,i)=>convo(i));
useLiveSessionStore.setState(state=>({sessions:[...state.sessions,...convos.map(entry=>entry.session)]}));
useExecutionStore.setState(state=>({runs:[...state.runs,...convos.flatMap(entry=>entry.run?[entry.run]:[])]}));
`;
const fixture = source
  .slice(source.indexOf('const fixture = `') + 17, source.indexOf('`;\nasync function applyTheme'))
  .replace("f.theme('dark');", `f.theme('${theme}');`)
  .replace('const mode=new URLSearchParams', `${extras}const mode=new URLSearchParams`);

const browser = await chromium.launch({
  channel: process.env.UI_BROWSER_CHANNEL ?? (process.platform === 'win32' ? 'msedge' : 'chrome'),
  headless: true,
});
const shots = [];
const skipped = [];
try {
  const page = await browser.newPage({ viewport: { width, height } });
  page.setDefaultTimeout(6000);
  await page.addInitScript(() => localStorage.setItem('jackalope.welcome.seen', '1'));
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.route('**/src/main.tsx*', (route) =>
    route.fulfill({ contentType: 'application/javascript', body: fixture }),
  );
  await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 120000 });
  await page.locator('.work-header-switch').waitFor({ timeout: 60000 });

  const slug = (text) =>
    text
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, '-')
      .replace(/^-|-$/g, '')
      .slice(0, 40);
  const shot = async (name) => {
    await page.evaluate(() => document.fonts.ready);
    await page.waitForTimeout(350);
    const file = `${String(shots.length + 1).padStart(2, '0')}-${name}.png`;
    await page.screenshot({ path: path.join(output, file) });
    shots.push(file);
  };
  /** Runs one step; a step that cannot be reached is listed rather than stopping the walk. */
  const step = async (name, action) => {
    try {
      await action();
      await shot(name);
    } catch (error) {
      skipped.push(`${name}: ${String(error.message).split('\n')[0]}`);
    }
  };
  const dismiss = async () => {
    await page.keyboard.press('Escape');
    await page.waitForTimeout(150);
  };
  const button = (name) => page.getByRole('button', { name, exact: true }).first();
  const sidebar = page.getByRole('navigation', { name: 'Workspace', exact: true });
  const main = page.locator('#workspace-main, main').first();

  // Work: home leads with the composer; the list, its menus and the board open on request.
  await step('work-home', async () => {});
  await step('work-list', () => page.getByRole('button', { name: /^All work/ }).click());
  await step('work-project-switcher', () => page.locator('.work-header-switch').click());
  await dismiss();
  await step('work-status-filter', () =>
    page.getByRole('combobox', { name: 'Filter tasks by status' }).click(),
  );
  await dismiss();
  await step('work-actions-menu', () => button('Work actions').click());
  await dismiss();
  await step('work-board', () => button('Board').click());
  await button('List')
    .click()
    .catch(() => {});
  await step('work-composer', () => button('New work').click());
  await step('work-composer-agent', () =>
    page
      .locator('.live-start-composer')
      .getByRole('button', { name: /Automatic/ })
      .click(),
  );
  await dismiss();
  await step('work-composer-options', () =>
    page.locator('.live-start-composer').getByRole('button', { name: 'Options' }).click(),
  );
  await dismiss();
  await dismiss();
  // An open task and its tabs.
  // Opened from the keyboard: the list may still be settling, and a pointer click aimed at
  // a row's old position would open its neighbour.
  await step('task', async () => {
    await page.locator('.work-sidebar-item', { hasText: 'Speed up the dashboard' }).click();
    await main.getByRole('tab', { name: 'Result', exact: true }).waitFor();
  });
  // The headline action leads to the pull request when one is followed.
  await step('task-pull-request', () => button('Fix checks').click());
  await step('task-review', () => main.getByRole('tab', { name: 'Review' }).first().click());
  await step('task-terminal', () => button('Terminal').click());
  await button('Close terminal').click();
  await step('task-activity', async () => {
    await main.getByRole('tab', { name: 'Result', exact: true }).click();
    await button('See what the agent did').click();
  });
  await step('task-question', () =>
    page.locator('.work-sidebar-item', { hasText: 'Rename the billing' }).click(),
  );
  await step('inbox', () => sidebar.getByRole('button', { name: 'Inbox', exact: true }).click());
  // The sidebar's queue opens work beside it; the page leads with the next call.
  await step('inbox-queue-open', () => page.locator('.queue-row').nth(2).click());
  await step('sidebar-more', async () => {
    await sidebar.getByRole('button', { name: 'Projects', exact: true }).click();
    await page.locator('.work-sidebar-more').first().click();
  });
  // The pointer leaves the row: its counts by status give way to the row's actions on hover.
  await step('sidebar-collapsed', async () => {
    await page.getByRole('button', { name: 'Collapse Atlas', exact: true }).click();
    await page.mouse.move(Math.round(width * 0.7), 400);
  });
  await page.getByRole('button', { name: 'Expand Atlas', exact: true }).click();
  // Jumps to the next work waiting on the person.
  await step('next-needs-you', () => page.keyboard.press('Control+Shift+U'));
  await step('help-menu', () => button('Help and community').click());
  await dismiss();
  await step('command-search', () => page.keyboard.press('ControlOrMeta+k'));
  await dismiss();
  await step('keyboard-shortcuts', () => page.keyboard.press('?'));
  await dismiss();

  // A project's own pages.
  await step('project-menu', () =>
    page
      .getByRole('button', { name: /Atlas options|Options for Atlas/ })
      .first()
      .click(),
  );
  await step('project-overview', () =>
    page.getByRole('menuitem', { name: 'Open project', exact: true }).click(),
  );
  const tabs = async (prefix) => {
    const track = main.locator('.ui-segmented, [class*="segmented"]').first();
    const names = (
      await track
        .getByRole('button')
        .allInnerTexts()
        .catch(() => [])
    )
      .map((text) => text.split('\n')[0].trim())
      .filter(Boolean);
    for (const name of names.slice(1))
      await step(`${prefix}-${slug(name)}`, () =>
        track.getByRole('button', { name, exact: true }).first().click(),
      );
  };
  await tabs('project');

  // Bots.
  await step('bots-overview', async () => {
    await button('Agents').click();
    await main.getByRole('button', { name: 'Bots', exact: true }).first().click();
  });
  await step('bots-options', () => button('Bot options').click());
  await dismiss();
  await step('bots-new-bot', () => button('New bot').click());
  await dismiss();
  await step('bots-project', () => page.locator('.bots-project').first().click());
  await step('bots-project-options', () => button('Bot options').click());
  await step('bots-share', () =>
    page.getByRole('menuitem', { name: 'Share these bots…', exact: true }).click(),
  );
  await dismiss();
  await step('bots-row-menu', () =>
    page.locator('.bots-roster-item').nth(1).click({ button: 'right' }),
  );
  await dismiss();

  // Agents and its sub-pages.
  await step('agents', () => button('Agents').click());
  await step('agents-add', () => button('Add agent').click());
  await dismiss();
  await tabs('agents');
  // Pages that share a tab are linked by a row under the heading.
  const sectionPage = (label, name) =>
    main.getByRole('navigation', { name: label }).getByRole('button', { name, exact: true });
  await step('agents-tools-apps', async () => {
    await main.getByRole('button', { name: 'Tools', exact: true }).first().click();
    await sectionPage('Tools pages', 'Apps').click();
  });
  await step('agents-usage-routing', async () => {
    await main.getByRole('button', { name: 'Usage', exact: true }).first().click();
    await sectionPage('Usage pages', 'Routing').click();
  });
  // Plugins: the preview shows sample plugins, so every view has content.
  await step('plugins-installed', async () => {
    await main.getByRole('button', { name: 'Tools', exact: true }).first().click();
    await sectionPage('Tools pages', 'Plugins').click();
  });
  await step('skills', () => sectionPage('Tools pages', 'Skills').click());
  await sectionPage('Tools pages', 'Plugins').click();
  const pluginView = (name) =>
    page.locator('.plugins-tabs').getByRole('button', { name, exact: false }).first();
  await step('plugins-browse', () => pluginView('Browse').click());
  await step('plugins-consent', () =>
    page
      .locator('.plugin-card', { hasText: 'format-on-save' })
      .getByRole('button', { name: 'Review update' })
      .click(),
  );
  await dismiss();
  await step('plugins-marketplaces', () => pluginView('Marketplaces').click());

  // Settings: every section in its list.
  await step('settings', () => button('Settings').click());
  const sections = await page.locator('.settings-sidebar button').allInnerTexts();
  for (const [index, label] of sections.entries()) {
    if (index === 0) continue;
    await step(`settings-${slug(label)}`, async () => {
      await page.locator('.settings-sidebar button').nth(index).click();
    });
  }

  // Status bar and title bar.
  await step('status-usage', () => button('Usage & quota').click());
  await step('status-devices', () => button('Devices').click());
  await step('status-branch', () =>
    page.locator('.branch-indicator, [class*="branch"]').first().click(),
  );
  await dismiss();
  await step('companion', () =>
    page.locator('.companion-inline button, .companion button').first().click(),
  );
  await dismiss();

  // Contact sheets: twelve screens to a page, for a first look before opening any one.
  const sheet = (files, index) => `<!doctype html><meta charset="utf-8">
<style>body{margin:0;padding:12px;background:#1b1b1f;font:12px system-ui;color:#ddd;display:grid;grid-template-columns:repeat(4,1fr);gap:10px}
figure{margin:0}img{width:100%;display:block;border-radius:4px}figcaption{padding:3px 0 0;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}</style>
${files.map((file) => `<figure><img src="${file}"><figcaption>${file}</figcaption></figure>`).join('\n')}
<!-- sheet ${index} -->`;
  for (let index = 0; index * 12 < shots.length; index += 1) {
    const html = path.resolve(output, `sheet-${index + 1}.html`);
    await writeFile(html, sheet(shots.slice(index * 12, index * 12 + 12), index + 1));
    const view = await browser.newPage({ viewport: { width: 1600, height: 900 } });
    await view.goto(`file:///${html.replaceAll('\\', '/')}`);
    await view.screenshot({ path: path.join(output, `sheet-${index + 1}.png`), fullPage: true });
    await view.close();
  }
  console.log(`${shots.length} screens in ${output}`);
  if (skipped.length) console.log(`Not reached:\n  ${skipped.join('\n  ')}`);
  if (errors.length) console.log(`Page errors:\n  ${[...new Set(errors)].join('\n  ')}`);
} finally {
  await browser.close();
}
