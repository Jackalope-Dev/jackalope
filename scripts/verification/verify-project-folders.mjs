import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { chromium } from 'playwright-core';
import { createServer } from 'vite';

// Project folders in the sidebar with fixture projects and a fake native bridge: create and
// name a folder, move projects into it, fold it, reload, and remove it. Nothing runs.
const server = process.env.JACKALOPE_PREVIEW_URL
  ? null
  : await createServer({
      root: path.resolve('apps/desktop'),
      configFile: path.resolve('apps/desktop/vite.config.ts'),
      server: { host: '127.0.0.1', port: 0 },
    });
await server?.listen();
const url =
  process.env.JACKALOPE_PREVIEW_URL ?? `http://127.0.0.1:${server.httpServer.address().port}`;
const output = 'output/playwright/project-folders';
await mkdir(output, { recursive: true });
const fixture = `
import React from '/node_modules/.vite/deps/react.js';
import ReactDOM from '/node_modules/.vite/deps/react-dom_client.js';
import {WorkSidebar} from '/src/components/layout/WorkSidebar.tsx';
import {useExecutionStore} from '/src/stores/executionStore.ts';
import {useLiveSessionStore} from '/src/stores/liveSessionStore.ts';
import {useProjectStore} from '/src/stores/projectStore.ts';
import {useSidebarStore} from '/src/stores/sidebarStore.ts';
import {applyThemeTokens,DEFAULT_THEME} from '/node_modules/@jackalope/brand/src/theme.ts';
import '/src/index.css';
import '/src/components/layout/workspace-shell.css';
window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener:()=>{}};
window.__TAURI_INTERNALS__={metadata:{currentWindow:{label:'main'},currentWebview:{label:'main'}},transformCallback:()=>0,invoke:async()=>null};
const project=(id,name)=>({id,name,path:'/Projects/'+id,gitBranch:'main',worktrees:[]});
useProjectStore.setState({projects:[project('atlas','Atlas'),project('beacon','Beacon'),project('comet','Comet'),project('delta','Delta')],activeProjectId:'atlas',loadWorktreesForActiveProject:async()=>{}});
useExecutionStore.setState({runs:[],selectedId:null,loading:false,refresh:async()=>{}});
useLiveSessionStore.setState({sessions:[],runs:[],loading:false,refresh:async()=>{}});
window.foldersFixture={sidebar:()=>useSidebarStore.getState(),theme:(dark)=>applyThemeTokens({...DEFAULT_THEME,isDark:dark})};
window.foldersFixture.theme(false);
const noop=()=>{};
ReactDOM.createRoot(document.getElementById('root')).render(React.createElement(React.Fragment,null,
 React.createElement('p',{style:{position:'fixed',bottom:0,right:4,zIndex:90,fontSize:10,pointerEvents:'none'}},'Browser fixture only; no native execution'),
 React.createElement('div',{className:'workspace-shell',style:{display:'flex',height:'100vh',padding:8,background:'var(--color-bg)'}},
  React.createElement('aside',{className:'workspace-navigation',style:{width:260,flex:'none',overflow:'auto'}},
   React.createElement(WorkSidebar,{activeTab:'kanban',onOpen:noop,onAddProject:noop,onOpenGeneral:noop,onOpenProject:noop,onNewWork:noop,onRemoveProject:noop,onCopyPath:noop,onRevealPath:noop,onOpenInEditor:noop})))));
`;
const browser = await chromium.launch({
  channel: process.env.UI_BROWSER_CHANNEL ?? (process.platform === 'win32' ? 'msedge' : 'chrome'),
  headless: true,
});
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 840 } });
  page.setDefaultTimeout(15000);
  const errors = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.route('**/src/main.tsx*', (route) =>
    route.fulfill({ contentType: 'application/javascript', body: fixture }),
  );
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await page.goto(url, { waitUntil: 'domcontentloaded', timeout: 60000 });
  const tree = page.getByRole('navigation', { name: 'Projects' });
  const names = () => tree.locator('.project-tree-label').allTextContents();
  await tree.getByRole('button', { name: 'New project folder' }).waitFor();

  // A new folder opens for naming; Enter saves the name.
  await tree.getByRole('button', { name: 'New project folder' }).click();
  const name = tree.getByRole('textbox', { name: 'Folder name' });
  await name.waitFor();
  await page.waitForFunction(
    () => document.activeElement?.getAttribute('aria-label') === 'Folder name',
  );
  await page.keyboard.type('Client work');
  await page.keyboard.press('Enter');
  const folder = tree.getByRole('button', { name: /^Client work(?! folder options)/ });
  await folder.waitFor();

  // A project moves in from its options menu; another moves into a new folder.
  for (const project of ['Comet', 'Atlas']) {
    await tree.getByRole('button', { name: `${project} options` }).click();
    await page.getByRole('menuitem', { name: 'Move to Client work' }).click();
  }
  assert.deepEqual(await names(), ['General', 'Client work', 'Atlas', 'Comet', 'Beacon', 'Delta']);
  await tree.getByRole('button', { name: 'Delta options' }).click();
  await page.getByRole('menuitem', { name: 'Move to new folder' }).click();
  await name.waitFor();
  await page.keyboard.press('Escape');
  assert.deepEqual(await names(), [
    'General',
    'Client work',
    'Atlas',
    'Comet',
    'New folder',
    'Delta',
    'Beacon',
  ]);

  // Folders line up with project rows and their projects sit one step in.
  const geometry = await page.evaluate(() => {
    const rect = (selector) => document.querySelector(selector).getBoundingClientRect();
    const mark = (row) => row.querySelector('.project-tree-mark').getBoundingClientRect();
    const heads = [...document.querySelectorAll('.project-tree-head')];
    const loose = heads.find((head) => head.textContent.includes('Beacon'));
    const inside = heads.find((head) => head.textContent.includes('Comet'));
    const folderHead = heads.find((head) => head.textContent.includes('Client work'));
    return {
      folderMark: mark(folderHead).left,
      looseMark: mark(loose).left,
      insideMark: mark(inside).left,
      folderHeight: folderHead.getBoundingClientRect().height,
      projectHeight: loose.getBoundingClientRect().height,
      tree: rect('.project-tree').width,
    };
  });
  assert.ok(Math.abs(geometry.folderMark - geometry.looseMark) <= 1, JSON.stringify(geometry));
  assert.equal(geometry.insideMark - geometry.looseMark, 12);
  assert.equal(geometry.folderHeight, geometry.projectHeight);

  // Folding keeps a count; the folder's state and contents survive a reload.
  await folder.click();
  assert.equal(await folder.getAttribute('aria-expanded'), 'false');
  assert.match(await folder.textContent(), /^Client work2 projects$/);
  assert.deepEqual(await names(), ['General', 'Client work', 'New folder', 'Delta', 'Beacon']);
  for (const dark of [false, true]) {
    await page.evaluate((value) => window.foldersFixture.theme(value), dark);
    await page.screenshot({
      path: `${output}/folded-${dark ? 'dark' : 'light'}.png`,
      clip: { x: 0, y: 0, width: 300, height: 400 },
    });
  }
  await folder.focus();
  await page.keyboard.press('Enter');
  assert.equal(await folder.getAttribute('aria-expanded'), 'true');
  await page.screenshot({
    path: `${output}/open-dark.png`,
    clip: { x: 0, y: 0, width: 300, height: 400 },
  });
  await page.reload({ waitUntil: 'domcontentloaded' });
  await folder.waitFor();
  assert.deepEqual(await names(), [
    'General',
    'Client work',
    'Atlas',
    'Comet',
    'New folder',
    'Delta',
    'Beacon',
  ]);

  // Removing a folder keeps its projects.
  await folder.click({ button: 'right' });
  await page.getByRole('menuitem', { name: 'Remove folder, keep its projects' }).click();
  assert.deepEqual(await names(), ['General', 'New folder', 'Delta', 'Atlas', 'Beacon', 'Comet']);
  assert.deepEqual(
    await page.evaluate(() => Object.values(window.foldersFixture.sidebar().projectPlacement)),
    [await page.evaluate(() => window.foldersFixture.sidebar().projectFolders[0].id)],
  );
  assert.deepEqual(errors, []);
  console.log('Project folders fixture passed; screenshots in', output);
} finally {
  await browser.close();
  await server?.close();
}
