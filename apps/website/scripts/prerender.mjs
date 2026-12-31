import { appendFile, mkdir, readdir, readFile, rm, writeFile } from 'node:fs/promises';
import { dirname, resolve, sep } from 'node:path';
import { createServer, loadEnv } from 'vite';
import { verifySeo } from './verify-seo.mjs';

const server = await createServer({
  mode: 'production',
  server: { middlewareMode: true, watch: null },
  appType: 'custom',
});
try {
  const { render } = await server.ssrLoadModule('/src/entry-server.tsx');
  const { pageHtml, routes, mirrorHeaderRules, movedPages } =
    await server.ssrLoadModule('/src/seo.ts');
  const { siteOrigin, pages } = await server.ssrLoadModule('/src/content.ts');
  const env = loadEnv('production', process.cwd(), 'VITE_');
  const origin = new URL(env.VITE_SITE_URL || siteOrigin).origin;
  const { applyThemeTokens } = await server.ssrLoadModule('@jackalope/brand/theme');
  const { DEFAULT_WEBSITE_THEME } = await server.ssrLoadModule('/src/theme.ts');
  const tokens = new Map();
  const previousDocument = globalThis.document;
  try {
    globalThis.document = {
      documentElement: { style: { setProperty: (name, value) => tokens.set(name, value) } },
    };
    applyThemeTokens(DEFAULT_WEBSITE_THEME);
  } finally {
    if (previousDocument === undefined) delete globalThis.document;
    else globalThis.document = previousDocument;
  }
  const themeStyle = [...tokens].map(([name, value]) => `${name}:${value}`).join(';');
  let template = '';
  const templatePath = resolve('dist/index.html');
  for (let attempt = 0; attempt < 10; attempt++) {
    try {
      template = await readFile(templatePath, 'utf8');
      break;
    } catch (error) {
      if (attempt === 9) throw error;
      await new Promise((r) => setTimeout(r, 100));
    }
  }
  // The entry stylesheet holds the shell and the home page. Inlining it lets the first
  // paint happen with the HTML alone. Every other page loads in a lazy chunk, so its page
  // links that chunk's stylesheet (shared and cached) and preloads its code.
  const manifestPath = resolve('dist/.vite/manifest.json');
  const manifest = JSON.parse(await readFile(manifestPath, 'utf8'));
  await rm(resolve('dist/.vite'), { recursive: true, force: true });
  const chunkFiles = (key, seen = new Set()) => {
    const chunk = manifest[key];
    if (!chunk || seen.has(key)) return { js: [], css: [] };
    seen.add(key);
    const nested = (chunk.imports ?? []).map((name) => chunkFiles(name, seen));
    return {
      js: [chunk.file, ...nested.flatMap((files) => files.js)],
      css: [...(chunk.css ?? []), ...nested.flatMap((files) => files.css)],
    };
  };
  const entry = chunkFiles('index.html');
  const lazyPages = chunkFiles('src/pages.tsx');
  if (!entry.css.length || !lazyPages.js.length) throw new Error('Unexpected build manifest.');
  let inlined = template;
  for (const file of entry.css) {
    const link = `<link rel="stylesheet" crossorigin href="/${file}">`;
    if (!inlined.includes(link)) throw new Error(`The built page does not link ${file}.`);
    const css = (await readFile(resolve('dist', file), 'utf8')).replaceAll('</style', '<\\/style');
    inlined = inlined.replace(link, `<style>${css}</style>`);
  }
  const pageAssets = [
    ...lazyPages.css
      .filter((file) => !entry.css.includes(file))
      .map((file) => `<link rel="stylesheet" crossorigin href="/${file}">`),
    ...lazyPages.js
      .filter((file) => !entry.js.includes(file))
      .map((file) => `<link rel="modulepreload" crossorigin href="/${file}">`),
  ].join('');
  const otherTemplate = inlined.replace('</head>', `${pageAssets}</head>`);
  for (const path of [...routes, '/404/']) {
    const html = pageHtml(path === '/' ? inlined : otherTemplate, path, origin, env)
      .replace('</head>', `<style>:root{${themeStyle}}</style></head>`)
      .replace('<div id="root"></div>', `<div id="root">${render(path)}</div>`);
    const target = resolve('dist', path === '/404/' ? '404.html' : `${path.slice(1)}index.html`);
    await mkdir(dirname(target), { recursive: true });
    await writeFile(target, html);
  }
  // Static assets' auto-trailing-slash answers /page with a temporary 307; list a
  // permanent redirect for every prerendered page so search engines keep one URL.
  for (const [from, to] of Object.entries(movedPages)) {
    if (routes.includes(from) || !routes.includes(to))
      throw new Error(`Moved page ${from} must not be a route and must point at one.`);
  }
  await writeFile(
    resolve('dist/_redirects'),
    `${[
      ...Object.entries(movedPages).flatMap(([from, to]) => [
        `${from.slice(0, -1)} ${to} 301`,
        `${from} ${to} 301`,
      ]),
      ...routes
        .filter((path) => path !== '/' && path.endsWith('/'))
        .map((path) => `${path.slice(0, -1)} ${path} 301`),
    ].join('\n')}\n`,
  );
  const published = (await readdir(resolve('dist'), { recursive: true })).map((name) =>
    name.split(sep).join('/'),
  );
  await appendFile(resolve('dist/_headers'), `\n${mirrorHeaderRules(published, origin)}`);
  console.log(`Prerendered ${routes.length} routes and the not-found page.`);
  await verifySeo(resolve('dist'), pages, origin);
} finally {
  await server.close();
}
