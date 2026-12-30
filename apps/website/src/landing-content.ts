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

export interface LandingCommit {
  name: string;
  kind: string;
  summary: string;
  href: string;
  fact: { value: string; label: string };
}

/** What happens to a task, in order, shown as commits on the page's graph. */
export function landingCommits(platforms: string): LandingCommit[] {
  return [
    {
      name: 'Parallel',
      kind: 'Agents',
      summary:
        'Give three tasks to three agents and they work at the same time. Questions come to you while the rest keeps moving.',
      href: '/parallel-coding-agents/',
      fact: { value: '1', label: 'workspace for all your coding agents' },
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
      name: 'Remembered',
      kind: 'Project context',
      summary:
        'Run /init once to write your project guidance. Save what an agent learns with /learn. The next task starts with both.',
      href: '/features/project-context-for-coding-agents/',
      fact: { value: 'AGENTS.md', label: 'a plain file you can edit' },
    },
    {
      name: 'Reviewed',
      kind: 'Review',
      summary:
        'The diff, the checks and the merge wait in one view. Nothing lands until you approve it.',
      href: '/blog/review-ai-generated-code-checklist/',
      fact: { value: '0', label: 'merges without you' },
    },
    {
      name: 'Local',
      kind: 'Desktop app',
      summary: `Repositories and credentials stay on your computer. Agents reach their providers under your settings. For ${platforms}, open source under Apache 2.0.`,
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

export const moreFeatures = [
  {
    title: 'Work and personal accounts',
    detail: 'Named profiles per agent, with project defaults and usage tracked by account.',
    href: '/blog/work-and-personal-accounts/',
  },
  {
    title: 'Browser automation',
    detail: 'Agents open pages, click through flows, take screenshots and audit what they built.',
    href: '/knowledge/mcp-and-browser-automation/',
  },
  {
    title: 'Desktop control',
    detail:
      'Agents can use a window, an app or the desktop you grant on Windows and macOS, and on Linux X11 and Wayland.',
    href: '/knowledge/windows-desktop-control/',
  },
  {
    title: 'Scheduled tasks',
    detail: 'Run chores on a schedule with a history for every run, while the app is open.',
    href: '/features/recurring-coding-agent-tasks/',
  },
  {
    title: 'Branch watchers',
    detail: 'Run a check whenever a branch changes. Watching makes no model calls.',
    href: '/features/recurring-coding-agent-tasks/',
  },
  {
    title: 'Bots',
    detail: 'Give a helper a role, an agent and the tools it may use, then ask it anything.',
    href: '/knowledge/bots/',
  },
];
