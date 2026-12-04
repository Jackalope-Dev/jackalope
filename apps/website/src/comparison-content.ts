import type { MarketingPage } from './marketing-content.ts';

type Comparison = {
  slug: string;
  name: string;
  /** Search title; defaults to "Jackalope vs <name>: Workflow comparison". */
  seoTitle?: string;
  /** Page heading; defaults to "Jackalope vs <name>". */
  headline?: string;
  description: string;
  lede: string;
  signals: string[];
  sections: MarketingPage['sections'];
} & NonNullable<MarketingPage['comparison']>;

const reviewed = '2026-09-09';
const published = '2026-09-09';
export const terminalComparison: NonNullable<MarketingPage['comparison']> = {
  name: 'Terminal tabs',
  published: '2026-09-10',
  reviewed: '2026-09-10',
  overview: {
    jackalope: 'Tasks, context, and review together across sessions.',
    competitor: 'A direct coding session with your own editor and Git tools.',
    shared: ['Your existing agents', 'Local projects', 'Git worktrees'],
  },
  rows: [
    {
      topic: 'Task context',
      jackalope: 'The brief, project, account, and follow-ups stay with the task.',
      competitor: 'You keep track of the brief and context across sessions.',
    },
    {
      topic: 'Parallel work',
      jackalope: 'Worktrees and plans with explicit task dependencies.',
      competitor: 'Create worktrees with Git and coordinate sessions yourself.',
    },
    {
      topic: 'Questions and history',
      jackalope: 'Questions, attempts, and results are grouped by task.',
      competitor: 'Return to individual sessions and your own notes.',
    },
    {
      topic: 'Review',
      jackalope: 'Prepare related results as a combined patch before integration.',
      competitor: 'Run checks and inspect changes with your existing tools.',
    },
  ],
  sources: [
    { label: 'Git worktree documentation', href: 'https://git-scm.com/docs/git-worktree' },
    { label: 'Jackalope worktrees', href: '/knowledge/git-worktrees/' },
  ],
  faqs: [],
};

const comparisons: Comparison[] = [
  {
    slug: 'codex-app',
    name: 'Codex app',
    published: '2026-09-17',
    reviewed: '2026-12-02',
    description:
      'Jackalope vs Codex app: compare local worktrees, cloud execution, code review, and using Codex alongside other coding-agent CLIs.',
    lede: "Both support parallel work in Git worktrees and reviewing changes. Jackalope brings multiple supported agent CLIs into one workflow on your computer; OpenAI's Codex experience also offers cloud environments you can reach on the web or on mobile.",
    signals: ['Git worktrees', 'Agent choice', 'Local or cloud', 'Code review'],
    overview: {
      jackalope: 'Coordinate supported agent CLIs, accounts, and combined local review.',
      competitor: 'Work with Codex across local checkouts, worktrees, and cloud environments.',
      shared: ['Parallel worktrees', 'Code review', 'Project setup'],
    },
    sources: [
      {
        label: 'OpenAI Codex environments',
        href: 'https://learn.chatgpt.com/docs/environments/modes',
      },
      {
        label: 'Codex worktrees',
        href: 'https://learn.chatgpt.com/docs/environments/git-worktrees',
      },
      {
        label: 'Codex local setup and Git tools',
        href: 'https://learn.chatgpt.com/docs/environments/local-environment',
      },
    ],
    rows: [
      {
        topic: 'Agent workflow',
        jackalope: 'Codex, Claude Code, Gemini CLI, and other supported local adapters.',
        competitor: "The Codex experience documented in OpenAI's desktop app.",
      },
      {
        topic: 'Execution environment',
        jackalope:
          'Agents on your computer; beta builds can also run Claude Code and Codex on a computer you pair, such as a Docker container or your own Agent37 account. Jackalope does not host computers.',
        competitor: 'Local, Worktree, and configured Cloud modes.',
      },
      {
        topic: 'Parallel changes',
        jackalope: 'Separate worktrees with reviewed plans, dependencies, and combined results.',
        competitor: 'Independent worktree chats and handoff between local and worktree checkouts.',
      },
      {
        topic: 'Review and delivery',
        jackalope: 'Patch, saved checks, outcome approval, and a separate guarded local merge.',
        competitor: 'Diff comments, staging, commits, branch pushes, and pull-request controls.',
      },
      {
        topic: 'Away from the desk',
        jackalope: 'Phone pairing over HTTPS, still in testing; no phone app in the app stores.',
        competitor: 'Start and continue cloud tasks on the web or on mobile.',
      },
    ],
    sections: [
      {
        title: 'Which Codex product is being compared?',
        paragraphs: [
          "This page compares the desktop Codex workflow, currently documented by OpenAI within the ChatGPT desktop app. The Codex CLI is a separate interface and is the adapter Jackalope launches. Connecting that CLI to Jackalope does not embed or control OpenAI's desktop app.",
          'OpenAI documents parallel chats in worktrees, local setup scripts, and Git review controls. Worktree support is common ground here. Choose around the surrounding workflow and where execution needs to happen.',
        ],
      },
      {
        title: 'When does a multi-agent workspace help?',
        paragraphs: [
          'Consider Jackalope when you use Codex alongside Claude Code or another supported CLI and want project accounts, task history, checks, and related changes together. [A reviewed plan can coordinate separate assignments](/parallel-coding-agents/) while keeping one parent result to inspect.',
          "If your work already fits Codex's local or cloud workflow, try its existing worktree and review controls first. A second workspace is worth adding when it fixes a concrete coordination problem. Being able to open more sessions isn't a reason on its own.",
        ],
        links: [{ label: 'Codex CLI integration in Jackalope', href: '/agents/codex/' }],
      },
      {
        title: 'Check the execution boundary and the finished result.',
        paragraphs: [
          "Codex documents a Cloud mode as well as execution on your computer, and notes that a cloud task does not automatically get your computer's local files, running processes, browser sign-ins or VPN access. Jackalope runs agents on your computer by default. Beta builds can run a project's Claude Code and Codex agents on another computer you pair, either a Docker container you start or an Agent37 computer on your own key, while review and merging stay on your machine. That is in beta, and Jackalope does not host computers. If work must continue in a hosted environment while your development computer is off, that's a real difference to weigh.",
          'For a local comparison, use a small change with a failing test and one follow-up. Check which files were tested, how review comments reach the agent, and how the result returns to the target branch. Provider access is supplied by your own account.',
        ],
        links: [
          { label: 'Jackalope review and merge controls', href: '/knowledge/review-and-merge/' },
        ],
      },
    ],
    faqs: [
      {
        question: 'Can I use Codex and Claude Code together in Jackalope?',
        answer:
          'Yes. Both have native task adapters. Install and sign in to each CLI, choose project accounts, and give parallel tasks separate scopes and worktrees. Installed-provider acceptance remains in progress.',
      },
      {
        question: 'Is Jackalope an OpenAI product or a Codex subscription?',
        answer:
          'No. Jackalope is an independent product of Jackalope Digital LLC. It does not include OpenAI model access, and its Codex integration uses your installed CLI and provider account.',
      },
    ],
  },
  {
    slug: 'cursor',
    name: 'Cursor',
    published: '2026-09-17',
    reviewed: '2026-12-02',
    seoTitle: 'Jackalope vs Cursor (now Grok Build): worktrees, review',
    headline: 'Jackalope vs Cursor, now Grok Build',
    description:
      'Cursor is now the Grok Build desktop app. Jackalope runs Claude Code, Codex and Gemini CLI side by side in Git worktrees with one review queue.',
    lede: 'On November 30, 2026, Cursor became the Grok Build desktop app, after SpaceX completed its acquisition of Cursor in August. It includes agent workflows with worktrees and cloud execution. Jackalope organizes supported coding-agent CLIs on your computer around tasks, project accounts, and a combined review.',
    signals: ['Local agents', 'Git worktrees', 'Cloud execution', 'Review'],
    overview: {
      jackalope: 'One local task and review workflow across supported agent CLIs.',
      competitor: 'The Grok Build agent, worktrees in the Agents Window, and Cloud Agents.',
      shared: ['Parallel agents', 'Git worktrees', 'Review before delivery'],
    },
    sources: [
      { label: 'Cursor is now Grok Build', href: 'https://grok.com/news/cursor-is-now-grok-build' },
      { label: 'Cursor is now a part of SpaceX', href: 'https://cursor.com/blog/joining-spacex' },
      {
        label: 'Grok Build agent overview',
        href: 'https://docs.grok.com/build/agents-window/agent/overview',
      },
      {
        label: 'Grok Build worktrees',
        href: 'https://docs.grok.com/build/agents-window/configuration/worktrees',
      },
      {
        label: 'Grok Build Cloud Agents',
        href: 'https://docs.grok.com/build/agents-window/cloud-agent',
      },
    ],
    rows: [
      {
        topic: 'Agent workflow',
        jackalope: 'Bring supported CLIs and their provider accounts into a shared workspace.',
        competitor:
          "Grok Build's agent, formerly Cursor's, edits files, searches the web, and runs terminal commands.",
      },
      {
        topic: 'Parallel work',
        jackalope: 'Worktrees, task dependencies, and combined results under one reviewed plan.',
        competitor: 'Separate worktree checkouts in the Agents Window, with configurable setup.',
      },
      {
        topic: 'Cloud execution',
        jackalope:
          'Agents on your computer; beta builds can also run Claude Code and Codex on a computer you pair, such as a Docker container or your own Agent37 account. Jackalope does not host computers.',
        competitor:
          'Cloud Agents run in their own virtual machines and do not need your computer to stay connected.',
      },
      {
        topic: 'Away from the desk',
        jackalope: 'Phone pairing over HTTPS, still in testing; no phone app in the app stores.',
        competitor: 'Start Cloud Agents from an iOS app, the web, Slack, GitHub, Linear or an API.',
      },
      {
        topic: 'Review',
        jackalope: 'Changed files, saved checks, outcome approval, and explicit local integration.',
        competitor:
          'Review worktree results, continue, create a commit or PR, or bring changes back.',
      },
    ],
    sections: [
      {
        title: 'Cursor is now Grok Build',
        paragraphs: [
          'On November 30, 2026, Cursor announced that "Cursor becomes the Grok Build desktop app" and that "the IDE, your agent sessions, and third-party models all work as they did before." The Grok Build terminal app now includes Cursor\'s agent harness. SpaceX completed its acquisition of Cursor in August 2026. Cursor\'s documentation links now lead to docs.grok.com, and cursor.com introduces Grok Build.',
        ],
        links: [
          {
            label: 'Cursor is now Grok Build',
            href: 'https://grok.com/news/cursor-is-now-grok-build',
          },
          {
            label: 'Cursor is now a part of SpaceX',
            href: 'https://cursor.com/blog/joining-spacex',
          },
        ],
      },
      {
        title: 'Cursor is more than an autocomplete comparison.',
        paragraphs: [
          "Grok Build's documentation, formerly Cursor's, covers an agent that edits code and runs tools, worktrees for parallel changes, and Cloud Agents. Its UI worktree controls live in the Agents Window. Evaluate the surface you intend to use.",
          "Jackalope's focus is the work around installed agent CLIs: which project and account own a task, what context carries forward, and how [several changes reach a reviewable result](/parallel-coding-agents/). It does not replace every editing feature in an IDE.",
        ],
      },
      {
        title: 'Decide where the work must run.',
        paragraphs: [
          "Grok Build documents Cloud Agents on separate virtual machines with browser and desktop control. That matters when a task must continue without your laptop online. Jackalope's tasks, recurring work, and local change monitors depend on the machine running the app. Beta builds can run a project's Claude Code and Codex agents on another computer you pair, either a Docker container you start or an Agent37 computer on your own key, while review and merging stay on your machine. That is in beta, and Jackalope does not host computers.",
          'Worktree separation alone does not isolate processes from local operating-system permissions. Check the tools, credentials, and environment used by the exact workflow you select in either product.',
        ],
        links: [{ label: "Jackalope's current roadmap", href: '/roadmap/' }],
      },
      {
        title: 'Compare a complete change, including one correction.',
        paragraphs: [
          'Use an existing repository and a small change with a clear acceptance check. Review the first result, send a focused correction, then inspect the final files and test output. Compare the effort required to recover context and deliver the change, rather than using agent count as a quality score.',
          "Consider Jackalope if coordinating several supported CLIs is the missing part of your workflow. Consider Grok Build's documented local and cloud flows when you want those capabilities in one editor. This comparison does not establish performance or cost advantages.",
        ],
        links: [{ label: 'Supported Jackalope agents', href: '/agents/' }],
      },
    ],
    faqs: [
      {
        question: 'Is Cursor still available?',
        answer:
          'Yes, as Grok Build. On November 30, 2026, Cursor became the Grok Build desktop app. Its announcement says the IDE, agent sessions and third-party models work as they did before.',
      },
      {
        question: 'Does Jackalope run the Cursor or Grok Build agent?',
        answer:
          'Jackalope has a native adapter for the Grok Build CLI, and its Add agent list includes Cursor among known ACP agents. It does not run the Grok Build desktop app or its Cloud Agents. You can use your preferred editor alongside a Jackalope project.',
      },
      {
        question: 'Does Jackalope replace Cursor Cloud Agents?',
        answer:
          "No. Jackalope runs agents on your computer. Beta builds can run a project's Claude Code and Codex agents on a computer you pair, such as a Docker container you start or an Agent37 computer on your own key. That is still in beta, and Jackalope does not host computers, so evaluate Grok Build's Cloud Agents separately if you need hosted execution.",
      },
      {
        question: 'Can I follow Jackalope work from my phone?',
        answer:
          'The desktop app can pair a phone over HTTPS, for example through Tailscale, to follow tasks, answer questions and review changes. Its release notes say the phone companion is still in testing, and the Android and iOS apps are not in the App Store or Google Play.',
      },
    ],
  },
  {
    slug: 'paradev',
    overview: {
      jackalope: 'Local tasks, dependencies, and one combined review.',
      competitor: 'Parallel agents on local, remote and cloud workspaces.',
      shared: ['Agent choice', 'Git worktrees', 'Scheduled work'],
    },
    name: 'Paradev',
    published,
    reviewed: '2026-12-02',
    seoTitle: 'Jackalope vs Paradev (formerly Superset): parallel agents',
    description:
      'Paradev, formerly Superset, and Jackalope both run coding agents in parallel Git worktrees. Compare platforms, dependencies, remote hosts and review.',
    lede: 'Both bring multiple coding agents into one workspace. The useful comparison is how you organize the work between the first prompt and the final integration.',
    signals: ['Agent choice', 'Worktree isolation', 'Recurring work', 'Review workflow'],
    sources: [
      { label: 'Paradev product overview', href: 'https://paradev.com/' },
      { label: 'Paradev documentation', href: 'https://docs.paradev.com/' },
      { label: 'Paradev automations', href: 'https://docs.paradev.com/automations' },
      { label: 'Paradev remote access', href: 'https://docs.paradev.com/remote-access' },
      { label: 'Paradev pricing', href: 'https://paradev.com/pricing' },
    ],
    rows: [
      {
        topic: 'Work organization',
        jackalope: 'Tasks with context, attempts, dependencies, and review.',
        competitor: 'Agent workspaces with branches, status, and review.',
      },
      {
        topic: 'Parallel changes',
        jackalope: 'Local worktrees; dependency-aware plans and combined patch preparation.',
        competitor: 'Isolated worktrees; branches and pull requests for integration.',
      },
      {
        topic: 'Recurring work',
        jackalope: 'Local recurring tasks and inspectable run history.',
        competitor: 'Scheduled agent sessions and automation controls.',
      },
      {
        topic: 'Remote execution',
        jackalope:
          'Agents on your computer; beta builds can also run Claude Code and Codex on a computer you pair, such as a Docker container or your own Agent37 account. Jackalope does not host computers.',
        competitor:
          'Remote hosts through its relay on Pro, and cloud workspaces on its Team and Ultra plans.',
      },
      {
        topic: 'Away from the desk',
        jackalope: 'Phone pairing over HTTPS, still in testing; no phone app in the app stores.',
        competitor: 'iOS and Android apps in the App Store and Google Play, on its Pro plan.',
      },
    ],
    sections: [
      {
        title: 'Where Paradev fits',
        paragraphs: [
          'Paradev was called Superset until its rename; superset.sh now redirects to paradev.com. It presents an MIT-licensed, agent-independent workspace with parallel worktrees, recurring automation, remote hosts, cloud workspaces and a built-in review flow. Its site offers macOS and Linux builds and says Windows is not yet available, and lists iOS and Android apps on its Pro plan. Its pricing page lists a free plan for one user with local workspaces, Pro at $20 per user per month with remote access, automations and mobile, and cloud workspaces from the $60 Team plan. It lets developers retain their agent accounts and switch agents by task. Its documentation also describes a CLI, TypeScript SDK, and MCP server for controlling the workspace programmatically.',
        ],
        links: [
          { label: "Read Paradev's product overview", href: 'https://paradev.com/' },
          {
            label: "Browse Paradev's documentation",
            href: 'https://docs.paradev.com/',
          },
          { label: 'Paradev automations', href: 'https://docs.paradev.com/automations' },
          { label: 'Paradev remote access', href: 'https://docs.paradev.com/remote-access' },
        ],
      },
      {
        title: 'Where Jackalope puts the emphasis',
        paragraphs: [
          'Jackalope starts with the outcome you want and keeps the brief, project context, selected account, attempts, questions, and result attached to it. That organization is useful when a task needs several follow-ups or when you return to a project after working elsewhere. You can inspect what happened without treating a terminal tab as the only record of the work.',
          'For coordinated changes, [a parallel plan](/parallel-coding-agents/) can name independent tasks, file scopes, dependencies, and a concurrency limit. Work that depends on another task waits for its changes to be integrated. This matters when an API change must land before an agent can build the interface that consumes it.',
        ],
      },
      {
        title: 'Compare integration, not just parallel execution',
        paragraphs: [
          'A good evaluation should include two agents changing related behavior. [Separate worktrees](/git-worktrees-for-ai-agents/) prevent edits from colliding in one directory, but they cannot prevent incompatible assumptions about an API or data shape. You still need a review of the combined result.',
          "Jackalope prepares a combined patch from selected results and rechecks the source and target before an explicit integration action. Assess whether that step helps you catch problems earlier than reviewing independent branches alone. Keep your project checks in the trial. A completed agent response or a clean merge doesn't prove the behavior is correct.",
        ],
      },
      {
        title: 'Accounts, automation, and cost',
        paragraphs: [
          "Paradev requires a Pro or Enterprise plan to create, run, or resume automations. Its automation documentation distinguishes a created workspace from a successful agent outcome: run history records dispatch, while the workspace contains the resulting work. It also documents failed dispatch to offline hosts. Include both the scheduled run and the agent's actual result when evaluating recurring work.",
          'For either workspace, list the agents and accounts you actually need before choosing. In Jackalope, provider support differs by adapter, and a catalog entry does not by itself mean task execution is implemented. Use the compatibility page to check your required agent and tool flow.',
          'Jackalope uses your installed agents and provider access; model usage is not included. Its public price has not been announced. Separate workspace charges, model usage, and any remote compute when estimating cost. Jackalope does not host computers; in beta builds, agents on a computer run in a Docker container you start or on your own Agent37 account. For unattended local tasks, include the practical requirement that the host and required services remain available.',
        ],
      },
      {
        title: 'Which workflow should you try?',
        paragraphs: [
          'Our take: put Paradev on your shortlist if remote hosts, hosted cloud workspaces, a phone app or scripting the workspace are central to how you work. Try Jackalope if your main problem is keeping task continuity and bringing dependent changes together for one deliberate review.',
          'Try a small feature split into a backend change, a user interface change, and a verification task. Record how often you must repeat context, how a blocked task becomes visible, and what evidence survives a follow-up. Those observations are more useful than counting how many sessions you can open.',
        ],
      },
    ],
    faqs: [
      {
        question: 'Is Paradev the same product as Superset?',
        answer:
          'Yes. Paradev is the new name of the coding-agent workspace previously called Superset; its old site and documentation addresses redirect to paradev.com. It is unrelated to Apache Superset, the data visualization project.',
      },
      {
        question: 'Is Jackalope a replacement for Paradev?',
        answer:
          'It is an alternative workspace for supervising coding agents. Evaluate the task and review flow against your needs. Remote execution in Jackalope is a beta feature on a computer you pair, and Jackalope does not host cloud workspaces.',
      },
      {
        question: 'Can I follow Jackalope work from my phone?',
        answer:
          'The desktop app can pair a phone over HTTPS, for example through Tailscale, to follow tasks, answer questions and review changes. Its release notes say the phone companion is still in testing, and the Android and iOS apps are not in the App Store or Google Play.',
      },
      {
        question: 'Can I keep using my existing agents?',
        answer:
          'Yes, with a supported Jackalope adapter and your own provider account. Check agent compatibility before moving work; provider features and authentication options differ.',
      },
      {
        question: 'Can I download Jackalope now?',
        answer:
          'Download Jackalope for Windows, macOS or Linux and start without an account; a free account is optional. Public pricing has not been announced.',
      },
    ],
  },
  {
    slug: 'orca',
    overview: {
      jackalope: 'Task history and evidence through to combined review.',
      competitor: 'Terminals, browser feedback, and diffs in one workspace.',
      shared: ['Git worktrees', 'Browser tools', 'Code review'],
    },
    name: 'Orca',
    published,
    reviewed: '2026-12-02',
    description:
      'Jackalope vs Orca: compare agent workspaces, browser evidence, terminals, remote access, account workflows, and review of parallel changes.',
    lede: 'Orca and Jackalope both bring agent work and code review together. Choose by the way you navigate active work, capture evidence, and finish a change.',
    signals: ['Task continuity', 'Browser tools', 'Agent accounts', 'Code review'],
    sources: [
      { label: 'Orca product overview', href: 'https://orca.dev/' },
      { label: 'What is Orca? Official documentation', href: 'https://orca.dev/docs' },
      { label: 'Orca Design Mode', href: 'https://orca.dev/docs/browser/design-mode' },
      { label: 'Orca mobile companion', href: 'https://orca.dev/docs/mobile' },
    ],
    rows: [
      {
        topic: 'Workspace focus',
        jackalope: 'Task intent, attempts, evidence, and review across projects.',
        competitor: 'Worktrees with agent sessions, terminals, browser panes, and diffs.',
      },
      {
        topic: 'Browser work',
        jackalope: 'Task-owned browser sessions and captured review evidence.',
        competitor: 'Per-worktree browser and Design Mode for sending UI context to agents.',
      },
      {
        topic: 'Review',
        jackalope: 'Individual results and combined patch preparation.',
        competitor: 'Diff annotation, agent feedback, and GitHub review tools.',
      },
      {
        topic: 'Away from the desktop',
        jackalope:
          'Phone pairing over HTTPS, still in testing, with no phone app in the app stores; agents on a computer you pair in beta builds.',
        competitor:
          'SSH hosts and cloud VMs you control, and a beta mobile companion in the App Store and Google Play.',
      },
    ],
    sections: [
      {
        title: 'Where Orca fits',
        paragraphs: [
          'Orca is a free, MIT-licensed app for macOS, Windows and Linux that combines agent terminals, Git worktrees, editing, browser tools, and diffs. Its product page describes Design Mode, inline diff comments sent to agents, remote servers, SSH hosts and cloud VMs, and a mobile companion for iOS and Android. Orca Bots take jobs from Slack, Linear, GitHub, Gmail or a webhook. Its documentation positions remote compute on machines and cloud accounts you control and says Orca is not a hosted VPS product.',
        ],
        links: [
          { label: "Explore Orca's published features", href: 'https://orca.dev/' },
          { label: "Read Orca's workspace model", href: 'https://orca.dev/docs' },
          { label: 'Orca Design Mode', href: 'https://orca.dev/docs/browser/design-mode' },
          { label: 'Orca mobile companion', href: 'https://orca.dev/docs/mobile' },
        ],
      },
      {
        title: 'A task can outlive its current session',
        paragraphs: [
          'Jackalope is organized around the work you want completed. A task retains its brief, project, account, follow-up attempts, questions, and result. When a change needs another pass, the original intent remains visible alongside what the agent did. This gives you a place to resume work without reconstructing the history from several terminal windows.',
          'That becomes useful across projects. You can look for work that needs attention, return to a specific task, and inspect its evidence before deciding what to ask next. The point of a trial is to see whether this organization reduces the effort of supervising your normal workload.',
        ],
      },
      {
        title: 'Browser inspection should end in usable evidence',
        paragraphs: [
          "For a user interface fix, include the reproduction steps, the expected result, a narrow viewport, and keyboard behavior in the task brief. Jackalope's browser workflow can retain screenshots and accessibility findings with the task so that review has more to go on than the agent's summary.",
          'Compare how naturally each workspace lets you move from an observed defect to a focused correction and then to evidence of the repaired behavior. A screenshot is one state, not proof that the entire flow works. Keep an explicit check for the original bug and any important failure state.',
        ],
      },
      {
        title: 'Review across more than one branch',
        paragraphs: [
          'Jackalope can prepare a combined patch from [parallel task results](/parallel-coding-agents/) before integration. For a feature with dependencies, its plan records which work must be integrated before the next task begins. These controls help separate "the agent finished" from "the change is ready for dependent work."',
          'A good trial includes a deliberately overlapping edit. Ask what happens when one task changes a shared type and another uses the old contract. Evaluate the review information, recovery path, and amount of manual explanation needed. Worktree isolation alone cannot resolve that kind of disagreement.',
        ],
      },
      {
        title: 'Choose around your daily loop',
        paragraphs: [
          "Orca's mobile companion documentation labels it beta. Its apps are in the App Store and Google Play, pair with a desktop through a one-time code over Orca Relay or the local network, and can reply to prompts, review changed files, commit and switch agent accounts. Jackalope's desktop app can pair a phone over HTTPS, for example through Tailscale, to follow tasks, answer questions and review changes, but its phone companion is still in testing and its Android and iOS apps are not in the stores.",
          'Our take: Orca is worth a look if a pane-based development environment, direct visual feedback to agents, a phone app or access to remote work is essential today. Jackalope is worth trying if you want project context, task continuity, and combined review to organize your agent work. Running agents on another computer is a beta feature in Jackalope that needs a Docker container you start or your own Agent37 account.',
          'Keep account requirements in the trial as well. Jackalope supports named agent profiles where the adapter permits them, but provider coverage differs. Model access comes from your own provider, and public Jackalope pricing has not been announced. Start with a disposable project and one familiar agent before moving a demanding workflow.',
        ],
      },
    ],
    faqs: [
      {
        question: "Does Jackalope have Orca's mobile workflow?",
        answer:
          "Not in the app stores yet. Jackalope's desktop app can pair a phone over HTTPS to follow tasks, answer questions and review changes, but its release notes say the phone companion is still in testing, and the Android and iOS apps are not in the App Store or Google Play. Running agents on a computer you pair, such as a Docker container or your own Agent37 account, is in beta builds only, and Jackalope does not host computers.",
      },
      {
        question: 'Do browser screenshots prove the code works?',
        answer:
          'No. In Jackalope they support review alongside the patch and reported checks. You still need to exercise the changed behavior and validate the result in the relevant environment.',
      },
      {
        question: 'Should I switch every project at once?',
        answer:
          'Start with one small project. Compare follow-up effort, review clarity, and account behavior before deciding whether to move more work.',
      },
    ],
  },
  {
    slug: 'conductor',
    overview: {
      jackalope: 'Coordinate dependent agent tasks on your machine.',
      competitor: 'Local and cloud workspaces with shared participation.',
      shared: ['Agent choice', 'Isolated workspaces', 'Diff review'],
    },
    name: 'Conductor',
    published,
    reviewed: '2026-12-02',
    description:
      'Jackalope vs Conductor, now part of Meta: compare platforms, cloud workspaces, shared sessions, phone access and how agent changes reach review.',
    lede: 'Conductor announced on November 4, 2026 that it is joining Meta, then said on November 13 that it is not shutting down. It is a Mac app with cloud workspaces and shared sessions. Jackalope is an open-source desktop app for Windows, macOS and Linux that coordinates agent tasks on your computer. Choose by where your agents should work and who needs to take part.',
    signals: [
      'Local or cloud',
      'Shared sessions',
      'Task dependencies',
      'Review before integration',
    ],
    sources: [
      { label: 'Conductor product overview', href: 'https://www.conductor.build/' },
      { label: 'Conductor documentation', href: 'https://www.conductor.build/docs' },
      {
        label: 'Conductor multiplayer',
        href: 'https://www.conductor.build/docs/cloud/collaboration',
      },
      { label: 'Conductor: joining Meta', href: 'https://www.conductor.build/announcement' },
      {
        label: 'Conductor 0.94.2: Conductor is back',
        href: 'https://www.conductor.build/changelog/0.94.2-conductor-is-back',
      },
      { label: 'Conductor: install', href: 'https://www.conductor.build/docs/installation' },
    ],
    rows: [
      {
        topic: 'Platforms',
        jackalope: 'Windows, macOS and Linux.',
        competitor: 'macOS; its install guide says Windows and Linux are not available yet.',
      },
      {
        topic: 'Execution',
        jackalope:
          'Agents on your computer; beta builds can also run them on a computer you pair, such as a Docker container.',
        competitor: 'Local workspaces and isolated cloud environments.',
      },
      {
        topic: 'Collaboration',
        jackalope: 'Coordination among agent tasks; shared human teams are future work.',
        competitor: 'Shared workspace links and real-time participation.',
      },
      {
        topic: 'Agent choice',
        jackalope: 'Supported native adapters with project/account configuration.',
        competitor: 'Claude Code, Codex, Cursor, and OpenCode are documented.',
      },
      {
        topic: 'Integration',
        jackalope: 'Dependency-aware plans and explicit combined patch review.',
        competitor: 'Workspace diffs, pull requests, merge, and archive flows.',
      },
      {
        topic: 'Away from the desk',
        jackalope: 'Phone pairing over HTTPS, still in testing; no phone app in the app stores.',
        competitor: 'An iOS app and an API, per its home page.',
      },
    ],
    sections: [
      {
        title: 'Conductor and Meta',
        paragraphs: [
          'On November 4, 2026, Conductor\'s founder announced that "Conductor is joining Meta". Reports at the time said new sign-ups and downloads had stopped and that Conductor Cloud would go read-only on November 13 and shut down on November 20. On November 13, Conductor\'s changelog said "Conductor isn\'t shutting down. It\'s back, and we\'re building again", and the announcement now reads "Plans have changed! We\'ll still be developing Conductor."',
          'As of December 2, 2026, its site carries the line "Conductor from Meta", offers a Mac download, and lists a December 1 release.',
        ],
        links: [
          {
            label: 'Conductor: the announcement',
            href: 'https://www.conductor.build/announcement',
          },
          {
            label: 'SiliconANGLE, November 4, 2026',
            href: 'https://siliconangle.com/2026/11/04/meta-acquires-ai-coding-startup-conductor-whose-app-runs-several-coding-agents-at-once/',
          },
          {
            label: 'The Register, November 5, 2026',
            href: 'https://www.theregister.com/a/5307711',
          },
          {
            label: 'Conductor 0.94.2: Conductor is back',
            href: 'https://www.conductor.build/changelog/0.94.2-conductor-is-back',
          },
        ],
      },
      {
        title: 'Where Conductor fits',
        paragraphs: [
          "Conductor's current site emphasizes cloud sandboxes and multiplayer workspaces. It describes isolated microVMs, shared workspace links, presence, and prompting agents together, and lists the desktop app, an iOS app and an API. Its documentation also describes local workspaces on a Mac and a workflow from agent execution through diff review, pull requests, merge, and archive.",
        ],
        links: [
          {
            label: "Read Conductor's cloud and multiplayer overview",
            href: 'https://www.conductor.build/',
          },
          { label: "Read Conductor's introduction", href: 'https://www.conductor.build/docs' },
          {
            label: 'Conductor multiplayer',
            href: 'https://www.conductor.build/docs/cloud/collaboration',
          },
        ],
      },
      {
        title: "Local coordination is Jackalope's starting point",
        paragraphs: [
          "Jackalope operates around installed agents and local Git projects, on Windows, macOS and Linux. The task carries its instructions, account, context, attempts, and review evidence. This is useful when your development workflow depends on tools and services already configured on your computer and you want to supervise the work there. Beta builds can also run a project's agents on another computer you pair, either a Docker container you start or an Agent37 computer on your own key, while review and merging stay on your machine. That is in beta, and Jackalope does not host computers.",
          "For multiple tasks, Jackalope can [create isolated worktrees](/git-worktrees-for-ai-agents/) and record dependencies. If a migration or API change needs to land first, dependent work waits for integration. Human collaboration in a shared live session is a different requirement; Jackalope's agent coordination should not be mistaken for a multiplayer product.",
        ],
      },
      {
        title: 'Choose the execution environment before the interface',
        paragraphs: [
          "Conductor's multiplayer documentation describes organization members opening shared workspaces and chats, seeing live output and presence, and reassigning work to teammates. Its direct workspace link is for organization members. That is a concrete human handoff flow to test if collaboration is your reason for choosing cloud execution.",
          'List what your project needs to run: a database, private packages, environment variables, a browser preview, and any platform-specific tooling. Then decide which of those can move to another environment. A remote workspace is useful only if it can reproduce the conditions under which your changes need to work.',
          'For a local Jackalope trial, start with a working checkout and establish a baseline build before asking an agent to edit it. Give each task clear setup and validation instructions. Local execution keeps the files on the host, but agents may still send code and context to their model providers.',
        ],
      },
      {
        title: 'Test how dependent changes reach review',
        paragraphs: [
          'A practical comparison is a feature with one shared contract and two callers. Let the first task propose the contract change, inspect it, and then let dependent work continue against the accepted result. Watch whether the tool makes the prerequisite and its status easy to understand.',
          "Jackalope's combined patch preparation provides a separate decision point before integration. You can examine selected outputs together, with source and target checks guarding against stale preparation. You still need project tests. A conflict-free combination can still break behavior.",
        ],
      },
      {
        title: 'Availability and the right fit',
        paragraphs: [
          'Our take: look at Conductor first if you are on a Mac and need shared cloud workspaces, live teammate participation or an iOS app today. Try Jackalope if you work on Windows or Linux, want an Apache 2.0 codebase, or want to coordinate local agents with project context and explicit review of dependent changes.',
          'Signing up for Jackalope is free, and public pricing has not been announced. Your provider account supplies model access. If you are budgeting for a cloud workflow, compare workspace subscription, execution resources, and model usage separately rather than treating the agent subscription as the whole cost.',
        ],
      },
    ],
    faqs: [
      {
        question: 'Is Conductor shutting down after joining Meta?',
        answer:
          'Not as of December 2, 2026. Conductor announced on November 4 that it is joining Meta and planned to wind down, then said on November 13 that it is not shutting down and is still being developed.',
      },
      {
        question: 'Does Jackalope run agents in hosted cloud sandboxes?',
        answer:
          "No. Agents run on your computer by default. Beta builds can run a project's agents on a computer you pair, such as a Docker container you start or an Agent37 computer on your own key. That is still in beta, and Jackalope does not host computers.",
      },
      {
        question: 'Can I follow Jackalope work from my phone?',
        answer:
          'The desktop app can pair a phone over HTTPS, for example through Tailscale, to follow tasks, answer questions and review changes. Its release notes say the phone companion is still in testing, and the Android and iOS apps are not in the App Store or Google Play.',
      },
      {
        question: 'Is agent coordination the same as multiplayer?',
        answer:
          'No. Jackalope coordinates tasks and dependencies among agents. Shared workspaces for human teammates are a separate, future capability.',
      },
      {
        question: 'Can local files still reach a model provider?',
        answer:
          'Yes. A local workspace describes where files and processes live. Agents and connected tools can send data under their own configuration and provider policies.',
      },
    ],
  },
  {
    slug: 'emdash',
    overview: {
      jackalope: 'Task dependencies and evidence in a combined review.',
      competitor: 'Parallel development with reusable tools and remote hosts.',
      shared: ['Git worktrees', 'MCP tools', 'Review workflow'],
    },
    name: 'Emdash',
    published,
    reviewed,
    description:
      'Jackalope vs Emdash: compare parallel agents, reusable context, MCP tools, recurring tasks, browser previews, remote development, and review.',
    lede: 'Both products connect agent work with the surrounding development workflow. Compare the depth of your required integrations and the way a task moves from setup to review.',
    signals: ['Reusable context', 'MCP connections', 'Recurring tasks', 'Browser evidence'],
    sources: [
      { label: 'Emdash product overview', href: 'https://emdash.com/' },
      { label: 'Emdash official documentation', href: 'https://emdash.com/docs' },
      { label: 'Emdash remote development', href: 'https://emdash.com/docs/remote-development' },
      { label: 'Emdash MCP library', href: 'https://emdash.com/docs/library/mcp' },
    ],
    rows: [
      {
        topic: 'Parallel tasks',
        jackalope: 'Isolated worktrees with task dependencies and a concurrency limit.',
        competitor: 'Worktree-based tasks with separate conversations and review state.',
      },
      {
        topic: 'Reusable resources',
        jackalope: 'Project instructions, knowledge, workflows, and selected MCP tools.',
        competitor: 'Library of prompts, skills, and MCP servers.',
      },
      {
        topic: 'Review and evidence',
        jackalope: 'Task evidence and combined patch preparation.',
        competitor: 'Diff review, browser previews, PRs, and CI monitoring.',
      },
      {
        topic: 'Remote development',
        jackalope: 'Planned; current task execution is local.',
        competitor: 'SSH and provisioned remote workspaces are documented.',
      },
    ],
    sections: [
      {
        title: 'Where Emdash fits',
        paragraphs: [
          'Emdash describes an open-source development environment with parallel agents, recurring work, an in-app browser, and reusable prompts, skills, and MCP servers. Its documentation includes issue intake, GitHub checks, remote development, and persistent terminal sessions. It advertises broad CLI agent coverage and desktop downloads for macOS, Windows, and Linux.',
        ],
        links: [
          { label: "Explore Emdash's product", href: 'https://emdash.com/' },
          { label: "Read Emdash's capability overview", href: 'https://emdash.com/docs' },
          {
            label: 'Emdash remote development',
            href: 'https://emdash.com/docs/remote-development',
          },
          { label: 'Emdash MCP library', href: 'https://emdash.com/docs/library/mcp' },
        ],
      },
      {
        title: 'Project context should survive changing agents',
        paragraphs: [
          'Jackalope keeps [project instructions and selected tools at the project level](/features/project-context-for-coding-agents/), with relevant context attached to the task. The goal is continuity when you change workers or revisit unfinished work. A follow-up should begin with an understandable brief and previous result, rather than requiring a fresh explanation of the entire project.',
          "When comparing resource libraries, bring one real project rule, one reusable workflow, and one external tool. Check whether each reaches the agent that needs it and whether you can inspect the effective configuration. A large library doesn't help much if its instructions never reach the intended task.",
        ],
      },
      {
        title: 'Tool availability is a contract to check',
        paragraphs: [
          "Emdash's MCP library writes configuration into the selected agents' native config files, making those connections available in sessions outside Emdash too. Jackalope's project selection is a different delivery model. When evaluating either, check whether a tool should follow the account everywhere or be selected for a particular project and task.",
          "Jackalope's MCP support depends on the selected agent adapter and connection. It manages project-selected tools centrally, but that does not mean every provider supports the same delivery method or interaction. Check compatibility for the exact agent and service combination you plan to use.",
          'Use a harmless read operation in your first trial. Confirm which project supplied the connection, whether the agent can discover the relevant capability, and what happens when access fails. Keep credentials and production write permissions out of a comparison exercise until you understand the flow.',
        ],
      },
      {
        title: 'Recurring work needs a review habit',
        paragraphs: [
          'A useful recurring task produces something you can inspect: a maintenance patch, a test report, or a bounded investigation. Jackalope keeps recurring work connected to local execution and task history. Plan around the availability of the host and its dependencies.',
          'Try a weekly dependency review with an explicit instruction to report findings before changing versions. Then evaluate how clearly you can identify the latest run, inspect its result, and stop or revise the task. Frequency is less important than whether an unattended result is understandable when you return.',
        ],
      },
      {
        title: 'Choose by the work around the agent',
        paragraphs: [
          'Our take: look at Emdash if a broad agent catalog, issue intake, or remote development is central to your workflow. Look at Jackalope if your priority is carrying context and evidence through a local task lifecycle, with dependent work and combined review.',
          'Use the same small UI change in both trials. Capture a browser check, request a follow-up, and review the final patch. Signing up for Jackalope is free. Model access remains with your provider, and public Jackalope pricing has not been announced.',
        ],
      },
    ],
    faqs: [
      {
        question: "Does Jackalope support every agent in Emdash's catalog?",
        answer:
          'No. Jackalope implements specific adapters, and some catalog entries support setup without task execution. Check the current compatibility page for your agent.',
      },
      {
        question: 'Does adding an MCP server make every tool available everywhere?',
        answer:
          'No. Tool delivery depends on connection configuration, project selection, and the agent adapter. Verify the exact combination with a small task.',
      },
      {
        question: 'Can I move my entire development setup without testing it?',
        answer:
          'Start with a disposable project and one workflow. Validate instructions, tool access, setup, and review before transferring important work.',
      },
    ],
  },
  {
    slug: 'braid',
    overview: {
      jackalope: 'Keep task context and dependent changes together.',
      competitor: 'Project setup, agent sessions, and the pull request lifecycle.',
      shared: ['Local agents', 'Git worktrees', 'Code review'],
    },
    name: 'Braid',
    published,
    reviewed,
    description:
      'Jackalope vs Braid: compare Git worktrees, agent sessions, project setup, GitHub review, task dependencies, and integration of parallel changes.',
    lede: 'Worktrees give parallel coding agents separate places to edit. The choice of workspace determines how you prepare those places and bring the results back together.',
    signals: ['Git worktrees', 'Project setup', 'Session context', 'Combined review'],
    sources: [
      { label: 'Braid product overview', href: 'https://getbraid.dev/' },
      {
        label: 'Braid projects and worktrees documentation',
        href: 'https://getbraid.dev/docs/features/projects-and-worktrees/',
      },
    ],
    rows: [
      {
        topic: 'Primary organization',
        jackalope: 'Tasks, attempts, project context, and review evidence.',
        competitor: 'Projects, worktrees, agent sessions, and a session/PR overview.',
      },
      {
        topic: 'Project setup',
        jackalope: 'Project instructions and task context for supported local agents.',
        competitor: 'Lifecycle scripts, copied setup files, and branch-prefix configuration.',
      },
      {
        topic: 'Review workflow',
        jackalope: 'Prepare selected changes as a combined patch before integration.',
        competitor: 'Built-in stage, commit, push, PR checks, and merge controls.',
      },
      {
        topic: 'Dependent work',
        jackalope: 'Plans hold dependent tasks until prerequisite integration.',
        competitor: 'Separate worktrees organize parallel branches and sessions.',
      },
    ],
    sections: [
      {
        title: 'Where Braid fits',
        paragraphs: [
          'Braid presents a desktop workspace with Git worktrees, agent sessions, terminals, an editor, and GitHub review controls. Its documentation describes per-project setup, run, and archive scripts, plus copying local configuration into new worktrees. Worktree navigation includes status indicators and pull request badges.',
        ],
        links: [
          { label: "Explore Braid's features", href: 'https://getbraid.dev/' },
          {
            label: "Read Braid's project setup documentation",
            href: 'https://getbraid.dev/docs/features/projects-and-worktrees/',
          },
        ],
      },
      {
        title: 'A worktree is the start of a task environment',
        paragraphs: [
          'A separate checkout gives an agent [its own files and branch](/git-worktrees-for-ai-agents/). It does not automatically provide dependencies, a database, environment configuration, or an unused development-server port. Include those requirements when comparing any workspace that creates worktrees for you.',
          'Jackalope attaches project context and instructions to tasks so the agent can understand the setup and expected outcome. For an evaluation, choose a repository whose baseline checks already pass. Record the commands needed to reproduce that baseline in a new checkout, then see how well the task retains that knowledge.',
        ],
      },
      {
        title: 'Follow the outcome through multiple attempts',
        paragraphs: [
          'In Jackalope, a task keeps the brief, agent, account, questions, follow-up attempts, and result together. That separates the work you asked for from any single run that tried to complete it. A correction remains part of the same outcome instead of becoming an unrelated session.',
          'Test this with a bug that needs a second pass. Ask the agent to fix the reproduction, inspect the result, and then supply a missed edge case. Compare how easy it is to understand the original requirement, the rejected behavior, and the latest change without reopening every conversation.',
        ],
      },
      {
        title: 'Review the relationship between branches',
        paragraphs: [
          "Jackalope's [parallel plans](/parallel-coding-agents/) can express dependencies and delay downstream work until an upstream change is integrated. Its review preparation combines selected task outputs and rechecks the source and target state before integration. Test this on changes that share a public interface.",
          'For example, split a settings feature into persistence, validation, and presentation. Decide which pieces can run independently and which require an accepted contract first. A workspace helps when it makes that sequence visible; opening all three agents at once is not necessarily the fastest route to a correct result.',
        ],
      },
      {
        title: 'Make the decision with a real branch lifecycle',
        paragraphs: [
          'Our take: Braid is worth trying if you want project setup, editing, sessions, and GitHub review close together. Try Jackalope if you want task history and explicit integration of dependent results to organize your work.',
          'Run the trial through review and cleanup rather than stopping when the agent replies. Verify that important uncommitted files remain available, identify which branch owns the final change, and confirm your normal checks on the combined result. Jackalope is in early access, with model access supplied by your provider and public pricing still unannounced.',
        ],
      },
    ],
    faqs: [
      {
        question: 'Do separate worktrees guarantee conflict-free changes?',
        answer:
          'No. They separate working directories. Different branches can still change the same code or make incompatible assumptions, so integration and behavior checks remain necessary.',
      },
      {
        question: 'Is a task the same as an agent session?',
        answer:
          'In Jackalope, a task can contain multiple attempts and follow-ups. The task preserves the requested outcome and its history beyond one session.',
      },
      {
        question: 'What should I compare before switching?',
        answer:
          'Use a real setup, edit, follow-up, review, and cleanup cycle. Check agent compatibility and preserve your existing work until the new workflow is accepted.',
      },
    ],
  },
  {
    slug: 'worktree',
    overview: {
      jackalope: 'Supervise local agent tasks and review combined changes.',
      competitor: 'Bring teammates into shared AI conversations.',
      shared: ['Local execution', 'Project context', 'MCP tools'],
    },
    name: 'Worktree',
    published,
    reviewed: '2026-12-02',
    description:
      'Jackalope vs Worktree: compare agent coordination with shared AI threads, team collaboration, where projects run, provider connections, and review.',
    lede: 'Worktree is a product for people collaborating with AI. Jackalope focuses on coordinating coding-agent tasks. Decide who needs to share the work before comparing the interfaces.',
    signals: ['Human collaboration', 'Agent coordination', 'Execution location', 'Review context'],
    sources: [
      { label: 'Worktree product overview', href: 'https://tryworktree.com/' },
      { label: 'Worktree documentation', href: 'https://tryworktree.com/docs' },
      { label: 'Worktree cloud workspaces', href: 'https://tryworktree.com/docs/cloud-workspaces' },
      { label: 'Worktree providers and MCP', href: 'https://tryworktree.com/docs/connections' },
      { label: 'Worktree downloads', href: 'https://tryworktree.com/download' },
    ],
    rows: [
      {
        topic: 'Collaboration model',
        jackalope: 'Local supervision and coordination of agent tasks.',
        competitor: 'Human teammates can participate in shared AI threads.',
      },
      {
        topic: 'Execution options',
        jackalope:
          'Agents on your computer; beta builds can also run Claude Code and Codex on a computer you pair, such as a Docker container or your own Agent37 account. Jackalope does not host computers.',
        competitor:
          'Projects run on your computer or on a host that shares them; its docs say managed Cloud workspaces are not available in the current alpha.',
      },
      {
        topic: 'Context and tools',
        jackalope: 'Project context and selected MCP tools for supported agents.',
        competitor:
          'Built on OpenCode; in a shared project, tools run on the host and each person uses their own provider.',
      },
      {
        topic: 'Availability',
        jackalope: 'Windows, macOS and Linux; free to download, account optional.',
        competitor: 'Free alpha downloads for macOS, Windows and Linux; no account needed.',
      },
      {
        topic: 'Review',
        jackalope: 'Task evidence, attempts, and combined patch preparation.',
        competitor: 'Conversation and changed files together for shared review.',
      },
    ],
    sections: [
      {
        title: 'Where Worktree fits',
        paragraphs: [
          'Worktree brings shared agent conversations, code changes, and human collaboration into a desktop workspace. Its docs describe the current release as an alpha, 0.1.0-alpha.1, built on OpenCode. Projects run on a computer you control, and sharing lets approved collaborators work with a project on its host computer, which has to be online. The docs say paid plans, account-based Teams and managed Cloud workspaces are not available in this release.',
        ],
        links: [
          { label: "Explore Worktree's collaboration model", href: 'https://tryworktree.com/' },
          {
            label: 'Read the Worktree Desktop documentation',
            href: 'https://tryworktree.com/docs',
          },
          {
            label: 'Worktree cloud workspaces',
            href: 'https://tryworktree.com/docs/cloud-workspaces',
          },
          { label: 'Worktree providers and MCP', href: 'https://tryworktree.com/docs/connections' },
        ],
      },
      {
        title: 'Separate team collaboration from agent coordination',
        paragraphs: [
          'Jackalope organizes tasks assigned to coding agents. It can carry project context, account choices, task dependencies, and results across a local workflow. That helps one operator supervise several pieces of work without confusing their branches or losing the original brief.',
          "A team sharing a live conversation has additional needs: who can join, who can send instructions, who owns the environment, and who makes the final review decision. Jackalope's current agent coordination does not implement that shared-human-workspace model. If your team needs that, it's a real gap, not a cosmetic one.",
        ],
      },
      {
        title: 'Decide who needs the execution environment',
        paragraphs: [
          "Worktree's provider documentation says each participant connects their own AI provider on their own computer. In a shared project, the host runs the agent and tools, model inference goes through the sender's own provider connection, and the host does not receive that person's API key or OAuth token. Running a shared project still needs the host computer to be online.",
          'If the same developer always runs and reviews the project, a local workflow may be sufficient. If a teammate needs to continue while that developer is offline, the lifetime and accessibility of the environment become part of the product choice. Write down those requirements before trialing tools.',
          "In Jackalope, repositories and task workspaces live on your computer. Beta builds can run a project's Claude Code and Codex agents on another computer you pair, either a Docker container you start or an Agent37 computer on your own key, while review and merging stay on your machine; Jackalope does not host computers. The desktop app can also pair a phone over HTTPS to follow tasks and answer questions, but the phone companion is still in testing and its Android and iOS apps are not in the app stores. Agents and connected services can still transmit context according to their configuration. Local storage does not imply that no data reaches a provider, and separate account profiles do not isolate access to local files.",
        ],
      },
      {
        title: 'Review with enough context to make a decision',
        paragraphs: [
          "Jackalope keeps the task's requested outcome, attempts, evidence, and resulting patch connected. For parallel work, [combined review](/parallel-coding-agents/) helps you inspect how changes fit together before integration. A dependency can wait for the prerequisite's actual integration rather than trusting a completion message.",
          'Try a bug investigation followed by an implementation and a verification pass. Ask whether another reviewer can identify what was requested, what changed, which checks ran, and what remains uncertain. A useful record makes those questions answerable without a separate verbal handoff.',
        ],
      },
      {
        title: 'Choose the collaboration you actually need',
        paragraphs: [
          'Our take: shortlist Worktree if teammates must participate in the same agent conversation or share an execution environment. Try Jackalope if your requirement is local coordination of independent and dependent agent tasks with a clear review decision.',
          "For costs, Worktree's documentation says its current alpha is free and that your AI provider's charges and subscription terms still apply. Jackalope's public pricing is unannounced, and it also uses your own agent provider access. Avoid comparing only subscription labels when hosting and model costs differ.",
        ],
        links: [
          { label: "Worktree's workspace and plan overview", href: 'https://tryworktree.com/docs' },
        ],
      },
    ],
    faqs: [
      {
        question: 'Is Worktree the same thing as a Git worktree?',
        answer:
          'No. Worktree is the product at tryworktree.com. A Git worktree is a separate checkout associated with a repository; both products use that Git concept in their workflows.',
      },
      {
        question: 'Can teammates join a Jackalope task live?',
        answer:
          'Shared team workspaces are future work. Current coordination concerns agent tasks and their dependencies, rather than multiple people participating in one live session.',
      },
      {
        question: 'Can I evaluate Jackalope for a solo workflow?',
        answer:
          'Yes. Sign up free, then start with a familiar local project and compare task history, context, and review against your existing process.',
      },
    ],
  },
  {
    slug: 'codius',
    overview: {
      jackalope: 'Local task continuity from the brief to the final patch.',
      competitor: 'Reach agents on your own hosts from desktop, web, or phone.',
      shared: ['Agent choice', 'Git worktrees', 'Scheduled work'],
    },
    name: 'Codius',
    published,
    reviewed: '2026-12-02',
    description:
      'Jackalope vs Codius: compare local agent tasks with desktop, web, and mobile access, host ownership, recurring work, providers, and code review.',
    lede: 'Codius emphasizes reaching your agents across devices. Jackalope emphasizes the continuity of local tasks and the review of their results. Start with where you need to work.',
    signals: ['Host ownership', 'Cross-device access', 'Task history', 'Review evidence'],
    sources: [
      { label: 'Codius product overview', href: 'https://codius.ai/' },
      { label: 'Codius CLI and host workflow', href: 'https://codius.ai/codius-cli' },
      { label: 'Codius pricing', href: 'https://codius.ai/pricing' },
    ],
    rows: [
      {
        topic: 'Access surfaces',
        jackalope:
          'Desktop app and terminal command; phone pairing over HTTPS is still in testing, with no phone app in the app stores.',
        competitor: 'Desktop for macOS, Windows and Linux, a web app, and iOS and Android apps.',
      },
      {
        topic: 'Execution host',
        jackalope:
          'Agents on your computer; beta builds can also run Claude Code and Codex on a computer you pair, such as a Docker container or your own Agent37 account. Jackalope does not host computers.',
        competitor:
          'Hosts you control, such as a laptop, private VM or dev server, reached directly or through an encrypted relay.',
      },
      {
        topic: 'Provider configuration',
        jackalope: 'Supported adapters, named accounts, and project choices.',
        competitor:
          'First-class agents, an ACP catalog, and optional Codius models on Pro ($20 a month) or Max ($100 a month).',
      },
      {
        topic: 'Work and review',
        jackalope: 'Attempts, task evidence, dependencies, and combined patches.',
        competitor: 'Sessions, worktrees, previews, review, and scheduled work.',
      },
    ],
    sections: [
      {
        title: 'Where Codius fits',
        paragraphs: [
          'Codius advertises desktop, browser, and phone access to coding agents running on hosts you control. Its site lists macOS, Windows, Linux, iOS, Android and web, and describes direct or encrypted relay connections, isolated worktrees, schedules, browser previews, and a catalog of agents. The CLI covers host, pairing, schedule, and daemon workflows. The Codius App is open source under AGPL-3.0 and free to use; optional Codius model access through a paid coding plan is distinct from bringing an existing agent account.',
        ],
        links: [
          { label: "Read Codius's product and provider overview", href: 'https://codius.ai/' },
          { label: 'Explore the Codius CLI', href: 'https://codius.ai/codius-cli' },
        ],
      },
      {
        title: 'Access and coordination are separate decisions',
        paragraphs: [
          'Being able to reach an agent from another device solves an access problem. Knowing which task needs attention, which account ran it, and whether related changes are ready to integrate solves a coordination problem. Some workflows need both; others are primarily local.',
          "Jackalope focuses on coordination, through tasks with project context, attempts, questions, results, and evidence. Its desktop app can pair a phone over HTTPS, for example through Tailscale, to follow tasks, answer questions and review changes, but the phone companion is still in testing and its Android and iOS apps are not in the App Store or Google Play. Beta builds can run a project's Claude Code and Codex agents on another computer you pair, either a Docker container you start or an Agent37 computer on your own key; Jackalope does not host computers. If checking in from a phone app is essential to your day, make that a requirement before weighing the rest of the interface.",
        ],
      },
      {
        title: 'Keep the account and project attached to the work',
        paragraphs: [
          'Jackalope supports project-level agent choices and named account profiles where the adapter permits them. A task continuation retains its original account binding. This is useful when work and personal projects must use different provider identities and you need to understand which identity belongs to an existing task.',
          'Evaluate the actual agent you intend to use rather than a provider logo. Authentication, model selection, tools, usage reporting, and continuation support can differ between adapters. A successful sign-in is not enough. Run a small task and a follow-up, then inspect the recorded result.',
        ],
      },
      {
        title: 'Review the result when you return',
        paragraphs: [
          'A task running while you are occupied elsewhere should leave a result you can understand. In Jackalope, the requested outcome, attempts, reported checks, and evidence remain together. [Selected parallel results](/parallel-coding-agents/) can be prepared as a combined patch before an explicit integration decision.',
          'For a useful trial, ask for a focused bug fix, leave it running, and come back without rereading the whole transcript. Can you identify the changed behavior, find the relevant files, and see what the agent did not verify? Then request a correction and confirm that the original intent remains easy to find.',
        ],
      },
      {
        title: 'Compare the full operating cost',
        paragraphs: [
          'Our take: look at Codius if cross-device access to your own hosts, including from a phone app today, is a priority. Try Jackalope if you want local task supervision, project continuity, and combined review without making remote access part of the workflow.',
          'List model usage, host resources, and any workspace or connection plan separately when comparing costs. Jackalope does not include an AI subscription and has not announced public pricing. For a local trial, include the practical cost of keeping your development environment available for scheduled tasks.',
        ],
      },
    ],
    faqs: [
      {
        question: 'Can Jackalope reach my agents from a phone?',
        answer:
          'The desktop app can pair a phone over HTTPS, for example through Tailscale, to follow tasks, answer questions and review changes. Its release notes say the phone companion is still in testing, and the Android and iOS apps are not in the App Store or Google Play. Work stays on the computer running it.',
      },
      {
        question: 'Does Jackalope include model credits?',
        answer:
          'No. You bring a supported locally installed agent and its provider account. The provider determines model access, usage limits, and charges.',
      },
      {
        question: 'What should I test with multiple accounts?',
        answer:
          'Check the selected identity on a new task, continue an existing task, and confirm the recorded account remains correct. Jackalope account support depends on the agent adapter.',
      },
    ],
  },
  {
    slug: 'hermes',
    overview: {
      jackalope: 'A workspace around your supported coding agents.',
      competitor: 'An agent with persistent memory and messaging.',
      shared: ['Persistent context', 'Tool use', 'Automation'],
    },
    name: 'Hermes Agent',
    published,
    reviewed,
    description:
      'Jackalope vs Hermes Agent by Nous Research: compare coding-agent workspaces with persistent agent memory, messaging, automation, and task review.',
    lede: 'Hermes is an agent with memory, tools, and automation. Jackalope is a workspace for supervising supported coding agents. They sit at different layers of a workflow.',
    signals: ['Agent or workspace', 'Persistent context', 'Automation', 'Human review'],
    sources: [
      { label: 'Hermes Agent by Nous Research', href: 'https://hermes-agent.nousresearch.com/' },
      { label: 'Hermes Agent documentation', href: 'https://hermes-agent.nousresearch.com/docs' },
      {
        label: 'Hermes memory system',
        href: 'https://hermes-agent.nousresearch.com/docs/user-guide/features/memory',
      },
      {
        label: 'Hermes tools and execution backends',
        href: 'https://hermes-agent.nousresearch.com/docs/user-guide/features/tools',
      },
    ],
    rows: [
      {
        topic: 'Product role',
        jackalope: 'Desktop workspace coordinating supported coding agents.',
        competitor: 'An autonomous agent with memory, tools, and model configuration.',
      },
      {
        topic: 'Continuity',
        jackalope: 'Project context, task attempts, results, and review history.',
        competitor: 'Persistent memory and reusable agent-created skills.',
      },
      {
        topic: 'Automation',
        jackalope: 'Local recurring tasks and dependency-aware agent plans.',
        competitor: 'Gateway scheduling, messaging integrations, and subagents.',
      },
      {
        topic: 'Execution and review',
        jackalope: 'Local Git worktrees and explicit combined patch review.',
        competitor: 'Configurable execution backends and general-purpose agent tools.',
      },
    ],
    sections: [
      {
        title: 'Where Hermes Agent fits',
        paragraphs: [
          "Nous Research's Hermes Agent combines persistent memory, skills, tools, messaging integrations, scheduling, and subagents. Its documentation describes configurable model providers and multiple execution backends. It is a general-purpose agent that can perform coding and other work, rather than solely an interface for supervising independent coding-agent products.",
        ],
        links: [
          { label: 'Explore Hermes Agent', href: 'https://hermes-agent.nousresearch.com/' },
          {
            label: 'Read the official Hermes documentation',
            href: 'https://hermes-agent.nousresearch.com/docs',
          },
          {
            label: 'Hermes memory system',
            href: 'https://hermes-agent.nousresearch.com/docs/user-guide/features/memory',
          },
          {
            label: 'Hermes tools and execution backends',
            href: 'https://hermes-agent.nousresearch.com/docs/user-guide/features/tools',
          },
        ],
      },
      {
        title: 'Choose the layer you need to change',
        paragraphs: [
          'If you want a different agent to reason, use tools, and remember previous work, you are evaluating the worker. If you already use several coding agents and want to organize their projects, accounts, tasks, and results, you are evaluating the workspace around those workers.',
          "Jackalope addresses that workspace layer. It retains the task brief, selected agent and account, worktree, attempts, questions, and evidence. It does not promise to make every provider behave identically or to replace the agent's reasoning. Judge it by the supervision and review work it helps you do.",
        ],
      },
      {
        title: 'Memory and project context are related but different',
        paragraphs: [
          'Hermes documents bounded memory files that are loaded as a snapshot at the start of a session. Updates persist for later sessions, and separate agents should use separate profiles. Compare those ownership and update rules with the project guidance you want a coding task to receive, instead of treating every form of persistent context as interchangeable.',
          'A useful comparison asks what information should persist, who controls it, and how it affects the next task. Personal preferences, project architecture, a reusable procedure, and evidence from a failed attempt are different kinds of context. Putting them all in one conversation can make later work harder to understand.',
          'Jackalope keeps project context and task history connected to the relevant project and outcome. When trialing it, return to an unfinished task after completing unrelated work. Check that the original request, account, and previous result remain identifiable, and that the agent receives the instructions appropriate to that project.',
        ],
      },
      {
        title: 'Automation still needs an acceptance step',
        paragraphs: [
          'An agent can finish a sequence of tool calls without satisfying the original requirement. Jackalope makes review part of the task lifecycle: inspect the patch, reported checks, and evidence before accepting the result. For [parallel work](/parallel-coding-agents/), prepare the combined changes and review their interaction before integration.',
          'Use two different trial tasks to separate these needs. One might be a recurring research summary, where freshness and useful sources matter. The other might be a code change across two dependent components, where branch state, tests, and integration matter. The best choice may differ between those tasks.',
        ],
      },
      {
        title: 'A complementary idea is not an implemented integration',
        paragraphs: [
          'Our take: look at Hermes if you want a persistent general-purpose agent with automation and messaging. Look at Jackalope if you want to supervise supported coding agents in local projects and retain a reviewable history of their work.',
          "Jackalope does not currently advertise a native Hermes task adapter. Don't assume the two can be connected just because their roles could fit together. Check supported adapters before planning a combined workflow. Jackalope is in early access, public pricing is unannounced, and model access comes from your own provider.",
        ],
      },
    ],
    faqs: [
      {
        question: 'Is Jackalope another AI model or agent?',
        answer:
          'Jackalope is a desktop workspace and execution harness for supported coding agents. Users bring locally installed agents and their provider accounts.',
      },
      {
        question: 'Can I run Hermes inside Jackalope?',
        answer:
          'A native Hermes task adapter is not currently advertised. Treat that integration as unsupported unless the current compatibility documentation explicitly says otherwise.',
      },
      {
        question: 'Which Hermes product is compared here?',
        answer:
          'This page refers to Hermes Agent by Nous Research at hermes-agent.nousresearch.com, not unrelated products with the Hermes name.',
      },
    ],
  },
  {
    slug: 'claude-squad',
    overview: {
      jackalope: 'A desktop app: tasks, worktrees, questions and review in one window.',
      competitor: 'A terminal UI with one tmux session and Git worktree per agent.',
      shared: ['Git worktrees', 'Your own agent CLIs', 'Free and open source'],
    },
    name: 'Claude Squad',
    seoTitle: 'Claude Squad alternative with a desktop GUI | Jackalope',
    headline: 'A Claude Squad alternative with a desktop GUI',
    published: '2026-12-02',
    reviewed: '2026-12-02',
    description:
      'Claude Squad runs coding agents in tmux and Git worktrees from your terminal. Compare it with Jackalope, an open-source desktop app for the same job.',
    lede: 'Claude Squad is a free, open-source terminal app that runs Claude Code, Codex, Gemini and other agents in separate tmux sessions and Git worktrees. If you want the same parallel workflow in a desktop window, with native Windows support and review in one place, Jackalope is an open-source alternative. Here is what each one does well.',
    signals: ['Terminal or desktop', 'Windows support', 'Agent choice', 'Review before merge'],
    sources: [
      { label: 'Claude Squad on GitHub', href: 'https://github.com/smtg-ai/claude-squad' },
      { label: 'Claude Squad website', href: 'https://smtg-ai.github.io/claude-squad/' },
      {
        label: 'Claude Squad install script',
        href: 'https://github.com/smtg-ai/claude-squad/blob/main/install.sh',
      },
      {
        label: 'Claude Squad v1.0.20 release',
        href: 'https://github.com/smtg-ai/claude-squad/releases/tag/v1.0.20',
      },
    ],
    rows: [
      {
        topic: 'Interface',
        jackalope: 'Desktop app, plus a jackalope terminal command that shares its conversations.',
        competitor: 'Terminal UI, started with cs, that manages tmux sessions.',
      },
      {
        topic: 'Platforms',
        jackalope: 'Windows (Microsoft Store), macOS and Linux; agents run natively on Windows.',
        competitor:
          'Builds for macOS, Linux and Windows; needs tmux, which its installer says to get through WSL or another method on Windows.',
      },
      {
        topic: 'Agents',
        jackalope:
          'Native adapters for Codex, Claude Code, Gemini CLI, Grok Build, OpenCode, Kimi Code and Antigravity, plus other ACP agents.',
        competitor:
          'Any command you configure; its README names Claude Code, Codex, Gemini and Aider, and its repository description adds OpenCode and Amp.',
      },
      {
        topic: 'Review',
        jackalope:
          "Each task's diff, checks and evidence, a combined patch for related tasks, and a merge only after you approve.",
        competitor:
          'Preview and diff tabs; commit and push a branch to GitHub, or check out changes and pause the session.',
      },
      {
        topic: 'License',
        jackalope: 'Apache 2.0.',
        competitor: 'AGPL-3.0.',
      },
    ],
    sections: [
      {
        title: 'What Claude Squad does well',
        paragraphs: [
          "Claude Squad is a terminal program, installed as cs through Homebrew or an install script, with tmux and the GitHub CLI as prerequisites. Each session runs an agent in its own tmux session on its own Git worktree branch, so several agents work at once without conflicts, and you move between them from one terminal window. A preview tab shows the agent's output and a diff tab shows its changes. You can attach to a session to prompt it again, check out its changes and pause it, or commit and push its branch to GitHub.",
          "An experimental --autoyes flag accepts prompts automatically for background work, and profiles let you switch between agent commands when you create a session. Because it runs in a terminal and leaves each agent's own interface as it is, it suits people who already work in tmux, including in an SSH session on another machine.",
        ],
        links: [{ label: 'Claude Squad README', href: 'https://github.com/smtg-ai/claude-squad' }],
      },
      {
        title: 'What Jackalope adds',
        paragraphs: [
          "Jackalope is a desktop app for the same job. Instead of tmux panes, each task has a page with its brief, the agent's questions and permission requests, the result, the diff, the checks that ran and any screenshots. A work list and an Inbox show what needs you across projects.",
        ],
        bullets: [
          'Runs natively on Windows from the Microsoft Store, with no tmux or WSL, as well as on macOS and Linux.',
          'Tasks can depend on each other, and related results can be reviewed as one combined patch before merging.',
          'Send one prompt to up to four agents and compare the results side by side.',
          'Named account profiles per agent, so a work and a personal account can both stay signed in.',
          'MCP connections, a built-in browser for agents and scheduled tasks.',
          'A jackalope terminal command that shares conversations with the app, for starting work from a shell.',
        ],
        links: [
          {
            label: 'Give two agents the same task',
            href: '/guides/compare-claude-code-and-codex-on-the-same-task/',
          },
          { label: 'The jackalope terminal command', href: '/knowledge/terminal-command/' },
          { label: 'Agents Jackalope runs', href: '/agents/' },
        ],
      },
      {
        title: 'Where Claude Squad is the better fit',
        paragraphs: [
          'Pick Claude Squad if you want everything inside tmux, work mostly in SSH sessions, or prefer one small command-line program to a desktop app. Jackalope is a larger app with more to learn, and its agents run on the computer where the app runs. Running agents on another machine is a beta feature in Jackalope that needs Docker or your own Agent37 account.',
        ],
      },
      {
        title: 'Moving from Claude Squad to Jackalope',
        paragraphs: [
          'Both use the agent CLIs you already installed and their existing sign-ins, so nothing changes on the agent side. Finish or check out your open Claude Squad sessions first, then add the repository as a project in Jackalope, pick its agents and start a task; Jackalope creates the worktree for it. The app is free to download and an account is optional.',
        ],
        links: [
          { label: 'Download Jackalope', href: '/download/' },
          { label: 'Git worktrees for AI agents', href: '/git-worktrees-for-ai-agents/' },
        ],
      },
    ],
    faqs: [
      {
        question: 'Is there a GUI for Claude Squad?',
        answer:
          'Claude Squad itself is a terminal UI. For the same workflow in a desktop window, Jackalope runs Claude Code, Codex and other agents in parallel Git worktrees in a desktop app for Windows, macOS and Linux.',
      },
      {
        question: 'Does Claude Squad work on Windows?',
        answer:
          'It publishes Windows builds, but it needs tmux, and its install script says to install tmux through WSL or another method on Windows. Jackalope runs agent CLIs natively on Windows.',
      },
      {
        question: 'Are Claude Squad and Jackalope free?',
        answer:
          'Yes. Claude Squad is open source under AGPL-3.0 and Jackalope under Apache 2.0. Both run your own agent CLIs, so model usage is billed by your provider.',
      },
    ],
  },
];

export const comparisonLinks = comparisons.map(({ slug, name }) => ({
  href: `/compare/${slug}/`,
  label: `Jackalope vs ${name}`,
}));

export const comparisonPages: MarketingPage[] = comparisons.map((comparison) => ({
  path: `/compare/${comparison.slug}/`,
  kind: 'Workspace comparison',
  title: comparison.seoTitle ?? `Jackalope vs ${comparison.name}: Workflow comparison`,
  description: comparison.description,
  headline: comparison.headline ?? `Jackalope vs ${comparison.name}`,
  lede: comparison.lede,
  image: 'review',
  signals: comparison.signals,
  sections: comparison.sections,
  comparison,
  related: [
    { href: '/compare/', label: 'All comparisons' },
    ...comparisonLinks.filter((link) => link.href !== `/compare/${comparison.slug}/`),
    { href: '/compare/terminal-tabs/', label: 'Jackalope and terminal tabs' },
    { href: '/parallel-coding-agents/', label: 'Parallel coding agents in Jackalope' },
    { href: '/git-worktrees-for-ai-agents/', label: 'Git worktrees for AI agents' },
  ],
}));
