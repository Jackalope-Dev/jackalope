import { guideMarkdown, guidePath, knowledgeFiles, knowledgeGuides } from '@jackalope/knowledge';
import { type Author, authorPath, authors, findAuthor, studioProducts } from './authors.ts';
import benchmarks from './benchmark-summary.json' with { type: 'json' };
import { blogImageSize, serializeBlogPost } from './blog-types.ts';
import { GITHUB_URL } from './community.ts';
import {
  changelogReleases,
  company,
  normalizePath,
  pages,
  posts,
  siteOrigin,
  tour,
  updates,
  updatesWith,
} from './content.ts';
import { type MarketingPage, marketingPages } from './marketing-content.ts';
import { platformDownloads } from './platform-downloads.ts';

const stripInlineLinks = (text: string) =>
  text.replace(/\[([^\]]+)\]\(((?:\/(?!\/)|https:\/\/)[^)\s]*)\)/g, '$1');
const escapeHtml = (value: string) =>
  value.replace(
    /[&<>"']/g,
    (character) =>
      ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[character] ||
      character,
  );
/** The share image; bump the version when the image changes so link previews refetch it. */
const SOCIAL_IMAGE = '/social-preview.png?v=3';
const SOCIAL_IMAGE_ALT =
  'Jackalope: Run your agents side by side. Codex, Claude Code, Gemini CLI and more, each in its own Git worktree.';

export const routes = pages.map((page) => page.path);

/** Retired URLs and the page that absorbed their content; each answers with a 301. */
export const movedPages: Record<string, string> = {
  '/blog/git-worktrees-for-ai-coding-agents/': '/git-worktrees-for-ai-agents/',
  '/blog/claude-code-and-codex-together/': '/guides/run-codex-and-claude-code-in-parallel/',
  '/guides/review-ai-generated-code/': '/blog/review-ai-generated-code-checklist/',
  '/compare/superset/': '/compare/paradev/',
  '/docs/': '/knowledge/',
  '/guides/': '/blog/',
  '/features/': '/parallel-coding-agents/',
};

function studioOwnedProducts(origin: string) {
  return [
    {
      '@type': 'SoftwareApplication',
      name: 'Jackalope',
      url: `${origin}/`,
    },
    ...studioProducts.map((product) => ({
      '@type': 'SoftwareApplication',
      name: product.name,
      url: product.url,
      description: product.description,
    })),
  ];
}

function personSchema(author: Author, origin: string) {
  return {
    '@type': 'Person',
    '@id': `${origin}${authorPath(author)}#person`,
    name: author.name,
    url: `${origin}${authorPath(author)}`,
    image: `${origin}${author.image}`,
    jobTitle: author.jobTitle,
    description: author.bio,
    sameAs: author.profiles.map((profile) => profile.url),
    worksFor: { '@type': 'Organization', name: company.name, url: company.url },
    ...(author.slug === 'caden-sumner' ? { owns: studioOwnedProducts(origin) } : {}),
  };
}
const indexablePages = pages.filter((page) => !page.noindex);

function lastModified(path: string) {
  const marketingPage = marketingPages.find((page) => page.path === path);
  if (marketingPage?.comparison) return marketingPage.comparison.reviewed;
  const marketingDate = marketingPage?.updated ?? marketingPage?.published;
  if (marketingDate) return marketingDate;
  const updated = pages.find((page) => page.path === path)?.updated;
  if (updated) return updated;
  if (path === '/knowledge/')
    return knowledgeGuides
      .map((guide) => guide.updated)
      .sort()
      .at(-1);
  if (path === '/tour/') return tour.published;
  if (path === '/changelog/') return updates[0]?.date;
  if (path === '/blog/')
    return posts
      .map((post) => post.updated ?? post.date)
      .sort()
      .at(-1);
  const author = authors.find((item) => path === authorPath(item));
  if (author)
    return posts
      .filter((post) => post.author === author.slug)
      .map((post) => post.updated ?? post.date)
      .sort()
      .at(-1);
  const post = posts.find((post) => path === `/blog/${post.slug}/`);
  return post?.updated ?? post?.date;
}

/**
 * `env` carries the build's download variables so structured data names only the
 * platforms the download page offers.
 */
export function pageHtml(
  html: string,
  path: string,
  origin = siteOrigin,
  env: Record<string, string | undefined> = {},
) {
  const normalized = normalizePath(path);
  const page = pages.find((item) => item.path === normalized);
  const post = posts.find((item) => normalized === `/blog/${item.slug}/`);
  const marketingPage = marketingPages.find((item) => item.path === normalized);
  const comparison = marketingPage?.comparison;
  const guide = knowledgeGuides.find((item) => normalized === guidePath(item.slug));
  const postAuthor = findAuthor(post?.author);
  const profile = authors.find((item) => normalized === authorPath(item));
  const title = page?.title || 'Page not found | Jackalope';
  const description = page?.description || 'Find your way back to Jackalope.';
  const url = `${origin}${normalized}`;
  const isArticle = Boolean(post || guide || comparison || normalized.startsWith('/guides/'));
  // A post's own cover replaces the site image in link previews and its structured data.
  const socialImage = post?.image?.url ?? `${origin}${SOCIAL_IMAGE}`;
  const socialImageAlt = post?.image?.alt ?? SOCIAL_IMAGE_ALT;
  const socialImageSize = post?.image ? blogImageSize(post.image) : { width: 1200, height: 630 };
  const postSchemaImage =
    post?.image && socialImageSize
      ? { '@type': 'ImageObject', url: socialImage, ...socialImageSize }
      : socialImage;
  const graph: Record<string, unknown>[] = [
    {
      '@type': 'Organization',
      '@id': `${origin}/#organization`,
      name: 'Jackalope',
      // "Jackalope" alone also names the folklore animal; these tie the brand to the product.
      alternateName: 'Jackalope AI',
      url: `${origin}/`,
      description:
        'Jackalope makes a desktop app for AI coding agents: run Codex, Claude Code, Gemini CLI and more in parallel, each in its own Git worktree, and review every change.',
      logo: { '@type': 'ImageObject', url: `${origin}/icon-256.png`, width: 256, height: 256 },
      sameAs: [
        GITHUB_URL,
        'https://x.com/JackalopeDotDev',
        'https://www.reddit.com/r/JackalopeDev/',
      ],
      parentOrganization: {
        '@type': 'Organization',
        name: company.name,
        url: company.url,
        founder: {
          '@type': 'Person',
          name: 'Caden Sumner',
          url: 'https://cadensumner.com/',
        },
        owns: studioOwnedProducts(origin),
      },
    },
    {
      '@type': 'WebSite',
      '@id': `${origin}/#website`,
      name: 'Jackalope',
      alternateName: new URL(origin).hostname,
      url: `${origin}/`,
      inLanguage: 'en',
      publisher: { '@id': `${origin}/#organization` },
    },
    {
      '@type': post
        ? 'BlogPosting'
        : profile
          ? 'ProfilePage'
          : comparison
            ? 'Article'
            : isArticle
              ? 'TechArticle'
              : normalized === '/blog/' ||
                  normalized === '/changelog/' ||
                  normalized === '/agents/' ||
                  normalized === '/knowledge/' ||
                  normalized === '/compare/'
                ? 'CollectionPage'
                : 'WebPage',
      '@id': url,
      url,
      name: title,
      headline: post?.title || guide?.title || marketingPage?.headline || title,
      description,
      inLanguage: 'en',
      isPartOf: { '@id': `${origin}/#website` },
      ...(comparison
        ? {
            datePublished: comparison.published,
            dateModified: comparison.reviewed,
            author: { '@id': `${origin}/#organization` },
            publisher: { '@id': `${origin}/#organization` },
            image: `${origin}${SOCIAL_IMAGE}`,
            mainEntityOfPage: url,
            citation: comparison.sources.map((source) => source.href),
            about: [
              { '@type': 'SoftwareApplication', name: 'Jackalope', url: origin },
              {
                '@type': 'SoftwareApplication',
                name: comparison.name,
                url: comparison.sources[0].href,
              },
            ],
          }
        : post
          ? {
              datePublished: post.date,
              dateModified: post.updated ?? post.date,
              author: postAuthor
                ? personSchema(postAuthor, origin)
                : { '@type': 'Organization', name: company.name, url: company.url },
              publisher: { '@id': `${origin}/#organization` },
              image: postSchemaImage,
              mainEntityOfPage: url,
            }
          : profile
            ? {
                mainEntity: personSchema(profile, origin),
                hasPart: posts
                  .filter((entry) => entry.author === profile.slug)
                  .map((entry) => ({
                    '@type': 'BlogPosting',
                    headline: entry.title,
                    url: `${origin}/blog/${entry.slug}/`,
                    datePublished: entry.date,
                  })),
              }
            : isArticle || marketingPage?.published
              ? {
                  ...(marketingPage?.published && {
                    datePublished: marketingPage.published,
                    dateModified: marketingPage.updated ?? marketingPage.published,
                  }),
                  author: { '@type': 'Organization', name: company.name, url: company.url },
                  publisher: { '@id': `${origin}/#organization` },
                  image: `${origin}${SOCIAL_IMAGE}`,
                  mainEntityOfPage: url,
                }
              : {}),
    },
  ];
  if (normalized === '/' || normalized === '/download/') {
    graph.push({
      '@type': 'SoftwareApplication',
      '@id': `${origin}/#application`,
      name: 'Jackalope',
      alternateName: 'Jackalope AI',
      url: `${origin}/`,
      applicationCategory: 'DeveloperApplication',
      // macOS and Linux always have public release builds; Windows is listed once configured.
      operatingSystem: platformDownloads(env)
        .filter((platform) => platform.url || platform.id !== 'windows')
        .map((platform) => platform.name)
        .join(', '),
      downloadUrl: `${origin}/download/`,
      // The account is free and the app is not sold; model access is the user's own.
      offers: { '@type': 'Offer', price: '0', priceCurrency: 'USD' },
      sameAs: [GITHUB_URL],
      description,
      image: `${origin}${SOCIAL_IMAGE}`,
      featureList: [
        'Parallel coding-agent tasks',
        'Isolated Git worktrees',
        'Project context and MCP connections',
        'Snapshot-bound code review evidence',
        'Recurring tasks and reusable workflows',
        'Agent account profiles and reported usage',
        'Automatic task guidance and agent selection',
        'Local change monitors without model calls',
        'Interactive codebase map and change impact',
        'Built-in browser automation and accessibility audits',
      ],
      publisher: { '@id': `${origin}/#organization` },
    });
    graph[2].mainEntity = { '@id': `${origin}/#application` };
  }
  if (page && normalized !== '/') {
    const ancestors = [
      { name: 'Jackalope', item: `${origin}/` },
      ...(post || profile ? [{ name: 'Field notes', item: `${origin}/blog/` }] : []),
      ...(guide ? [{ name: 'Knowledgebase', item: `${origin}/knowledge/` }] : []),
      ...(normalized.startsWith('/agents/') && normalized !== '/agents/'
        ? [{ name: 'Agents', item: `${origin}/agents/` }]
        : []),
      ...(normalized.startsWith('/compare/') && normalized !== '/compare/'
        ? [{ name: 'Compare workflows', item: `${origin}/compare/` }]
        : []),
      {
        name:
          post?.title ||
          profile?.name ||
          guide?.shortTitle ||
          title.replace(/ [|:] Jackalope$/, ''),
        item: url,
      },
    ];
    graph[2].breadcrumb = { '@id': `${url}#breadcrumbs` };
    graph.push({
      '@type': 'BreadcrumbList',
      '@id': `${url}#breadcrumbs`,
      itemListElement: ancestors.map((entry, index) => ({
        '@type': 'ListItem',
        position: index + 1,
        ...entry,
      })),
    });
  }
  const guideFaq = guide?.sections
    .filter((section) => section.question.trim().endsWith('?') && section.paragraphs.length > 0)
    .map((section) => ({
      question: section.question,
      answer: section.paragraphs.map(stripInlineLinks).join(' '),
    }));
  const faq = post?.faq ?? marketingPage?.faqs ?? guideFaq;
  if (faq && faq.length >= 2) {
    graph.push({
      '@type': 'FAQPage',
      '@id': `${url}#faq`,
      mainEntity: faq.map((entry) => ({
        '@type': 'Question',
        name: entry.question,
        acceptedAnswer: { '@type': 'Answer', text: entry.answer },
      })),
    });
  }
  if (normalized === '/blog/') {
    graph.push({
      '@type': 'ItemList',
      itemListElement: posts.map((entry, index) => ({
        '@type': 'ListItem',
        position: index + 1,
        url: `${origin}/blog/${entry.slug}/`,
        name: entry.title,
      })),
    });
  }
  if (normalized === '/tour/') {
    graph.push({
      '@type': 'VideoObject',
      '@id': `${url}#video`,
      name: tour.title,
      description: tour.description,
      thumbnailUrl: `${origin}${tour.poster}`,
      uploadDate: tour.published,
      duration: `PT${tour.durationSeconds}S`,
      contentUrl: `${origin}${tour.video}`,
      transcript: tour.transcript,
      inLanguage: 'en',
      publisher: { '@id': `${origin}/#organization` },
    });
    graph[2].mainEntity = { '@id': `${url}#video` };
  }
  if (normalized === '/knowledge/') {
    graph[2].mainEntity = {
      '@type': 'ItemList',
      itemListElement: knowledgeGuides.map((entry, index) => ({
        '@type': 'ListItem',
        position: index + 1,
        name: entry.title,
        url: `${origin}${guidePath(entry.slug)}`,
      })),
    };
  }
  const head = [
    `<title>${escapeHtml(title)}</title>`,
    `<meta name="description" content="${escapeHtml(description)}" />`,
    `<meta name="robots" content="${page && !page.noindex ? 'index,follow,max-image-preview:large,max-snippet:-1,max-video-preview:-1' : 'noindex,follow'}" />`,
    `<link rel="canonical" href="${escapeHtml(url)}" />`,
    `<meta property="og:type" content="${isArticle ? 'article' : 'website'}" />`,
    `<meta property="og:site_name" content="Jackalope" />`,
    `<meta property="og:locale" content="en_US" />`,
    `<meta property="og:title" content="${escapeHtml(title)}" />`,
    `<meta property="og:description" content="${escapeHtml(description)}" />`,
    `<meta property="og:url" content="${escapeHtml(url)}" />`,
    `<meta property="og:image" content="${escapeHtml(socialImage)}" />`,
    ...(socialImageSize
      ? [
          `<meta property="og:image:width" content="${socialImageSize.width}" />`,
          `<meta property="og:image:height" content="${socialImageSize.height}" />`,
        ]
      : []),
    `<meta property="og:image:alt" content="${escapeHtml(socialImageAlt)}" />`,
    `<meta name="twitter:card" content="summary_large_image" />`,
    `<meta name="twitter:site" content="@JackalopeDotDev" />`,
    `<meta name="twitter:image:alt" content="${escapeHtml(socialImageAlt)}" />`,
    `<meta name="twitter:title" content="${escapeHtml(title)}" />`,
    `<meta name="twitter:description" content="${escapeHtml(description)}" />`,
    `<meta name="twitter:image" content="${escapeHtml(socialImage)}" />`,
    ...(post
      ? [
          `<meta property="article:published_time" content="${post.date}T12:00:00Z" />`,
          `<meta property="article:modified_time" content="${post.updated ?? post.date}T12:00:00Z" />`,
          ...(postAuthor
            ? [
                `<meta property="article:author" content="${origin}${authorPath(postAuthor)}" />`,
                `<meta name="author" content="${escapeHtml(postAuthor.name)}" />`,
              ]
            : []),
        ]
      : []),
    `<script type="application/ld+json">${JSON.stringify({ '@context': 'https://schema.org', '@graph': graph }).replace(/</g, '\\u003c')}</script>`,
    `<link rel="alternate" type="application/rss+xml" title="Jackalope field notes" href="${origin}/feed.xml" />`,
    `<link rel="alternate" type="text/plain" title="About Jackalope for language models" href="${origin}/llms.txt" />`,
    `<link rel="describedby" href="${origin}/llms.txt" />`,
    `<link rel="sitemap" type="application/xml" href="${origin}/sitemap.xml" />`,
  ].join('\n');
  return html
    .replace(/<title>[\s\S]*?<\/title>/g, '')
    .replace(
      /<meta\s+(?:name="(?:description|author|robots|twitter:[^"]+)"|property="(?:og:[^"]+|article:[^"]+)")[^>]*>/g,
      '',
    )
    .replace(/<link rel="(?:canonical|alternate|sitemap)"[^>]*>/g, '')
    .replace(/<script type="application\/ld\+json">[\s\S]*?<\/script>/g, '')
    .replace('</head>', `${head}\n</head>`);
}

function marketingPageText(page: MarketingPage, origin: string) {
  const comparison = page.comparison;
  const body = page.sections
    .map((section) =>
      [
        `## ${section.title}`,
        ...section.paragraphs,
        ...(section.table?.rows.map((row) =>
          row.map((cell, index) => `${section.table?.columns[index]}: ${cell}`).join('\n'),
        ) || []),
        ...(section.bullets?.map((item) => `- ${item}`) || []),
        ...(section.code
          ? [`${section.code.label}\n\`\`\`${section.code.language}\n${section.code.value}\n\`\`\``]
          : []),
        ...(section.links?.map((link) => `[${link.label}](${link.href})`) || []),
      ].join('\n\n'),
    )
    .join('\n\n');
  const details = comparison
    ? [
        `Sources reviewed ${comparison.reviewed}. Editorial comparison by Jackalope, based on official documentation, not hands-on performance rankings.`,
        ...comparison.rows.map(
          (row) =>
            `## ${row.topic}\n\nJackalope: ${row.jackalope}\n${comparison.name}: ${row.competitor}`,
        ),
        ...comparison.faqs.map((faq) => `## ${faq.question}\n\n${faq.answer}`),
        '## Official sources',
        ...comparison.sources.map((source) => `- [${source.label}](${source.href})`),
      ].join('\n\n')
    : (page.faqs ?? []).map((faq) => `## ${faq.question}\n\n${faq.answer}`).join('\n\n');
  const dates = page.published
    ? `Published ${page.published} by Jackalope.${page.updated && page.updated !== page.published ? ` Updated ${page.updated}.` : ''}\n\n`
    : '';
  return `# ${page.headline}\n${origin}${page.path}\n\n${dates}${page.lede}\n\n${body}\n\n${details}`;
}

/**
 * Markdown mirrors and llms*.txt files stay public for language models but out of
 * search results: each one is served with noindex and a canonical Link to the
 * HTML page it mirrors (its directory's page, so /knowledge/x/index.md -> /knowledge/x/).
 * Agent discovery files under .well-known/ (agent-discovery.ts) mirror no page.
 */
export function mirrorHeaderRules(fileNames: string[], origin = siteOrigin) {
  return fileNames
    .filter((name) => !name.startsWith('.well-known/'))
    .filter((name) => name.endsWith('.md') || /(^|\/)llms(-full)?\.txt$/.test(name))
    .sort()
    .map((name) => {
      const page = `/${name}`.replace(/[^/]*$/, '');
      if (!routes.includes(page)) throw new Error(`${name} mirrors ${page}, which is not a page.`);
      return `/${name}\n  X-Robots-Tag: noindex\n  Link: <${origin}${page}>; rel="canonical"\n`;
    })
    .join('\n');
}

export function discoveryFiles(
  origin = siteOrigin,
  env: Record<string, string | undefined> = {},
  releases = changelogReleases,
) {
  // macOS and Linux always have public release builds; Windows is listed once configured.
  const platforms = platformDownloads(env)
    .filter((platform) => platform.url || platform.id !== 'windows')
    .map((platform) =>
      platform.store
        ? `${platform.name} through Microsoft Store`
        : platform.url
          ? `${platform.name} version ${env.VITE_RELEASE_VERSION?.trim()}`
          : platform.name,
    );
  const availability = `Desktop downloads are available for ${new Intl.ListFormat('en', { type: 'conjunction' }).format(platforms)}. See ${origin}/download/ for current availability. The app runs without an account. Signup is open: a free Jackalope account with a confirmed email adds settings, lesson and skill sync across computers, invitations and a request to join the beta program, which delivers beta builds through Microsoft Store. The Microsoft Store download itself needs no account. On macOS 11 or later, Jackalope also installs with Homebrew: brew tap jackalope-dev/tap, then brew install --cask jackalope (Homebrew 7 and later first asks you to run brew trust jackalope-dev/tap). Model access is separate.`;
  const intro = `# Jackalope\n\n> A desktop workspace for coding agents, local Git projects, tasks, worktrees, and review.\n\nJackalope is a product of Jackalope Digital LLC (${company.url}). The canonical product website is ${origin}.\n\n## Availability\n\n${availability} Users bring their own locally installed agents and provider accounts; an AI subscription is not included.\n\n## Product\n\nTasks keep ideas, attempts, results, and review together. Isolated Git worktrees separate working directories. Users inspect patches and run project checks before deciding what to integrate. Website screenshots and the recorded tour use Atlas sample project data.\n\n`;
  const publicPages = indexablePages;
  const links = publicPages
    .map((page) => `- [${page.title}](${origin}${page.path}): ${page.description}`)
    .join('\n');
  return {
    ...knowledgeFiles(origin),
    'knowledge/llms.txt': `# Jackalope knowledgebase\n\n> Official help for Jackalope and its local agent tools.\n\n## Guides\n\n${knowledgeGuides.map((guide) => `- [${guide.title}](${origin}/knowledge/${guide.slug}/index.md): ${guide.description}`).join('\n')}\n`,
    'robots.txt': `User-agent: *\nAllow: /\nSitemap: ${origin}/sitemap.xml\n`,
    'sitemap.xml': `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">${publicPages.map((page) => `<url><loc>${escapeHtml(origin + page.path)}</loc>${lastModified(page.path) ? `<lastmod>${lastModified(page.path)}</lastmod>` : ''}</url>`).join('')}</urlset>`,
    'llms.txt': `${intro}## Agent support\n\nNative task adapters: Codex, Claude Code, Grok Build, OpenCode, Kimi Code, Gemini CLI, and Antigravity. Direct project MCP connections support Codex, Claude Code, OpenCode, and Kimi Code; all seven adapters support on-demand discovery. Kimi supports named accounts, model selection, structured questions, task tokens, membership quota, routing, and Ask Jackalope. Antigravity is worker-only; its current model and subscription quota use read-only CLI commands. Named profiles use Gemini API keys with separate billing, while subscription login is shared. Gemini CLI runs worker tasks with session continuation; outside plan sessions every tool, shell commands included, runs without asking. Its quota is unknown, and it does not coordinate routing or Ask Jackalope. Installed-provider acceptance remains open. Provider access and reported usage vary by adapter. See ${origin}/agents/ for coverage and limits and ${origin}/agents/kimi-code/ for Kimi setup.\n\n## Knowledgebase & Diagnostics\n\n- [Agent-readable documentation index](${origin}/knowledge/llms.txt)\n- [Ask Jackalope and local MCP tools](${origin}/knowledge/ask-jackalope/index.md)\n\nOfficial documentation, architecture guides, and troubleshooting recipes are available at ${origin}/knowledge/:\n- Isolated Git Worktree Architecture: Preventing checkout collisions across parallel agents\n- Task Routing & Quota Handoff: Reported quota windows, preflight headroom estimates, and up to three handoffs\n- Multi-Account Profiles: Segregating Work and Personal agent provider sign-ins\n- MCP Tools & Built-In Browser Automation: Central Model Context Protocol management\n- Diagnostic Playbook: Resolving missing CLI PATH, expired tokens, and worktree lock errors\n\n## Agent interfaces\n\n- [Website MCP server](${origin}/api/mcp): read-only MCP server (Streamable HTTP, no authentication) to search pages, read pages as Markdown, list help guides and read the changelog. Card: ${origin}/.well-known/mcp/server-card.json\n- [Website A2A agent](${origin}/api/a2a): read-only A2A agent over the same tools. Card: ${origin}/.well-known/agent-card.json\n- [Agent skills](${origin}/.well-known/agent-skills/index.json): how to read this site, install Jackalope and use its terminal command\n\nThese serve the public website content only; Jackalope's own MCP connections are local to each desktop installation.\n\n## Pages\n\n${links}\n\n## Optional\n\n- [Full text](${origin}/llms-full.txt)\n- [RSS feed](${origin}/feed.xml)\n`,
    'llms-full.txt': `${intro}${marketingPages.map((page) => marketingPageText(page, origin)).join('\n\n')}\n\n# ${tour.title}\n${origin}/tour/\n\n${tour.description}\n\nTranscript: ${tour.transcript}\n\n# Agent performance benchmarks\n${origin}/benchmarks/\n\nMeasured ${benchmarks.date} across ${benchmarks.agentTrials} agent trials. ${benchmarks.environment.scope}.\n\n${[...benchmarks.comparisons, ...benchmarks.experiments].map((entry) => `## ${entry.title}\n\n${entry.detail}`).join('\n\n')}\n\n# Jackalope Knowledgebase & Documentation\n${origin}/knowledge/\n\n${knowledgeGuides.map((guide) => guideMarkdown(guide, origin)).join('\n\n')}\n\n${posts.map((post) => `# ${post.title}\n${origin}/blog/${post.slug}/\nPublished ${post.date} by ${findAuthor(post.author)?.name ?? company.name}.${post.updated ? ` Updated ${post.updated}.` : ''}\n\n${serializeBlogPost(post)}`).join('\n\n')}\n\n# Changelog\n${origin}/changelog/\n\n${updatesWith(
      releases,
    )
      .map(
        (update) =>
          `## ${update.date}: ${update.title} (${update.status}${update.version ? ` ${update.version}` : ''})\n\n${update.description}\n${update.items.map((item) => `- ${item}`).join('\n')}\n\n${update.note ?? ''}`,
      )
      .join('\n\n')}\n`,
    'feed.xml': `<?xml version="1.0" encoding="UTF-8"?>\n<rss version="2.0" xmlns:atom="http://www.w3.org/2005/Atom"><channel><title>Jackalope field notes</title><link>${origin}/blog/</link><description>Notes from the Jackalope studio.</description><language>en</language><atom:link href="${origin}/feed.xml" rel="self" type="application/rss+xml"/>${posts.map((post) => `<item><title>${escapeHtml(post.title)}</title><link>${origin}/blog/${post.slug}/</link><guid isPermaLink="true">${origin}/blog/${post.slug}/</guid><pubDate>${new Date(`${post.date}T12:00:00Z`).toUTCString()}</pubDate><description>${escapeHtml(post.description)}</description></item>`).join('')}</channel></rss>`,
    'site.webmanifest': JSON.stringify({
      name: 'Jackalope',
      short_name: 'Jackalope',
      description: pages[0].description,
      id: '/',
      start_url: '/',
      display: 'browser',
      icons: [
        { src: '/icon-128.png?v=2', sizes: '128x128', type: 'image/png' },
        { src: '/icon-256.png?v=2', sizes: '256x256', type: 'image/png' },
      ],
    }),
  };
}
