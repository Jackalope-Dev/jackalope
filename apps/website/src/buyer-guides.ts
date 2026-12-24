import { GITHUB_URL } from './community.ts';
import type { MarketingPage } from './marketing-content.ts';

/**
 * Guides that answer buying questions. Statements about other products come from
 * each product's own site or documentation, linked beside the claim, as read on
 * the date the page states. Recheck those sources before editing a claim.
 */
export const buyerGuidePages: MarketingPage[] = [
  {
    path: '/guides/conductor-alternatives/',
    kind: 'Buying guide',
    title: '6 Conductor Alternatives for Windows, Linux & Mac (2026)',
    description:
      'Looking for a Conductor alternative after the Meta acquisition? Compare 6 open-source & cross-platform coding agent workspaces for Windows, Linux, and macOS.',
    headline: 'Conductor alternatives for Windows, Linux and macOS.',
    lede: 'Conductor announced on November 4, 2026 that it is joining Meta. It first said it would wind down, then reversed that on November 13 and is still developing the Mac app. If you work on Windows or Linux, or want an open-source tool, these are the workspaces to look at, with what each one states about itself and where each is stronger.',
    image: 'tasks',
    published: '2026-11-30',
    updated: '2026-12-02',
    signals: ['Windows and Linux', 'Open-source options', 'Agent choice', 'Phone access'],
    sections: [
      {
        title: 'Conductor and Meta: what changed.',
        paragraphs: [
          'On November 4, 2026, Conductor\'s founder announced that "Conductor is joining Meta". Reports at the time said new sign-ups and downloads had stopped, Conductor Cloud would go read-only on November 13 and shut down on November 20, and the Mac app would stop getting new models and fixes in early 2027. On November 13, Conductor\'s changelog said "Conductor isn\'t shutting down. It\'s back, and we\'re building again", and the announcement now strikes through the shutdown paragraph and reads "Plans have changed! We\'ll still be developing Conductor."',
          'As of December 2, 2026, Conductor\'s site carries the line "Conductor from Meta", offers a Mac download, and lists a December 1 release. Its installation guide says it is not available for Windows or Linux yet.',
        ],
        links: [
          {
            href: 'https://www.conductor.build/announcement',
            label: 'Conductor: the announcement',
          },
          {
            href: 'https://siliconangle.com/2026/11/04/meta-acquires-ai-coding-startup-conductor-whose-app-runs-several-coding-agents-at-once/',
            label: 'SiliconANGLE, November 4, 2026',
          },
          {
            href: 'https://www.theregister.com/a/5307711',
            label: 'The Register, November 5, 2026',
          },
          {
            href: 'https://www.conductor.build/changelog/0.94.2-conductor-is-back',
            label: 'Conductor 0.94.2: Conductor is back',
          },
          {
            href: 'https://www.conductor.build/docs/installation',
            label: 'Conductor: install',
          },
        ],
      },
      {
        title: 'What Conductor does, and who looks for an alternative.',
        paragraphs: [
          'Conductor\'s home page describes running "a team of coding agents in the cloud" and says it runs "the first-party Claude Code, Codex, Cursor, and OpenCode agents". Its documentation explains that each workspace is a Git worktree on its own branch, and the home page describes Conductor Cloud sandboxes, multiplayer workspaces, an iOS app and an API. The pages we read do not state a price.',
          "People usually look for an alternative for one of four reasons: they work on Windows or Linux, they want to read or change the source, they use an agent Conductor does not list, or they were unsure about Conductor's future after the Meta news. If you are on a Mac and Conductor fits, there is no reason to switch. Conductor's details were rechecked on December 2, 2026; the other products were checked against their own sites on November 29, 2026. These tools change quickly, so confirm anything you depend on.",
        ],
        links: [
          { href: 'https://www.conductor.build/', label: 'Conductor' },
          { href: 'https://www.conductor.build/docs', label: 'Conductor documentation' },
          {
            href: 'https://www.conductor.build/docs/concepts/workspaces-and-branches',
            label: 'Conductor: workspaces and branches',
          },
        ],
      },
      {
        title: 'Conductor alternatives at a glance.',
        paragraphs: [
          'Every tool here runs agent CLIs you install and sign in to yourself, and every one uses Git worktrees or separate workspaces to keep parallel work apart. The differences that decide most choices are the desktop platform, the license, and whether work can be reached from another device.',
        ],
        table: {
          columns: ['Product', 'Desktop platforms', 'License and price', 'Away from the desk'],
          rows: [
            [
              'Conductor',
              'macOS. Its install guide says Windows and Linux are not available yet.',
              'Not stated on the pages we read.',
              'Conductor Cloud, multiplayer, an iOS app and an API, per its home page.',
            ],
            [
              'Jackalope',
              'Windows, macOS and Linux.',
              'Open source, Apache 2.0. Free download; paid plans not announced.',
              'Phone pairing over HTTPS, still in testing; agents on other computers in beta builds. No phone app in the app stores.',
            ],
            [
              'Orca',
              'macOS, Windows (x64 and ARM64) and Linux.',
              'Open source, MIT. Its site says "Free and open source".',
              'iOS and Android companion apps; SSH hosts and remote servers.',
            ],
            [
              'Paseo',
              'Desktop downloads including Windows.',
              'Open source, Apache 2.0.',
              'Native mobile app; remote machines.',
            ],
            [
              'Emdash',
              'Emdash Classic: macOS, Windows and Linux.',
              'Emdash Classic is open source.',
              'Runs locally, on your servers or on Emdash cloud, per its site.',
            ],
            [
              'Paradev (formerly Superset)',
              'macOS and Linux. Its site says Windows is not yet available.',
              'Open source, MIT. Free tier for one user with local workspaces.',
              'iOS and Android apps and remote access on its Pro plan; cloud workspaces on higher plans.',
            ],
            [
              'Codex in the ChatGPT desktop app',
              'Runs natively on Windows; also macOS.',
              'Part of ChatGPT; runs Codex only.',
              'Cloud environments are documented.',
            ],
          ],
        },
        links: [
          { href: 'https://orca.dev/', label: 'Orca' },
          { href: 'https://paseo.sh/', label: 'Paseo' },
          { href: 'https://emdash.com/', label: 'Emdash' },
          { href: 'https://paradev.com/', label: 'Paradev' },
          {
            href: 'https://learn.chatgpt.com/docs/windows/windows-app',
            label: 'OpenAI: ChatGPT desktop app on Windows',
          },
        ],
      },
      {
        title: 'If you need Windows.',
        paragraphs: [
          "Jackalope, Orca, Paseo and Emdash Classic all offer Windows builds. Jackalope installs from the Microsoft Store and runs your agent CLIs natively, without WSL. If you only use Codex, OpenAI's desktop app runs natively on Windows with PowerShell and has its own worktrees, so try that before adding another tool.",
          "On Windows, check two things in a trial: that the workspace finds each agent CLI on your PATH, and that a second task in a second worktree can run your project's build without colliding with the first on a port or an output folder.",
        ],
        links: [
          {
            href: '/guides/run-claude-code-and-codex-on-windows/',
            label: 'Run Claude Code and Codex in parallel on Windows',
          },
          { href: '/download/', label: 'Download Jackalope for Windows' },
        ],
      },
      {
        title: 'If you need to check on agents from a phone.',
        paragraphs: [
          'Orca, Paseo and Paradev have phone apps today, and Conductor lists an iOS app; that is a real reason to pick one of them. Paradev lists its mobile app and remote access under its Pro plan.',
          "Jackalope's desktop app can pair a phone: Remote access shows a QR code, and the phone follows work, answers questions and reviews changes over HTTPS, for example through Tailscale. Its release notes say the phone companion is still in testing, and the Android and iOS apps are not in the App Store or Google Play. Beta builds can also run a project's agents on another computer, either a Docker container you start or an Agent37 computer on your own key; that is in beta too, and Jackalope does not host computers. If phone access is the main reason you are switching, pick a tool that has shipped it.",
        ],
        links: [
          { href: '/changelog/', label: 'Jackalope changelog' },
          { href: '/roadmap/', label: 'Jackalope roadmap' },
        ],
      },
      {
        title: 'Where Jackalope fits.',
        paragraphs: [
          'Jackalope is an open-source desktop workspace for Windows, macOS and Linux. It runs Codex, Claude Code, Gemini CLI, Grok Build, OpenCode, Kimi Code and Antigravity, gives each task [its own Git worktree](/git-worktrees-for-ai-agents/), and merges nothing until you approve it. Its emphasis is what happens after the agents finish: tasks can depend on each other, related results are prepared as one combined patch, and checks are tied to the files they ran against.',
          'It is weaker where the others have shipped more: no phone app in the app stores, no hosted cloud workspaces, no shared team sessions, and no pull-request workflow as deep as tools built around GitHub review. Pricing has not been announced; the app is free to download and you bring your own agent accounts.',
        ],
        bullets: [
          'Pick Jackalope for Windows or Linux, an Apache 2.0 codebase, and review of dependent changes together.',
          'Pick Orca or Paseo if a phone app or remote machines matter most.',
          'Pick Paradev for cloud workspaces on macOS or Linux.',
          'Stay with Conductor if you are on a Mac and it already fits.',
        ],
        links: [
          { href: '/compare/conductor/', label: 'Jackalope vs Conductor in detail' },
          { href: '/knowledge/git-worktrees/', label: 'How Jackalope isolates Git worktrees' },
          { href: '/agents/', label: 'Agents Jackalope runs' },
          { href: '/pricing/', label: 'Jackalope pricing' },
        ],
      },
    ],
    faqs: [
      {
        question: 'Is Conductor shutting down after joining Meta?',
        answer:
          'Not as of December 2, 2026. Conductor announced on November 4 that it is joining Meta and planned to wind down, then said on November 13 that it is not shutting down and is still being developed. Its site offers a Mac download.',
      },
      {
        question: 'Is there a Conductor alternative for Windows?',
        answer:
          "Yes. Jackalope, Orca, Paseo and Emdash Classic all publish Windows builds, and Codex users can use the ChatGPT desktop app, which runs natively on Windows. Conductor's install guide says it is not available for Windows or Linux yet.",
      },
      {
        question: 'Is there an open-source alternative to Conductor?',
        answer:
          'Several. Jackalope and Paseo are Apache 2.0, Orca and Paradev are MIT, and Emdash Classic is open source. Check each repository for the current license before you build on it.',
      },
      {
        question: 'Does Jackalope run on Linux?',
        answer:
          'Yes. Jackalope publishes a Linux AppImage alongside its Windows and macOS builds. The download page lists the current builds.',
      },
    ],
    related: [
      {
        href: '/guides/cross-platform-coding-agent-orchestrators/',
        label: 'Cross-platform agent orchestrators compared',
      },
      { href: '/compare/', label: 'All workspace comparisons' },
      { href: '/parallel-coding-agents/', label: 'Parallel coding agents in Jackalope' },
      {
        href: '/blog/review-ai-generated-code-checklist/',
        label: 'AI-generated code review checklist',
      },
    ],
  },
  {
    path: '/guides/run-claude-code-and-codex-on-windows/',
    kind: 'Practical guide',
    title: 'Run Claude Code and Codex in parallel on Windows',
    description:
      'Run Claude Code and Codex side by side on Windows without WSL: install both CLIs natively, give each a Git worktree in PowerShell, and review one patch.',
    headline: 'Run Claude Code and Codex in parallel on Windows.',
    lede: 'Install Claude Code in PowerShell with irm https://claude.ai/install.ps1 | iex and Codex with powershell -ExecutionPolicy ByPass -c "irm https://chatgpt.com/codex/install.ps1 | iex", the installers Anthropic and OpenAI document for Windows. Both CLIs run natively, so you do not need WSL. Then give each agent its own Git worktree from PowerShell, start claude in one folder and codex in the other, and review the combined result before anything reaches your main branch. Jackalope, a free desktop app for Windows, macOS and Linux, can do the worktree and review part for you.',
    image: 'tasks',
    published: '2026-11-30',
    updated: '2026-12-02',
    signals: ['Native Windows', 'No WSL required', 'One worktree per agent', 'One review'],
    sections: [
      {
        title: 'What you need.',
        paragraphs: [
          'You need Windows 10 version 1809 or later, Git for Windows, and an account with access to each agent. Claude Code installs natively from PowerShell or CMD, without Administrator rights; Anthropic recommends Git for Windows so the agent can use Git Bash, and falls back to PowerShell without it. Anthropic also documents winget install Anthropic.ClaudeCode. OpenAI publishes a standalone Windows installer for the Codex CLI, and npm install -g @openai/codex works if you already use Node.js.',
          'WSL is optional for both. Choose it when your project needs a Linux toolchain; otherwise stay native so the agents use the same compilers, paths and credentials as your editor.',
        ],
        code: {
          label: 'Install both CLIs in a new PowerShell window, then confirm each starts',
          language: 'powershell',
          value:
            'irm https://claude.ai/install.ps1 | iex\npowershell -ExecutionPolicy ByPass -c "irm https://chatgpt.com/codex/install.ps1 | iex"\n\nclaude --version\ncodex --version',
        },
        links: [
          {
            href: 'https://code.claude.com/docs/en/setup',
            label: 'Anthropic: set up Claude Code on Windows',
          },
          {
            href: 'https://learn.chatgpt.com/docs/codex/cli',
            label: 'OpenAI: install the Codex CLI',
          },
          {
            href: 'https://learn.chatgpt.com/docs/windows/windows-sandbox',
            label: 'OpenAI: Codex on Windows',
          },
        ],
      },
      {
        title: 'Give each agent its own worktree.',
        paragraphs: [
          "Two agents in one folder overwrite each other's files. A Git worktree is a second folder attached to the same repository with its own branch, and the commands are the same in PowerShell as anywhere else. Create one per task from the commit you intend, then start each agent inside its own folder.",
          'Keep worktree folders close to the drive root. Windows path limits are easier to hit when a deep project is nested inside a deep worktree path.',
        ],
        code: {
          label: 'PowerShell, from your repository; replace main if needed',
          language: 'powershell',
          value:
            'git status --short\ngit worktree add -b task/api-fix ..\\api-fix main\ngit worktree add -b task/docs-update ..\\docs-update main\n\n# Terminal 1\ncd ..\\api-fix; claude\n\n# Terminal 2\ncd ..\\docs-update; codex',
        },
        links: [
          {
            href: '/git-worktrees-for-ai-agents/',
            label: 'Git worktrees for AI agents: setup to cleanup',
          },
        ],
      },
      {
        title: 'Avoid the Windows-specific collisions.',
        paragraphs: [
          'Separate folders do not separate everything. Two dev servers still want the same port, two builds may write to the same output folder outside the repository, and both agents share your user account and its credentials.',
        ],
        bullets: [
          'Give each worktree its own port and install its dependencies there; a new worktree has no node_modules or virtual environment.',
          'If a command fails with "Unable to create index.lock", an editor, indexer or antivirus is usually still holding the file. Close it and retry before deleting anything.',
          'If a CLI works in your terminal but a desktop app cannot find it, the PATH change has not reached that app yet. Restart the app after installing.',
          'Stop each agent and its dev server before removing a worktree, or Windows will refuse to delete files that are in use.',
        ],
        links: [
          {
            href: '/knowledge/resolving-git-worktree-locks/',
            label: 'Remove a stale index.lock safely',
          },
          { href: '/knowledge/fixing-cli-path-on-windows/', label: 'Fix a CLI missing from PATH' },
        ],
      },
      {
        title: 'Review the combined result.',
        paragraphs: [
          'Each task passing in its own folder does not mean the two changes work together. Read each diff, merge both branches into a scratch branch, and run your checks there before touching main. The same commands work in PowerShell.',
        ],
        code: {
          label: 'Inspect each task, then test the combination',
          language: 'powershell',
          value:
            'git -C ..\\api-fix diff main...HEAD\ngit -C ..\\docs-update diff main...HEAD\n\ngit switch -c review/combined main\ngit merge --no-ff task/api-fix task/docs-update',
        },
        links: [
          {
            href: '/blog/review-ai-generated-code-checklist/',
            label: 'AI-generated code review checklist',
          },
        ],
      },
      {
        title: 'Or let a workspace manage it.',
        paragraphs: [
          "The steps above work with nothing but Git and two terminals. They get tedious at four or five tasks, when you are tracking which folder, branch, account and question belongs to which agent. OpenAI's ChatGPT desktop app runs natively on Windows and manages worktrees for Codex. Anthropic offers a desktop app for Claude Code, and the CLI can create its own worktree with claude --worktree.",
          "Jackalope is an open-source desktop app for Windows, macOS and Linux that runs both CLIs, and five other agents, in one place. It creates the worktree for each task, keeps each agent's questions with its task, prepares related results as a combined patch, and merges nothing until you approve it. It installs from the Microsoft Store and uses the CLIs and accounts you already have.",
        ],
        links: [
          { href: '/download/', label: 'Download Jackalope for Windows' },
          {
            href: '/guides/run-codex-and-claude-code-in-parallel/',
            label: 'Plan the work across both agents',
          },
          { href: 'https://code.claude.com/docs/en/worktrees', label: 'Claude Code: worktrees' },
        ],
      },
    ],
    faqs: [
      {
        question: 'Do I need WSL to run Claude Code or Codex on Windows?',
        answer:
          'No. Both run natively on Windows. Claude Code installs from PowerShell or CMD and uses Git Bash when Git for Windows is installed. OpenAI documents a native Windows sandbox for Codex. WSL remains an option for projects that need a Linux toolchain.',
      },
      {
        question: 'Can Claude Code and Codex work on the same repository at once?',
        answer:
          'Yes, when each one works in its own Git worktree on its own branch. They share the repository history but not a working folder, so neither overwrites the other. Review and test the two branches together before merging.',
      },
      {
        question: 'Is there a Windows app that runs several coding agents together?',
        answer:
          'Yes. Jackalope runs Claude Code, Codex, Gemini CLI and four other agent CLIs on Windows, each task in its own Git worktree. Orca, Paseo and Emdash also publish Windows builds.',
      },
    ],
    related: [
      {
        href: '/guides/run-codex-and-claude-code-in-parallel/',
        label: 'Run Codex and Claude Code in parallel: step by step',
      },
      { href: '/agents/claude-code/', label: 'Claude Code in Jackalope' },
      { href: '/agents/codex/', label: 'Codex in Jackalope' },
      { href: '/guides/conductor-alternatives/', label: 'Conductor alternatives for Windows' },
    ],
  },
  {
    path: '/guides/cross-platform-coding-agent-orchestrators/',
    kind: 'Buying guide',
    title: 'Cross-platform coding agent orchestrators compared',
    description:
      'Which coding agent orchestrators run on Windows, macOS and Linux? Compare Jackalope, Orca, Paseo, Emdash, Paradev and Conductor by platform and license.',
    headline: 'Coding agent orchestrators that run on Windows, macOS and Linux.',
    lede: 'An orchestrator runs several coding agents at once, keeps their work apart, and brings the results back for review. Many started on the Mac. This guide lists the ones that publish builds for all three desktop platforms, what each says about itself, and how to choose between them.',
    image: 'agents',
    published: '2026-11-30',
    updated: '2026-12-02',
    signals: ['Windows, macOS, Linux', 'License', 'Agents supported', 'Review workflow'],
    sections: [
      {
        title: 'What "cross-platform" should mean here.',
        paragraphs: [
          'Count a tool as cross-platform when it publishes a build for Windows, macOS and Linux that runs your agents natively, without asking Windows users to work inside WSL. That matters for a team with mixed machines, and for one person who uses a Windows desktop and a Mac laptop and wants the same workflow on both.',
          "The table below records what each product's own site stated on November 29, 2026. It is not a ranking, and it does not cover everything each tool does.",
        ],
      },
      {
        title: 'Platform, license and agents.',
        paragraphs: [
          'All of these run agent CLIs you install yourself, on your own accounts. None of them includes model access.',
        ],
        table: {
          columns: ['Product', 'Desktop platforms', 'License', 'Agents named on its site'],
          rows: [
            [
              'Jackalope',
              'Windows (Microsoft Store), macOS (Apple silicon and Intel), Linux (AppImage).',
              'Apache 2.0',
              'Codex, Claude Code, Gemini CLI, Grok Build, OpenCode, Kimi Code, Antigravity.',
            ],
            [
              'Orca',
              'Windows (x64 and ARM64), macOS (Apple silicon and Intel), Linux.',
              'MIT',
              'Claude Code, Codex, OpenCode, Grok, and other agent CLIs.',
            ],
            [
              'Emdash Classic',
              'Windows, macOS and Linux.',
              'Open source',
              'Claude Code, Codex, Cursor, OpenCode, and agents over ACP.',
            ],
            [
              'Paseo',
              'Offers a Windows download; see its download page for other builds.',
              'Apache 2.0 license',
              'Claude Code, Codex, OpenCode, Cursor, Antigravity and more.',
            ],
            [
              'Paradev (formerly Superset)',
              'macOS and Linux (AppImage). Windows is not yet available.',
              'MIT license',
              'Claude Code, Codex, OpenCode, Gemini CLI, Cursor Agent and others.',
            ],
            [
              'Conductor',
              'macOS. Its site does not mention Windows or Linux.',
              'Not stated',
              'Claude Code, Codex, Cursor, OpenCode.',
            ],
          ],
        },
        links: [
          { href: 'https://orca.dev/', label: 'Orca' },
          { href: 'https://paseo.sh/', label: 'Paseo' },
          { href: 'https://emdash.com/', label: 'Emdash' },
          { href: 'https://paradev.com/', label: 'Paradev' },
          { href: 'https://www.conductor.build/', label: 'Conductor' },
        ],
      },
      {
        title: 'Choose by the requirement you cannot give up.',
        paragraphs: [
          'Platform support narrows the list; the workflow decides it. Start from the one thing you cannot compromise on.',
        ],
        table: {
          columns: ['If you need', 'Look at', 'Why'],
          rows: [
            [
              'A phone app today',
              'Orca, Paseo, Paradev',
              'Each lists iOS and Android apps. Jackalope can pair a phone over HTTPS, but its phone companion is still in testing and not in the app stores.',
            ],
            [
              'Agents on a remote server or in the cloud',
              'Orca, Paseo, Emdash, Paradev',
              "Each documents remote machines or cloud workspaces. Jackalope runs tasks on your computer; its beta builds can also run a project's agents on a computer you pair, such as a Docker container or an Agent37 computer, which is still in beta.",
            ],
            [
              'Dependent tasks reviewed as one patch',
              'Jackalope',
              'Tasks can wait on each other, and related results are prepared as a combined patch before you merge.',
            ],
            [
              'Gemini CLI, Kimi Code or Antigravity as task runners',
              'Jackalope, Paradev, Paseo',
              'Check the agent list on each site for the exact CLI you use.',
            ],
            [
              'Only Codex, or only Claude Code',
              "The vendor's own desktop app",
              "OpenAI's desktop app manages worktrees for Codex, and Claude Code can create its own with --worktree.",
            ],
          ],
        },
        links: [
          { href: '/compare/orca/', label: 'Jackalope vs Orca' },
          { href: '/compare/emdash/', label: 'Jackalope vs Emdash' },
          { href: '/compare/paradev/', label: 'Jackalope vs Paradev' },
        ],
      },
      {
        title: 'What Jackalope does on all three platforms.',
        paragraphs: [
          "Jackalope is an open-source desktop workspace, licensed under Apache 2.0, with the same workflow on Windows, macOS and Linux. Each task gets [its own Git worktree](/git-worktrees-for-ai-agents/) and branch. You see every agent's progress and questions in one place, review each change, and nothing is merged until you approve it.",
          'Seven agent CLIs run as tasks: Codex, Claude Code, Gemini CLI, Grok Build, OpenCode, Kimi Code and Antigravity. What each adapter supports differs, and the agents page lists the limits. The app is free to download, an account is optional, and paid plans have not been announced.',
        ],
        links: [
          { href: '/agents/', label: 'Agent support and limits' },
          { href: '/download/', label: 'Download for Windows, macOS or Linux' },
          { href: '/pricing/', label: 'Pricing' },
        ],
      },
      {
        title: 'Run the same trial on each candidate.',
        paragraphs: [
          'Install two candidates on the operating system you actually use. Give each the same small feature split into two tasks where one depends on the other, and ask for one correction after the first result. Then check four things: you can find the original request, you know which account ran it, the checks you see belong to the current files, and cleanup leaves no stray worktrees behind.',
        ],
        links: [
          {
            href: '/guides/run-codex-and-claude-code-in-parallel/',
            label: 'A worked two-agent plan',
          },
          { href: '/compare/', label: 'Detailed comparisons' },
        ],
      },
    ],
    faqs: [
      {
        question: 'Which coding agent orchestrators work on Windows, macOS and Linux?',
        answer:
          'Jackalope, Orca and Emdash Classic each publish builds for all three. Paseo offers a Windows download and other desktop builds. Paradev covers macOS and Linux and says Windows is not yet available. Conductor describes itself as a Mac app.',
      },
      {
        question: 'Are cross-platform agent orchestrators open source?',
        answer:
          'Most of the ones listed here are. Jackalope and Paseo use Apache 2.0, Orca and Paradev use MIT, and Emdash Classic is open source. Some sell paid plans for cloud or mobile features on top.',
      },
      {
        question: 'Do these tools include Claude or GPT access?',
        answer:
          'No. They run agent CLIs such as Claude Code and Codex that you install and sign in to with your own subscription or API key. Model usage is billed by the provider.',
      },
    ],
    related: [
      { href: '/guides/conductor-alternatives/', label: 'Conductor alternatives' },
      {
        href: '/guides/run-claude-code-and-codex-on-windows/',
        label: 'Claude Code and Codex on Windows',
      },
      { href: '/compare/', label: 'Compare coding-agent workspaces' },
      { href: '/parallel-coding-agents/', label: 'Parallel coding agents' },
    ],
  },
  {
    path: '/guides/compare-claude-code-and-codex-on-the-same-task/',
    kind: 'Practical guide',
    title: 'Same task to Claude Code and Codex: keep the better result',
    description:
      'Give Claude Code and Codex the same prompt in separate Git worktrees, compare the diffs and checks, and keep the better result, by hand or in Jackalope.',
    headline: 'Give Claude Code and Codex the same task, then keep the better result.',
    lede: 'Start both agents on the same prompt from the same commit, each in its own Git worktree, then compare their diffs and run the same checks on each before you merge the one you keep. Two worktrees and two terminals are enough, and the commands are below. In Jackalope, a free desktop app, you pick up to four agents beside Send; it starts one isolated task per agent and shows their results side by side.',
    image: 'agents',
    published: '2026-12-02',
    updated: '2026-12-02',
    signals: [
      'Same prompt, same commit',
      'One worktree per agent',
      'Results side by side',
      'Keep one, archive the rest',
    ],
    sections: [
      {
        title: 'Start both agents from the same commit.',
        paragraphs: [
          'Create both worktrees from the same commit so the agents start from identical files, and paste the identical prompt into each, including the checks you will judge them by. A new worktree has no installed packages or ignored files such as .env, so set up each folder before you start the agents.',
        ],
        code: {
          label: 'From your repository; replace main if your base branch differs',
          language: 'sh',
          value:
            'git worktree add -b try/claude ../try-claude main\ngit worktree add -b try/codex ../try-codex main\n\n# Terminal 1\ncd ../try-claude && claude\n\n# Terminal 2\ncd ../try-codex && codex',
        },
        links: [
          { href: 'https://git-scm.com/docs/git-worktree', label: "Git's worktree reference" },
          { href: '/git-worktrees-for-ai-agents/', label: 'Git worktrees for AI agents' },
        ],
      },
      {
        title: 'Or run both without watching.',
        paragraphs: [
          'Both CLIs have a non-interactive mode. claude -p runs one prompt and prints the result; --allowedTools lets it read and edit files without asking. codex exec runs in a read-only sandbox by default, so --sandbox workspace-write lets it edit its worktree. Run the two commands in separate terminals so they work at the same time.',
        ],
        code: {
          label: 'One prompt, two agents, two folders',
          language: 'sh',
          value:
            'PROMPT=\'Fix the failing date parsing test in src/dates. Do not change other modules.\'\n\n(cd ../try-claude && claude -p "$PROMPT" --allowedTools "Read,Edit")\n(cd ../try-codex && codex exec --sandbox workspace-write "$PROMPT")',
        },
        links: [
          {
            href: 'https://code.claude.com/docs/en/headless',
            label: 'Anthropic: run Claude Code programmatically',
          },
          {
            href: 'https://learn.chatgpt.com/docs/non-interactive-mode',
            label: 'OpenAI: Codex non-interactive mode',
          },
        ],
      },
      {
        title: 'Compare the results, not the summaries.',
        paragraphs: [
          'Read both diffs and run the same checks in each folder. Ask the same questions of each attempt: do the checks pass, how much did it change, did it touch files outside the request, and would its tests fail if the fix were removed. New files that are not yet tracked do not appear in git diff, so check git status too.',
        ],
        code: {
          label: 'Inspect each attempt, then run your checks in both folders',
          language: 'sh',
          value:
            'git -C ../try-claude status --short\ngit -C ../try-claude diff main --stat\ngit -C ../try-codex status --short\ngit -C ../try-codex diff main --stat\n\n# the same check in each folder, for example:\n(cd ../try-claude && npm test)\n(cd ../try-codex && npm test)',
        },
        links: [
          {
            href: '/blog/review-ai-generated-code-checklist/',
            label: 'AI-generated code review checklist',
          },
        ],
      },
      {
        title: 'Keep one and clean up the other.',
        paragraphs: [
          'Commit the attempt you keep on its branch and merge it through your normal review. If the other attempt had one good idea, bring that part over by hand first. Then remove the other worktree and delete its branch; they are separate steps. Git refuses to remove a worktree with uncommitted changes, so look at them before you reach for --force.',
        ],
        code: {
          label: 'Keeping the Claude Code attempt in this example',
          language: 'sh',
          value:
            'git -C ../try-claude add -A\ngit -C ../try-claude commit -m "Fix date parsing"\ngit merge try/claude\n\ngit worktree remove ../try-codex\ngit branch -D try/codex',
        },
      },
      {
        title: 'How Jackalope runs the same comparison.',
        paragraphs: [
          "In Jackalope's composer, the agent button beside Send offers Automatic, one agent, or up to four agents to compare. With several selected, Jackalope sends the same prompt to each one as a separate isolated task, each with its own worktree created from the project's base branch and the project's setup and check settings.",
          "Each attempt runs on your own agent CLIs and accounts, so a comparison uses each provider's quota or credits. A judge's scores are another agent's opinion; read the diffs and run the checks before you keep one.",
        ],
        bullets: [
          'Compared tasks link to each other and show status, time, checks, changed lines and reported tokens side by side.',
          'Keeping one archives the other finished attempts. Keeping does not merge; the kept task goes through review like any other.',
          'An optional read-only judge, by default an agent from a different vendor than the ones that wrote the attempts, scores each attempt against criteria taken from your request, recommends one to build on and lists parts of the others worth bringing over.',
          'Keep and combine drafts a follow-up on the kept attempt and holds the other worktrees until that follow-up finishes.',
          'From a terminal, jackalope -p --agents claude,codex "your prompt" sends one message to two to four agents, each in its own workspace, and prints every reply.',
        ],
        links: [
          { href: '/download/', label: 'Download Jackalope' },
          { href: '/knowledge/terminal-command/', label: 'The jackalope terminal command' },
          { href: '/agents/', label: 'Agents Jackalope runs' },
        ],
      },
      {
        title: 'When a comparison is worth it.',
        paragraphs: [
          'A comparison costs a full run per agent plus extra review time. It pays off for a bug with an unclear cause, a change where you are unsure of the approach, or when you are deciding which agent to use for a kind of work. For routine changes, one agent and a careful review is usually enough. To compare agents on your own bugs over time, use a fixed scorecard rather than one-off impressions.',
        ],
        links: [
          {
            href: '/blog/coding-agent-model-evaluation-bug-fix-scorecard/',
            label: 'Score models on a real bug fix',
          },
        ],
      },
    ],
    faqs: [
      {
        question: 'How do I give the same task to Claude Code and Codex?',
        answer:
          'Create one Git worktree per agent from the same commit, start claude in one folder and codex in the other, and give both the identical prompt. Compare the diffs, run the same checks in each folder, and merge only the attempt you keep.',
      },
      {
        question: 'Can I compare Claude Code, Codex and Gemini CLI on one task?',
        answer:
          'Yes. Add a third worktree for Gemini CLI and run it the same way. Jackalope compares up to four of the agents you have set up on one prompt and shows their results side by side.',
      },
      {
        question: 'Does Jackalope merge the winning attempt automatically?',
        answer:
          'No. Keeping an attempt archives the others; the kept task still goes through review, and it merges when you approve it.',
      },
    ],
    related: [
      {
        href: '/guides/run-codex-and-claude-code-in-parallel/',
        label: 'Run Codex and Claude Code on different tasks',
      },
      { href: '/git-worktrees-for-ai-agents/', label: 'Git worktrees for AI agents' },
      { href: '/agents/claude-code/', label: 'Claude Code in Jackalope' },
      { href: '/agents/codex/', label: 'Codex in Jackalope' },
    ],
  },
  {
    path: '/guides/run-coding-agents-side-by-side-on-linux/',
    kind: 'Practical guide',
    title: 'Run Claude Code, Codex and Gemini CLI side by side on Linux',
    description:
      'Install Claude Code, Codex and Gemini CLI on Linux, give each agent a Git worktree, and run them side by side in terminals or in the Jackalope AppImage.',
    headline: 'Run Claude Code, Codex and Gemini CLI side by side on Linux.',
    lede: 'Install each CLI with its official installer, create one Git worktree per agent, and start claude, codex and gemini in their own folders. That works in any terminal. Jackalope is a free, open-source desktop app with a Linux x64 AppImage that runs all three, each task in its own worktree, with one place to answer questions and review the results.',
    image: 'agents',
    published: '2026-12-02',
    updated: '2026-12-02',
    signals: ['Official installers', 'One worktree per agent', 'x64 AppImage', 'X11 and Wayland'],
    sections: [
      {
        title: 'Install the three CLIs.',
        paragraphs: [
          'Anthropic and OpenAI publish install scripts for Linux, and Google publishes Gemini CLI on npm, so that one needs Node.js. Anthropic lists Ubuntu 20.04+, Debian 10+ and Alpine Linux 3.19+ for Claude Code. Open a new terminal after installing so each command is on your PATH, then sign in by running each CLI once.',
        ],
        code: {
          label: 'Install, then confirm each one starts',
          language: 'sh',
          value:
            'curl -fsSL https://claude.ai/install.sh | bash\ncurl -fsSL https://chatgpt.com/codex/install.sh | sh\nnpm install -g @google/gemini-cli\n\nclaude --version\ncodex --version\ngemini --version',
        },
        links: [
          { href: 'https://code.claude.com/docs/en/setup', label: 'Anthropic: set up Claude Code' },
          {
            href: 'https://learn.chatgpt.com/docs/codex/cli',
            label: 'OpenAI: install the Codex CLI',
          },
          {
            href: 'https://github.com/google-gemini/gemini-cli',
            label: 'Google: Gemini CLI',
          },
        ],
      },
      {
        title: 'Give each agent its own worktree.',
        paragraphs: [
          'Three agents in one folder overwrite each other. Create a worktree per agent from the same commit, set up dependencies in each, and give each agent a separate task. If the agents start dev servers, give each its own port.',
        ],
        code: {
          label: 'From your repository; replace main if needed',
          language: 'sh',
          value:
            'git worktree add -b task/api ../task-api main\ngit worktree add -b task/ui ../task-ui main\ngit worktree add -b task/docs ../task-docs main\n\n(cd ../task-api && claude)   # terminal 1\n(cd ../task-ui && codex)     # terminal 2\n(cd ../task-docs && gemini)  # terminal 3',
        },
        links: [
          {
            href: '/git-worktrees-for-ai-agents/',
            label: 'Git worktrees for AI agents: setup to cleanup',
          },
        ],
      },
      {
        title: 'Run them in Jackalope on Linux.',
        paragraphs: [
          "Download the x64 AppImage from the download page, in the Stable or Beta channel, make it executable and run it. At startup Jackalope reads your login shell's PATH, so CLIs installed in your home directory are found, and it uses their existing sign-ins. API keys you save in Jackalope go to your desktop's Secret Service keyring; if none is available, saving fails instead of writing the key to a plain file.",
          'Each task gets its own Git worktree and branch, questions from each agent stay with its task, and nothing merges until you approve it. Codex, Claude Code and Gemini CLI are three of the seven agent CLIs Jackalope runs; the agents page lists what each adapter supports.',
        ],
        code: {
          label: 'In the folder where you downloaded the AppImage',
          language: 'sh',
          value: 'chmod +x Jackalope_*_x86_64.AppImage\n./Jackalope_*_x86_64.AppImage',
        },
        links: [
          { href: '/download/', label: 'Download the Linux AppImage' },
          { href: '/agents/', label: 'Agent support and limits' },
        ],
      },
      {
        title: 'Desktop control on X11 and Wayland.',
        paragraphs: [
          'Agents can also use apps on your Linux desktop, with your permission. What they can use depends on the session. Desktop control on macOS and Linux is newer than on Windows and is still being tested on real devices.',
        ],
        bullets: [
          'X11: one window. Grants start paused until you click Resume, and any input pauses control.',
          "Ubuntu's GNOME 46 on Wayland: one window, through the Jackalope Window Control extension.",
          "KDE Plasma, GNOME 44 and later, and other Wayland desktops with the standard remote desktop portal: one app or the whole desktop, after you approve your desktop's sharing prompt.",
          "Sway, Hyprland and other Wayland desktops without the remote desktop portal, and headless sessions: not supported. Jackalope's release notes list this portal requirement as a known issue.",
        ],
        links: [
          { href: '/knowledge/windows-desktop-control/', label: 'Desktop control by platform' },
          { href: '/changelog/', label: 'Changelog' },
        ],
      },
      {
        title: 'What is still open on Linux.',
        paragraphs: [
          "There is an x64 AppImage and no arm64 build. Jackalope's release notes say signed installation and updates still need validation on each platform, and newer features list the checks still to run in an installed app. Check the changelog for the build you install.",
        ],
      },
    ],
    faqs: [
      {
        question: 'Does Jackalope run on Linux?',
        answer:
          'Yes. The download page has a Linux x64 AppImage in Stable and Beta channels. It runs Claude Code, Codex, Gemini CLI and four other agent CLIs that you install yourself.',
      },
      {
        question: 'Does desktop control work on Wayland?',
        answer:
          "On Wayland desktops with the remote desktop portal, such as KDE Plasma and GNOME 44 and later, agents can use one app or the whole desktop after you approve the system prompt. Ubuntu's GNOME 46 also supports one window through an extension. Wayland desktops without the portal are not supported.",
      },
      {
        question: 'Can Claude Code, Codex and Gemini CLI work on one repository at once?',
        answer:
          'Yes, if each one has its own Git worktree on its own branch. They share history but not a working folder. Review and test the branches together before merging.',
      },
    ],
    related: [
      {
        href: '/guides/cross-platform-coding-agent-orchestrators/',
        label: 'Cross-platform agent orchestrators compared',
      },
      { href: '/agents/gemini-cli/', label: 'Gemini CLI in Jackalope' },
      {
        href: '/guides/run-claude-code-and-codex-on-windows/',
        label: 'Claude Code and Codex on Windows',
      },
      { href: '/download/', label: 'Download Jackalope' },
    ],
  },
  {
    path: '/pricing/',
    kind: 'Pricing',
    title: 'Jackalope pricing: free, open-source desktop app',
    description:
      'Jackalope is free to download for Windows, macOS and Linux and open source under Apache 2.0. No paid plans have been announced. You bring your own agents.',
    headline: 'Jackalope is free to download and open source.',
    lede: 'There is nothing to buy today. The desktop app is free for Windows, macOS and Linux, the source is published under the Apache 2.0 license, and an account is optional. Paid plans have not been announced.',
    image: 'tasks',
    published: '2026-11-30',
    updated: '2026-12-02',
    signals: ['Free download', 'Apache 2.0', 'Account optional', 'Bring your own agents'],
    sections: [
      {
        title: 'What Jackalope costs today.',
        paragraphs: [
          'Nothing. Jackalope costs $0: you can download the app and use it without paying and without creating an account.',
        ],
        table: {
          columns: ['What', 'Price today', 'Notes'],
          rows: [
            ['Desktop app', '$0', 'Windows, macOS and Linux builds on the download page.'],
            ['Source code', '$0, Apache 2.0', 'Read, build and modify it under the license terms.'],
            [
              'Jackalope account',
              '$0, optional',
              'Adds settings, lesson and skill sync across your computers.',
            ],
            [
              'AI model usage',
              'Not included',
              'Paid to your agent provider under your own plan or API key.',
            ],
          ],
        },
        links: [
          { href: '/download/', label: 'Download Jackalope' },
          { href: GITHUB_URL, label: 'Source on GitHub' },
        ],
      },
      {
        title: 'What you pay someone else for.',
        paragraphs: [
          'Jackalope runs coding agents such as Codex, Claude Code and Gemini CLI that you install and sign in to yourself. It does not include model access. Subscription requirements, usage limits and charges are set by each provider, and the usage Jackalope shows is what the agent reports, not an invoice.',
        ],
        links: [
          { href: '/agents/', label: 'Supported agents and what each needs' },
          {
            href: '/blog/coding-agent-subscription-vs-api/',
            label: 'Subscription or API access: a decision table',
          },
        ],
      },
      {
        title: 'Paid plans.',
        paragraphs: [
          'We have not announced paid plans, prices or dates. The roadmap describes ideas we are exploring, such as an always-on Jackalope and team features; those are exploratory and have no pricing.',
          'Our terms say that creating an account does not authorize a charge, and that any future paid offering needs separately disclosed pricing and purchase terms. They also say that changes to the terms do not revoke existing open-source license grants.',
        ],
        links: [
          { href: '/roadmap/', label: 'Roadmap' },
          { href: '/terms/', label: 'Terms of service' },
        ],
      },
    ],
    faqs: [
      {
        question: 'Is Jackalope free?',
        answer:
          'Yes. Jackalope costs $0: the desktop app is free to download for Windows, macOS and Linux, and an account is optional and free. No paid plans have been announced.',
      },
      {
        question: 'Is Jackalope open source?',
        answer: 'Yes. The source is published on GitHub under the Apache License 2.0.',
      },
      {
        question: 'Do I need a Claude, ChatGPT or Gemini subscription?',
        answer:
          'You need access to at least one supported coding agent through your own subscription or API key. Jackalope does not include model access, and your provider bills that usage.',
      },
    ],
    related: [
      { href: '/download/', label: 'Download Jackalope' },
      { href: '/agents/', label: 'Supported agents' },
      { href: '/compare/', label: 'Compare coding-agent workspaces' },
    ],
  },
];
