import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
import { chromium } from 'playwright-core';

const url = process.env.JACKALOPE_PREVIEW_URL ?? 'http://127.0.0.1:5188';
const output = 'output/playwright/core-flows';
await mkdir(output, { recursive: true });
const fixture = `
import React from '/node_modules/.vite/deps/react.js';
import ReactDOM from '/node_modules/.vite/deps/react-dom_client.js';
import {Shell} from '/src/components/layout/Shell.tsx';
import {TaskPreview} from '/src/components/tasks/TaskPreview.tsx';
import {TaskDelivery} from '/src/components/tasks/TaskDelivery.tsx';
import {useExecutionStore} from '/src/stores/executionStore.ts';
import {useProjectStore} from '/src/stores/projectStore.ts';
import {useLiveSessionStore} from '/src/stores/liveSessionStore.ts';
import {useWorkViewStore} from '/src/stores/workViewStore.ts';
import {useReferralStore} from '/src/stores/referralStore.ts';
import {useAccountStore} from '/src/stores/accountStore.ts';
import {useCompanionStore} from '/src/stores/companionStore.ts';
import {applyThemeTokens,DEFAULT_THEME} from '/node_modules/@jackalope/brand/src/theme.ts';
import '/src/index.css';
import '/src/components/tasks/task-workspace.css';
import '/src/components/tasks/task-detail.css';
const base={id:'sample',taskId:'sample',projectId:'atlas',projectName:'Atlas',projectPath:'C:/Projects/atlas',workspace:'C:/Projects/atlas-task',branch:'task/search',targetBranch:'main',baseHead:'abc',agent:'codex',account:'Personal',model:'Example model',prompt:'Make search easier with a keyboard',status:'review',startedAt:'2026-09-11T12:00:00Z',endedAt:'2026-09-11T12:02:00Z',sessionId:'session',result:'Search supports arrow keys.',activity:[],diagnostics:[],error:null,persistenceError:null,exitCode:0,usage:{input:0,output:0,cacheRead:0,cacheWrite:0,reported:false,estimatedCostUsd:null}};
useProjectStore.setState({projects:[{id:'atlas',name:'Atlas',path:base.projectPath,gitBranch:'main',worktrees:[],agentProvider:'codex'},{id:'orbit',name:'Orbit',path:'C:/Projects/orbit',gitBranch:'main',worktrees:[],agentProvider:'codex'}],activeProjectId:'atlas'});
useExecutionStore.setState({runs:[base,{...base,id:'blocked',taskId:'blocked',prompt:'Export reports as CSV',status:'review',verificationError:'Project check failed'},{...base,id:'orbit-task',taskId:'orbit-task',projectId:'orbit',projectName:'Orbit',prompt:'Improve billing'}],runners:[{id:'codex',name:'Codex',available:true,signedIn:true,version:'Fixture',path:'fixture'}],selectedId:null,drafts:{},loading:false,error:null,refresh:async()=>{},discover:async()=>{},start:async()=>{throw new Error('Fixture execution disabled')}});
useLiveSessionStore.setState({sessions:[{id:'live',title:'Live keyboard exploration',request:{projectId:'atlas',projectName:'Atlas'},createdAt:base.startedAt,updatedAt:base.startedAt,paused:true,closed:false,pinned:false,messages:[],batches:[],draft:{text:'',revision:0},error:null}],runs:[],loading:false,refresh:async()=>{}});
const f=window.coreFixture={calls:[],preview:null,feedback:'',handoff:'',theme:appearance=>applyThemeTokens({...DEFAULT_THEME,isDark:appearance==='dark'}),view:()=>useWorkViewStore.getState(),preferences:()=>useProjectStore.getState().projects[0].preferences};
f.theme('dark');
const referrals={limit:5,remaining:3,accepted:2,downloaded:1,connected:1,shareUrl:'https://example.test/invite',invites:[]};
useReferralStore.setState({referrals,load:async()=>{}});
f.passes=remaining=>{useAccountStore.setState({status:{state:'connected',email:'person@example.test',userCode:null,expiresAt:null},load:async()=>useAccountStore.getState().status});useReferralStore.setState({referrals:remaining===null?null:{...referrals,remaining}});};
f.notices=count=>useCompanionStore.setState({readIds:[],sources:{fixture:Array.from({length:count},(_,index)=>({id:'notice-'+index,title:'Review fixture result',detail:'Fixture only',kind:'attention'}))}});
const mode=new URLSearchParams(location.search).get('mode');
if(mode) window.__TAURI_INTERNALS__={invoke:async(command,args={})=>{
 f.calls.push({...args,command});
 if(command==='task_preview_status')return structuredClone(f.preview);
 if(command==='project_readiness')return {previewCommand:'pnpm run dev -- --port {port} --host 127.0.0.1'};
 if(command==='task_preview_start')return f.preview={running:true,ready:false,port:61234,command:args.command,output:'Starting fixture',exitCode:null};
 if(command==='task_preview_stop'){f.preview=null;return;}
 if(command==='task_preview_inspect')return {screenshot:{id:'capture',name:'Preview fixture',timestamp:'2026-09-11T12:03:00Z',filePath:'C:/fixture/preview.png',url:'http://127.0.0.1:61234/',width:390,height:640},snapshot:'button Save changes [ref=save]',errors:''};
 if(command==='task_screenshot')return Array.from(atob('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mP8/x8AAwMCAO+j2WQAAAAASUVORK5CYII='),c=>c.charCodeAt(0));
 if(command==='task_preview_inspect_cancel')return;
 if(command==='git_working_changes')return {branch:'task/search',head:'local-head',files:[{path:'src/search.ts',status:'modified'}]};
 if(command==='git_generate_pull_request')return {title:'Search with the keyboard',body:'Search supports arrow keys.'};
 if(command==='git_commit_changes')return 'abc1234';
 if(command==='git_push_changes')return 'Pushed task/search to origin/task/search.';
 if(command==='task_pull_request_create')return 'https://github.com/example/example/pull/2';
 if(command==='task_pull_request_status')return {url:args.url,number:2,state:'OPEN',headRefOid:'local-head',mergeable:'MERGEABLE',reviewDecision:'',statusCheckRollup:[{name:'Build',status:'IN_PROGRESS'}]};
 if(command==='notification_pull_request')return;
 if(command==='task_delivery_status')return {head:'local-head',branch:'task/search',changed:true,upstream:'origin/task/search',ahead:1,behind:0,pullRequest:args.remote?{url:'https://github.com/example/example/pull/1',state:'OPEN',headRefOid:'different-head',statusCheckRollup:[{name:'Build',conclusion:'FAILURE'}]}:null,remoteNote:'Fixture state only',checkedAt:'2026-09-11T12:00:00Z'};
 throw new Error('Unexpected fixture command: '+command);
}};
ReactDOM.createRoot(document.getElementById('root')).render(React.createElement(React.Fragment,null,
React.createElement('p',{style:{position:'fixed',bottom:0,right:4,zIndex:90,fontSize:10,color:'var(--color-text-secondary)',pointerEvents:'none'}},'Browser fixture only; no native execution'),
mode?React.createElement('main',{style:{height:'100vh',overflow:'auto',padding:24}},mode==='preview'?React.createElement(TaskPreview,{run:base,onFeedback:text=>{f.feedback=text}}):React.createElement(TaskDelivery,{run:base,onHandoff:text=>{f.handoff=text}})):React.createElement(Shell)));
`;
async function applyTheme(page, appearance) {
  const foreground = await page.evaluate((value) => {
    window.coreFixture.theme(value);
    const probe = document.createElement('span');
    probe.style.cssText = 'color: var(--color-text-primary); transition: none';
    document.body.append(probe);
    const color = getComputedStyle(probe).color;
    probe.remove();
    return color;
  }, appearance);
  await page.waitForFunction(
    (color) => getComputedStyle(document.body).color === color,
    foreground,
  );
  return foreground;
}
const browser = await chromium.launch({ channel: 'msedge', headless: true });
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 840 } });
  page.setDefaultTimeout(15000);
  // The first-launch welcome is covered by its own checks; these flows start after it.
  await page.addInitScript(() => localStorage.setItem('jackalope.welcome.seen', '1'));
  await page.emulateMedia({ reducedMotion: 'reduce' });
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.route('**/src/main.tsx*', (route) =>
    route.fulfill({ contentType: 'application/javascript', body: fixture }),
  );
  await page.route('http://127.0.0.1:61234/**', (route) =>
    route.fulfill({
      contentType: 'text/html',
      body: '<h1>Local preview fixture</h1><button>Save changes</button>',
    }),
  );
  await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await page.locator('.work-header-switch').waitFor();
  // Trial passes live in Settings → Invitations while signup is invitation-based.
  await page.getByRole('button', { name: 'Settings', exact: true }).first().click();
  await page.getByRole('button', { name: 'Invitations', exact: true }).click();
  await page.getByRole('heading', { name: 'Invitations', exact: true }).waitFor();
  // Invitations belong to an account. The fixture has none, which also clears passes, so
  // it connects one and restores them to check the page.
  await page.evaluate(() => window.coreFixture.passes(3));
  await page.getByText('of 5 Instant Access Passes available', { exact: true }).waitFor();
  // A project in the sidebar opens its Work page, here widened to every project.
  await page.locator('.project-tree-name').filter({ hasText: 'Atlas' }).click();
  await page.locator('.work-header-switch').click();
  await page.getByRole('menuitemradio', { name: 'All projects', exact: true }).click();
  await page.getByRole('heading', { name: 'Work', exact: true }).waitFor();
  // Work that needs the person counts too, so fixture notices add to that baseline.
  await page.evaluate(() => window.coreFixture.notices(0));
  const badgeText = () =>
    page.evaluate(() => document.querySelector('.companion-badge')?.textContent?.trim() ?? '0');
  const waiting = Number(await badgeText());
  for (const count of [1, 10, 100]) {
    await page.evaluate((value) => window.coreFixture.notices(value), count);
    const total = waiting + count;
    await page
      .locator('.companion-badge')
      .filter({ hasText: total > 99 ? '99+' : String(total) })
      .waitFor();
    const badge = await page.locator('.companion-badge').boundingBox();
    // In the status bar the badge is a pill: one height, growing sideways with its digits.
    assert.equal(badge.height, 13, 'Notification badge keeps one height');
    assert.ok(badge.width >= badge.height, 'Notification badge is never narrower than tall');
  }
  await page.evaluate(() => window.coreFixture.notices(0));
  // The Work page leads with the composer; New work brings it up from anywhere.
  await page.getByRole('button', { name: 'New work', exact: true }).first().click();
  const message = page.getByRole('textbox', { name: 'Message', exact: true });
  await message.waitFor();
  for (const width of [1280, 960, 680]) {
    await page.setViewportSize({ width, height: width === 1280 ? 840 : 640 });
    for (const appearance of ['light', 'dark']) {
      await applyTheme(page, appearance);
      await page.emulateMedia({ reducedMotion: 'reduce' });
      await page.evaluate(() => document.fonts.ready);
      const composerBottom = await page.evaluate(
        () => document.querySelector('.live-start-composer').getBoundingClientRect().bottom,
      );
      assert.ok(
        composerBottom <= (width === 1280 ? 840 : 640),
        'The opened composer must be visible',
      );
      assert.equal(
        await page.evaluate(() => document.documentElement.scrollWidth > innerWidth),
        false,
      );
      assert.equal(await page.getByText('Conversation limits', { exact: true }).count(), 0);
      await page.screenshot({ path: `${output}/composer-${width}-${appearance}.png` });
    }
  }
  await page.setViewportSize({ width: 1280, height: 840 });
  // Work opened from the sidebar lists every project.
  // Home leads with the composer alone; the full list opens on request.
  await page.getByRole('button', { name: /^All work/ }).click();
  await page.locator('.work-item').filter({ hasText: 'Improve billing' }).waitFor();
  // A filter left on the list is cleared so the rest shows. Pressed from the keyboard: the
  // list is still settling after the resize above, and a pointer click aimed at the
  // button's old position would miss it.
  const clear = page.getByRole('button', { name: 'Clear filters', exact: true });
  if (await clear.count()) {
    await clear.focus();
    await page.keyboard.press('Enter');
  }
  await page.locator('.work-item').filter({ hasText: 'Live keyboard exploration' }).waitFor();
  const rows = page.locator('.work-item');
  await rows.first().focus();
  await page.keyboard.press('ArrowDown');
  assert.equal(await rows.nth(1).evaluate((node) => node === document.activeElement), true);
  for (const width of [1280, 960]) {
    await page.setViewportSize({ width, height: width === 1280 ? 840 : 640 });
    for (const appearance of ['light', 'dark']) {
      const foreground = await applyTheme(page, appearance);
      await page.emulateMedia({ reducedMotion: 'reduce' });
      await page.waitForFunction(
        (color) => getComputedStyle(document.querySelector('.work-item')).color === color,
        foreground,
      );
      assert.equal(
        await page.evaluate(() => document.documentElement.scrollWidth > innerWidth),
        false,
      );
      await page.screenshot({ path: `${output}/home-${width}-${appearance}.png` });
    }
  }
  await page.setViewportSize({ width: 1280, height: 840 });
  await page.locator('.work-header-switch').click();
  await page.getByRole('menuitemradio', { name: 'Atlas', exact: true }).click();
  await page.getByRole('searchbox', { name: 'Search tasks', exact: true }).fill('Export');
  await page.locator('.work-header-switch').click();
  await page.getByRole('menuitemradio', { name: 'All projects', exact: true }).click();
  await page.getByRole('searchbox', { name: 'Search tasks', exact: true }).fill('billing');
  await page.reload();
  await page.getByRole('heading', { name: 'Work', exact: true }).waitFor();
  // Each project scope keeps its own search across a reload.
  assert.equal(
    await page.getByRole('searchbox', { name: 'Search tasks', exact: true }).inputValue(),
    'billing',
  );
  await page.locator('.work-item').filter({ hasText: 'Improve billing' }).waitFor();
  await page.locator('.work-header-switch').click();
  await page.getByRole('menuitemradio', { name: 'Atlas', exact: true }).click();
  assert.equal(
    await page.getByRole('searchbox', { name: 'Search tasks', exact: true }).inputValue(),
    'Export',
  );
  await page.getByRole('button', { name: 'Clear filters', exact: true }).click();
  await page.keyboard.press('Control+k');
  const palette = page.getByRole('dialog');
  await palette.getByRole('searchbox', { name: 'Search commands' }).fill('keyboard');
  await palette.getByRole('button', { name: /Live keyboard exploration/ }).waitFor();
  await palette.getByRole('searchbox', { name: 'Search commands' }).fill('term');
  await palette.getByRole('button', { name: /Open terminal in Atlas/ }).waitFor();
  assert.equal(await palette.getByText(/No matches/).count(), 0);
  await palette.getByRole('searchbox', { name: 'Search commands' }).fill('zzzz-nothing');
  await palette.getByText(/No matches/).waitFor();
  await palette.getByRole('searchbox', { name: 'Search commands' }).fill('Orbit');
  await palette.getByRole('button', { name: 'Orbit', exact: true }).click();
  await page.getByRole('heading', { name: 'Orbit', exact: true }).waitFor();
  await page.screenshot({ path: `${output}/project-overview.png` });
  await page.goto(`${url}/?mode=preview`);
  await page.locator('summary').filter({ hasText: 'Preview setup' }).click();
  await page.getByRole('button', { name: 'Detect preview command' }).click();
  assert.equal(
    await page.evaluate(() =>
      window.coreFixture.calls.some((call) => call.command === 'task_preview_start'),
    ),
    false,
  );
  await page.getByRole('button', { name: 'Start preview', exact: true }).click();
  await page.getByText('Starting · waiting for the local server', { exact: true }).waitFor();
  assert.equal(await page.locator('iframe').count(), 0);
  assert.equal(
    await page.evaluate(
      () => window.coreFixture.calls.find((call) => call.command === 'task_preview_start').port,
    ),
    0,
  );
  assert.match(
    await page.evaluate(() => window.coreFixture.preferences().previewCommand),
    /\{port\}/,
  );
  await page.evaluate(() => {
    window.coreFixture.preview.ready = true;
  });
  await page.getByText('Ready · local server responding', { exact: true }).waitFor();
  await page
    .frameLocator('iframe')
    .getByRole('heading', { name: 'Local preview fixture' })
    .waitFor();
  await page.getByRole('button', { name: 'Use phone width' }).click();
  assert.equal(await page.getByRole('button', { name: 'Add evidence to follow-up' }).count(), 0);
  await page.locator('summary').filter({ hasText: 'Capture a fresh page snapshot' }).click();
  await page.getByRole('button', { name: 'Capture evidence', exact: true }).click();
  await page.getByRole('combobox', { name: 'Element to discuss' }).click();
  await page.getByRole('option', { name: 'button Save changes [ref=save]', exact: true }).click();
  await page.getByRole('button', { name: 'Add evidence to follow-up' }).click();
  assert.match(await page.evaluate(() => window.coreFixture.feedback), /phone width.*390px/);
  assert.match(await page.evaluate(() => window.coreFixture.feedback), /C:\/fixture\/preview.png/);
  assert.match(await page.evaluate(() => window.coreFixture.feedback), /Save changes \[ref=save\]/);
  assert.equal(
    await page.evaluate(
      () => window.coreFixture.calls.find((call) => call.command === 'task_preview_inspect').narrow,
    ),
    true,
  );
  await page.screenshot({ path: `${output}/preview-feedback.png` });
  await page.getByRole('button', { name: 'Stop preview', exact: true }).click();
  await page.getByRole('button', { name: 'Start preview', exact: true }).waitFor();
  await page.goto(`${url}/?mode=delivery`);
  await page.getByRole('button', { name: 'More', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Check pull request and CI', exact: true }).click();
  await page
    .getByText('The PR head differs from the inspected local revision.', { exact: false })
    .waitFor();
  // A pull request found on the branch is followed from then on, with its failing checks.
  const pullRequest = page.getByRole('region', { name: 'Pull request', exact: true });
  await pullRequest.getByText('PR checks failed', { exact: true }).waitFor();
  assert.match(await pullRequest.innerText(), /1 of 1 check failed[\s\S]*Failed: Build/);
  await pullRequest.getByRole('button', { name: 'Ask the agent to fix', exact: true }).click();
  await page.waitForFunction(() => window.coreFixture.handoff.includes('- Build'));
  const repair = await page.evaluate(() => window.coreFixture.handoff);
  assert.match(repair, /pull\/1[\s\S]*- Build/);
  assert.match(repair, /to update the pull request; do not force-push/);
  await page.getByRole('button', { name: 'More', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Ask the agent to prepare…' }).click();
  await page.getByRole('menuitem', { name: 'Deployment', exact: true }).click();
  const deployment = await page.evaluate(() => window.coreFixture.handoff);
  assert.match(deployment, /Deploy this result\./);
  assert.match(deployment, /an environment this project already deploys to/);
  assert.match(deployment, /Do not force-push/);
  assert.equal(
    await page.evaluate(() =>
      window.coreFixture.calls.some((call) => /push|deploy|create|merge/.test(call.command)),
    ),
    false,
  );
  await page.screenshot({ path: `${output}/delivery.png` });
  // Stop following it, so the task can open a pull request of its own.
  await pullRequest.getByRole('button', { name: 'Pull request options', exact: true }).click();
  await page
    .getByRole('menuitem', { name: 'Stop following this pull request', exact: true })
    .click();
  await pullRequest.waitFor({ state: 'hidden' });
  await page.goto(`${url}/?mode=delivery`);
  await page.getByRole('button', { name: 'Create pull request', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Create pull request' });
  await dialog.getByText('Commits 1 changed file', { exact: false }).waitFor();
  assert.equal(
    await page.evaluate(() =>
      window.coreFixture.calls.some((call) =>
        /commit_changes|push|pull_request_create/.test(call.command),
      ),
    ),
    false,
    'Opening the dialog must not publish anything',
  );
  await dialog.getByRole('button', { name: 'Open draft pull request', exact: true }).click();
  // The new pull request is followed straight away and replaces the create action.
  await pullRequest.getByText('Pull request #2', { exact: true }).waitFor();
  await pullRequest.getByText('PR checks running', { exact: true }).waitFor();
  assert.equal(await page.getByRole('button', { name: 'Create pull request' }).count(), 0);
  const published = await page.evaluate(() =>
    window.coreFixture.calls
      .filter((call) => /commit_changes|push|pull_request_create/.test(call.command))
      .map((call) => ({ command: call.command, draft: call.draft, paths: call.paths })),
  );
  assert.deepEqual(published, [
    { command: 'git_commit_changes', draft: undefined, paths: ['src/search.ts'] },
    { command: 'git_push_changes', draft: undefined, paths: undefined },
    { command: 'task_pull_request_create', draft: true, paths: undefined },
  ]);
  assert.deepEqual(errors, []);
  console.log(
    'Core flow browser fixtures passed: scoped unified work, visible attention items, keyboard navigation, project/task search, preview setup/readiness/feedback, guarded delivery drafts, followed pull requests with CI repair drafts and confirmed pull request creation. No native execution.',
  );
} catch (error) {
  const page = browser.contexts()[0]?.pages()[0];
  if (page) {
    console.error(await page.locator('body').innerText());
    await page.screenshot({ path: `${output}/failure.png` });
  }
  throw error;
} finally {
  await browser.close();
}
