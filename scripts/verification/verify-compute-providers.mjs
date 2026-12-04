import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { chromium } from 'playwright-core';
import { createServer } from 'vite';

// Renders Settings → Computers (Compute providers and the computers list) and a bot's
// computer chooser with a fake native bridge. No provider is reached, no token is saved
// and no computer is created outside the page.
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
const output = 'output/playwright/compute-providers';
await mkdir(output, { recursive: true });
const fixture = `
import React from '/node_modules/.vite/deps/react.js';
import ReactDOM from '/node_modules/.vite/deps/react-dom_client.js';
import { ComputersSettings } from '/src/components/settings/ComputersSettings.tsx';
import { BotComputerSettings, ProjectComputerSettings } from '/src/components/computers/BotComputerSettings.tsx';
import { applyThemeTokens, DEFAULT_THEME } from '/node_modules/@jackalope/brand/src/theme.ts';
import '/src/index.css';
import '/src/components/settings/settings.css';
const size=(id,label,cpus,memoryGb,usdPerHour)=>({id,label,cpus,memoryGb,usdPerHour});
const provider=(id,label,connect,extra)=>({id,label,connect,connected:false,account:null,detail:null,command:null,computers:0,sizes:[],defaultSize:null,token:null,createsComputers:false,...extra});
const providers={
 agent37:provider('agent37','Agent37','token',{connected:true,computers:1,createsComputers:true,
  pitch:'Linux computers on your own Agent37 account that sleep when idle.',
  pricing:'From $0.007/h · asleep: disk only, about $0.09 per GB a month · no minimum',regions:'US, EU, India',
  sizes:[size('2x4','2 vCPU · 4 GB',2,4,0.0068),size('4x8','4 vCPU · 8 GB',4,8,0.0128),size('4x16','4 vCPU · 16 GB',4,16,0.0212),size('4x32','4 vCPU · 32 GB',4,32,0.038)],defaultSize:'2x4',
  token:{label:'Agent37 API key',placeholder:'sk_live_…',help:'Computers run and bill on your own Agent37 account.',url:'https://www.agent37.com/',urlLabel:'Get a key from Agent37',refuse:null}}),
 boat:provider('boat','Boat','oauth',{pitch:'Linux sandboxes on your own Boat account that keep their disk when stopped.',
  pricing:'From $0.018/h · $20 a month minimum plan · 7-day trial',regions:'EU: Germany, Finland, France',
  sizes:[size('small','2 vCPU · 4 GB',2,4,0.018),size('default','4 vCPU · 8 GB',4,8,0.036),size('large','8 vCPU · 16 GB',8,16,0.072)],defaultSize:'default',createsComputers:true}),
 'github-codespaces':provider('github-codespaces','GitHub Codespaces','github-cli',{account:'octocat',
  detail:'Your GitHub CLI sign-in cannot use Codespaces yet. Run gh auth refresh -h github.com -s codespace in a terminal, then check again.',
  command:'gh auth refresh -h github.com -s codespace',
  pitch:'Codespaces on your GitHub account, through the GitHub CLI sign-in you already have.',
  pricing:'From $0.18/h · billed by GitHub · free monthly hours on personal accounts',regions:'US, Europe, Asia, Australia',
  sizes:[size('basicLinux32gb','2 cores · 8 GB',2,8,0.18),size('standardLinux32gb','4 cores · 16 GB',4,16,0.36),size('premiumLinux','8 cores · 32 GB',8,32,0.72)],defaultSize:'basicLinux32gb',
  createsComputers:true,repository:true}),
 'fly-sprites':provider('fly-sprites','Fly.io Sprites','token',{createsComputers:true,
  pitch:'Linux machines with 8 vCPUs on your own Sprites organization that sleep seconds after use and wake on the next request.',
  pricing:'$0.0385/CPU-hour + $0.022/GB-hour of memory while active · asleep: storage only',regions:'Global',
  token:{label:'Sprites token',placeholder:'org-name/…',help:'A Sprites token, created at sprites.dev for an organization. A Fly.io token does not work here.',url:'https://sprites.dev/',urlLabel:'Get a token at sprites.dev',
   refuse:{prefixes:['FlyV1 ','fm2_','fo1_','fm1r_'],message:"That's a Fly.io token. Create a Sprites token at sprites.dev instead."}}}),
};
if(location.search.includes('boat-connected'))providers.boat={...providers.boat,connected:true,account:'octocat'};
if(location.search.includes('sprites'))providers['fly-sprites']={...providers['fly-sprites'],connected:true,account:'acme'};
if(new URLSearchParams(location.search).has('connected'))providers['github-codespaces']={...providers['github-codespaces'],connected:true,detail:null,command:null};
const repositories=[
 {name:'acme/web-app',private:true,description:'The storefront and its admin',pushedAt:'2026-12-02T10:00:00Z'},
 {name:'octocat/hello-world',private:false,description:null,pushedAt:'2026-11-20T10:00:00Z'},
 {name:'acme/infrastructure',private:true,description:'Terraform for every environment',pushedAt:'2026-11-01T10:00:00Z'},
];
const base={ownerKind:'bot',ownerId:'b',machineId:null,createdAt:'2026-12-01T00:00:00Z',lastUsedAt:null,settings:{cpus:2,memoryMb:4096,network:true,idleStopMinutes:10},phase:null,error:null,viewer:false,startable:false,inUse:false,stoppedIdle:false,usage:null};
const computers=[
 {...base,id:'c1',name:'Scout computer',provider:'local-docker',providerLabel:'Local sandbox',canStop:true,idleStop:true,state:'running',viewer:true,usage:'idle 3 min · stops in 7 min'},
 {...base,id:'c2',name:'Web App agents',ownerKind:'project',ownerId:'p',provider:'agent37',providerLabel:'Agent37',canStop:true,idleStop:false,state:'stopped',settings:{...base.settings,size:'4x8'}},
 {...base,id:'c4',name:'Docs computer',provider:'github-codespaces',providerLabel:'GitHub Codespaces',canStop:true,idleStop:true,state:'running',viewer:true,usage:'idle 2 min · stops in 8 min',settings:{...base.settings,size:'basicLinux32gb',repository:'acme/web-app'}},
];
const f=window.computeFixture={calls:[],providers,signIn:null,
 theme:(isDark)=>applyThemeTokens({...DEFAULT_THEME,isDark}),
 finishSignIn:()=>{const pending=f.signIn;f.signIn=null;providers.boat={...providers.boat,connected:true,account:'octocat'};pending.resolve(providers.boat);}};
window.__TAURI_EVENT_PLUGIN_INTERNALS__={unregisterListener:()=>{}};
window.__TAURI_INTERNALS__={metadata:{currentWindow:{label:'main'},currentWebview:{label:'main'}},transformCallback:()=>0,unregisterCallback:()=>{},invoke:async(command,args={})=>{
 f.calls.push({command,...args,...(args.token?{token:'[redacted]'}:{})});
 switch(command){
  case 'computer_docker_status':return {available:true,engine:'docker-desktop',clientVersion:'29.1',serverVersion:'29.1',arch:'arm64',message:null,installUrl:null};
  case 'computer_machines':return {machines:[],hostedAvailable:false,image:'ghcr.io/jackalope-dev/jackalope-computer:0.1.0-abc'};
  case 'computer_list':return computers;
  case 'computer_status':return null;
  case 'computer_preferences':return {keepRunningOnQuit:false,keepApiKeysOnDevice:false};
  case 'computer_agent_credentials':return [];
  case 'computer_providers':return Object.values(providers);
  case 'computer_provider_usage':return args.id==='agent37'?{totalUsd:4.21,periodStart:'2026-12-01',computers:{c2:1.37}}:null;
  case 'computer_provider_token':
   if(args.token?.startsWith('FlyV1 '))throw new Error('The fixture should never receive a Fly.io token.');
   providers[args.id]={...providers[args.id],connected:true,account:'acme'};return providers[args.id];
  case 'computer_provider_oauth_begin':return 'https://boat.dev/api/boat/oauth2/authorize?client_id=fixture';
  case 'computer_provider_oauth_complete':return new Promise((resolve,reject)=>{f.signIn={resolve,reject};});
  case 'computer_provider_oauth_cancel':if(f.signIn){f.signIn.reject(new Error('Boat sign-in was canceled.'));f.signIn=null;}return null;
  case 'computer_provider_check':providers[args.id]={...providers[args.id],connected:true,detail:null,command:null};return providers[args.id];
  case 'computer_provider_disconnect':
   if(providers[args.id].computers)throw new Error('Delete your '+providers[args.id].label+' computer before disconnecting.');
   providers[args.id]={...providers[args.id],connected:false,account:null};return providers[args.id];
  case 'computer_provider_repositories':return repositories;
  case 'computer_prepare':
   if(location.search.includes('gitlab'))throw new Error("This project's origin is on gitlab.com, not GitHub. Codespaces are made from a repository on github.com.");
   return {...args.settings,repository:args.settings.repository??'acme/web-app'};
  case 'computer_configure':return {...base,id:'c3',name:'Scout computer',provider:args.provider,providerLabel:providers[args.provider]?.label,canStop:true,idleStop:false,state:'not-created',settings:args.settings};
  case 'computer_start':return {...base,id:'c3',name:'Scout computer',provider:'agent37',state:'starting',phase:'Starting'};
  case 'plugin:opener|open_url':return null;
  default:return null;
 }
}};
const bot=location.search.includes('bot');
const project=location.search.includes('project');
ReactDOM.createRoot(document.getElementById('root')).render(React.createElement('main',{className:'settings-section',style:{padding:24}},
 React.createElement('p',{style:{position:'fixed',bottom:0,right:4,zIndex:90,fontSize:10,pointerEvents:'none'}},'Browser fixture only; no provider is reached'),
 bot?React.createElement(BotComputerSettings,{bot:{id:'b',name:'Scout'}}):project?React.createElement(ProjectComputerSettings,{project:{id:'p',name:'Web App'}}):React.createElement(ComputersSettings)));
`;
const browser = await chromium.launch({
  channel: process.env.UI_BROWSER_CHANNEL ?? (process.platform === 'win32' ? 'msedge' : 'chrome'),
  headless: true,
});
const theme = (page, dark) => page.evaluate((value) => window.computeFixture.theme(value), dark);
const noOverflow = async (page, width) => {
  const overflow = await page.evaluate(
    () => document.documentElement.scrollWidth - document.documentElement.clientWidth,
  );
  assert.ok(overflow <= 1, `Horizontal overflow at ${width}px: ${overflow}`);
};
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
  await theme(page, false);

  // Every provider shows its price, regions, connection and how many computers use it.
  const card = (name) => page.getByRole('article', { name });
  await card('Agent37').getByText('Connected').waitFor();
  for (const name of ['Agent37', 'Boat', 'GitHub Codespaces', 'Fly.io Sprites']) {
    await card(name).getByText('Price').waitFor();
    await card(name).getByText('Regions').waitFor();
  }
  await card('Agent37').getByText('$4.21').waitFor();
  await card('Agent37').getByText('1 computer').waitFor();
  await card('Boat').getByText('From $0.018/h · $20 a month minimum plan · 7-day trial').waitFor();
  await card('Boat').getByText('Not connected').waitFor();

  // The computers list names each computer's provider and its spend.
  await page.getByText('Agent37 · $1.37 this month', { exact: false }).waitFor();
  await page.getByText('Local sandbox', { exact: false }).first().waitFor();
  await page.getByText('GitHub Codespaces · acme/web-app', { exact: false }).waitFor();

  for (const width of [1280, 960, 680]) {
    await page.setViewportSize({ width, height: width === 1280 ? 840 : 640 });
    for (const dark of [false, true]) {
      await theme(page, dark);
      await noOverflow(page, width);
      await page.screenshot({
        path: `${output}/settings-${width}-${dark ? 'dark' : 'light'}.png`,
        fullPage: true,
      });
    }
  }
  await page.setViewportSize({ width: 1280, height: 840 });
  await theme(page, false);

  // A pasted Fly.io token is refused before anything is sent.
  const sprites = card('Fly.io Sprites');
  const tokenField = sprites.getByLabel('Sprites token');
  await tokenField.fill('FlyV1 fm2_fixture');
  await sprites
    .getByText("That's a Fly.io token. Create a Sprites token at sprites.dev instead.")
    .waitFor();
  assert.ok(await sprites.getByRole('button', { name: 'Connect' }).isDisabled());
  await sprites.screenshot({ path: `${output}/sprites-fly-token.png` });
  await tokenField.fill('acme/1234/abcd/fixture');
  await sprites.getByRole('button', { name: 'Connect' }).click();
  await sprites.getByText('Connected as acme').waitFor();
  assert.equal(
    await sprites.getByText('cannot create Fly.io Sprites computers yet', { exact: false }).count(),
    0,
  );
  const tokenCalls = await page.evaluate(() =>
    window.computeFixture.calls.filter((call) => call.command === 'computer_provider_token'),
  );
  assert.deepEqual(tokenCalls, [
    { command: 'computer_provider_token', id: 'fly-sprites', token: '[redacted]' },
  ]);

  // Boat signs in through the browser; Cancel stops the wait.
  const boat = card('Boat');
  await boat.getByRole('button', { name: 'Sign in with Boat' }).click();
  await boat.getByText('Waiting for Boat…', { exact: false }).waitFor();
  await boat.screenshot({ path: `${output}/boat-waiting.png` });
  await page.waitForFunction(() => window.computeFixture.signIn);
  await boat.getByRole('button', { name: 'Cancel' }).click();
  await boat.getByRole('button', { name: 'Sign in with Boat' }).waitFor();
  assert.equal(await boat.getByRole('alert').count(), 0, 'a canceled sign-in is not an error');
  await boat.getByRole('button', { name: 'Sign in with Boat' }).click();
  await boat.getByText('Waiting for Boat…', { exact: false }).waitFor();
  await page.waitForFunction(() => window.computeFixture.signIn);
  await page.evaluate(() => window.computeFixture.finishSignIn());
  await boat.getByText('Connected as octocat').waitFor();
  assert.equal(
    await boat.getByText('cannot create Boat computers yet', { exact: false }).count(),
    0,
    'Boat creates computers',
  );

  // Codespaces shows the exact command for the missing scope, then checks again.
  const codespaces = card('GitHub Codespaces');
  await codespaces
    .getByText('gh auth refresh -h github.com -s codespace', { exact: true })
    .waitFor();
  await codespaces.getByRole('button', { name: 'Copy command' }).waitFor();
  await codespaces.screenshot({ path: `${output}/codespaces-scope.png` });
  await codespaces.getByRole('button', { name: 'Check again' }).click();
  await codespaces.getByText('Connected as octocat').waitFor();

  // Disconnect lives in the card's options menu and works from the keyboard.
  await sprites.getByRole('button', { name: 'Fly.io Sprites options' }).focus();
  await page.keyboard.press('Enter');
  await page.getByRole('menuitem', { name: 'Disconnect…' }).waitFor();
  await page.keyboard.press('Enter');
  const confirm = page.getByRole('dialog', { name: 'Disconnect Fly.io Sprites?' });
  await confirm.waitFor();
  await confirm.getByRole('button', { name: 'Disconnect' }).click();
  await sprites.getByText('Not connected').waitFor();
  // One in use refuses with the reason.
  await card('Agent37').getByRole('button', { name: 'Agent37 options' }).click();
  await page.getByRole('menuitem', { name: 'Disconnect…' }).click();
  const refuse = page.getByRole('dialog', { name: 'Disconnect Agent37?' });
  await refuse.getByRole('button', { name: 'Disconnect' }).click();
  await refuse.getByText('Delete your Agent37 computer before disconnecting.').waitFor();
  await page.keyboard.press('Escape');
  await page.screenshot({ path: `${output}/settings-connected-light.png`, fullPage: true });

  // The chooser lists this device's options, then every provider; keyboard picks one.
  await page.goto(`${url}/?bot`, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await theme(page, false);
  const chooser = page.getByRole('group', { name: 'Computer' });
  await chooser.getByRole('button', { name: /Agent37/ }).waitFor();
  const names = await chooser
    .getByRole('button')
    .evaluateAll((buttons) =>
      buttons.map((button) => button.querySelector('.ui-choice-title')?.textContent),
    );
  assert.deepEqual(names, [
    'None',
    'Local sandbox',
    'Your cloud machine',
    'Agent37',
    'Boat',
    'GitHub Codespaces',
    'Fly.io Sprites',
  ]);
  await chooser.getByRole('button', { name: /Agent37/ }).focus();
  await page.keyboard.press('Space');
  assert.equal(
    await chooser.getByRole('button', { name: /Agent37/ }).getAttribute('aria-pressed'),
    'true',
  );
  const sizes = page.getByRole('group', { name: 'Size' });
  await sizes.getByText('$0.0068/h while running').waitFor();
  assert.equal(
    await sizes.getByRole('button', { name: /2 vCPU · 4 GB/ }).getAttribute('aria-pressed'),
    'true',
    'the default size starts chosen',
  );
  await sizes.getByRole('button', { name: /4 vCPU · 8 GB/ }).click();
  for (const width of [1280, 680]) {
    await page.setViewportSize({ width, height: width === 1280 ? 840 : 640 });
    for (const dark of [false, true]) {
      await theme(page, dark);
      await noOverflow(page, width);
      await page.screenshot({
        path: `${output}/chooser-${width}-${dark ? 'dark' : 'light'}.png`,
        fullPage: true,
      });
    }
  }
  await page.setViewportSize({ width: 1280, height: 840 });
  await theme(page, false);
  await page.getByRole('button', { name: 'Create and start' }).click();
  await page.waitForFunction(() =>
    window.computeFixture.calls.some((call) => call.command === 'computer_start'),
  );
  const configured = await page.evaluate(() =>
    window.computeFixture.calls.find((call) => call.command === 'computer_configure'),
  );
  assert.equal(configured.provider, 'agent37');
  assert.equal(configured.settings.size, '4x8');

  // A connected Boat offers its sizes and creates a computer there.
  await page.goto(`${url}/?bot&boat-connected`, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await theme(page, false);
  await page.getByRole('group', { name: 'Computer' }).getByRole('button', { name: /Boat/ }).click();
  const boatSizes = page.getByRole('group', { name: 'Size' });
  await boatSizes.getByText('$0.036/h while running').waitFor();
  assert.equal(
    await boatSizes.getByRole('button', { name: /4 vCPU · 8 GB/ }).getAttribute('aria-pressed'),
    'true',
    "Boat's default size starts chosen",
  );
  await boatSizes.getByRole('button', { name: /2 vCPU · 4 GB/ }).click();
  for (const dark of [false, true]) {
    await theme(page, dark);
    await page.screenshot({
      path: `${output}/chooser-boat-${dark ? 'dark' : 'light'}.png`,
      fullPage: true,
    });
  }
  await theme(page, false);
  await page.getByRole('button', { name: 'Create and start' }).click();
  await page.waitForFunction(() =>
    window.computeFixture.calls.some((call) => call.command === 'computer_start'),
  );
  const boatConfigured = await page.evaluate(() =>
    window.computeFixture.calls.find((call) => call.command === 'computer_configure'),
  );
  assert.equal(boatConfigured.provider, 'boat');
  assert.equal(boatConfigured.settings.size, 'small');

  // An unconnected provider offers its connect action in place.
  await page.goto(`${url}/?bot`, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await theme(page, false);
  await page.getByRole('group', { name: 'Computer' }).getByRole('button', { name: /Boat/ }).click();
  await page.getByRole('button', { name: 'Sign in with Boat' }).waitFor();
  await page
    .getByRole('group', { name: 'Computer' })
    .getByRole('button', { name: /Fly.io Sprites/ })
    .click();
  await page.getByLabel('Sprites token').waitFor();
  await page.screenshot({ path: `${output}/chooser-connect-light.png`, fullPage: true });

  // A connected Sprites organization creates computers with its one shape.
  await page.goto(`${url}/?bot&sprites`, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await theme(page, false);
  await page
    .getByRole('group', { name: 'Computer' })
    .getByRole('button', { name: /Fly.io Sprites/ })
    .click();
  await page.getByText('8 vCPUs', { exact: false }).first().waitFor();
  assert.equal(await page.getByRole('group', { name: 'Size' }).count(), 0);
  for (const width of [1280, 680]) {
    await page.setViewportSize({ width, height: width === 1280 ? 840 : 640 });
    for (const dark of [false, true]) {
      await theme(page, dark);
      await noOverflow(page, width);
      await page.getByRole('button', { name: 'Create and start' }).waitFor();
      await page.evaluate(
        () => new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done))),
      );
      await page.screenshot({
        path: `${output}/chooser-sprites-${width}-${dark ? 'dark' : 'light'}.png`,
        fullPage: true,
      });
    }
  }
  await page.setViewportSize({ width: 1280, height: 840 });
  await theme(page, false);
  await page.getByRole('button', { name: 'Create and start' }).click();
  await page.waitForFunction(() =>
    window.computeFixture.calls.some((call) => call.command === 'computer_start'),
  );
  const spritesConfigured = await page.evaluate(() =>
    window.computeFixture.calls.find((call) => call.command === 'computer_configure'),
  );
  assert.equal(spritesConfigured.provider, 'fly-sprites');
  assert.equal(spritesConfigured.settings.size ?? null, null);

  // A bot's codespace is made from a repository the person picks: searched, or typed.
  await page.goto(`${url}/?bot&connected`, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await theme(page, false);
  await page
    .getByRole('group', { name: 'Computer' })
    .getByRole('button', { name: /GitHub Codespaces/ })
    .click();
  const repository = page.getByRole('group', { name: 'Repository' });
  await repository.getByRole('button', { name: /acme\/web-app/ }).waitFor();
  const create = page.getByRole('button', { name: 'Create and start' });
  assert.ok(await create.isDisabled(), 'a codespace needs a repository first');
  const search = repository.getByRole('searchbox', { name: 'Search your repositories' });
  await search.fill('terraform');
  await repository.getByRole('button', { name: /acme\/infrastructure/ }).waitFor();
  assert.equal(await repository.getByRole('button', { name: /acme\/web-app/ }).count(), 0);
  await search.fill('octo/new-repo');
  await repository.getByText('Use this repository').waitFor();
  await search.fill('web');
  await repository.getByRole('button', { name: /acme\/web-app/ }).focus();
  await page.keyboard.press('Space');
  assert.equal(
    await repository.getByRole('button', { name: /acme\/web-app/ }).getAttribute('aria-pressed'),
    'true',
  );
  await search.fill('');
  assert.ok(!(await create.isDisabled()));
  await page
    .getByRole('group', { name: 'Size' })
    .getByRole('button', { name: /4 cores/ })
    .click();
  for (const width of [1280, 680]) {
    await page.setViewportSize({ width, height: width === 1280 ? 840 : 640 });
    for (const dark of [false, true]) {
      await theme(page, dark);
      await noOverflow(page, width);
      await page.screenshot({
        path: `${output}/codespaces-repository-${width}-${dark ? 'dark' : 'light'}.png`,
        fullPage: true,
      });
    }
  }
  await page.setViewportSize({ width: 1280, height: 840 });
  await theme(page, false);
  await create.click();
  await page.waitForFunction(() =>
    window.computeFixture.calls.some((call) => call.command === 'computer_start'),
  );
  const codespace = await page.evaluate(() =>
    window.computeFixture.calls.find((call) => call.command === 'computer_configure'),
  );
  assert.equal(codespace.provider, 'github-codespaces');
  assert.equal(codespace.settings.repository, 'acme/web-app');
  assert.equal(codespace.settings.size, 'standardLinux32gb');

  // A project's codespace uses the project's own repository, or says why it cannot.
  await page.goto(`${url}/?project&connected`, { waitUntil: 'domcontentloaded', timeout: 60000 });
  await theme(page, false);
  await page
    .getByRole('group', { name: 'Agents run on' })
    .getByRole('button', { name: /GitHub Codespaces/ })
    .click();
  await page.getByText('this project’s repository', { exact: false }).waitFor();
  await page.getByText('acme/web-app', { exact: true }).waitFor();
  assert.equal(await page.getByRole('group', { name: 'Repository' }).count(), 0);
  assert.ok(!(await page.getByRole('button', { name: 'Create and start' }).isDisabled()));
  await page.screenshot({ path: `${output}/codespaces-project-light.png`, fullPage: true });
  await page.goto(`${url}/?project&connected&gitlab`, {
    waitUntil: 'domcontentloaded',
    timeout: 60000,
  });
  await theme(page, true);
  await page
    .getByRole('group', { name: 'Agents run on' })
    .getByRole('button', { name: /GitHub Codespaces/ })
    .click();
  await page.getByText("This project's origin is on gitlab.com", { exact: false }).waitFor();
  assert.ok(await page.getByRole('button', { name: 'Create and start' }).isDisabled());
  await page.screenshot({ path: `${output}/codespaces-project-gitlab-dark.png`, fullPage: true });
  assert.deepEqual(errors, []);
  console.log('Compute providers fixture passed; screenshots in', output);
} finally {
  await browser.close();
  await server?.close();
}
