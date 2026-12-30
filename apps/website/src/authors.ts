/** People who can sign a post. A post without an author keeps the company byline; only
    name someone who reviewed the post and stands behind it. */
export type Author = {
  slug: string;
  name: string;
  jobTitle: string;
  bio: string;
  /** Search description for the author page; at most 160 characters. */
  summary: string;
  /** Square photo served from public/. */
  image: string;
  profiles: { label: string; url: string }[];
};

export type StudioProduct = {
  name: string;
  url: string;
  description: string;
  extraLinks?: { label: string; url: string }[];
};

/** Live sibling products built at Jackalope Digital LLC. */
export const studioProducts: StudioProduct[] = [
  {
    name: 'Haunts',
    url: 'https://hauntsapp.com/',
    description:
      'iOS lifestyle map app where your places appear as 3D objects on a quiet map, with friends and curated city lists.',
    extraLinks: [
      { label: 'city lists', url: 'https://hauntsapp.com/lists' },
      { label: 'Denver', url: 'https://hauntsapp.com/city/denver' },
    ],
  },
  {
    name: 'Moxie Docs',
    url: 'https://moxiedocs.com/',
    description:
      'Documentation for private GitHub repositories that flags stale pages when code changes.',
  },
  {
    name: 'LopeBase',
    url: 'https://lopebase.com/',
    description: 'Ops console, MCP server, and CLI for running several SaaS products in one place.',
  },
  {
    name: 'StormDue',
    url: 'https://stormdue.com/',
    description: 'Severe weather and hail alerts before storms hit.',
  },
  {
    name: 'Chaosword',
    url: 'https://chaosword.com/',
    description: 'Three daily crossword puzzles generated and checked every evening.',
  },
];

export const authors: Author[] = [
  {
    slug: 'caden-sumner',
    name: 'Caden Sumner',
    jobTitle: 'Founder, Jackalope Digital',
    bio: 'Caden Sumner is the founder of Jackalope Digital in Denver, Colorado, where he builds Jackalope, a desktop workspace for running coding agents side by side, alongside Haunts, Moxie Docs, LopeBase, StormDue, and Chaosword. He writes about splitting work across agents, reviewing what they produce, and giving them project context they can follow.',
    summary:
      'Guides from Caden Sumner, founder of Jackalope Digital, on running coding agents in parallel, reviewing their changes and writing context they follow.',
    image: '/authors/caden-sumner.jpg',
    profiles: [
      { label: 'Website', url: 'https://cadensumner.com/' },
      { label: 'LinkedIn', url: 'https://www.linkedin.com/in/cadensumner/' },
      { label: 'X', url: 'https://x.com/CadenSumner' },
      { label: 'GitHub', url: 'https://github.com/Ghosts' },
    ],
  },
];

export const authorPath = (author: Author) => `/authors/${author.slug}/`;

export const findAuthor = (slug: string | undefined) =>
  authors.find((author) => author.slug === slug);
