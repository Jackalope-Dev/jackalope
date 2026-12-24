// Finishing a conversation's work: the header leads to a prepared merge, approving keeps
// the review loaded, and merging records the approval. Browser fixture only.
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
import { chromium } from 'playwright-core';

const url = process.env.JACKALOPE_PREVIEW_URL ?? 'http://127.0.0.1:5198';
const output = 'output/playwright/finish-work';
await mkdir(output, { recursive: true });
const fixture = `
import React from '/node_modules/.vite/deps/react.js';
import ReactDOM from '/node_modules/.vite/deps/react-dom_client.js';
import { LiveSessionView } from '/src/components/sessions/LiveSessionView.tsx';
import { useExecutionStore } from '/src/stores/executionStore.ts';
import { useLiveSessionStore } from '/src/stores/liveSessionStore.ts';
import { useProjectStore } from '/src/stores/projectStore.ts';
import { applyThemeTokens, DEFAULT_THEME } from '/node_modules/@jackalope/brand/src/theme.ts';
import '/src/index.css';
import '/src/components/tasks/task-workspace.css';
import '/src/components/tasks/core-workflow.css';
const run = {id:'run',taskId:'run',liveSessionId:'session',projectId:'atlas',projectName:'Atlas',projectPath:'C:/Projects/atlas',workspace:'C:/Projects/atlas-session',branch:'session/search',targetBranch:'main',baseHead:'base',agent:'claude',account:'Personal',model:'Example',prompt:'Improve search',status:'review',startedAt:'2026-09-11T12:00:00Z',endedAt:'2026-09-11T12:05:00Z',sessionId:'provider-session',result:'Search results now use the full width.',activity:[],diagnostics:[],prompts:[],error:null,persistenceError:null,exitCode:0,usage:{input:0,output:0,cacheRead:0,cacheWrite:0,reported:false},
 contextReceipt:{entries:[{id:'k',kind:'memory',title:'Repository test script',revision:1,content:'Run the tests.',updatedAt:'2026-09-10T12:00:00Z'}],bytes:401,reasons:{k:'Request matched: test.'}}};
const session = {id:'session',title:'Search walkthrough',request:{projectId:'atlas',projectName:'Atlas',projectPath:run.projectPath,agent:'claude'},createdAt:run.startedAt,updatedAt:run.startedAt,paused:false,closed:false,pinned:false,draft:{text:'',revision:0},error:null,messages:[{id:'first',text:'The search results need more room.',createdAt:run.startedAt,runId:'run',canceled:false}],batches:[{runId:'run',messageIds:['first'],previousRunId:null,error:null,settled:true}]};
useProjectStore.setState({projects:[{id:'atlas',name:'Atlas',path:run.projectPath,gitBranch:'main'}],selectedProjectId:'atlas'});
const patch = 'diff --git a/src/search.tsx b/src/search.tsx\\n--- a/src/search.tsx\\n+++ b/src/search.tsx\\n@@ -1 +1 @@\\n-narrow\\n+roomy\\n';
let plan = null;
const f = window.finishFixture = {
 calls:[], unknown:[], failPrepare:false,
 update: changes => useLiveSessionStore.setState(s=>({sessions:s.sessions.map(item=>({...item,...changes}))})),
 run: changes => useLiveSessionStore.setState(s=>({runs:s.runs.map(item=>({...item,...changes}))})),
};
window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
window.__TAURI_INTERNALS__ = { transformCallback:()=>0, metadata:{currentWindow:{label:'main'},currentWebview:{label:'main'}}, invoke: async (command,args={}) => {
 f.calls.push({command,...args});
 switch(command) {
 case 'live_session_snapshot': return {sessions:useLiveSessionStore.getState().sessions,runs:useLiveSessionStore.getState().runs,error:null};
 case 'task_change_stats': return {run:{files:1,added:1,removed:1}};
 case 'integration_plans': return plan?[plan]:[];
 case 'integration_prepare':
  if(f.failPrepare) throw new Error('A preview is still running in this workspace.');
  plan={id:'plan',runIds:args.runIds,projectPath:run.projectPath,targetBranch:'main',status:'ready',files:['src/search.tsx'],masterHead:'baseline',patch,conflicts:[],commitMessage:args.commitMessage||'Improve search',commitPolicy:{attribution:'agent',cleanupAfterMerge:true}};return plan;
 case 'integration_apply': plan={...plan,status:'applied',cleanupResults:[{workspace:run.workspace,removed:true}]};f.update({integratedRunId:'run',closed:true,paused:true});return plan;
 case 'task_mark_reviewed': f.run({status:'reviewed'});return;
 case 'live_session_action': f.update({paused:args.action!=='resume',closed:args.action==='finish'});return;
 case 'live_session_review': return {files:['src/search.tsx'],diff:patch,note:'',patchPath:'C:/Exports/session.patch',tree:'tree',verified:true};
 case 'queue_snapshot': return {items:[],managedTasks:[],messages:[],enabledProjects:[],concurrency:3,bridgeUrl:null,bridgeError:null,mergedRunIds:[]};
 case 'knowledge_list': return [];
 case 'task_effort_levels': return ['low','medium','high'];
 case 'project_files_list': return [];
 case 'agent_save_policy': case 'plugin:event|listen': case 'plugin:event|unlisten': return 0;
 case 'task_preview_status': return null;
 default: f.unknown.push(command); throw new Error('Unexpected fixture command: '+command);
 }
}};
useExecutionStore.setState({refresh:async()=>{}});
useLiveSessionStore.setState({sessions:[session],runs:[run],selectedId:'session',loading:false,refresh:async()=>{}});
applyThemeTokens({...DEFAULT_THEME,isDark:true});
function Example(){const {sessions,runs}=useLiveSessionStore();return React.createElement('main',{style:{height:'100vh',display:'flex',flexDirection:'column'}},React.createElement('p',{style:{fontSize:11,padding:'4px 14px',color:'var(--color-text-muted)'}},'Browser fixture only; no native tasks launched.'),React.createElement(LiveSessionView,{session:sessions[0],runs}));}
ReactDOM.createRoot(document.getElementById('root')).render(React.createElement(Example));
`;
const browser = await chromium.launch({ channel: 'msedge', headless: true });
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 840 } });
  const errors = [];
  page.on('pageerror', (error) => {
    errors.push(error.message);
    console.error(error.message);
  });
  page.on('console', (message) => {
    if (
      message.type() === 'error' &&
      /same key|In HTML|cannot contain a nested/.test(message.text())
    )
      errors.push(message.text());
  });
  page.setDefaultTimeout(15000);
  // Each load starts on the conversation, not the view the last one left open.
  await page.addInitScript(() => localStorage.clear());
  await page.route('**/src/main.tsx*', (route) =>
    route.fulfill({ contentType: 'application/javascript', body: fixture }),
  );
  const commands = () => page.evaluate(() => window.finishFixture.calls.map((c) => c.command));
  const status = () => page.locator('.live-status').first().innerText();
  const open = async () => {
    await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 60000 });
    await page.getByRole('heading', { name: 'Search walkthrough' }).waitFor();
  };

  await open();
  // The reply names its agent, not the adapter id, and holds no empty row inside the bubble.
  const author = await page.locator('.live-reply .live-author').innerText();
  assert.notEqual(author, 'claude');
  assert.match(author, /Claude/);
  const bubble = await page.locator('.live-reply .live-bubble').boundingBox();
  const lastLine = await page.locator('.live-reply .live-bubble p').last().boundingBox();
  assert.ok(
    bubble.y + bubble.height - (lastLine.y + lastLine.height) < 24,
    'The reply bubble ends just under its last line',
  );
  await page.screenshot({ path: `${output}/done.png` });

  // One step from the conversation to a merge that is already prepared.
  await page.getByRole('button', { name: 'Review and merge', exact: true }).click();
  const merge = page.getByRole('button', { name: 'Merge into main and clean up', exact: true });
  await merge.waitFor();
  assert.ok((await commands()).includes('integration_prepare'), 'The merge prepares on its own');
  // Review is one surface: no tabs inside it, and the merge sits in its readiness header.
  assert.equal(await page.getByRole('tab', { name: 'Merge', exact: true }).count(), 0);
  assert.equal(
    await page
      .locator('.review-readiness')
      .getByRole('button', { name: 'Merge into main and clean up', exact: true })
      .count(),
    1,
  );
  assert.match(await status(), /Ready for your review/, 'A review pause is not shown as Paused');
  assert.equal(await page.getByText('Saved context used', { exact: false }).count(), 0);
  assert.equal(await page.getByRole('button', { name: 'Save to project' }).count(), 0);
  await page.getByRole('button', { name: 'More', exact: true }).click();
  await page.getByRole('menuitem', { name: 'Save to project…', exact: true }).waitFor();
  await page.keyboard.press('Escape');
  await page.screenshot({ path: `${output}/merge.png` });

  // Approving needs no confirmation here, keeps the review and returns to the merge.
  await page.getByRole('button', { name: 'Approve work', exact: true }).click();
  await merge.waitFor();
  assert.equal(await page.getByRole('dialog').count(), 0);
  assert.equal(await page.getByRole('button', { name: 'Load current changes' }).count(), 0);
  assert.equal((await commands()).filter((c) => c === 'task_mark_reviewed').length, 1);
  assert.equal(
    (await commands()).filter((c) => c === 'integration_prepare').length,
    1,
    'Approval changes no files, so the merge is not prepared again',
  );
  assert.match(await status(), /Ready to merge/);

  // Editing the commit message holds the merge until the preview is updated.
  await page.getByRole('textbox', { name: 'Commit message' }).fill('Give search more room');
  await merge.waitFor({ state: 'detached' });
  await page.getByRole('button', { name: 'Update preview', exact: true }).click();
  await merge.waitFor();

  // Merging without approving first records the approval, then merges.
  await open();
  await page.getByRole('button', { name: 'Review and merge', exact: true }).click();
  await merge.click();
  await page.getByText('Merged into main', { exact: false }).first().waitFor();
  const order = await commands();
  assert.ok(order.includes('task_mark_reviewed'), 'Merging accepts the work');
  assert.ok(order.indexOf('task_mark_reviewed') < order.indexOf('integration_apply'));
  assert.match(await status(), /Merged/);
  await page.screenshot({ path: `${output}/merged.png` });

  // A preparation that fails says why and leaves a retry.
  await open();
  await page.evaluate(() => {
    window.finishFixture.failPrepare = true;
  });
  await page.getByRole('button', { name: 'Review and merge', exact: true }).click();
  await page.getByText('A preview is still running in this workspace.').waitFor();
  await page.evaluate(() => {
    window.finishFixture.failPrepare = false;
  });
  await page.getByRole('button', { name: 'Try again', exact: true }).click();
  await merge.waitFor();

  assert.deepEqual(errors, []);
  const unknown = await page.evaluate(() => [...new Set(window.finishFixture.unknown)]);
  console.log(
    `Finish-work browser checks passed. Screenshots: ${output}. Browser fixtures only; no native tasks launched.${unknown.length ? ` Unstubbed commands: ${unknown.join(', ')}.` : ''}`,
  );
} finally {
  await browser.close();
}
