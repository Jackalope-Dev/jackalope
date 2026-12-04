import { createHash } from 'node:crypto';
import { readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath, pathToFileURL } from 'node:url';

// Tells IndexNow (Bing, Yandex and others) about pages a deploy added or changed.
// Run by .github/workflows/website-indexnow.yml after Workers Builds deploys master:
//
//   node scripts/indexnow.mjs snapshot <origin> <file>   hash every live sitemap page
//   node scripts/indexnow.mjs submit <origin> <state> [baseline]
//
// `submit` compares the live pages with <state>, the hashes recorded at the last
// successful submission, and submits only new or changed pages. Without a state it
// compares with [baseline], a snapshot taken before the deploy went live; without
// either it records the current hashes and submits nothing. The state is written
// only after IndexNow accepts the submission, so a failed submission is retried by
// the next deploy rather than lost.

const ENDPOINT = 'https://api.indexnow.org/indexnow';
const BATCH = 10000;
const publicDir = fileURLToPath(new URL('../public/', import.meta.url));

/** The site's key: the public/<key>.txt file whose content is its own name. */
export function indexNowKey(directory = publicDir) {
  const keys = readdirSync(directory)
    .map((name) => name.match(/^([0-9a-f]{32})\.txt$/)?.[1])
    .filter((key) => key && readFileSync(`${directory}/${key}.txt`, 'utf8').trim() === key);
  if (keys.length !== 1) throw new Error(`Expected one IndexNow key file, found ${keys.length}.`);
  return keys[0];
}

export const sitemapUrls = (xml) =>
  [...xml.matchAll(/<loc>([^<]+)<\/loc>/g)].map((match) => match[1].replace(/&amp;/g, '&'));

/**
 * What makes a page worth resubmitting: its search metadata and main content. Shared
 * chrome, structured data and hashed asset names change with unrelated deploys.
 */
export function pageHash(html) {
  const head = [
    /<title>[\s\S]*?<\/title>/,
    /<meta name="description"[^>]*>/,
    /<meta name="robots"[^>]*>/,
    /<link rel="canonical"[^>]*>/,
  ].map((pattern) => html.match(pattern)?.[0] ?? '');
  const main = html.match(/<main[\s>][\s\S]*<\/main>/)?.[0] ?? html;
  const content = [...head, main]
    .join('\n')
    .replace(/(\/assets\/[^"'\s)]+?)-[\w-]{8}(\.\w+)/g, '$1$2');
  return createHash('sha256').update(content).digest('hex');
}

/** Pages to submit: new or changed since `previous`. Nothing without a previous record. */
export function changedUrls(previous, current) {
  if (!previous) return [];
  return Object.keys(current).filter((url) => previous[url] !== current[url]);
}

/**
 * The state after a successful submission: the current hashes, keeping the recorded
 * hash for a page that could not be read so a later run still compares it.
 */
export const nextState = (previous, current, unreadable) => ({
  ...current,
  ...Object.fromEntries(
    unreadable.filter((url) => previous?.[url]).map((url) => [url, previous[url]]),
  ),
});

async function mapLimit(items, limit, task) {
  const results = new Array(items.length);
  let next = 0;
  await Promise.all(
    Array.from({ length: Math.min(limit, items.length) }, async () => {
      while (next < items.length) {
        const index = next++;
        results[index] = await task(items[index]);
      }
    }),
  );
  return results;
}

/** Hashes of every live sitemap page; pages that do not answer 200 are listed separately. */
export async function snapshot(origin, fetcher = fetch) {
  const get = (url) =>
    fetcher(url, {
      signal: AbortSignal.timeout(30000),
      headers: { accept: 'text/html', 'cache-control': 'no-cache' },
    });
  const sitemap = await get(new URL('/sitemap.xml', origin));
  if (!sitemap.ok) throw new Error(`sitemap.xml answered ${sitemap.status}`);
  const urls = sitemapUrls(await sitemap.text()).filter(
    (url) => new URL(url).origin === new URL(origin).origin,
  );
  const pages = await mapLimit(urls, 8, async (url) => {
    const response = await get(url).catch(() => undefined);
    return response?.status === 200 ? pageHash(await response.text()) : undefined;
  });
  return {
    hashes: Object.fromEntries(
      urls.flatMap((url, index) => (pages[index] ? [[url, pages[index]]] : [])),
    ),
    unreadable: urls.filter((_, index) => !pages[index]),
  };
}

/** Submits URLs in batches; resolves only when IndexNow accepts every batch (200 or 202). */
export async function submit(urls, { origin, key, fetcher = fetch }) {
  const { host } = new URL(origin);
  for (let start = 0; start < urls.length; start += BATCH) {
    const response = await fetcher(ENDPOINT, {
      method: 'POST',
      signal: AbortSignal.timeout(30000),
      headers: { 'content-type': 'application/json; charset=utf-8' },
      body: JSON.stringify({
        host,
        key,
        keyLocation: `${new URL(origin).origin}/${key}.txt`,
        urlList: urls.slice(start, start + BATCH),
      }),
    });
    if (response.status !== 200 && response.status !== 202)
      throw new Error(`IndexNow answered ${response.status}: ${await response.text()}`);
  }
}

const readJson = (file) => {
  try {
    return JSON.parse(readFileSync(file, 'utf8'));
  } catch (error) {
    if (error.code === 'ENOENT') return undefined;
    throw error;
  }
};

if (process.argv[1] && import.meta.url === pathToFileURL(process.argv[1]).href) {
  const [command, origin, file, baselineFile] = process.argv.slice(2);
  if (command === 'snapshot' && origin && file) {
    const { hashes, unreadable } = await snapshot(origin);
    writeFileSync(file, `${JSON.stringify(hashes, null, 2)}\n`);
    console.log(`Hashed ${Object.keys(hashes).length} pages; ${unreadable.length} unreadable.`);
  } else if (command === 'submit' && origin && file) {
    const key = indexNowKey();
    const state = readJson(file);
    const previous = state ?? (baselineFile ? readJson(baselineFile) : undefined);
    const { hashes, unreadable } = await snapshot(origin);
    for (const url of unreadable) console.warn(`Skipped ${url}: it did not answer 200.`);
    const urls = changedUrls(previous, hashes);
    if (!previous) console.log('No earlier hashes: recording a baseline without submitting.');
    if (urls.length) {
      await submit(urls, { origin, key });
      console.log(`Submitted ${urls.length} new or changed pages:\n${urls.join('\n')}`);
    } else if (previous) console.log('No new or changed pages.');
    writeFileSync(file, `${JSON.stringify(nextState(previous, hashes, unreadable), null, 2)}\n`);
  } else {
    console.error(
      'Usage: indexnow.mjs snapshot <origin> <file> | submit <origin> <state> [baseline]',
    );
    process.exit(2);
  }
}
