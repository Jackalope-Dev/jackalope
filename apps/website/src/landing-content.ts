/** The landing page's facts, kept as data so every number shown has one source. */

export const roster = [
  { id: 'codex', name: 'Codex' },
  { id: 'claude', name: 'Claude Code' },
  { id: 'gemini', name: 'Gemini CLI' },
  { id: 'grok', name: 'Grok' },
  { id: 'opencode', name: 'OpenCode' },
  { id: 'kimi', name: 'Kimi Code' },
  { id: 'antigravity', name: 'Antigravity' },
];

export const providers = [
  { id: 'deepseek', name: 'DeepSeek' },
  { id: 'openrouter', name: 'OpenRouter' },
  { id: 'ollama', name: 'Ollama' },
];

/** A still of the app, captured by scripts/capture-tour.js and encoded for the home page. */
export interface LandingShot {
  name: string;
  alt: string;
  /** Where a narrow screen's crop sits, from 0 (left, top) to 1 (right, bottom). */
  focus: [number, number];
}

export interface LandingCommit {
  name: string;
  kind: string;
  summary: string;
  href: string;
  fact: { value: string; label: string };
  shot?: LandingShot;
}

/** What happens to a task, in order, shown as commits on the page's graph. */
export function landingCommits(platforms: string): LandingCommit[] {
  return [
    {
      name: 'Parallel',
      kind: 'New work',
      summary:
        'Send a task to one agent, or the same prompt to up to four and keep the best attempt. Everything you start lands on one board.',
      href: '/parallel-coding-agents/',
      fact: { value: '4', label: 'agents on one prompt, compared side by side' },
      shot: {
        name: 'board',
        focus: [0.2, 0.6],
        alt: 'The board for a project, with tasks under Needs you, Working, In review, Drafts and Finished.',
      },
    },
    {
      name: 'Isolated',
      kind: 'Git worktrees',
      summary:
        'Each task gets its own branch and folder, so agents working at once never overwrite each other.',
      href: '/git-worktrees-for-ai-agents/',
      fact: { value: '1', label: 'Git worktree per task' },
    },
    {
      name: 'Answered',
      kind: 'Inbox',
      summary:
        'Questions, approvals and finished results from every project collect in Inbox. Answer one and that agent carries on while the rest keep working.',
      href: '/knowledge/workspace-modes/',
      fact: { value: '1', label: 'Inbox across all your projects' },
      shot: {
        name: 'inbox',
        focus: [0.32, 0.1],
        alt: 'Inbox with two tasks ready for review, one still running, and a summary of each project.',
      },
    },
    {
      name: 'Remembered',
      kind: 'Project context',
      summary:
        'Run /init once to write your project guidance. Save what an agent learns with /learn. The next task starts with both.',
      href: '/features/project-context-for-coding-agents/',
      fact: { value: 'AGENTS.md', label: 'a plain file you can edit' },
    },
    {
      name: 'Reviewed',
      kind: 'Review and merge',
      summary:
        'The diff, the checks and the merge wait in one view. Ask another agent to review, leave comments or approve, then merge into your branch.',
      href: '/knowledge/review-and-merge/',
      fact: { value: 'Local', label: 'merges by default. Nothing is pushed until you choose.' },
      shot: {
        name: 'review',
        focus: [0.83, 0.2],
        alt: 'A finished task on its Review tab: one file changed, checks passed, and a form to merge it into main.',
      },
    },
    {
      name: 'Local',
      kind: 'Desktop app',
      summary: `Repositories and task workspaces stay on your computer, and agents reach their providers under your own accounts. For ${platforms}, open source under Apache 2.0.`,
      href: '/download/',
      fact: { value: '$0', label: 'for your account. Bring the agents you already pay for.' },
    },
  ];
}

/** A sample finished task waiting in the review queue, one per agent in `roster` order. */
export interface ReviewTask {
  task: string;
  branch: string;
  added: number;
  removed: number;
}

/** Sample work for the review queue. The page labels these as samples. */
export const reviewTasks: ReviewTask[] = [
  { task: 'Add a dark mode toggle to settings', branch: 'dark-mode-toggle', added: 48, removed: 6 },
  { task: 'Fix the flaky cart test', branch: 'fix-cart-test', added: 12, removed: 9 },
  { task: 'Write the 2.4 release notes', branch: 'release-notes-2-4', added: 64, removed: 0 },
  { task: 'Upgrade the date library', branch: 'upgrade-dates', added: 31, removed: 27 },
  { task: 'Rate limit the public API', branch: 'api-rate-limit', added: 88, removed: 4 },
  { task: 'Translate onboarding into Spanish', branch: 'onboarding-es', added: 140, removed: 2 },
  { task: 'Speed up the image import', branch: 'faster-image-import', added: 23, removed: 41 },
];

/** Shipped features beyond the core flow. A feature without its own guide has no link. */
export const moreFeatures: { title: string; detail: string; href?: string }[] = [
  {
    title: 'Plan with me',
    detail:
      'For bigger work, an agent reads the code first, asks only what it cannot check, and returns a plan you approve before anything changes.',
  },
  {
    title: 'Issues to tasks',
    detail: 'Turn GitHub, Linear and Jira issues into task drafts that keep a link to the source.',
    href: '/knowledge/task-composer-and-effort-levels/',
  },
  {
    title: 'Tools for agents',
    detail:
      'Add MCP servers from the directory for each project. Built-in tools open pages, take screenshots and audit what agents built.',
    href: '/knowledge/mcp-and-browser-automation/',
  },
  {
    title: 'Desktop control',
    detail:
      'Agents can use a window, an app or the desktop you grant. Windows first; macOS and Linux support is newer and still being tested.',
    href: '/knowledge/windows-desktop-control/',
  },
  {
    title: 'Schedules and monitors',
    detail:
      'Run chores on a schedule while the app is open, or a check when files change. Watching makes no model calls.',
    href: '/features/recurring-coding-agent-tasks/',
  },
  {
    title: 'Work and personal accounts',
    detail: 'Named profiles per agent, with project defaults and usage tracked by account.',
    href: '/blog/work-and-personal-accounts/',
  },
];
