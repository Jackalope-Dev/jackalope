export type GuideCategory =
  | 'workflows'
  | 'architecture'
  | 'routing'
  | 'agents'
  | 'mcp'
  | 'desktop-control'
  | 'troubleshooting'
  | 'themes';

export interface CategoryInfo {
  id: GuideCategory;
  label: string;
  description: string;
}

export const guideCategories: CategoryInfo[] = [
  {
    id: 'workflows',
    label: 'Workflows',
    description: 'Task composer, effort tiers, Pierre diffs, and recurring schedules.',
  },
  {
    id: 'architecture',
    label: 'Git worktrees',
    description: 'Isolated Git worktrees, concurrency locks, and integration safeguards.',
  },
  {
    id: 'routing',
    label: 'Routing & limits',
    description: 'Automatic agent selection, reported quota windows, and bounded handoff.',
  },
  {
    id: 'agents',
    label: 'Agents & Accounts',
    description: 'Supported coding agents, account profiles, and credential storage limits.',
  },
  {
    id: 'mcp',
    label: 'Tools & browser',
    description: 'Central Model Context Protocol broker, tool gating, and headless browser.',
  },
  {
    id: 'desktop-control',
    label: 'Desktop Control',
    description: 'Attempt-scoped window grants, visual status bars, and physical input protection.',
  },
  {
    id: 'troubleshooting',
    label: 'Troubleshooting',
    description: 'Resolving missing PATH, clearing stale Git locks, and history recovery.',
  },
  {
    id: 'themes',
    label: 'Appearance',
    description: 'Color harmonies, 64-step atmosphere, and mascot companion reactions.',
  },
];

export interface TroubleshootingScenario {
  id: string;
  title: string;
  symptom: string;
  quickFix: string;
  targetSlug: string;
  targetAnchor?: string;
}

export const troubleshootingScenarios: TroubleshootingScenario[] = [
  {
    id: 'cli-not-found',
    title: 'CLI executable not found in PATH',
    symptom:
      'Desktop app reports "CLI not found" or "Command failed: codex/claude not recognized".',
    quickFix:
      'Check the installed command in a fresh terminal, verify persistent PATH, and fully restart Jackalope before checking discovery again.',
    targetSlug: 'fixing-cli-path-on-windows',
  },
  {
    id: 'git-locked',
    title: 'Git index or worktree is locked',
    symptom: 'Unable to create or checkout worktree with error "fatal: .git/index.lock exists".',
    quickFix:
      'Identify the affected checkout and confirm lock ownership before changing files. Use the guide to distinguish an index lock from a protected worktree.',
    targetSlug: 'resolving-git-worktree-locks',
  },
  {
    id: 'rate-limit-429',
    title: 'Hit 5-hour quota or HTTP 429 limit',
    symptom: 'Claude Code or Codex halts with rate limit or subscription window exhaustion.',
    quickFix:
      'Automatic tasks can hand off recognized quota failures when enabled and an eligible alternative remains. Explicit assignments stay pinned; inspect capacity before retrying.',
    targetSlug: 'task-routing-and-quotas',
    targetAnchor: 'three-attempt-failover',
  },
  {
    id: 'input-paused',
    title: 'Desktop control paused unexpectedly',
    symptom: 'The desktop control bar shows Paused while an agent is using an app.',
    quickFix:
      'Control pauses when you step in while Jackalope is acting, keep clicking or typing in its window, or press Escape. Moving the mouse, scrolling and using other apps never do. Click Resume on the bar to continue.',
    targetSlug: 'windows-desktop-control',
    targetAnchor: 'physical-interruption',
  },
  {
    id: 'mcp-timeout',
    title: 'MCP tool connection failed or timed out',
    symptom: 'Agent fails to discover or execute tools configured in Agents → Tools.',
    quickFix:
      'Check the executable or endpoint, authentication, and selected agent’s transport support. Then verify a real tool request.',
    targetSlug: 'mcp-and-browser-automation',
    targetAnchor: 'debugging-mcp',
  },
  {
    id: 'interrupted-task',
    title: 'Task abruptly stopped after reboot',
    symptom: 'A running task attempt appears frozen or incomplete following an unexpected restart.',
    quickFix:
      'Saved local journals retain attempt history. Inspect interrupted work before retrying; it is not automatically resumed.',
    targetSlug: 'troubleshooting-and-diagnostics',
    targetAnchor: 'history-recovery',
  },
];

export interface KnowledgeGuideSection {
  id: string;
  question: string;
  paragraphs: string[];
  bullets?: string[];
  steps?: string[];
  links?: { label: string; href: string }[];
  codeBox?: {
    title: string;
    code: string;
  };
  callout?: {
    kind: 'note' | 'tip' | 'important';
    text: string;
  };
}

export interface KnowledgeGuide {
  slug: string;
  category: GuideCategory;
  title: string;
  shortTitle: string;
  description: string;
  readingTime: string;
  /** Date (YYYY-MM-DD) of the guide's last substantive change, for the website sitemap. */
  updated: string;
  sections: KnowledgeGuideSection[];
}

export const knowledgeGuides: KnowledgeGuide[] = [
  {
    slug: 'getting-started-in-the-beta',
    category: 'workflows',
    title: 'Get started with Jackalope',
    shortTitle: 'Getting started',
    description:
      'Install Jackalope, optionally connect a free account, find your way around and send feedback.',
    readingTime: '3 min read',
    updated: '2026-12-02',
    sections: [
      {
        id: 'install',
        question: 'How do I install Jackalope?',
        paragraphs: [
          'On Windows 10 or later (x64), install Jackalope from the Microsoft Store. On macOS 11 or later, download the Apple silicon or Intel build, or install it with Homebrew. On Linux, download the x64 AppImage, make it executable with chmod +x and run it. The download page lists each one.',
          'The Homebrew cask is jackalope in the jackalope-dev/tap tap. It installs the Stable build and links the jackalope terminal command into the Homebrew bin folder. Homebrew 7 and later asks you to trust a third-party tap once with brew trust.',
          'The download page offers the Stable release by default. Beta builds arrive sooner and may be less polished; choose Beta in the release picker only if you want them. On Windows, Beta builds come through the Microsoft Store beta program, which you join from Settings → Updates with a free account.',
        ],
        codeBox: {
          title: 'Install on macOS with Homebrew',
          code: 'brew tap jackalope-dev/tap\nbrew trust jackalope-dev/tap\nbrew install --cask jackalope',
        },
        links: [
          { label: 'Download Jackalope', href: '/download/' },
          {
            label: 'Jackalope Homebrew tap',
            href: 'https://github.com/Jackalope-Dev/homebrew-tap',
          },
        ],
      },
      {
        id: 'connect',
        question: 'Do I need a Jackalope account?',
        paragraphs: [
          'No. Tasks, conversations, terminals and the jackalope command run with your own agent CLIs without one. Choose Continue without an account on the welcome screen, and connect later from Settings → Jackalope account or the sidebar.',
          'A free account syncs settings, lessons and skills across your computers and adds invitations and the Windows beta program, which delivers Beta builds through Microsoft Store. To connect, choose Connect account; your browser opens and the app shows a code. Sign in or create your account, check that the code matches and confirm. Account features keep working offline for up to 72 hours.',
        ],
      },
      {
        id: 'first-look',
        question: 'What do I see the first time I open it?',
        paragraphs: [
          'A short welcome introduces the main features and how to reach us. Project setup then asks for your repository, its agents and an optional first task. Routing, commit behavior and colors start from defaults you can change in Project settings.',
          'The Work page holds your conversations, tasks and plans. The sidebar lists each project with its work, things that need you first. Inbox collects what needs you across projects, and Library keeps screenshots and files from your work. An open item shows review, preview and terminal beside its conversation.',
        ],
      },
      {
        id: 'feedback',
        question: 'How do I report a problem or suggest something?',
        paragraphs: [
          'Choose Feedback in the bottom bar at any time. Pick a bug, feature request or idea, describe what happened, and review the message before you send it. A sentence about what you were trying to do helps most.',
        ],
        callout: {
          kind: 'tip',
          text: 'The Discord is a good place to compare workflows with other people using Jackalope and hear about changes as they ship.',
        },
      },
      {
        id: 'updates',
        question: 'How do updates work?',
        paragraphs: [
          'Jackalope checks for updates every hour and offers to install them. Turn on Download updates automatically in Settings → Updates to have them ready in advance; Restart to update then appears in the title bar. Microsoft Store builds update through the Store.',
        ],
      },
    ],
  },
  {
    slug: 'workspace-modes',
    category: 'workflows',
    title: 'Find your way around Work, Inbox and Library',
    shortTitle: 'Work, Inbox & Library',
    description:
      'The sidebar keeps your projects and work in view. Inbox shows what needs you, Library keeps screenshots and files, and pins and folders keep work close.',
    readingTime: '3 min read',
    updated: '2026-12-23',
    sections: [
      {
        id: 'which-mode',
        question: 'How is the Work page laid out?',
        paragraphs: [
          'The sidebar lists each project with its work. Inside a project, work that needs you comes first, then running work, then a few recent results. Select an item to open its result, with review, preview, terminal and activity beside the conversation. A project with no work yet shows a launchpad of ways to start and links to its pages.',
          'The work list on the page can show a list or a board. Use the board when several agents are running and you want every stage in view.',
          'Collapse the sidebar with Ctrl+B (Cmd+B on macOS) to keep one conversation on screen, and press it again to bring your work back.',
        ],
      },
      {
        id: 'keyboard',
        question: 'Which keyboard shortcuts can I use?',
        paragraphs: [
          'Press ? outside a text field to see every shortcut with your own keys. These use Cmd on macOS; use Ctrl on Windows and Linux.',
          'In the new-work composer, Cmd+Shift+M opens the agent and model picker and Cmd+Shift+P turns plan mode on or off. Cmd+Shift+E opens the effort picker wherever the agent offers effort levels, Cmd+I puts the cursor in the composer and Cmd+Enter sends from any composer. Cmd+Shift+G opens the branch menu. In an open picker the arrow keys move, Enter chooses and Escape closes; in the agent picker, Left and Right move between the agents and their models.',
          'Change a shortcut in Settings → Keyboard shortcuts: record new keys, clear it or reset it. Keys another action already uses are named, with the option to swap. Copy as JSON and Import move your shortcuts to another computer.',
        ],
      },
      {
        id: 'favorites-and-folders',
        question: 'How do I keep important work close?',
        paragraphs: [
          'Right-click a project or a piece of work in the sidebar, or use its options button, to find these.',
        ],
        bullets: [
          'Add to favorites puts a project or piece of work in a row of tiles at the top of the sidebar. Choose Remove from favorites to take it off.',
          'Pin keeps a piece of work at the top of its project. Choose Unpin to let it move with the rest.',
          'New folder on a project creates a folder you can name. Move work into it with Move to or Move to new folder, and take it out with Remove from folder. Double-click a folder to rename it. Remove folder, keep its work puts its work back in the project list.',
        ],
        callout: {
          kind: 'note',
          text: 'Favorites, pins and folders are saved on this computer. They do not change the work itself or sync to other devices.',
        },
      },
      {
        id: 'inbox',
        question: 'What is the Inbox?',
        paragraphs: [
          'Inbox, at the top of the sidebar, gathers what needs you across every project. Its count shows how many items are waiting on you.',
          'Needs you lists questions, results ready to review, failed checks and work that needs recovery. Each card shows who is asking and the decision in a line or two, with one action. New results shows what finished recently, with screenshots first. Alerts collects app notices, including an agent allowance that is running low or used up. Answer a question right on its card, or choose Details to read the full decision with its evidence and risk before you act. Press Command+Shift+U on a Mac or Ctrl+Shift+U on Windows and Linux to open the next work that needs you.',
          'Pick one project to narrow the page. Mark all read clears the new markers on results or alerts. Open any item to go straight to it.',
        ],
      },
      {
        id: 'overview',
        question: 'Where can I see everything that is running?',
        paragraphs: [
          'Inbox shows it. Below what needs you, Running now and Projects cover every project at once; search for Open Inbox in command search to get there from anywhere.',
          'Running now lists every task, conversation, planned task, bot reply and agent review that is running, with its project, agent and model, the step it is on and how long it has run. Projects gives each project a card with what needs you, what is ready to review, what is running and its drafts, plus its target branch, open pull requests and their checks, the last project check and any running preview. Projects that need you come first.',
          'Alerts lists accounts that are near or at their limit, New results shows what finished recently, and Waiting on others lists pull requests waiting on someone else. Select anything to open it.',
        ],
      },
      {
        id: 'library',
        question: 'Where do screenshots and files from my work go?',
        paragraphs: [
          'Library, in the sidebar, shows screenshots agents took while checking their work, review captures, images you pasted into prompts, files agents saved under .jackalope/artifacts and images or PDFs a task changed. Newest items come first.',
          'Filter by project and by Screenshots, Images or Files. Select an item to see where it came from. Show in Finder (Explorer on Windows, Files on Linux) finds it on disk, Open file opens images, PDFs and text files, and Open work goes to the work that made it. Other file types only open from the file manager, since agents write these folders.',
        ],
      },
      {
        id: 'switching',
        question: 'What happened to Focus, Build and Oversee?',
        paragraphs: [
          'They became one layout: a collapsed sidebar covers what Focus did, and the board view covers Oversee. Your work, drafts and saved filters are unchanged.',
        ],
      },
      {
        id: 'coming-back',
        question: 'What do I see when I come back?',
        paragraphs: [
          'After 15 minutes away from Jackalope, the Work page opens with Since you left. It starts with one line about what needs you, then lists what finished or failed while you were away, with screenshots first.',
          'Below that, every item waiting on you has its own card: the decision to make, what it changes, the checks and screenshots behind it, and how risky it is. When the evidence is clear, such as passing checks on a finished task, the card suggests a next step. Open an item from its card, or dismiss the summary when you are done.',
          'Jackalope builds this from your recorded work on your computer, without asking a model. If nothing changed while you were away, it stays hidden.',
        ],
      },
    ],
  },
  {
    slug: 'voice-to-text',
    category: 'workflows',
    title: 'Talk instead of typing with voice to text',
    shortTitle: 'Voice to text',
    description:
      'Dictate into any composer. Jackalope turns speech into text on your computer with a Whisper model you download once.',
    readingTime: '2 min read',
    updated: '2026-11-20',
    sections: [
      {
        id: 'dictate',
        question: 'How do I dictate a message?',
        paragraphs: [
          'Click the mic in a composer, say what you need, then click it again. Your words appear at your cursor, ready to edit. Nothing is sent until you send it yourself.',
          'Press Escape while recording to throw the recording away. A recording stops on its own after about a minute and is then transcribed. The spoken language is detected automatically.',
        ],
      },
      {
        id: 'first-use',
        question: 'What happens the first time?',
        paragraphs: [
          'The first time you click the mic, Jackalope asks you to pick a voice model and downloads it once from Hugging Face. It checks the download before using it.',
        ],
        bullets: [
          'Fast: Whisper base, about 60 MB. Quick on any computer.',
          'Balanced: Whisper small, about 190 MB. More accurate, still quick.',
          'Most accurate: Whisper large v3 turbo, about 574 MB. Best with accents and jargon.',
        ],
        callout: {
          kind: 'tip',
          text: 'Jackalope recommends Most accurate on Apple silicon Macs and Fast everywhere else. Pause download stops a download, and installing again picks up where it stopped.',
        },
      },
      {
        id: 'privacy',
        question: 'Where does my voice go?',
        paragraphs: [
          'The mic records only while it is on. Speech is turned into text on this computer, and Jackalope does not save the audio.',
          'If Jackalope cannot use the microphone, it shows the reason. Allow microphone access for Jackalope in your system settings and try again.',
        ],
      },
      {
        id: 'manage-models',
        question: 'How do I change or remove a voice model?',
        paragraphs: [
          'Open Settings → Editor & terminal → Voice to text. Each model shows its size and whether it is in use. Use switches to an installed model, Delete removes one, and Install downloads another.',
        ],
      },
      {
        id: 'own-server',
        question: 'Can I use my own transcription server?',
        paragraphs: [
          'Yes, but you do not need one. Under Your own transcription server, enter an OpenAI-compatible endpoint on this computer, at 127.0.0.1 or [::1], and its model name. Jackalope uses it only when no voice model is in use, and recordings then go to that server.',
        ],
      },
    ],
  },
  {
    slug: 'bots',
    category: 'agents',
    title: 'Create bots that work on their own',
    shortTitle: 'Bots',
    description:
      'Save an agent with a role, instructions and the tools it may use, then talk to it, let it wake up on its own and work with other bots.',
    readingTime: '4 min read',
    updated: '2026-10-30',
    sections: [
      {
        id: 'what-is-a-bot',
        question: 'What is a bot?',
        paragraphs: [
          'A bot is a saved agent profile: a name, a role, standing instructions, an agent and model, a project and the connected apps it may use. Each bot keeps the character and color you choose, everywhere it appears.',
          'Templates cover reviewing, fixing, triaging reports, testing, documentation, security, release notes and onboarding. Triage classifies each report as a bug, not a bug, a duplicate or needing more information, reproduces a bug with a failing test or capture before drafting any fix, and asks you before it replies, closes or publishes anything. A template fills in the editor, including a suggested wake-up that starts turned off; it never grants access, enables connections or starts work on its own.',
        ],
      },
      {
        id: 'create',
        question: 'How do I create one?',
        steps: [
          'Open Bots and choose a template or start from scratch.',
          'Name and look: give the bot a name, a character and a color.',
          'Project and agent: choose its project, agent and model.',
          'Role and instructions: describe its job in up to 6,000 characters.',
          'Apps and tools: choose which connected apps it may use.',
          'Wake-ups and teamwork: choose what wakes it and whether it works with other bots, then save.',
        ],
        paragraphs: [
          'Edits apply to new conversations. Existing conversations keep the settings they started with.',
        ],
      },
      {
        id: 'talk',
        question: 'How do conversations work?',
        paragraphs: [
          'Message a bot from the Bots page. Its role and instructions are sent with every message, so it stays in character across follow-ups and restarts. Bot conversations stay on the Bots page rather than in Work, and they skip workspace preparation and automatic checks so answers arrive quickly.',
          'Bots can show you cards: a decision with options, a question, a suggested next step, sources they used or an update. Answer a card from the conversation or from the bot’s Needs you section, and the bot continues with your answer. The Bots item in the sidebar counts cards and suggestions waiting on you, and with notifications on, Jackalope tells you when a bot needs you while it is in the background.',
        ],
      },
      {
        id: 'wake-ups',
        question: 'How do bots wake up on their own?',
        paragraphs: [
          'A wake-up works without you: on a schedule, when the project or a path in it changes on the target branch, or when a connected app returns new data. For connected apps, choose a tool the connection marks read-only and how often to check; the first check records the current result and later differences wake the bot.',
          'It continues its latest conversation while that conversation is open, so the bot builds on earlier runs; finishing or pausing the conversation makes the next wake-up start fresh. Each wake-up shows when it runs next and what happened last. Use Run now to try one immediately. Choose Pause all wake-ups from the options beside Create a new bot to stop them for every bot; Run now still works. Wake-ups missed while Jackalope was closed are skipped, a bot wakes at most 12 times an hour, and conversations a bot starts pause after 20 replies until you resume them.',
          'Routines created before wake-ups existed keep running as automations; manage their timing and history under Bots, then Schedules.',
        ],
      },
      {
        id: 'teamwork',
        question: 'How do bots work together?',
        paragraphs: [
          'With teamwork on, a bot can look up your other bots, send one a request and receive its reply in the same conversation. Both conversations show who sent each message, and the bot’s activity lists every hand-off. A bot’s message is never treated as your approval.',
          'Bots can also suggest a new bot when work has no owner. Review the suggestion to open the editor with its details, or dismiss it; nothing is created until you save. Turn off Works with other bots to keep a bot to itself. Deleting a bot keeps its past conversations and stops its wake-ups.',
        ],
      },
    ],
  },
  {
    slug: 'terminal-command',
    category: 'workflows',
    title: 'Work with Jackalope from the terminal',
    shortTitle: 'Terminal command',
    description:
      'Use the jackalope command to start and rejoin conversations from the current directory, and move a conversation between the app and your terminal.',
    readingTime: '3 min read',
    updated: '2026-11-20',
    sections: [
      {
        id: 'start-terminal',
        question: 'How do I start a conversation from the terminal?',
        paragraphs: [
          'Open a terminal in your project and run jackalope. Describe the work; Jackalope chooses the agent and shows which one it picked and why, the step it is on and the output as it arrives. The directory becomes a project in the app if it was not one already. In a directory that is not a Git repository yet, jackalope asks before creating one and making an initial commit of the current files. Answering no edits that folder directly, with no separate worktree or patch. jackalope --init creates the repository without the question. Home directories and drive roots are left unchanged.',
          'The command uses the same sessions, agent accounts and Jackalope sign-in as the app. Replies go to the same conversation. When an agent asks a question, its choices open in the terminal so you can answer with one keypress. Type /help for commands such as /agent to choose the next agent, /diff to review and commit in the app, /stop and /sessions.',
        ],
        codeBox: {
          title: 'Common commands',
          code: 'jackalope              # start a conversation here\njackalope --continue   # rejoin the latest one here\njackalope ls           # list open conversations\njackalope attach 5cd0  # rejoin by id prefix',
        },
      },
      {
        id: 'not-running',
        question: 'What if Jackalope is not open?',
        paragraphs: [
          'The command asks whether to open the app or run it in the background, and remembers your answer. Running in the background keeps your work available without a window. Opening the app later brings up the same session rather than a second copy.',
          'Leaving the terminal, with /quit or Ctrl+C, does not stop the work. Rejoin it from any terminal or the app.',
        ],
      },
      {
        id: 'app-terminal',
        question: 'Can I use it inside the app or move it to my own terminal?',
        paragraphs: [
          'Choose Terminal in the bottom status bar, or press Cmd+J (Ctrl+J on Windows and Linux), to open the command for the current project in its own window. Open in Terminal continues the same conversation in your system terminal and closes the app window.',
        ],
      },
      {
        id: 'install-command',
        question: 'Why does my shell say the command is not found?',
        paragraphs: [
          'Installed Jackalope adds the command automatically: on macOS and Linux it links ~/.local/bin/jackalope, and on Windows the installer adds its folder to your PATH. Open a new terminal after installing.',
          'The default macOS shell does not search ~/.local/bin. Choose Install command in the app terminal window to add a link in /usr/local/bin; macOS asks for an administrator password.',
        ],
      },
    ],
  },
  {
    slug: 'chat-and-follow-ups',
    category: 'workflows',
    title: 'Continue coding-agent work with conversations and follow-ups',
    shortTitle: 'Conversations and follow-ups',
    description:
      'Start a conversation, queue corrections, pause work, and review a saved result in Jackalope. Recover after a failed attempt or restart.',
    readingTime: '3 min read',
    updated: '2026-11-24',
    sections: [
      {
        id: 'start-chat',
        question: 'How do I start a conversation in Jackalope?',
        paragraphs: [
          'Open Work, choose your project and agent account, and send the first message. The conversation keeps its messages and successive batches in one isolated Git workspace. You need a supported installed agent and a usable provider account to run work; a Jackalope account is optional.',
          'Describe one observable change and how it should be checked. Use New task for a structured brief or a reviewed plan when the work needs separate assignments. A conversation processes batches in order; it is not a parallel plan. Each row in the work list shows its shape: Conversation, Task, Planned task or Draft.',
        ],
        links: [
          { label: 'Set up an agent and account', href: '/knowledge/multi-account-and-agents/' },
        ],
      },
      {
        id: 'queue-correction',
        question: 'Should I queue a message or stop current work?',
        paragraphs: [
          'Queue message saves a correction for the next batch while the current attempt continues. Messages are processed in order in the same workspace and account. Choose Stop and send when the active attempt needs to stop before the correction runs; Jackalope waits for shutdown and saves the message before resuming.',
          'Pause queue prevents later batches from starting. Stop work also stops the active attempt. Ordinary tasks offer Queue follow-up and Stop & send with the same distinction. A failed save keeps the draft so you can recover it.',
        ],
        codeBox: {
          title: 'A focused follow-up',
          code: 'Keep the existing form layout.\nMake each validation error reachable from its input with a screen reader.\nCheck keyboard focus after a failed submission and report the checks you ran.',
        },
      },
      {
        id: 'resume-session',
        question: 'What happens after failure, restart, or closing a popout?',
        paragraphs: [
          'Failures and app restarts pause dispatch. Open the saved conversation, inspect the last attempt and any required action, then explicitly resume or retry when the problem is resolved. Queued messages do not silently replay after a restart.',
          'Pop out opens a compact conversation window, and its pin keeps that window on top. Closing the popout leaves execution running. Use the task’s stop controls when you want to stop work.',
        ],
        links: [
          { label: 'Diagnose a stopped task', href: '/knowledge/troubleshooting-and-diagnostics/' },
        ],
      },
      {
        id: 'session-limits',
        question: 'Do conversation limits enforce a spending cap?',
        paragraphs: [
          'No. Optional batch and estimated-cost thresholds pause subsequent batches. A running batch can exceed the threshold. If cost is unavailable and a cost threshold is set, Jackalope pauses further dispatch instead of assuming the work was free. Provider billing and usage limits remain separate.',
        ],
      },
      {
        id: 'review-chat',
        question: 'How do I merge a finished conversation?',
        paragraphs: [
          'Pause dispatch, then run or cancel queued messages. Stop any preview before integration. Review the cumulative patch and checks for the latest batch, approve the outcome when it meets your request, and explicitly merge into the intended branch.',
          'Changes since my last review compares files with a saved review position; it does not approve or merge them. After a successful merge, continue in a new conversation from the updated branch. The delivered conversation retains its history and cannot start more work in the old workspace.',
        ],
        links: [{ label: 'Review and merge step by step', href: '/knowledge/review-and-merge/' }],
      },
    ],
  },
  {
    slug: 'review-and-merge',
    category: 'workflows',
    title: 'Review, approve, and merge AI-generated changes',
    shortTitle: 'Review and merge AI changes',
    description:
      'Inspect changed files and checks, approve a task outcome, and merge into your target branch. Learn why a merge can be blocked and how to recover.',
    readingTime: '3 min read',
    updated: '2026-12-23',
    sections: [
      {
        id: 'review-changes',
        question: 'What should I review before merging an agent’s work?',
        paragraphs: [
          'Review the current patch against the requested behavior, read checks that apply to that patch, and try the changed flow. In Jackalope, open Review: one page shows whether the result is ready to merge, then its checks, then the changed files. Tasks, planned tasks, and conversations use the same review controls.',
          'Search the changed-file list and inspect the full diff, including unexpected files. For planned work, review the combined result under the parent task. A worker’s passing checks do not prove that several changes work together.',
        ],
        steps: [
          'Read the original outcome and any unanswered questions.',
          'Inspect the patch and compare it with the requested scope.',
          'Read the saved check commands, exit results, and output for the current files.',
          'Use a local preview or the application to check behavior the automated checks do not cover.',
          'Request a correction or approve the outcome, then review the separate merge action.',
        ],
        links: [
          {
            label: 'A practical AI code review checklist',
            href: '/blog/review-ai-generated-code-checklist/',
          },
        ],
      },
      {
        id: 'approval-and-markers',
        question: 'Does marking a file reviewed approve the work?',
        paragraphs: [
          'No. File review markers track your place for the displayed patch and reset when it changes. Approve work records acceptance of the task outcome for its snapshot. Merging is a separate action that applies the prepared change to the target branch.',
          'Agent review prepares an editable request for another agent. It runs only after you submit it. Review its findings and check the actual change; an agent response does not replace your acceptance or required project checks.',
          'Challenge this change asks one or two other agents to break the change in their own copy of the files. Only failures a reviewer reproduced with a command count, and Checks shows each command, what it printed and what was expected. Run again repeats a command in a fresh copy, and Send to the author adds the findings you select to the follow-up for you to send.',
          'Agent assessments of expected outcomes show how strong their evidence is: Stated, Cited code, Reasoned through, Ran it or Shown in the app. Jackalope lowers a level when a cited file or line does not exist, a run has no command or output, or no recorded screenshot or preview page matches. Requirements show the weakest level, and Safe because names the one fact the agent says the change depends on. Older reports show Unrated. A strong level is still the agent’s evidence, not your acceptance.',
        ],
      },
      {
        id: 'commit-hooks',
        question: 'What happens when a commit hook rejects my commit?',
        paragraphs: [
          'Changes explains that a hook stopped the commit, names the hook when it can and keeps its output under a disclosure. Your staged files and message stay as they were.',
          'Choose Fix with agent to send the hook output to an agent that works in the same checkout and branch. Its progress stays on Changes, with Stop and Open task while it runs. When it finishes, review what it changed and choose Commit again.',
        ],
      },
      {
        id: 'blocked-merge',
        question: 'Why is the merge blocked even though the agent finished?',
        paragraphs: [
          'A finished attempt is not necessarily ready to merge. Required checks, outcome acceptance, active work, queued messages, a running preview, or changed source and target files can prevent a merge. The diff remains available so you can inspect the work while resolving the blocker.',
        ],
        bullets: [
          'If checks failed, inspect the output and send the relevant failure with a focused follow-up.',
          'If files or the target branch changed, refresh the prepared review and run the required checks on the new result.',
          'For a conversation, pause it and run or cancel queued messages before preparing the merge.',
          'Stop the task’s preview before continuing, merging, or removing its workspace.',
          'Keep unrelated local changes and the source worktree until you have resolved the reported conflict.',
        ],
        links: [
          { label: 'Worktree and integration safeguards', href: '/knowledge/git-worktrees/' },
        ],
      },
      {
        id: 'merge-and-cleanup',
        question: 'What happens after a local merge?',
        paragraphs: [
          'Inspect the target branch, combined patch, checks, and proposed commit message before applying the merge. A successful local merge puts the reviewed change on that branch. Workspace cleanup is explicit. If cleanup fails, retain the receipt and retry cleanup; do not assume the merge itself failed.',
          'To land a large change as smaller commits, choose Split into commits before merging. Your default agent proposes up to 12 ordered commits; review their files and messages, then approve them or keep one commit. Jackalope applies a split only when its commits add up to exactly the reviewed files.',
          'A local merge does not push a branch, create a pull request, or deploy. Delivery can read local Git and optional GitHub PR and CI state through your authenticated CLI and prepare an editable next-step draft. Review its destination and effects before starting publication work.',
        ],
        links: [
          {
            label: 'Continue a conversation after delivery',
            href: '/knowledge/chat-and-follow-ups/#review-chat',
          },
        ],
      },
    ],
  },
  {
    slug: 'ask-jackalope',
    category: 'workflows',
    title: 'Ask Jackalope: help, appearance and local agent tools',
    shortTitle: 'Ask Jackalope',
    description:
      'Use your configured agent to find answers, personalize Jackalope and prepare work. Connect external agents to the same local tools.',
    readingTime: '4 min read',
    updated: '2026-11-20',
    sections: [
      {
        id: 'open-helper',
        question: 'How do I use the helper?',
        paragraphs: [
          'Open the Jackalope companion at the bottom right and choose Ask. Ask a question, request an appearance change, or prepare a task. Activity retains notifications, feedback and task shortcuts.',
          'The helper uses your default agent, configured model and active account. Codex, Claude Code, Grok, OpenCode and Kimi Code have helper adapters; unsupported defaults show a configuration message. Messages and shared context go to that provider and may count toward its usage limits. A question can require several model requests as the helper reads tools and documentation.',
          'The helper works without an open project. It uses an app-owned working directory and does not attach repository files. It retains its own local conversation and reported token usage. Usage & quota lists those turns separately from tasks. New turns record the date and, when project sharing is on, the open project. Older turns have no date. Stop ends the active response; interrupted requests are never automatically replayed. New conversation archives the previous record locally, and those turns stay in Usage.',
        ],
      },
      {
        id: 'try-a-question',
        question: 'Try it: ask for a theme preview',
        paragraphs: [
          'Start with a small request whose result you can see. This example uses appearance context and leaves the final choice with you.',
        ],
        steps: [
          'Open the settings button beside Close to review Ask context. Appearance and project context are on by default; saved choices are preserved.',
          'Ask: "Preview a calm dark theme with a blue accent and low atmosphere."',
          'Read the proposed values and open the preview. Try reading a task and its controls before choosing Keep theme, or cancel to restore your saved choice.',
        ],
        callout: {
          kind: 'tip',
          text: 'If the helper only describes a change, look for an actual proposal before assuming anything changed. For an answer about the app, ask it to cite the bundled guide it used.',
        },
        links: [
          {
            label: 'Understand appearance previews',
            href: '/knowledge/theme-editor-and-atmosphere/',
          },
        ],
      },
      {
        id: 'context',
        question: 'What can the helper read?',
        paragraphs: [
          'Official knowledgebase guides are bundled with the app, so documentation tools work offline. The selected agent still needs its usual provider connection. Answers should cite the source guide; bundled documentation describes that app build and may differ from newer website content.',
          'App version, current screen and agent availability are shared. Helper settings lets you change sharing for appearance and supported preferences, or project names and selected-project task statuses. Both are on by default; saved choices are preserved. Files, paths, task prompts, results, logs and credentials are excluded from this context.',
          'Each question includes up to eight prior replies from the current helper conversation. Turning off context sharing stops new reads; earlier information can remain in conversation history. Start a new conversation to leave that history out.',
        ],
      },
      {
        id: 'actions',
        question: 'What can it change?',
        paragraphs: [
          'Changes appear as proposals for review. An agent cannot claim a proposal was applied. Review the values in the helper, then apply or cancel.',
        ],
        bullets: [
          'Preview light, dark or automatic appearance, accent color, color harmony and atmosphere. Keep theme saves it; closing or canceling the preview restores the saved appearance.',
          'Change companion animation, notification level, operating-system notifications, toolbar theme picker visibility and log auto-scroll. Undo remains available in the current panel while those values have not changed again.',
          'Open Tasks, Agents, configuration, MCP, Usage, settings, recurring tasks, project context and worktrees.',
          'Prepare a task for a shared project. Open draft creates a separate composer draft without overwriting an existing one. Starting work still uses the normal composer and its checks.',
          'Open a shared task or request that it stop through native cancellation. Choose another enabled, installed default agent without changing an active task or its bound account.',
          'Execution permissions, telemetry consent, credentials, filesystem operations, commits, merges and deletion are outside the helper tool surface.',
        ],
      },
      {
        id: 'connect-agent',
        question: 'How do I connect another agent through MCP?',
        paragraphs: [
          'In Helper settings → External agent connection, choose Connect an external agent, then Copy MCP connection. The copied JSON contains a Streamable HTTP URL on 127.0.0.1 and a bearer credential. Configure it in a compatible local MCP client; clients have different configuration formats.',
          'The copied mcpServers entry can be used with Claude Code HTTP MCP configuration. For Codex, use the URL as the server url and supply the bearer credential through an environment variable named by bearer_token_env_var. Keep the credential out of repository files and shared messages.',
          'Access expires after one hour, when you disconnect, or when Jackalope closes. Enabling a new connection replaces the old credential. A remote cloud agent cannot reach this loopback endpoint directly. There is no public remote management endpoint.',
          'Connected agents can read only the context selected in the helper and can propose actions for review there. The app must be running; fresh app context requires an open workspace. Requests from browser origins are rejected. This is not a security boundary against another process running as the same OS user.',
        ],
      },
      {
        id: 'tool-reference',
        question: 'Which tools are available?',
        paragraphs: [
          'The local MCP server exposes the following tools. set_theme, set_preferences, navigate and prepare_task return proposal IDs; get_action reads the current status and actual application result.',
        ],
        bullets: [
          'search_docs(query), read_doc(slug)',
          'get_app_context(), get_preferences(), list_agents(), list_projects(), list_tasks()',
          'set_theme(scope, appearance?, accent?, harmony?, atmosphere?)',
          'set_preferences(notifications?, mascot_animations?, show_theme_picker?, auto_scroll_logs?, os_notifications?)',
          'navigate(destination), prepare_task(project_id, prompt), get_action(id)',
          'open_task(run_id), stop_task(run_id), set_default_agent(agent)',
        ],
      },
    ],
  },
  {
    slug: 'git-worktrees',
    category: 'architecture',
    title: 'Work on separate branches with Git worktrees',
    shortTitle: 'Git worktrees',
    description:
      'How Jackalope uses native Git worktrees to isolate parallel coding agents, prevent dirty checkout collisions, and enforce guarded fast-forward integration.',
    readingTime: '3 min read',
    updated: '2026-12-18',
    sections: [
      {
        id: 'why-worktrees',
        question: 'Why use Git worktrees for parallel tasks?',
        paragraphs: [
          'Separate worktrees give independent tasks their own files, index, and branch while sharing the repository’s Git object database. Each checkout still uses disk space for working files, dependencies, and build output.',
          'Choose an [isolated worktree for independent work](/git-worktrees-for-ai-agents/) or use the current checkout deliberately. Worktrees do not sandbox processes: agents retain their local permissions, and shared services, ports, and external resources can still conflict.',
        ],
      },
      {
        id: 'parallel-example',
        question: 'Try it: separate two independent changes',
        paragraphs: [
          'Suppose one task adds an empty state while another updates API documentation. Give each task its own worktree and identify its intended files. If the documentation needs an API change from the first task, record that dependency instead of starting both against an outdated interface.',
        ],
        steps: [
          'Check the project branch and its uncommitted changes. Choose the intended starting state for each task.',
          'Describe each outcome and select a separate worktree. Tell the tasks about shared services or files that could still collide.',
          'Review each result and its checks, then prepare the combined patch in Review & merge. Run the checks needed for the combined result before merging.',
          'Keep the worktrees until the integrated result is verified. Review their remaining files before choosing cleanup.',
        ],
        links: [
          {
            label: 'Diagnose a blocked worktree',
            href: '/knowledge/resolving-git-worktree-locks/',
          },
          {
            label: 'Write a task with clear acceptance checks',
            href: '/knowledge/task-composer-and-effort-levels/',
          },
        ],
      },
      {
        id: 'concurrency-collisions',
        question: 'How does Jackalope coordinate parallel work?',
        paragraphs: [
          'Substantial requests are split into subtasks automatically: your selected development agent plans independent pieces with separate file ownership, and they start without a review step. Small requests go straight to one agent. Choose Review before starting while it plans to check the assignments first, or turn off Split work into subtasks in Project settings → Automation to always review plans. One parent keeps planning, worker attempts, usage, and the combined result together.',
          'While subtasks run, agents can read each other’s in-progress files, copy a finished interface into their own workspace, and hear right away when their changes stop merging. An agent that finds separable work can split it off to a new parallel worker, and Split this task asks a running agent to do the same. Each piece keeps separate file ownership and joins the combined review.',
          '[Parallel plans](/parallel-coding-agents/) record task scopes, dependencies, and a concurrency limit. The coordinator reserves work before launching an agent; dependencies wait for the changes they need to be integrated.',
          'New managed plans combine groups of completed assignments while other work continues. Shared contracts have one owner or an explicit dependency. Jackalope resolves overlaps in a separate workspace and checks the combined result before handing it to dependent work or final review.',
          'Plan, Work, Check and Review keep the complete result, preview and checks together. Work details expands individual assignments. A failed check can receive up to two automatic repair attempts; a correction authorizes a fresh allowance. If more help is needed, the task keeps the result and offers a correction or another repair. Provider failures and interrupted processes require explicit recovery.',
          'Pause dispatch holds pending work; Stop task also stops active attempts. Restart leaves dispatch paused. Review the final outcomes and combined changes before Apply changes to the target branch. Cleanup follows your selected apply option; the app does not push the changes.',
          'Time and usage includes all attempts and repairs. Focused review counts a visible result window with focus; elapsed delivery time also includes waiting. These measurements do not guarantee savings or establish that someone was actively reading.',
          'Retries can use a fresh worktree. Interrupted work retains its history and ownership information instead of being silently relaunched. Pause stops new dispatch; use Stop for an active task.',
        ],
      },
      {
        id: 'guarded-integration',
        question: 'What happens before changes enter the target branch?',
        paragraphs: [
          'Open Review & merge, select finished tasks, and prepare their combined patch. Inspect the results, changes, and saved checks before choosing Merge tasks into the target branch.',
          'Applying the review rechecks source and target state, dirty files, and saved evidence, then uses a guarded fast-forward. It does not automatically stash, push, or remove task worktrees. A prepared patch does not prove that the combined code builds.',
        ],
        links: [
          {
            label: 'AI-generated code review checklist',
            href: '/blog/review-ai-generated-code-checklist/',
          },
        ],
      },
      {
        id: 'switch-branches',
        question: 'How do I switch or create a branch for the project?',
        paragraphs: [
          'Click the branch name in the bottom status bar. Under Project branches, filter the list and choose a branch to switch the project checkout to it. Choosing a remote branch creates a local branch that tracks it; Jackalope does not fetch first. New branch creates a branch at the current commit and switches to it, taking your uncommitted changes with it.',
          "Switching to an existing branch needs a clean checkout, so commit your changes first or create a new branch to take them with you. Jackalope also refuses while a task works in the project checkout. A branch that a task's worktree has checked out opens that task instead, and a branch checked out in another folder shows where. The same menu offers Review changes and Manage worktrees.",
        ],
      },
      {
        id: 'worktree-cleanup',
        question: 'How do I remove completed worktrees?',
        paragraphs: [
          'Open Project → Worktrees and choose a cleanup action. Integration and task archival do not automatically delete the worktree. Active or interrupted ownership, locks, submodules, and mismatched Git registrations can block removal.',
          'Archive & remove preserves recoverable commits, tracked changes, and untracked non-ignored files before removing an eligible worktree. Review ignored-file handling separately. Prune missing worktrees removes registrations for folders that are already gone.',
        ],
      },
      {
        id: 'manual-worktree-commands',
        question: 'How can I inspect worktrees from a terminal?',
        paragraphs: [
          'Use read-only Git commands to identify the checkout and its changes before choosing cleanup. Check active tasks and archive anything you need to keep.',
        ],
        codeBox: {
          title: 'Inspect a worktree',
          code: 'git worktree list\ngit -C .worktrees/task-auth-flow status --short\ngit -C .worktrees/task-auth-flow log -5 --oneline',
        },
      },
    ],
  },
  {
    slug: 'cloudflare-artifacts',
    category: 'architecture',
    title: 'Keep projects on Cloudflare Artifacts (beta)',
    shortTitle: 'Cloudflare Artifacts',
    description:
      'Connect your Cloudflare account, create a project backed by an Artifacts repository or move an existing one, push branches, and share expiring review snapshots.',
    readingTime: '3 min read',
    updated: '2026-11-20',
    sections: [
      {
        id: 'what-artifacts-is',
        question: 'What is Cloudflare Artifacts?',
        paragraphs: [
          'Artifacts is Cloudflare’s Git-compatible storage built for agents. Each repository has a standard Git remote, cheap forks and short-lived access tokens, so many agents, reviewers and automations can work from copies of the same project.',
          'In Jackalope it is a beta option. Tasks still run in local worktrees on your computer; Artifacts is where the project lives remotely.',
        ],
        links: [
          {
            label: 'Cloudflare Artifacts documentation',
            href: 'https://developers.cloudflare.com/artifacts/',
          },
        ],
      },
      {
        id: 'connect-account',
        question: 'How do I connect my Cloudflare account?',
        paragraphs: [
          'Artifacts requires the Workers Paid plan, and Cloudflare bills operations and storage to your account. Open Settings → Cloudflare and fill in Cloudflare Artifacts.',
        ],
        steps: [
          'Choose Connect Cloudflare and approve Jackalope in your browser, or choose Use an API token.',
          'For a token, create one with the Account → Artifacts → Edit permission and paste it. Jackalope finds the account it covers, or asks which one when it covers several.',
          'Choose a namespace for Jackalope repositories, such as jackalope.',
          'Optionally restrict data to the EU or US. This applies only when Jackalope creates the namespace and cannot be changed later.',
          'Choose Connect. Jackalope checks the token with Cloudflare before saving it in your system’s protected storage.',
        ],
      },
      {
        id: 'create-or-move',
        question: 'How do I create a new project on Artifacts or move an existing one?',
        paragraphs: [
          'In project setup, choose Create on Artifacts. Jackalope creates the repository, a local project folder with Git, and pushes the first commit.',
          'For an existing repository, open Project settings → Integrations → Cloudflare Artifacts and choose Move to Artifacts. Jackalope creates the repository, adds a remote named artifacts and pushes your branches, tags and notes. Your other remotes stay as they are, and Jackalope task branches stay local. A repository without commits offers Create first commit, which commits your files as your Git identity after showing how many there are.',
        ],
        callout: {
          kind: 'note',
          text: 'Artifacts repositories are limited to 1 GB, with files up to 32 MB. A push that exceeds these limits is refused and shows Git’s message.',
        },
      },
      {
        id: 'push-and-share',
        question: 'How do pushing and review snapshots work?',
        paragraphs: [
          'Push to Artifacts sends local branches, tags and notes using a token that lasts 15 minutes and is revoked afterward. Tokens are never written into the remote URL or Git configuration. Changes that are not fast-forwards are refused rather than overwritten.',
          'Share a review snapshot makes a read-only copy of what was last pushed and a clone command that expires after 1 hour, 1 day or 7 days. The command contains a read token and is shown only once; anyone who has it can read that snapshot until it expires.',
        ],
      },
    ],
  },
  {
    slug: 'task-routing-and-quotas',
    category: 'routing',
    title: 'Choose agents and handle usage limits',
    shortTitle: 'Routing & usage limits',
    description:
      'Choose eligible agents using reported capacity, preserve work during quota handoff, and understand pinned tasks and limits.',
    readingTime: '3 min read',
    updated: '2026-12-23',
    sections: [
      {
        id: 'lock-hierarchy',
        question: 'How does Jackalope coordinate task execution?',
        paragraphs: [
          'The native coordinator reserves tasks before launch and shares execution guards with the runtime. Routing model calls run outside these locks so other desktop operations can continue.',
          'Task history is saved locally in versioned JSON journals with atomic writes. Interrupted attempts remain visible after restart; they are not automatically replayed.',
        ],
      },
      {
        id: 'routing-subprocess',
        question: 'How does automatic agent selection work?',
        paragraphs: [
          'Agents → Usage & quota → Routing chooses Local rules, Agent-powered or Jev-assisted decisions. Projects inherit the app default unless you override it. Automatic tasks select among eligible agents, configured models, and permitted accounts. Project restrictions, tool compatibility, and reported capacity constrain the options.',
          'Local rules use preferences and current capacity without a model call. Agent-powered routing uses your default agent. Optional Jev uses your TypeSafe key and may reduce routing cost and latency; savings are not guaranteed. Jackalope validates the decision and saves its reason and any reported usage. For Jev uncertainty or service errors, choose Local (the default, with no extra model cost) or Agent-powered fallback, which uses agent tokens or subscription capacity. If that agent attempt fails, local rules take over. Codex, Claude Code, Grok, OpenCode, and Kimi Code can coordinate; Antigravity and Gemini CLI run as workers. Explicit assignments remain available.',
          'Under Routing goals and optional assistance, choose Quality first, Balanced or Economical. Cost-aware choices need sufficient relevant history with complete recorded costs; otherwise quality ranking stays in place. You can add sourced facts for exact models. Unknown capabilities and costs remain unknown.',
          'Additional Jev helpers are off by default. Enable relevant context selection, failure categories, requirement coverage, review priorities, unrelated-change filtering or Automatic assignment matching per app or project. These calls may send guidance, candidate lessons, diffs, results and check output to TypeSafe and have separate API costs. Advice cannot approve work, change explicit assignments or retry a denied action. Usage lists their purposes separately, including calls that launched no worker.',
          'Task assessments use the same project preference. Local fast paths and unchanged recent requests avoid model calls; other eligible requests make one bounded assessment, with one extra agent attempt only when you select that Jev fallback. Both provider attempts remain visible in Usage. Jev classifies the approach but cannot generate or authorize a plan. Usage lists assessment calls separately, including calls that never launched a task, and counts reused assessments once. Real-provider cost and quality comparisons remain open.',
        ],
      },
      {
        id: 'quota-headroom-admission',
        question: 'How does Jackalope use account capacity reports?',
        paragraphs: [
          'Codex, Claude Code, and Grok capacity readers use their installed CLIs. Reported windows, reset times, and coverage vary by provider; missing or stale capacity is not unlimited quota.',
          'Automatic admission leaves a 10-percentage-point reserve in the limiting reported window and accounts for estimated reservations from other local tasks sharing the pool. These estimates reduce risk but cannot prevent provider throttling or account use elsewhere. Monetary budgets are not implemented.',
        ],
      },
      {
        id: 'three-attempt-failover',
        question: 'What happens when an automatic task runs out of quota?',
        paragraphs: [
          'With automatic quota handoff enabled, a recognized provider quota error can trigger another eligible worker. Ordinary test failures and assistant prose do not trigger handoff.',
          'Jackalope stops the owned worker, retains the same attempt and worktree, and supplies progress context to the replacement. It excludes the exhausted account or quota pool and allows at most three handoffs.',
          'If no eligible alternative remains, routing fails, or the handoff limit is reached, work stops with an actionable error and preserves progress. Handoff is not a guarantee of uninterrupted completion.',
          'Retry continues that attempt from its changes in the same worktree. You can add a short focus for the next agent; Task details shows the handoff context it received. New work goes back to your preferred account once its quota resets.',
          'A provider declining the request under its content policy is a refusal, not a quota error, so it does not switch accounts.',
        ],
      },
      {
        id: 'task-pinning',
        question: 'What happens to explicitly assigned tasks and continuations?',
        paragraphs: [
          'An explicitly chosen agent stays pinned, as does a continuing session. Quota exhaustion does not silently switch its provider or account. Inspect the error and capacity before retrying; use a new task when a different account is needed.',
        ],
      },
      {
        id: 'capacity-check',
        question: 'What should I do when a task cannot start?',
        paragraphs: [
          'Separate an unavailable worker from an exhausted account. An installed agent can still be excluded by project settings, a missing tool transport, an expired sign-in, or a reported quota window.',
        ],
        steps: [
          'Open the task and read the routing or launch error. Check whether the assignment is Automatic or explicitly pinned.',
          'Check the selected account and its reported capacity. A reset time only describes the provider’s reported window; it does not reserve future capacity.',
          'Review project agent, model, and account restrictions. If the task needs MCP tools, check that the candidate adapter supports their delivery.',
          'Retry after correcting the cause. For a pinned session, create a new task if you deliberately want another account; review and preserve existing work first.',
        ],
        links: [
          {
            label: 'Repair the correct account profile',
            href: '/knowledge/multi-account-and-agents/',
          },
          {
            label: 'Check tool delivery by agent',
            href: '/knowledge/mcp-and-browser-automation/',
          },
        ],
      },
    ],
  },
  {
    slug: 'multi-account-and-agents',
    category: 'agents',
    title: 'Set up agents and account profiles',
    shortTitle: 'Agents & accounts',
    description:
      'Set up supported agent CLIs, choose project accounts, and understand credential storage limits.',
    readingTime: '3 min read',
    updated: '2026-11-20',
    sections: [
      {
        id: 'supported-adapters',
        question: 'Which coding agents can run tasks?',
        paragraphs: [
          'Codex, Claude Code, Grok Build, OpenCode, Kimi Code, Antigravity, and Gemini CLI have native task adapters. For DeepSeek and other supported API providers, use Connect an API provider in Agents: Jackalope prepares a private OpenCode runner, saves your protected key and discovers models. No separate OpenCode installation or account is needed. Other agents use their installed CLIs. Model access, permissions, and billing remain with your provider.',
          'Kimi Code uses kimi for tasks, routing, and Ask Jackalope. Antigravity uses agy for worker tasks. Gemini CLI runs worker tasks with saved-session continuation. Outside plan sessions Grok, Antigravity and Gemini CLI run every tool, shell commands included, without asking and without Jackalope’s per-command check. Discovery of an executable is not proof of valid authentication.',
        ],
      },
      {
        id: 'kimi-code',
        question: 'What does Kimi Code support?',
        paragraphs: [
          'Install the current Kimi Code CLI and open Agents and choose Configure Kimi Code. Use kimi login for the default account or Add account & sign in for a separate profile. Named profiles use KIMI_CODE_HOME for configuration, sign-in data, and sessions; migrate legacy Python CLI setups before using them.',
          'Kimi tasks stream text and tool activity, offer the CLI’s tool approval choices and structured questions, and continue the exact saved session with its original account. Declining or leaving an approval unanswered stops the attempt. Selected models come from the account’s CLI session configuration.',
          'Kimi supports automatic routing and Ask Jackalope with tools disabled for those requests. Worker token usage uses session-total deltas; cache breakdown, cost, and helper tokens remain unknown. Membership quota requires a managed Kimi account with a current login. Detection and authentication checks do not establish signed-in execution or installed-app acceptance.',
        ],
        links: [
          { href: '/agents/kimi-code/', label: 'Kimi Code setup, project tools, and limits' },
        ],
      },
      {
        id: 'first-account',
        question: 'How do I check a new account before using it?',
        paragraphs: [
          'Use a small task in a project that is appropriate for the account. This helps distinguish CLI discovery, successful sign-in, and the ability to run your chosen model.',
        ],
        steps: [
          'Install the agent CLI, open Agents and choose Configure beside the agent. Select the intended default or named account.',
          'Complete that profile’s sign-in or key setup. Review provider billing and model access for the selected account.',
          'Choose the account in the project settings, then create an explicitly assigned task: "Read the project instructions and summarize how to run the tests. Do not change files."',
          'Inspect the bound agent/account and the result. If access fails, repair that same profile before trying a larger task.',
        ],
        links: [
          {
            label: 'Fix an executable Jackalope cannot find',
            href: '/knowledge/fixing-cli-path-on-windows/',
          },
          {
            label: 'Use automatic routing after setup',
            href: '/knowledge/task-routing-and-quotas/',
          },
        ],
      },
      {
        id: 'work-personal-segregation',
        question: 'How do work and personal account profiles differ?',
        paragraphs: [
          'Named Codex, Claude Code, Grok, OpenCode, and Kimi Code profiles use separate supported CLI directories. The Agents page saves enable/disable, default task agent, and account choices for the selected project. Its Defaults section offers Work/Personal group selection, and each agent’s Configure page lists its allowed accounts. Choose All projects on that page for app-wide limits. New work uses the project default; continuations retain their bound profile.',
          'Antigravity named profiles require Gemini API keys with separate API billing. Its existing subscription login is shared and can change outside Jackalope. Profiles organize credentials; they do not isolate OS permissions or inherited provider configuration.',
        ],
      },
      {
        id: 'keychain-storage',
        question: 'Where are credentials stored?',
        paragraphs: [
          'Provider CLI sign-ins remain owned by the CLI and its selected profile. Jackalope does not replace each CLI’s credential storage with a universal keychain.',
          'Jackalope-managed agent keys use Windows DPAPI or owner-only files on Unix. The hosted Jackalope account credential has a separate storage contract. Native secure storage and release acceptance on macOS and Linux remain open; do not assume all secrets use those platforms’ keychains.',
          'Agents authenticate with their providers and may send task context under your provider settings. Review the provider and connected tool policies before using sensitive projects.',
        ],
      },
      {
        id: 'credential-drift',
        question: 'How do I recover from an expired agent sign-in?',
        paragraphs: [
          'Open Agents, choose Configure beside the agent and select the affected account. Complete its sign-in flow, using Copy link or Open browser if needed. Check the same profile that the task uses; signing in to the default CLI account does not repair a separate named profile.',
          'Some adapters validate access only when launched. A detected executable or saved credential does not prove the provider will accept the next request.',
        ],
      },
      {
        id: 'execution-boundaries',
        question: 'What do project restrictions control?',
        paragraphs: [
          'Project settings constrain agent, model, account, and selected tool choices within Jackalope. Task settings can narrow the project connections supplied to an agent.',
          'These controls do not create an OS sandbox or a network firewall. CLI-global tools, inherited environment variables, plugins, and local file permissions still apply.',
        ],
      },
    ],
  },
  {
    slug: 'mcp-and-browser-automation',
    category: 'mcp',
    title: 'Use project tools and the built-in browser',
    shortTitle: 'Tools & browser automation',
    description:
      'Choose tools for a task, check agent compatibility, and inspect browser results with useful evidence.',
    readingTime: '3 min read',
    updated: '2026-12-11',
    sections: [
      {
        id: 'central-broker',
        question: 'How are project MCP tools delivered?',
        paragraphs: [
          'Configure connections in Agents → Tools and select the project tools for a task. Codex supports direct stdio and HTTP connections; Claude Code also supports SSE.',
          'Every task adapter, including a custom ACP agent, offers on-demand discovery for stdio and HTTP connections. Grok, Antigravity, and Gemini CLI use an HTTP bridge and need permission for an HTTP client. Direct delivery supports Codex, Claude Code, OpenCode, Kimi Code, and a custom ACP agent for stdio and HTTP; CLI-global tools still use the agent’s own configuration.',
        ],
      },
      {
        id: 'tool-gating',
        question: 'How do I limit the tools supplied to a task?',
        paragraphs: [
          'Select the project connections needed for the work and review task overrides under Customize task. On-demand discovery exposes eligible connections through the task’s authenticated bridge.',
          'Task selection does not remove tools configured globally in a CLI. Effort levels do not grant or revoke tool access, and there is no universal per-tool Allowed / Ask / Blocked policy.',
        ],
      },
      {
        id: 'browser-engine',
        question: 'What can the built-in browser do?',
        paragraphs: [
          'Jackalope bundles agent-browser and launches installed Edge or Chrome with a fresh task profile. No separate agent-browser installation or cloud browser subscription is required.',
          'Agents can navigate, inspect accessibility snapshots, fill forms, press keys, manage tabs, change viewport and appearance, inspect console errors, run accessibility audits, and save screenshot evidence. Sessions close on stop, completion, or app shutdown.',
          'The seven tools are browser_navigate, browser_snapshot, browser_interact, browser_configure, browser_inspect, browser_tabs, and browser_screenshot. Arbitrary JavaScript evaluation, persistent browser sign-ins, and uploads are not exposed. Automated audits supplement manual accessibility checks.',
        ],
      },
      {
        id: 'browser-check-example',
        question: 'Try it: verify a local page with browser evidence',
        paragraphs: [
          'Start the project’s development server and include its exact local URL in the task. A fresh browser profile will not carry over sign-ins from your personal browser. Use a page and test data the task can access.',
          'Review which URL and state each screenshot represents. A picture of a success message proves the rendered state; verifying delivery, persistence, or a backend side effect requires separate evidence. If the server is unreachable, fix the preview before treating the page as tested.',
        ],
        codeBox: {
          title: 'Example browser-check brief',
          code: 'Open the local preview URL I provide. Check the sign-up form at desktop and narrow widths.\nUse test data to trigger required-field and invalid-email errors.\nCheck labels, keyboard navigation, visible focus, and console errors.\nSave screenshots of the observed states and report what passed, failed, or could not be checked.\nDo not submit a real registration.',
        },
        links: [
          {
            label: 'Add a project MCP connection',
            href: '/knowledge/connecting-custom-mcp-servers/',
          },
          {
            label: 'Use a desktop app instead',
            href: '/knowledge/windows-desktop-control/',
          },
        ],
      },
      {
        id: 'question-bridge',
        question: 'How can agents ask for input?',
        paragraphs: [
          'Supported task tools let an agent submit a question and read the saved answer. Jackalope displays the question in the task so you can respond with a choice or text.',
          'Delivery differs by adapter. This does not suspend every agent process or answer arbitrary CLI permission dialogs; agents must use a supported question flow.',
        ],
      },
      {
        id: 'debugging-mcp',
        question: 'Where do I configure and diagnose connections?',
        paragraphs: [
          'Open Agents → Tools. Check the command and arguments for stdio, or the endpoint and transport for a remote server. Verify that the selected agent supports that transport.',
          'Use the connection probe for configured header or environment authentication. CLI-owned OAuth sessions must be checked in that CLI and account profile. A successful probe does not establish that every task can use the tool.',
        ],
      },
    ],
  },
  {
    slug: 'windows-desktop-control',
    category: 'desktop-control',
    title: 'Let an agent work in your apps',
    shortTitle: 'Desktop control',
    description:
      'Grant a window, an app or your desktop for a task, see which platforms support which grants, and pause or cancel when you need your computer.',
    readingTime: '3 min read',
    updated: '2026-11-24',
    sections: [
      {
        id: 'window-grants',
        question: 'How do window, app and desktop grants work?',
        paragraphs: [
          'When an agent asks, you choose what it may use for the current task: one window, every window of one app, or your whole desktop. Jackalope’s own windows are always off limits. Jackalope’s desktop tools check that grant before accessibility reads, captures, and native input.',
          'For a window or app you can choose Always allow for the project, so later tasks that name that app start without asking. Full desktop access is asked for every task. Remove remembered apps and websites in Project settings → Integrations → Desktop control.',
          'To use your signed-in web accounts, grant your browser as an app. The first time the agent reaches a website, Jackalope asks whether to allow it for this task, always, or never.',
          'These grants control Jackalope’s desktop tools, not the agent’s other local capabilities. Desktop control operates your live session and does not create an OS sandbox.',
        ],
      },
      {
        id: 'attach-window',
        question: 'Can I hand an agent a window myself?',
        paragraphs: [
          'Yes. In a conversation, drag the agent at the top left out of Jackalope and drop it on any window. Jackalope names the window under your pointer, then asks whether the agent may see it or see and control it. Nothing is shared until you choose.',
          "The agent's next request for one window uses the window you picked, without asking again, for up to 30 minutes. See-only lets it read and screenshot the window but not click or type.",
          'While it waits, the window wears a small Jackalope badge on its top edge and a thin outline, dashed for see-only. Click the badge to ask Jackalope about the window, or its × to detach it. In the conversation, the agent dims while its window is attached; click the app name beside it to find the window again.',
          'You can attach a window from the new-work box too. It goes to the conversation that Send starts. Plans, comparisons and Plan with me start several agents, so they leave the window detached.',
          'If Jackalope finishes its turn while control of the window is paused, the window stays attached and its badge shows Resume. Click it and Jackalope picks up where it left off, without you typing anything.',
          'Prefer the keyboard? Focus the agent and press Enter to choose from a list of open windows. The drag works on Windows and macOS; Linux on X11 uses the list.',
        ],
      },
      {
        id: 'platforms',
        question: 'Which platforms support desktop control?',
        paragraphs: [
          'What an agent can use depends on your system. Windows has had the most real-world use; macOS and Linux support is newer and still being tested on real devices.',
        ],
        bullets: [
          'Windows and macOS: one window, one app or the whole desktop.',
          'Linux on X11: one window.',
          "Ubuntu's GNOME 46 on Wayland: one window, through the Jackalope Window Control extension once it is enabled.",
          'KDE Plasma, GNOME 44 and later, and other Wayland desktops with the standard remote desktop portal: one app or the whole desktop. Single windows are not offered there.',
          'Sway, Hyprland and other Wayland desktops without the remote desktop portal, and headless Linux sessions, are not supported.',
        ],
      },
      {
        id: 'visual-indicators',
        question: 'How do I know an agent is using my computer?',
        paragraphs: [
          'On Windows, a bar at the top of the screen says what Jackalope is doing, such as "Jackalope is working here", and a glow in your accent color surrounds the active window. On macOS and Linux X11 a similar bar appears, and macOS adds a frame around the granted window or screens. Each bar has Pause or Resume and Stop or Cancel buttons.',
          'When the granted window is behind other windows, the bar says Jackalope is working in the background and stays at the top of the screen, so you can pause or stop it. A glow outlines the window it is working in, just above that window, so windows you put in front of it still cover it.',
          'On macOS and Linux X11, a grant starts paused. Click Resume on the bar to begin.',
          "On Wayland desktops that use the remote desktop portal, there is no Jackalope bar. Approve your desktop's own sharing prompt to begin, and use its sharing indicator to see or stop access. The task's Screen view shows control on every platform.",
        ],
      },
      {
        id: 'physical-interruption',
        question: 'What pauses or cancels control?',
        paragraphs: [
          'Your own input always comes first. When you take over the granted window yourself, Jackalope stops interacting right away. You can keep working in other apps while it works.',
        ],
        bullets: [
          'Control pauses only when you get in its way: a click or key in its window while Jackalope is acting, a few clicks or keys in a row, or Escape. A single stray click, moving the mouse and scrolling let it keep going. The bar always says why.',
          'Switching to another app, or moving, resizing or minimizing the granted window, does not pause control on Windows and macOS. Jackalope keeps working in the window where it is: it reads it, clicks, types, presses keys and scrolls without moving your pointer or taking your keyboard. Safari, Firefox-based browsers and Windows Store apps take only button presses and field edits this way; their clicks at a spot, key presses and typing wait until you bring the window back, as do key combinations on Windows. Nothing it does pulls a window in front of your work. A minimized window waits until you restore it.',
          'Pressing Escape while the granted window is in front pauses control. Escape in another app stays with that app. Stop on the bar and Revoke in the Screen view always end control.',
          'Only you can click Resume. The agent waits for it instead of asking you in the conversation. After you resume, it takes a fresh snapshot so it does not click on an outdated screen.',
          "On portal desktops, your input does not pause control and Escape does not cancel. Stop sharing from your desktop's indicator, or stop the task, to end access.",
        ],
      },
      {
        id: 'input-leasing',
        question: 'Can two tasks control the desktop at once?',
        paragraphs: [
          'Only one task can hold Jackalope’s desktop input lease at a time. A conflicting request cannot take over the active lease. Stop or cancel the current grant before granting another task control.',
        ],
      },
      {
        id: 'first-window-task',
        question: 'How do I start and check a window task?',
        paragraphs: [
          'Begin with an inspection task, such as reading the labels in a sample app. Public pages usually fit the built-in browser tools; desktop control is for your own apps and your signed-in browser.',
        ],
        steps: [
          'Open the application and choose its window or app when the agent asks. State the intended action and anything that requires your review.',
          'Follow along in the task’s Screen view, which lists each action, how it was sent and a small capture afterwards.',
          "Watch the control status. You can keep working in other apps meanwhile. If you need the granted window, pause or stop from the control bar, or from your desktop's sharing indicator on portal desktops.",
          'After an interruption, review the current window before resuming. The agent needs a fresh snapshot because the UI may have changed.',
          'Read the task result and inspect the application itself. A completed input action is not proof that an external service accepted or saved it.',
        ],
        links: [
          {
            label: 'Run a browser-only check',
            href: '/knowledge/mcp-and-browser-automation/',
          },
        ],
      },
    ],
  },
  {
    slug: 'troubleshooting-and-diagnostics',
    category: 'troubleshooting',
    title: 'Find the cause of a stopped or failed task',
    shortTitle: 'Troubleshooting & diagnostics',
    description:
      'Narrow a failure to setup, routing, execution, or recovery, then collect the right evidence for support.',
    readingTime: '2 min read',
    updated: '2026-11-23',
    sections: [
      {
        id: 'missing-cli-path',
        question: 'Did the task fail before the agent started?',
        paragraphs: [
          'Read the first launch error. "Executable not found" points to installation or discovery; an authentication error points to the selected account; a capacity or eligibility message points to routing. Repeated retries will not fix a missing executable or an expired sign-in.',
        ],
        links: [
          {
            label: 'Follow the Windows CLI discovery steps',
            href: '/knowledge/fixing-cli-path-on-windows/',
          },
          {
            label: 'Check account sign-in',
            href: '/knowledge/multi-account-and-agents/',
          },
          {
            label: 'Inspect routing and capacity',
            href: '/knowledge/task-routing-and-quotas/',
          },
        ],
      },
      {
        id: 'stale-git-locks',
        question: 'Did workspace preparation fail?',
        paragraphs: [
          'Check the task’s target checkout and the exact Git error. A lock, a dirty target, and a branch mismatch require different fixes. Preserve changes and inspect worktree ownership before attempting cleanup.',
        ],
        links: [
          {
            label: 'Locate and diagnose a Git lock',
            href: '/knowledge/resolving-git-worktree-locks/',
          },
          {
            label: 'Understand integration and cleanup checks',
            href: '/knowledge/git-worktrees/',
          },
        ],
      },
      {
        id: 'execution-failure',
        question: 'The agent ran, but the task failed. What evidence helps?',
        paragraphs: [
          'Find the earliest substantive error in the result or command output. Later failures may only be consequences: for example, a test command cannot assess the code if dependencies never installed.',
        ],
        bullets: [
          'Record the failing command, its working directory, exit status, and relevant error. Distinguish "could not run" from a test assertion failure.',
          'Check which files changed before retrying. An unsuccessful task may still have useful work or an unfinished edit.',
          'For browser or MCP failures, record the connection, requested action, and observed error. Remove tokens, private URLs, and personal data from anything you share.',
          'For support, explain the expected result, what actually happened, and the smallest steps that reproduce it. Include the app version from the support report.',
        ],
      },
      {
        id: 'history-recovery',
        question: 'What happens to task history after an unexpected shutdown?',
        paragraphs: [
          'Jackalope saves task records in local versioned JSON journals with atomic replacement. On restart, unfinished attempts are marked interrupted and their saved history remains available. Unreadable files are preserved for recovery.',
          'Interrupted attempts are not automatically replayed or resumed because process ownership may be uncertain. Inspect the task and worktree before retrying. Settings → Data & reset can restore archived history or import a task recovery export.',
        ],
      },
      {
        id: 'app-updates',
        question: 'How does Jackalope update itself?',
        paragraphs: [
          'Installed Jackalope checks for updates shortly after it opens and every hour while its window is in use. When a newer version is ready, Jackalope tells you and offers Download and install. To get updates ready sooner, turn on Download updates automatically in Settings → Updates; when a download finishes, Restart to update appears in the title bar. Nothing installs until you choose it, and installing waits until running tasks finish. Microsoft Store builds update through the Store.',
          'In Settings → Updates you can check now, turn automatic checks off and, when offered, choose the Stable or Beta update channel. If a check fails, the notice shows the reason.',
        ],
      },
      {
        id: 'diagnostic-bundles',
        question: 'How do I prepare a support report?',
        paragraphs: [
          'In Settings → Help & community, choose Preview support report. It shows app version, OS, and task outcome counts, excluding account names, credentials, project paths, prompts, code, and command output.',
          'Add reproduction details, then choose Copy report and feedback. Review your own text for sensitive information before sharing. Copying the report does not send it.',
        ],
      },
      {
        id: 'verification-checklist',
        question: 'What should I check before requesting support?',
        paragraphs: [
          'Check that the CLI works in a terminal, inspect git status and git worktree list, and review the selected profile by opening Agents and choosing Configure beside the agent. Check Settings → Updates for update information. Include the actual error and reproduction steps in your report.',
        ],
      },
    ],
  },
  {
    slug: 'fixing-cli-path-on-windows',
    category: 'troubleshooting',
    title: 'Fix "CLI not found" on Windows for Codex & Claude Code',
    shortTitle: 'Fix CLI discovery',
    description:
      'Fix Windows CLI detection for Codex, Claude Code, Grok, OpenCode, Kimi Code, and Antigravity with PATH checks and restart steps.',
    readingTime: '2 min read',
    updated: '2026-11-30',
    sections: [
      {
        id: 'root-cause',
        question: 'Why does a CLI work in my terminal but fail inside the desktop app?',
        paragraphs: [
          'A running app keeps the environment it inherited when it started. Installing a CLI or changing PATH does not update every already-running process. A terminal may also define a shell alias or profile command that is unavailable to Jackalope’s process runner.',
          'First check from a newly opened, non-administrator PowerShell window under the same Windows account. Locate the real executable or command shim, not just an alias. If the command fails there too, repair the CLI installation before troubleshooting Jackalope.',
        ],
        codeBox: {
          title: 'Find the command in a fresh PowerShell window',
          code: 'Get-Command codex -All | Select-Object CommandType, Source\nwhere.exe codex\n# Replace codex with the CLI you installed.',
        },
      },
      {
        id: 'npm-global-path',
        question: 'How do I check the installed command directory?',
        paragraphs: [
          'Use the installation method you actually chose. For npm, inspect its configured global prefix; for another installer, locate its executable directory. Do not add every common package-manager directory just in case.',
          'Open Windows "Edit environment variables for your account", edit the User Path, and add the verified directory if it is missing. Keep existing entries. The commands below inspect values; they do not change PATH.',
        ],
        codeBox: {
          title: 'Inspect npm and User PATH',
          code: 'npm config get prefix\n[Environment]::GetEnvironmentVariable("Path", "User") -split ";"',
        },
      },
      {
        id: 'desktop-refresh',
        question: 'How do I verify the repair?',
        paragraphs: [
          'Save work before restarting the app. Closing a terminal alone does not refresh Jackalope’s inherited environment.',
        ],
        steps: [
          'Fully quit Jackalope, including its tray instance, and reopen it after saving the persistent PATH change.',
          'Check discovery in Agents, then choose Configure beside the agent. If the app still inherits an old environment, save your other work and sign out of Windows, then sign back in.',
          'Select the intended account and run a small task. If discovery succeeds but the provider rejects the request, continue with account setup rather than changing PATH again.',
        ],
        links: [
          {
            label: 'Validate the account after discovery',
            href: '/knowledge/multi-account-and-agents/',
          },
        ],
      },
    ],
  },
  {
    slug: 'resolving-git-worktree-locks',
    category: 'troubleshooting',
    title: 'Fix Git "index.lock: File exists" and stale lock files',
    shortTitle: 'Resolve Git locks',
    description:
      'How to safely diagnose, remove and prevent stale Git index locks and orphaned worktrees left behind by an unexpected shutdown.',
    readingTime: '4 min read',
    updated: '2026-12-18',
    sections: [
      {
        id: 'what-are-git-locks',
        question: 'What causes "Unable to create .git/index.lock: File exists" errors?',
        paragraphs: [
          'Git uses lockfiles while updating repository data. A lock may mean an operation is still active; after an interrupted write, a stale file may remain. The exact error identifies which operation and path were blocked.',
          'Older Git versions follow the path with "Another git process seems to be running in this repository, e.g. an editor opened by \'git commit\'. Please make sure all processes are terminated then try again. If it still fails, a git process may have crashed in this repository earlier: remove the file manually to continue."',
          'Recent Git versions print a shorter message: "Another git process seems to be running in this repository, or the lock file may be stale". With the core.lockfilePid setting turned on, Git also records which process took the lock and can say "Lock was held by process N, which is no longer running; the lock file appears to be stale". Both wordings describe the same situation and have the same fix.',
          'An index.lock and a locked worktree registration are different. A registration can be deliberately locked to protect a checkout on a temporarily unavailable drive. The existence or age of a lock alone does not establish that it is safe to remove.',
        ],
      },
      {
        id: 'step-by-step-unlock',
        question: 'How do I diagnose a Git lock safely?',
        paragraphs: [
          'Inspect the affected checkout with git status and git worktree list. Confirm that no task, editor, or Git process is still using it before changing lock files. A linked worktree’s .git may be a file, not a directory.',
          'Use git rev-parse --git-path index.lock from that checkout to locate its index lock. Remove only a lock you have confirmed is stale. Worktree locks can be intentional; do not bulk-delete locks or force-remove a checkout to clear an error.',
        ],
        codeBox: {
          title: 'Locate the affected lock',
          code: 'git status --short\ngit worktree list\ngit rev-parse --git-path index.lock',
        },
      },
      {
        id: 'remove-stale-index-lock',
        question: 'How do I remove a stale index.lock file?',
        paragraphs: [
          'First check that no Git process is still running. If one is, let it finish or close the tool that started it; the lock is doing its job. When nothing is running, delete that one file from the affected checkout and retry the command that was blocked.',
          'Asking Git for the path matters in a linked worktree, where the lock sits under the main repository’s .git/worktrees folder, not in the worktree’s own directory. On Windows, use the PowerShell steps below.',
        ],
        codeBox: {
          title: 'Check for a running Git, then remove only this lock',
          code: '# macOS and Linux\npgrep -fl git\nrm "$(git rev-parse --git-path index.lock)"',
        },
        callout: {
          kind: 'important',
          text: 'Remove a lock only when no Git process is running in that repository. Deleting the lock under a live commit, rebase or checkout can corrupt the index.',
        },
      },
      {
        id: 'windows-powershell',
        question: 'How do I force-remove a stale index.lock in Windows PowerShell?',
        paragraphs: [
          'First confirm that no Git process is running. Get-Process git lists every running git.exe; when it prints nothing, no Git command holds the lock. If something is listed, let it finish or close the editor or tool that started it, then check again.',
          'Then delete that one file with Remove-Item -Force, run from the top of the repository. In the main checkout the lock is .git\\index.lock. A linked worktree keeps its lock in the main repository at .git\\worktrees\\<name>\\index.lock, where <name> is the worktree’s folder under .git\\worktrees. Inside the worktree, git rev-parse --git-path index.lock prints the exact path.',
          '-Force lets PowerShell delete the file when it is hidden or read-only. It cannot delete a file another program has open: "being used by another process" or "access denied" means an editor’s Git integration, a file indexer or antivirus still holds it. Close that program and try again.',
          'A locked worktree is a different lock. If git worktree list shows the checkout as locked, release it with git worktree unlock and its path. If the worktree folder itself was deleted, git worktree prune clears the leftover registration. Prune does not remove an index.lock, and it skips locked worktrees.',
        ],
        codeBox: {
          title: 'Windows PowerShell: confirm, then remove only this lock',
          code: '# 1. Should print nothing\nGet-Process git -ErrorAction SilentlyContinue\n\n# 2. Main checkout\nRemove-Item -Force .git\\index.lock\n\n# Or a linked worktree, from the main repository\nRemove-Item -Force .git\\worktrees\\<name>\\index.lock\n\n# Or let Git print the path from inside the checkout\nRemove-Item -Force (git rev-parse --git-path index.lock)\n\n# Worktree registrations: unlock one, or prune deleted folders\ngit worktree unlock ..\\search-keyboard\ngit worktree prune --dry-run --verbose\ngit worktree prune',
        },
      },
      {
        id: 'locked-worktree',
        question: 'How do I unlock a locked worktree?',
        paragraphs: [
          'A locked worktree is a separate case with its own command. git worktree lock marks a checkout so Git will not prune, move or delete it, which is useful for a worktree on a removable or network drive. git worktree list --porcelain shows "locked" and the reason, if one was given.',
          'Run git worktree unlock with the worktree’s path to release it. Unlock only a worktree you no longer need protected. Removing a locked worktree with git worktree remove needs --force twice, which is a strong hint to check its contents first.',
        ],
        codeBox: {
          title: 'Inspect and release a worktree lock',
          code: 'git worktree list --porcelain\ngit worktree unlock ../search-keyboard',
        },
      },
      {
        id: 'preventing-locks',
        question: 'How can I reduce file contention?',
        paragraphs: [
          'Avoid overlapping Git operations in the same checkout. Close tools holding the affected files after saving work, then retry. Keep independent tasks in separate worktrees and investigate recurring errors before changing system settings.',
        ],
        links: [
          {
            label: 'Run coding agents in parallel without checkout collisions',
            href: '/parallel-coding-agents/',
          },
        ],
      },
      {
        id: 'after-unlock',
        question: 'What should I check after resolving the lock?',
        paragraphs: [
          'Only remove the exact lock after confirming its owning operation has ended. Do not use a recursive "delete all lockfiles" command. If ownership is uncertain, leave it in place while you investigate.',
        ],
        steps: [
          'Run git status in the affected checkout and inspect remaining changes. Retry the single operation that was blocked.',
          'If the lock returns, identify what is writing to that checkout: an agent, editor, Git command, or another tool. Repeated deletion hides the underlying conflict.',
          'If the problem is a missing worktree folder, inspect git worktree list --porcelain and the registration’s lock reason. Use Project → Worktrees to review eligible cleanup; pruning is not a remedy for an active index lock.',
        ],
        links: [
          {
            label: 'Review worktree cleanup safeguards',
            href: '/knowledge/git-worktrees/',
          },
          {
            label: 'Review AI-generated code before merging',
            href: '/blog/review-ai-generated-code-checklist/',
          },
          {
            label: 'Prepare a support report if the error persists',
            href: '/knowledge/troubleshooting-and-diagnostics/',
          },
        ],
      },
    ],
  },
  {
    slug: 'connecting-custom-mcp-servers',
    category: 'mcp',
    title: 'Find and connect MCP tools',
    shortTitle: 'Connect MCP tools',
    description:
      'Add local commands or remote HTTP endpoints, choose the project and agent, and verify a real tool request.',
    readingTime: '2 min read',
    updated: '2026-11-20',
    sections: [
      {
        id: 'mcp-overview',
        question: 'How do I connect project tools?',
        paragraphs: [
          'Open Agents → Tools and choose Add tools for a curated collection of publisher-maintained tools. Review what a service does and its setup guide, then choose Configure. Search or choose All servers to browse the wider AllMCPs directory. Use Add custom connection for your own endpoint or local command.',
        ],
      },
      {
        id: 'stdio-setup',
        question: 'How do I add a local stdio server?',
        paragraphs: [
          'Choose Local command in the connection form. Use the executable and arguments from the server’s own documentation; installing a package does not tell Jackalope which resources it should expose.',
        ],
        steps: [
          'Give the connection a recognizable Name. Choose this project or all projects and the eligible agents. A unique identifier is generated; you can change it in Advanced settings.',
          'Put only the executable in Command. Add each command-line argument separately under Arguments; do not paste a whole shell command into Command.',
          'Configure required environment values under Advanced settings. Check that the executable is discoverable under the same user account as Jackalope.',
          'Choose Save and check. This starts the local process and may download its package. A failed check keeps your settings so you can edit or retry. Then try a small task that requests a specific, read-only action.',
        ],
        callout: {
          kind: 'note',
          text: 'A server process can start successfully without exposing the tool you need. Confirm the requested tool returns the expected data before giving it a larger task.',
        },
      },
      {
        id: 'sse-setup',
        question: 'How do I add a remote connection?',
        paragraphs: [
          'Choose Remote URL and use the server’s documented HTTP MCP endpoint. A product homepage, dashboard URL, or ordinary REST endpoint is not necessarily an MCP endpoint. Configure the authentication and client options the server documents.',
          'Codex direct delivery supports HTTP; Claude Code supports HTTP and legacy SSE. On-demand discovery supports HTTP and stdio, not SSE. The form retains Legacy SSE for existing SSE connections; new connections use Local command or Remote URL.',
          'For a token, choose Bearer token / API key and use the masked field. Other headers and client options are under Advanced settings. Save and check tests configured credentials. OAuth services instead offer Sign in through Codex or Claude: save, then finish sign-in in each selected agent account. Saving does not verify sign-in, and the connection check cannot verify an agent-owned OAuth session.',
        ],
      },
      {
        id: 'enforcing-tool-gating',
        question: 'How do I choose tools for a task?',
        paragraphs: [
          'Review project and all-project connections under Customize task → Tools. Project overrides take precedence over all-project connections with the same identifier. Existing saved task restrictions still apply to project connections. Check CLI-global configuration separately. A connection selection is not a guarantee that the agent has no other tools or local permissions.',
        ],
      },
      {
        id: 'verify-connection',
        question: 'How do I tell whether the task can use the connection?',
        paragraphs: [
          'Ask for one known record or a read-only list from the connected service. Specify the connection name and expected kind of result, then inspect the task’s tool result. An agent saying it has access is not a connection test.',
        ],
        bullets: [
          '"Command not found": verify the local executable and its arguments.',
          'Authentication failure: check the server credential or the bound CLI account, including its permissions.',
          'Connection probes successfully but no tool appears: review project scope, task selection, agent eligibility, and transport support.',
          'Tool returns the wrong data: check the server’s account, workspace, resource scope, and request arguments.',
        ],
        links: [
          {
            label: 'Check agent transport support',
            href: '/knowledge/mcp-and-browser-automation/',
          },
          {
            label: 'Repair local command discovery',
            href: '/knowledge/fixing-cli-path-on-windows/',
          },
        ],
      },
    ],
  },
  {
    slug: 'recurring-schedules-and-automation',
    category: 'workflows',
    title: 'Set up a recurring task',
    shortTitle: 'Recurring tasks',
    description:
      'Create a repeatable check, choose a timezone and missed-run policy, and inspect each scheduled result.',
    readingTime: '3 min read',
    updated: '2026-11-20',
    sections: [
      {
        id: 'why-schedules',
        question: 'Why run coding agent tasks on recurring schedules?',
        paragraphs: [
          'Some work is worth running on a schedule instead of waiting for someone to ask, such as daily dependency vulnerability checks, nightly test suite refactors, documentation drift scans or codebase health reports.',
          'Jackalope keeps recurring work with its project, instructions, account, and execution target. Each agent run has its own result and review history. Choose the checks in your instructions and inspect their evidence when the task returns.',
        ],
      },
      {
        id: 'first-schedule',
        question: 'Try it: a weekday documentation check',
        paragraphs: [
          'Start with a report-only task so you can inspect its output before giving recurring work permission to edit. In Bots → Schedules, choose New schedule for the intended project.',
        ],
        steps: [
          'Choose the agent/account and execution target. Write a narrow brief that identifies the files to inspect and the expected report.',
          'Select Weekdays, a local time, and the schedule timezone. Check the missed-run policy and choose skip or a single catch-up deliberately.',
          'Save the schedule paused and review its configuration. Enable automatic runs when you are ready, with Jackalope open and the computer awake.',
          'After a run, inspect its outcome and evidence. Pause the schedule before changing a brief that repeatedly fails or produces noise.',
        ],
        codeBox: {
          title: 'Example recurring brief',
          code: 'Compare README setup instructions with package scripts and the documented development workflow.\nReport outdated commands with file references and a suggested correction.\nDo not edit, commit, push, install dependencies, or contact external services.\nIf nothing changed, say which files and scripts you checked.',
        },
      },
      {
        id: 'cadence-options',
        question: 'Which schedule timings are available?',
        paragraphs: [
          'Choose Every day, Weekdays, Every week, Every few hours, or Custom cron. Hourly presets support 1, 2, 3, 4, 6, 8, and 12 hours at a selected minute. They align to clock hours in the schedule timezone rather than counting from the last run.',
          'Custom cron uses five fields: minute, hour, day, month, weekday. For example, 0 */6 * * * checks at 00:00, 06:00, 12:00, and 18:00 in the selected timezone. Daylight-saving changes follow the scheduler’s timezone behavior.',
        ],
      },
      {
        id: 'safe-execution',
        question: 'When can a schedule run?',
        paragraphs: [
          'Jackalope must be open, including in the tray, and the computer awake. New schedules start paused. Choose whether a missed occurrence is skipped or caught up once; interrupted dispatch is not silently replayed.',
          'Scheduled agent tasks use the existing account, workspace, capacity, and overlap checks. Checks and successful outcomes depend on the task; scheduling alone does not verify the code or merge changes.',
          'For lighter monitoring, choose to notify about committed local branch/path changes or run an agent only after a change. Baseline and unchanged checks make no model calls and do not fetch from remotes.',
        ],
      },
      {
        id: 'missed-run',
        question: 'Why did my scheduled check not produce an agent result?',
        paragraphs: [
          'Check that the schedule is enabled, the app was open, and the computer was awake at the due time in the selected timezone. Then inspect the saved outcome for eligibility, capacity, or overlap failures.',
          'A local change monitor can legitimately produce no agent result when the watched committed branch/path is unchanged. It does not fetch remote branches or treat an uncommitted edit as a new remote change. Choose an always-run agent task when you need an inspection regardless of changes.',
        ],
        links: [
          {
            label: 'Check account capacity and eligibility',
            href: '/knowledge/task-routing-and-quotas/',
          },
          {
            label: 'Investigate a failed run',
            href: '/knowledge/troubleshooting-and-diagnostics/',
          },
        ],
      },
    ],
  },
  {
    slug: 'task-composer-and-effort-levels',
    category: 'workflows',
    title: 'Write, run, and review your first task',
    shortTitle: 'Your first task',
    description:
      'Describe outcomes, match project guidance, choose effort, and review changes with their saved evidence.',
    readingTime: '2 min read',
    updated: '2026-12-23',
    sections: [
      {
        id: 'first-task',
        question: 'Try it: improve one empty state',
        paragraphs: [
          'Work opens with a composer. Send a message to start a conversation, or use Options for a structured brief with effort, agent, and tool choices. For a first task, describe the starting state, desired result, constraints, and how the agent should check it. Replace the example page and commands with ones that exist in your project.',
          'Project setup takes three steps: your repository, your agents, and an optional first task. Routing, Git behavior and colors start from defaults you can change in Project settings. Preparation, check, and preview commands are detected in the background without replacing your saved choices. Review or edit them in Project settings → Commands before starting work; setup does not run commands or enable automatic checks.',
          'Select Sharpen, the sparkle button under the message box, to rewrite your draft into a deeper version of the same task: what an expert would also check, the raw material to start from, the methods to use and an outside check that proves the result. Choices that are yours stay open. It uses one agent call, never sends, and Undo sharpen brings back your draft until you edit it. In the terminal, /sharpen <draft> does the same.',
          'The composer offers optional starters for GitHub issues, PR feedback, failing CI and dependency updates. GitHub evidence is read through your installed, signed-in CLI. The prepared request stays editable; it does not publish, reply or resolve threads.',
        ],
        codeBox: {
          title: 'Example task brief',
          code: 'On the saved-items page, show a helpful empty state when the list has no items.\nExplain what belongs here and include a link to the existing browse page.\nUse the shared controls and theme tokens. Preserve loading and error states.\nCheck the empty and populated states, keyboard focus, and a narrow layout.\nReport changed files, checks actually run, and any remaining uncertainty.',
        },
        steps: [
          'Choose the project and confirm the target branch or workspace. Choose Work in a copy when other work is in progress.',
          'Pick an effort level and review Customize task for agent, account, context, and tools. Include a reachable preview URL when you expect browser checks.',
          'Start the task and check Understood as, the agent’s own short restatement of the goal and the smallest change it plans (short, fully specified requests skip it). If it misread the request, stop or send a correction early. Respond if it asks for missing information. Read the result and actual checks, then merge into the target branch and remove the workspace.',
        ],
      },
      {
        id: 'effort-tiers',
        question: 'What do Quick, Balanced, and Thorough change?',
        paragraphs: [
          'Effort adds guidance to the task: Quick requests a focused change and targeted checks; Balanced asks for a brief plan and verification of affected flows; Thorough asks for deeper investigation, broader checks, and a separate review pass.',
          'These are instructions, not hard token budgets, guaranteed response times, or automatic grants of tools and subagents. Provider and task settings still determine model access and execution.',
        ],
      },
      {
        id: 'decision-log',
        question: 'How do I see why the agent made its choices?',
        paragraphs: [
          'On long or multi-step work, agents keep a Decision log: real forks, pivots, reverts, blockers and finished steps, each with why, evidence and the result. Find it at the top of a task’s Activity tab, or under the reply in a bot conversation. Each retry or continuation starts a new group, and a corrected entry stays visible and is marked Superseded.',
          'When the attempt ends, Jackalope checks each evidence pointer on your computer, such as a file and line, a commit or a recorded check, without using any model. Pointers it cannot find are marked Not found. A found pointer is still the agent’s claim, so review the change itself before merging.',
        ],
      },
      {
        id: 'task-speed',
        question: 'Can I speed up tasks without reducing model effort?',
        paragraphs: [
          "Choose Codex speed in the composer's Options. Provider setting keeps the existing CLI choice. Standard and Fast request an explicit processing tier for Codex workers. Fast can use more credits and requires a supported model and account; it does not change model effort. Other agents keep their own settings.",
          'The choice follows planned assignments, retries and continuations. Task details record the requested tier and offer Execution timing for measured setup, context and check stages. Some stages overlap, and older records may have no measurements. Provider acceptance and actual speed gains require observation.',
          'Jackalope supplies relevant repository context and completed setup facts, reuses matching saved checks and schedules independent work through workspace safeguards. Required verification and review still apply.',
        ],
      },
      {
        id: 'review-feedback',
        question: 'How do I discuss specific changes or start from an issue?',
        paragraphs: [
          'In Review, use the line gutter or Add comment to attach feedback to a file and line. Add the unresolved comments to one follow-up, then review and send it. Earlier-patch comments retain their original location and ask the agent to recheck it. Show conversation keeps the result alongside Review or Preview; smaller windows stack the panes.',
          'Open Start from an issue on Project, or Browse issues and pull requests in task workflows. GitHub uses your signed-in GitHub CLI, GitLab your signed-in GitLab CLI (glab), and Bitbucket Cloud the API token you connect in Settings → Connected work. Connect Linear or Jira Cloud there too. Choose an issue to prepare an editable task draft; Linked work opens its source later. Browsing does not update the issue or publish code.',
        ],
      },
      {
        id: 'remote-access',
        question: 'How do I continue from another computer or my phone?',
        paragraphs: [
          'On the machine that runs your work, open Settings → Devices → Let devices use this one, choose the projects to share, turn on remote access and save. Keep Jackalope running. Selected projects share task content and allow paired devices to start isolated tasks, answer questions and send follow-ups using the host’s saved settings.',
          'For another desktop, open Settings → Devices → Use other computers and choose Connect a host. Use an SSH alias that already signs in with a verified host key, or an HTTPS address. Create a pairing code on the host and paste it on the connecting desktop.',
          "For a phone, set up private HTTPS with Tailscale after signing both devices into Tailscale, or enter your existing HTTPS proxy address under Connection settings. Create a pairing link, open it on the phone and name the device. Links work once and expire after five minutes. Revoke devices from the host's Devices page.",
          'Work continues on the host when you disconnect. Refresh status before retrying an interrupted action. Reconnecting reuses saved send identifiers to avoid duplicate messages. Host restart retains normal paused/recovery behavior. Phone and multi-device installed acceptance remain in progress; native mobile applications and managed hosting are not included.',
        ],
      },
      {
        id: 'try-result',
        question: 'How do I see the result and request a correction?',
        paragraphs: [
          'Open Preview after work stops. Jackalope detects a supported local preview command when none is saved. Review the command and choose Start preview. Jackalope remembers the command and can choose an available port. A responding server means the preview is reachable; inspect the behavior and project checks before accepting the work.',
          'Use Select in preview to open the task-owned preview browser. Interact or sign in there, select an element, describe the change and add your selections to a follow-up. It captures that browser’s current state, with a cropped screenshot and HTML/style context. Selection notes survive view changes. The embedded page has separate browser state. A fresh page snapshot remains available in a disclosure.',
          'A preview holds its workspace while running. Stop preview and continue saves its logs and resumes work with your follow-up. Running tasks offer Queue follow-up and Stop & send. Queued instructions stay in order, continue in the same workspace and account, and pause after failures or restart. Run or cancel queued follow-ups before merging. Chat also lets you queue messages or explicitly stop current work and send.',
          'On Chat’s start page, pick up work waiting across your projects. Session limits can pause later batches after a batch count or an estimated dollar threshold. A running batch can exceed the threshold, and missing cost reports pause further work when a cost limit is set. This is not a provider billing cap.',
        ],
        links: [
          { label: 'Queue messages and recover a chat', href: '/knowledge/chat-and-follow-ups/' },
        ],
      },
      {
        id: 'delivery-state',
        question: 'Are my changes published after a local merge?',
        paragraphs: [
          'A local merge integrates changes into your target branch. It does not push, publish or deploy them. Delivery can inspect the local branch and read the PR and its checks: through your signed-in GitHub CLI, through the GitLab CLI (glab) for a merge request and its pipeline, or with your Bitbucket API token. A PR with a different head does not verify your current local result.',
          'Prepare a PR, CI verification or deployment to create an editable handoff with the result and recorded checks. Review the draft before starting it. The handoff asks for concrete destinations and effects before any publishing action. Deployment stays unverified until behavior is checked in the intended environment.',
        ],
      },
      {
        id: 'prompt-refinement',
        question: 'How do I give a task the right instructions?',
        paragraphs: [
          'Choose the project, describe the outcome, and open Customize task when you need more control. New tasks match guidelines to the prompt and inherit project defaults. Review or override the selection; saved manual choices stay explicit until reset.',
          'Keep expected outcomes specific. Project lessons, reusable workflows, and selected tools can supplement the brief, and task history records the context supplied at launch.',
        ],
      },
      {
        id: 'pierre-diffs',
        question: 'What should I inspect before integrating a result?',
        paragraphs: [
          'Open the result and review changes file by file in the unified or side-by-side diff. Compare the patch with your requested outcome, including accidental changes outside the scope.',
          'Read the saved command output and checks. Confirm they ran in the intended checkout and exercised the changed behavior. A successful build does not establish that a browser flow or native application worked.',
          'Review shows readiness and merging, checks and the changed files on one page. Track files with optional review markers, then use Approve work to accept the outcome for the displayed snapshot. Preparing and applying the merge remains a separate step; inspect the combined result and required checks first.',
          'Chat uses the same guarded merge path for its latest batch. Pause dispatch and run or cancel queued messages before preparing the merge. After integration, continue in a new chat to work from the updated target branch.',
          'Changes since my last review compares the current files with a review position you explicitly saved. Marking them seen does not accept changes or replace checks. You can optionally rate usefulness and report review minutes; Usage summarizes these locally and offers an aggregate report to copy.',
        ],
        links: [
          {
            label: 'Review, approval, and blocked-merge recovery',
            href: '/knowledge/review-and-merge/',
          },
          {
            label: 'Understand Review & merge',
            href: '/knowledge/git-worktrees/',
          },
        ],
      },
    ],
  },
  {
    slug: 'theme-editor-and-atmosphere',
    category: 'themes',
    title: 'Make Jackalope feel like your workspace',
    shortTitle: 'Appearance & themes',
    description:
      'Preview colors, appearance, and atmosphere, keep a comfortable theme, and understand companion activity.',
    readingTime: '2 min read',
    updated: '2026-11-20',
    sections: [
      {
        id: 'try-a-theme',
        question: 'Try it: build a comfortable reading theme',
        paragraphs: [
          'Open the appearance picker and start with the mode you use most often. Make one change at a time so you can judge its effect on real content.',
        ],
        steps: [
          'Choose light, dark, or automatic appearance and an accent you can recognize in links and selected controls.',
          'Start with Single harmony and low atmosphere. Preview Duo or Trio if you want more color, then check a dense task list and a code diff.',
          'Adjust atmosphere while checking text, borders, selected states, and keyboard focus. Keep theme saves the preview; cancel restores the previous choice.',
          'If motion distracts you, use the companion animation preference and your operating system’s reduced-motion setting. Activity and notices remain available.',
        ],
        callout: {
          kind: 'tip',
          text: 'You can ask the helper to propose a theme in plain language. Review its preview in the same way before keeping it.',
        },
        links: [
          {
            label: 'Ask the helper for an appearance change',
            href: '/knowledge/ask-jackalope/#try-a-question',
          },
        ],
      },
      {
        id: 'harmonies',
        question: 'What are Single, Duo, and Trio color harmonies?',
        paragraphs: [
          'Single uses one accent hue, Duo adds its complementary hue, and Trio uses hues 120 degrees apart. Shared theme tokens derive readable surfaces, text, and control colors from the palette.',
          'Preview colors and light, dark, or automatic appearance before keeping the theme. Cancel restores the saved choice. Reduced-motion preferences keep the interface usable without animation.',
        ],
      },
      {
        id: 'atmosphere-slider',
        question: 'What does the Atmosphere slider change?',
        paragraphs: [
          'Atmosphere controls the color saturation and visual depth of background surfaces, sidebars, and elevation layers. At low atmosphere (8–12), the interface stays quiet and neutral. At higher atmosphere (up to 64), your accent color tints cards, elevated surfaces and window glass.',
        ],
      },
      {
        id: 'mascot-moods',
        question: 'What do the companion’s moods mean?',
        paragraphs: [
          'The companion has idle, thinking, working, success, and sleeping moods. Reactions follow activity and interactions; a celebration is not proof that checks passed or code was merged.',
          'Read task results and saved evidence for the actual outcome. Reduced motion keeps a static expression, and notices remain available when work needs attention.',
        ],
      },
    ],
  },
];
