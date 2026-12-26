import { guidePath, knowledgeGuides } from '@jackalope/knowledge';
import { authorPath, authors } from './authors.ts';
import { practicalPosts } from './blog-content.ts';
import { markdownPosts } from './blog-markdown.ts';
import type { BlogPost } from './blog-types.ts';
import changelog from './changelog.json' with { type: 'json' };
import { type ReleaseMap, withReleases } from './changelog.ts';
import { growthPost } from './growth-content.ts';
import { marketingPages } from './marketing-content.ts';
import { recentPosts } from './recent-posts.ts';

/** The brand suffix only when it still fits search results' 60 characters. */
const postTitle = (title: string) =>
  title.length + ' | Jackalope'.length <= 60 ? `${title} | Jackalope` : title;

export const siteOrigin = 'https://jackalope.dev';
export const company = { name: 'Jackalope Digital LLC', url: 'https://jackalope.digital' };

export const tour = {
  title: 'More room to build.',
  description:
    'Explore themes, project setup, task dispatch, browser tools, agent accounts, and the interactive codebase map in a 64-second tour with sample data.',
  durationSeconds: 64,
  video: '/media/launch-v4-720p.mp4',
  poster: '/media/launch-v4-poster.png',
  captions: '/media/launch-v4.vtt',
  published: '2026-09-09T18:00:00Z',
  transcript:
    'Your next idea. Already in motion. Choose a theme, set up a project and its agents, and open your workspace. Describe an outcome and dispatch a task. Watch a sample browser booking flow, then inspect its check results and screenshot evidence in Jackalope. Bring Codex, Claude Code, Grok, and OpenCode together, with separate work and personal accounts. Explore directories and file dependencies in the interactive codebase map. More room to build. Sign up free at jackalope.dev. This recorded frontend walkthrough uses fictional Atlas data and an original instrumental track. Task execution, account identities, and check results are sample states; browser interactions are scripted. No native agent task or Windows app-control session is launched.',
};

/**
 * Further reading for posts published as Markdown files, whose front matter carries
 * no related links. Without an entry a post is linked only from the blog index.
 */
const markdownRelated: Record<string, NonNullable<BlogPost['related']>> = {
  'coding-agent-subscription-vs-api': [
    {
      label: 'Reduce coding agent costs: a checklist',
      href: '/blog/reduce-coding-agent-costs-checklist/',
    },
    {
      label: 'Coding agent credential management checklist',
      href: '/blog/coding-agent-credential-management-checklist/',
    },
    {
      label: 'Set up work and personal agent accounts',
      href: '/knowledge/multi-account-and-agents/',
    },
    { label: 'How quota windows and handoff work', href: '/knowledge/task-routing-and-quotas/' },
  ],
  'reduce-coding-agent-costs-checklist': [
    {
      label: 'Subscription or API access: a decision table',
      href: '/blog/coding-agent-subscription-vs-api/',
    },
    {
      label: 'Open source coding agents compared',
      href: '/blog/open-source-coding-agents-cost-control/',
    },
    {
      label: 'Score models on a real bug fix',
      href: '/blog/coding-agent-model-evaluation-bug-fix-scorecard/',
    },
    { label: 'How quota windows and handoff work', href: '/knowledge/task-routing-and-quotas/' },
  ],
  'open-source-coding-agents-cost-control': [
    {
      label: 'Reduce coding agent costs: a checklist',
      href: '/blog/reduce-coding-agent-costs-checklist/',
    },
    {
      label: 'Subscription or API access: a decision table',
      href: '/blog/coding-agent-subscription-vs-api/',
    },
    { label: 'Agents Jackalope runs side by side', href: '/agents/' },
  ],
  'coding-agent-model-evaluation-bug-fix-scorecard': [
    { label: 'Benchmarks and methodology', href: '/benchmarks/' },
    {
      label: 'Reduce coding agent costs: a checklist',
      href: '/blog/reduce-coding-agent-costs-checklist/',
    },
    {
      label: 'Troubleshoot a coding agent before you retry',
      href: '/blog/coding-agent-troubleshooting/',
    },
    {
      label: 'Run Codex and Claude Code on the same task',
      href: '/guides/run-codex-and-claude-code-in-parallel/',
    },
  ],
  'coding-agent-credential-management-checklist': [
    {
      label: 'Coding agent sandboxing with testable boundaries',
      href: '/blog/coding-agent-sandboxing/',
    },
    {
      label: 'Subscription or API access: a decision table',
      href: '/blog/coding-agent-subscription-vs-api/',
    },
    {
      label: 'Set up work and personal agent accounts',
      href: '/knowledge/multi-account-and-agents/',
    },
  ],
  'coding-agent-sandboxing': [
    {
      label: 'Coding agent credential management checklist',
      href: '/blog/coding-agent-credential-management-checklist/',
    },
    {
      label: 'Undo AI code changes: a Git checklist',
      href: '/blog/undo-ai-code-changes-checklist/',
    },
    { label: 'Git worktrees for AI coding agents', href: '/git-worktrees-for-ai-agents/' },
  ],
  'undo-ai-code-changes-checklist': [
    {
      label: 'Troubleshoot a coding agent before you retry',
      href: '/blog/coding-agent-troubleshooting/',
    },
    {
      label: 'Coding agent sandboxing with testable boundaries',
      href: '/blog/coding-agent-sandboxing/',
    },
    { label: 'Review and merge agent changes in Jackalope', href: '/knowledge/review-and-merge/' },
  ],
  'coding-agent-troubleshooting': [
    {
      label: 'Undo AI code changes: a Git checklist',
      href: '/blog/undo-ai-code-changes-checklist/',
    },
    {
      label: 'Remove a stale Git index.lock file safely',
      href: '/knowledge/resolving-git-worktree-locks/',
    },
    {
      label: 'Score models on a real bug fix',
      href: '/blog/coding-agent-model-evaluation-bug-fix-scorecard/',
    },
    {
      label: 'Collect diagnostics in Jackalope',
      href: '/knowledge/troubleshooting-and-diagnostics/',
    },
  ],
};

export const posts: BlogPost[] = [
  ...markdownPosts.map((post) => ({ ...post, related: markdownRelated[post.slug] })),
  ...recentPosts,
  ...practicalPosts,
  growthPost,
  {
    slug: 'work-and-personal-accounts',
    cover: { kind: 'accounts', tone: 'rose', label: 'A place for both' },
    title: 'Work and personal accounts, with room for both.',
    seoTitle: 'Work and personal Claude Code accounts: CLAUDE_CONFIG_DIR',
    category: 'Working with agents',
    date: '2026-09-06',
    updated: '2026-12-02',
    readingTime: '4 min read',
    description:
      'Keep a work and a personal Claude Code account signed in at once with CLAUDE_CONFIG_DIR, do the same for Codex with CODEX_HOME, or let Jackalope manage the profiles.',
    seoDescription:
      'Run work and personal Claude Code accounts side by side: give each its own CLAUDE_CONFIG_DIR (and CODEX_HOME for Codex), or let Jackalope manage the profiles.',
    sections: [
      {
        title: 'The short answer: one config directory per account.',
        paragraphs: [
          "Claude Code keeps its settings, session history and sign-in in one configuration directory, ~/.claude by default. Set the CLAUDE_CONFIG_DIR environment variable to a different directory for each account, and each directory gets its own settings, history and claude.ai login or API key. Anthropic's authentication docs use an alias for this: claude-work starts Claude Code with your work account, and plain claude keeps your personal one.",
          'Open a new terminal and run claude-work once; Claude Code walks you through login for the new directory. On macOS it keys its Keychain entry to the directory too, so the two sign-ins stay apart. One exception from the same docs: separate directories do not keep two Claude Console sign-ins made without an API key apart, because Claude Code stores that kind of sign-in outside the configuration directory.',
          'Codex works the same way with CODEX_HOME, which defaults to ~/.codex. When Codex stores credentials in a file, they are in auth.json under CODEX_HOME, so a second directory holds a second login.',
        ],
        code: {
          label: 'Add to ~/.zshrc or ~/.bashrc, then open a new terminal',
          language: 'sh',
          value:
            "alias claude-work='CLAUDE_CONFIG_DIR=~/.claude-work claude'\n\nmkdir -p ~/.codex-work\nalias codex-work='CODEX_HOME=~/.codex-work codex'",
        },
        links: [
          {
            label: 'Anthropic: stay signed in to multiple accounts',
            href: 'https://code.claude.com/docs/en/authentication',
          },
          {
            label: 'Anthropic: CLAUDE_CONFIG_DIR',
            href: 'https://code.claude.com/docs/en/env-vars',
          },
          {
            label: 'OpenAI: Codex config and state locations',
            href: 'https://learn.chatgpt.com/docs/config-file/config-advanced',
          },
        ],
      },
      {
        title: 'Or let Jackalope keep the profiles for you.',
        paragraphs: [
          'Aliases work well for one or two accounts. If you also want each project to remember which account it uses, Jackalope, a free desktop app for running coding agents side by side, manages this for you. Each named account profile gets its own directory, and Jackalope starts Claude Code with CLAUDE_CONFIG_DIR and Codex with CODEX_HOME pointed at it. Create separate profiles for Codex, Claude Code, Grok and OpenCode, give each a useful name, then choose which projects use it.',
        ],
      },
      {
        title: '01. Give each sign-in a name.',
        paragraphs: [
          'In Agents → Configuration, expand Accounts for your agent. Add profiles with useful names such as Work and Personal, then use Sign in for each one. The agent opens its own sign-in flow with a separate profile directory; you do not paste provider passwords into Jackalope.',
          'The active account supplies the default for projects that inherit it. You can also return to the normal CLI sign-in. These labels are yours to manage; a profile name is not proof of the provider identity signed in there.',
        ],
      },
      {
        title: "02. Set the project's account and context.",
        paragraphs: [
          'Open Project → Settings. Choose the default task agent, restrict which agents are available for that project, and select an account for each supported agent. Pin Work for your client project and Personal for your own project instead of leaving both on "Whichever account is active."',
          "Add the project instructions and review the context included with a new task. Select the tools the task needs. Project-selected connections are additional to the agent's existing configuration, so review any inherited provider or CLI-global tools too.",
        ],
      },
      {
        title: '03. Follow the work across accounts.',
        paragraphs: [
          'Jackalope records the account profile used for an attempt. Continuing that task retains the original profile even if you change the active account later. To work under another account, start a new task rather than moving an existing conversation between identities.',
          'Use Tasks to follow progress, answer questions, and inspect changes. Parallel plans coordinate agent work in separate Git worktrees, with scopes and dependencies; review and integration remain explicit decisions.',
          "In Usage, filter by account, project, and period, then inspect or export the selected attempts. Token totals use reported usage from Jackalope tasks. Missing reports stay unavailable, and this view doesn't fully cover activity outside Jackalope.",
        ],
      },
      {
        title: 'Know what the separation means.',
        paragraphs: [
          "Profiles separate supported agents' sign-in and configuration directories. Project settings organize instructions and agent choices. They do not create separate operating-system users or prevent an agent with local permissions from reading other files.",
          "Provider accounts, subscriptions, data policies, and connected tools still apply. Follow your organization's requirements for repositories and credentials. Jackalope makes the choices easier to manage and inspect; it does not promise complete data isolation or a replacement for provider billing.",
        ],
      },
    ],
    related: [
      {
        label: 'Coding agent credential management checklist',
        href: '/blog/coding-agent-credential-management-checklist/',
      },
      {
        label: 'Subscription or API access: a decision table',
        href: '/blog/coding-agent-subscription-vs-api/',
      },
      { label: 'Account profiles and agent setup', href: '/knowledge/multi-account-and-agents/' },
    ],
  },
  {
    slug: 'room-for-the-work',
    cover: { kind: 'studio', tone: 'indigo', label: 'Room to think' },
    title: 'A little more room for the work.',
    seoTitle: 'Why we are building a coding-agent workspace',
    category: 'From the studio',
    date: '2026-09-06',
    readingTime: '3 min read',
    description:
      'Why we are building a calmer desktop home for your projects, coding agents, and the decisions that stay yours.',
    seoDescription:
      'Why we are building Jackalope: a calmer desktop home for your projects and coding agents, with isolated worktrees and a review where decisions stay yours.',
    sections: [
      {
        title: 'The task is bigger than the prompt.',
        paragraphs: [
          'A good prompt is a beginning. There is still a project to understand, a branch to work from, progress to follow, and a change to review. When that context lives across several terminals and tabs, keeping track becomes its own job.',
          'Jackalope brings that surrounding work into one desktop workspace. It is a product of Jackalope Digital LLC, built around the idea that your tools should give you room to think.',
        ],
      },
      {
        title: 'Your agents, with their own room to work.',
        paragraphs: [
          'You bring a local Git repository and your existing coding-agent setup. Jackalope works with locally configured agents such as Codex and Claude Code. It does not include an AI subscription or replace your provider account.',
          'Tasks keep the brief and the work together. An isolated Git worktree gives a task a separate working directory, so experiments can happen alongside other work. Isolation helps organize changes; it does not make unreviewed code safe to merge.',
        ],
      },
      {
        title: 'The final call stays with you.',
        paragraphs: [
          'When an attempt is ready, read the result, inspect its patch, and run the project checks. Continue with feedback when something needs another pass. A completed agent response is a point for review, not a promise that the change is correct.',
          "That's the rhythm we're designing for: an idea, room to explore, and a clear return to you.",
        ],
      },
      {
        title: 'Growing in the open.',
        paragraphs: [
          'Sign up free to start using Jackalope. The app tour gives you a look at the workspace using sample project data.',
          "We'll share development notes and release announcements here.",
        ],
      },
    ],
  },
  {
    slug: 'from-brief-to-review',
    cover: { kind: 'review', tone: 'mint', label: 'From idea to review' },
    title: 'From a clear brief to a considered review.',
    seoTitle: 'Coding-agent workflow: From brief to code review',
    category: 'Working with agents',
    date: '2026-09-06',
    updated: '2026-09-17',
    readingTime: '3 min read',
    description:
      'A practical walkthrough of the task workflow: choose the project, describe the outcome, then inspect what comes back.',
    seoDescription:
      'A walkthrough of the coding-agent task workflow: choose the project, describe the outcome, follow the run, then read the patch and checks before merging.',
    sections: [
      {
        title: '01. Start with the right project.',
        paragraphs: [
          'Choose your local Git repository and the branch you intend to work from. Keep the project guidelines close: how to build, which checks matter, and any conventions an agent should follow.',
          'Configure your coding agent and its account before starting work. Jackalope uses your local agent installation and existing sign-in. If that setup is missing or unavailable, resolve it first.',
        ],
      },
      {
        title: '02. Describe the outcome.',
        paragraphs: [
          'Open New task and describe what should be different when the work is done. For example: "Make search usable from the keyboard. Arrow keys should move through results, Enter should open the selected result, and Escape should close the list."',
          'Open Customize task to review automatic guidance, agent selection, and the execution target. A separate worktree is useful when you want an experiment to have its own working directory. Save an idea for later when you are still shaping the brief.',
        ],
      },
      {
        title: '03. Stay available for the important decisions.',
        paragraphs: [
          'Follow the task as it runs and respond when it needs input. The result belongs to an attempt, so its context stays connected to the original task.',
          'If the direction is wrong, stop and adjust the brief. A specific request works better than letting a task keep growing.',
        ],
      },
      {
        title: '04. Read, check, then decide.',
        paragraphs: [
          'Open Review and inspect its readiness, checks and changes on one page. Read the patch and actual command output, then try the changed behavior. File markers track your place; Approve work records outcome acceptance for the current snapshot. Preparing and applying a merge is a separate action. Changed files need fresh review and checks.',
          'Ask for another iteration when necessary. Review the combined result before integrating work from multiple tasks. Each task can pass on its own while the combination still needs attention.',
        ],
      },
    ],
    related: [
      { label: 'Review and merge step by step', href: '/knowledge/review-and-merge/' },
      { label: 'Chat and queued follow-ups', href: '/knowledge/chat-and-follow-ups/' },
    ],
  },
];
// Newest first: the blog index, feed and sitemap list posts in this order.
posts.sort((a, b) => b.date.localeCompare(a.date));

/** Set by the website build from release tags; absent in tooling that loads this file directly. */
declare const __CHANGELOG_RELEASES__: ReleaseMap | undefined;
export const changelogReleases: ReleaseMap =
  typeof __CHANGELOG_RELEASES__ === 'undefined' ? {} : __CHANGELOG_RELEASES__;
export const updatesWith = (releases: ReleaseMap) => withReleases(changelog, releases);
export const updates = updatesWith(changelogReleases);

export type SitePage = {
  path: string;
  title: string;
  description: string;
  noindex?: boolean;
  /** Date (YYYY-MM-DD) of the page's last substantive content change, for the sitemap. */
  updated?: string;
};

// A published Markdown post must not take over a hand-written post's URL.
const duplicateSlug = posts.find(
  (post, index) => posts.findIndex((other) => other.slug === post.slug) !== index,
);
if (duplicateSlug) throw new Error(`Two blog posts use the slug ${duplicateSlug.slug}.`);

/**
 * Search titles and descriptions for guides whose bundled-help wording does not
 * name what people search for, or is too short for a search snippet. The guide
 * text itself stays in packages/knowledge.
 */
const guideSearch: Record<string, { title?: string; description?: string }> = {
  'resolving-git-worktree-locks': {
    title: 'Fix Git "index.lock: File exists" & Worktree Lock Errors',
    description:
      'Fix "Unable to create .git/index.lock: File exists", stale locks, and locked Git worktrees safely. Copyable macOS, Linux, and Windows PowerShell commands.',
  },
  'fixing-cli-path-on-windows': {
    title: 'Fix "CLI not found" on Windows for Codex & Claude Code',
  },
  'getting-started-in-the-beta': {
    description:
      'Install Jackalope on Windows, macOS or Linux, start without an account or connect a free one, find your way around, get updates and send feedback.',
  },
  'multi-account-and-agents': {
    description:
      'Set up Codex, Claude Code, Kimi Code and other agent CLIs in Jackalope, keep work and personal account profiles apart, and fix an expired sign-in.',
  },
  'mcp-and-browser-automation': {
    description:
      "Choose the MCP tools a coding-agent task gets, check which agents support each transport, and verify local pages with Jackalope's built-in browser.",
  },
  'recurring-schedules-and-automation': {
    description:
      'Run a coding-agent check on a schedule: pick daily, weekday, hourly or cron timing, a timezone and a missed-run policy, then inspect each saved result.',
  },
  'task-composer-and-effort-levels': {
    description:
      'Write your first coding-agent task in Jackalope: describe the outcome, choose Quick, Balanced or Thorough effort, then review the diff and its evidence.',
  },
  'theme-editor-and-atmosphere': {
    description:
      "Customize Jackalope's look: preview themes, Single, Duo and Trio color harmonies and the Atmosphere slider, and learn what the companion's moods mean.",
  },
  'troubleshooting-and-diagnostics': {
    description:
      'Find why a coding-agent task stopped or failed: narrow it to setup, Git workspace, routing or execution, check saved history and prepare a support report.',
  },
  'connecting-custom-mcp-servers': {
    description:
      'Connect MCP servers to coding agents in Jackalope: add a local stdio command or a remote HTTP endpoint, choose the project and agent, and test a real call.',
  },
  'voice-to-text': {
    description:
      'Dictate into any Jackalope composer. Speech becomes text on your computer with a Whisper model you download once, and Jackalope does not save the audio.',
  },
  'task-routing-and-quotas': {
    description:
      'How Jackalope picks an eligible coding agent from reported capacity, hands automatic tasks to another agent when a quota runs out, and keeps pinned tasks.',
  },
};

export const pages: SitePage[] = [
  {
    path: '/',
    title: 'Jackalope: Run AI coding agents in parallel',
    updated: '2026-12-02',
    description:
      'Run Codex, Claude Code, Gemini CLI and more in parallel, each in its own Git worktree. Review every change in one desktop app for Windows, macOS and Linux.',
  },
  {
    path: '/download/',
    title: 'Download Jackalope Free — Windows, macOS & Linux',
    updated: '2026-12-18',
    description:
      'Free open-source download for Windows (Microsoft Store), macOS (DMG & Homebrew), and Linux (AppImage). Run Claude Code, Codex & Gemini CLI—no account needed.',
  },
  {
    path: '/benchmarks/',
    updated: '2026-11-25',
    title: 'Agent performance benchmarks & methodology | Jackalope',
    description:
      'Measured task performance through Jackalope and the native agent CLI, with token usage, independent checks, limitations, and reproducible methodology.',
  },
  {
    path: '/tour/',
    title: 'Jackalope app tour: Tasks, coding agents & code review',
    description: tour.description,
  },
  {
    path: '/blog/',
    title: 'Coding-agent workflows & field notes | Jackalope',
    description:
      'Practical guides and field notes on AI coding agents: running them in parallel, reviewing their code, AGENTS.md and CLAUDE.md, MCP tools, costs and credentials.',
  },
  {
    path: '/changelog/',
    title: 'Changelog: new features and releases | Jackalope',
    description:
      "What's new in Jackalope, the desktop workspace for AI coding agents: dated notes on new features, improvements and releases for Windows, macOS and Linux.",
  },
  {
    path: '/knowledge/',
    title: 'Coding-agent guides & troubleshooting | Jackalope',
    description:
      'Explore official guides, parallel worktree architecture, multi-account setup, automatic quota handoff, and troubleshooting recipes for Jackalope.',
  },
  {
    path: '/privacy/',
    updated: '2026-11-25',
    title: 'Privacy policy | Jackalope',
    description:
      'How Jackalope handles information from website visits, accounts, the desktop app, connected providers, feedback and optional usage reports, and your choices.',
  },
  {
    path: '/terms/',
    updated: '2026-11-20',
    title: 'Terms of service | Jackalope',
    description:
      "Terms for Jackalope's website and hosted account service: availability, access, the open-source desktop license, generated output, feedback and liability.",
  },
  {
    path: '/waitlist/',
    noindex: true,
    title: 'Confirm your email | Jackalope',
    description: 'Confirm your email and manage your Jackalope account.',
  },
  {
    path: '/access/',
    noindex: true,
    title: 'Your account | Jackalope',
    description: 'Sign in to your Jackalope account and get your download.',
  },
  {
    path: '/feedback/',
    noindex: true,
    title: 'Share your experience | Jackalope',
    description: 'Share private feedback about your experience with Jackalope.',
  },
  ...marketingPages.map((page) => ({
    path: page.path,
    title: page.title,
    description: page.description,
  })),
  ...authors.map((author) => ({
    path: authorPath(author),
    title: `${author.name}, ${author.jobTitle} | Jackalope`,
    description: author.summary,
  })),
  ...posts.map((post) => ({
    path: `/blog/${post.slug}/`,
    title: postTitle(post.seoTitle || post.title),
    description: post.seoDescription || post.description,
  })),
  ...knowledgeGuides.map((guide) => ({
    path: guidePath(guide.slug),
    title: guideSearch[guide.slug]?.title ?? `${guide.shortTitle} | Jackalope`,
    description: guideSearch[guide.slug]?.description ?? guide.description,
    updated: guide.updated,
  })),
];

export function normalizePath(path: string) {
  const trimmed = path.replace(/\/index\.html$/, '/').replace(/\/+$/, '');
  return trimmed ? `${trimmed}/` : '/';
}
