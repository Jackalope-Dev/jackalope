import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import test from 'node:test';
import {
  changedUrls,
  indexNowKey,
  nextState,
  pageHash,
  sitemapUrls,
  snapshot,
  submit,
} from '../scripts/indexnow.mjs';

const page = (body, { title = 'Guide', assets = 'index-CFZ-VI2n' } = {}) =>
  `<html><head><title>${title}</title><meta name="description" content="About it" />` +
  `<script type="module" src="/assets/${assets}.js"></script>` +
  `<script type="application/ld+json">{"deploy":"${assets}"}</script></head>` +
  `<body><header>Menu</header><main id="main">${body}<img src="/assets/map-a1B2c3D4.png"></main>` +
  `<footer>Footer ${assets}</footer></body></html>`;

test('the committed key file is the one IndexNow key and serves its own name', () => {
  const key = indexNowKey();
  assert.match(key, /^[0-9a-f]{32}$/);
  const directory = mkdtempSync(join(tmpdir(), 'indexnow-'));
  writeFileSync(join(directory, `${key}.txt`), `${key}\n`);
  writeFileSync(join(directory, `${'0'.repeat(32)}.txt`), 'something else');
  assert.equal(indexNowKey(directory), key);
  writeFileSync(join(directory, `${'1'.repeat(32)}.txt`), '1'.repeat(32));
  assert.throws(() => indexNowKey(directory), /found 2/);
});

test('page hashes follow metadata and main content, not asset names or shared chrome', () => {
  const base = pageHash(page('<h1>Fix it</h1>'));
  assert.equal(pageHash(page('<h1>Fix it</h1>', { assets: 'index-Zz9_x0Q1' })), base);
  assert.notEqual(pageHash(page('<h1>Fix it now</h1>')), base);
  assert.notEqual(pageHash(page('<h1>Fix it</h1>', { title: 'New title' })), base);
});

test('only new or changed pages are submitted, and a first run only records a baseline', () => {
  const current = { 'https://x.test/a/': '1', 'https://x.test/b/': '2', 'https://x.test/c/': '3' };
  assert.deepEqual(changedUrls(undefined, current), []);
  assert.deepEqual(
    changedUrls(
      { 'https://x.test/a/': '1', 'https://x.test/b/': 'old', 'https://x.test/gone/': '9' },
      current,
    ),
    ['https://x.test/b/', 'https://x.test/c/'],
  );
  assert.deepEqual(changedUrls(current, current), []);
});

test('a page that could not be read keeps its recorded hash', () => {
  assert.deepEqual(
    nextState(
      { 'https://x.test/a/': 'old', 'https://x.test/b/': 'old' },
      { 'https://x.test/b/': 'new' },
      ['https://x.test/a/', 'https://x.test/new/'],
    ),
    { 'https://x.test/a/': 'old', 'https://x.test/b/': 'new' },
  );
});

test('snapshot hashes same-origin sitemap pages and lists the ones that failed', async () => {
  const fetcher = async (url) => {
    const { pathname } = new URL(url);
    if (pathname === '/sitemap.xml')
      return new Response(
        '<urlset><url><loc>https://x.test/</loc></url><url><loc>https://x.test/missing/</loc></url>' +
          '<url><loc>https://elsewhere.test/</loc></url></urlset>',
      );
    return pathname === '/' ? new Response(page('Home')) : new Response('', { status: 404 });
  };
  assert.deepEqual(sitemapUrls('<loc>https://x.test/?a=1&amp;b=2</loc>'), [
    'https://x.test/?a=1&b=2',
  ]);
  assert.deepEqual(await snapshot('https://x.test', fetcher), {
    hashes: { 'https://x.test/': pageHash(page('Home')) },
    unreadable: ['https://x.test/missing/'],
  });
});

test('submission posts the IndexNow body and fails unless IndexNow accepts it', async () => {
  const requests = [];
  const accept = async (url, init) => {
    requests.push({ url, body: JSON.parse(init.body) });
    return new Response(null, { status: 202 });
  };
  await submit(['https://x.test/a/'], {
    origin: 'https://x.test',
    key: 'k'.repeat(32),
    fetcher: accept,
  });
  assert.deepEqual(requests, [
    {
      url: 'https://api.indexnow.org/indexnow',
      body: {
        host: 'x.test',
        key: 'k'.repeat(32),
        keyLocation: `https://x.test/${'k'.repeat(32)}.txt`,
        urlList: ['https://x.test/a/'],
      },
    },
  ]);
  await assert.rejects(
    submit(['https://x.test/a/'], {
      origin: 'https://x.test',
      key: 'k',
      fetcher: async () => new Response('Key not valid', { status: 403 }),
    }),
    /403/,
  );
});

test('the deploy workflow runs the change-scoped submission, never a full resubmission', () => {
  const workflow = readFileSync(
    new URL('../../../.github/workflows/website-indexnow.yml', import.meta.url),
    'utf8',
  );
  assert.match(workflow, /indexnow\.mjs submit/);
  assert.doesNotMatch(workflow, /schedule:/);
});
