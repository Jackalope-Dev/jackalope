export const roadmapHeadline = 'A little further. A lot more possible.';
export const roadmapLede =
  "Explore what's implemented, what we're validating, and what we're considering next. Plans may change as we learn from contributors and people using Jackalope.";

export const roadmapStages = [
  {
    id: 'built',
    label: 'Built',
    caption: 'The foundation',
    status: 'Implemented · Available now',
    title: 'Your work, together.',
    description:
      'One place for your projects, agents, and everything between an idea and a reviewed result. Jackalope is out for Windows, macOS and Linux, with free signup. Installed validation of newer features continues.',
    next: 'Next, make that foundation ready for everyday work.',
    link: { label: 'Explore agent compatibility', href: '/agents/' },
    items: [
      {
        title: 'A workspace that fits how you work.',
        summary: 'A unified Work page, workspace status, split terminals and desktop preferences.',
        detail:
          'Keep conversations, tasks and plans in Work, with recent work, favorites, pins and folders in the sidebar, an Inbox as your home, showing what needs you with questions you can answer right on their cards, everything running and how each project is doing, a Library of screenshots and files your work made, and workspace, activity and quota information along the bottom. Switch or create branches from the status bar. Review, preview and terminals open beside the conversation, the work list switches between a list and a board, and the sidebar folds away when you want one thing on screen. Send one prompt to several agents and compare their results side by side, attach images and files to a request, and open or attach project files from command search. Type / for commands and @ for files, pick the effort for each message, and ask a quick side question with /btw without interrupting the work. Edit from an earlier turn to rewind both the files and the agent conversation, with Undo. Work rows show elapsed time, changed lines and unread results, shortcuts switch between recently opened work and jump to the next thing that needs you, and Changes shows recent commit history. Claude Code and Codex conversations you had in a terminal appear under their project, setup finds the repositories you already work in, you can import your past conversations by project, and you can continue one in Jackalope where it ran. Configure zoom, editor and shell preferences, rebind any shortcut, reuse saved prompts and commands, and optionally retain stopped terminal output. Talk instead of typing with a speech model that runs on your computer. A .worktreeinclude file, commands that run when a worktree is created, optional cleanup of finished worktrees and worktree size inspection support isolated work. Open a shell in the task workspace, hand its files to an installed editor, or pop out a result, review, preview or terminal. Group chat messages into reversible topics and prepare source-linked task drafts. Saved feedback returns to the task before sending. Incremental session updates and optional local timing exports support performance investigation. Installed acceptance and comparisons of real workflow efficiency remain in progress.',
      },
      {
        title: 'Feedback where the work happens.',
        summary: 'Line comments, visual selections, and issues that become task drafts.',
        detail:
          'Comment on changed lines and collect feedback into one follow-up. Keep the conversation beside Review or Preview. Select an element in a persistent preview browser to capture its current state, screenshot and style context. Browse GitHub, Linear and Jira issues, then review the task draft before starting. These workflows use the existing workspace controls and remain subject to installed acceptance.',
      },
      {
        title: 'Start with or without an account.',
        summary: 'Use the app right away; a free account adds sync.',
        detail:
          'The app runs without an account. Signup is open to everyone: sign up with your email and confirm it to create a free account, then connect the desktop by comparing a code to sync settings, lessons and skills. Optional bot protection guards signup. Connections survive restarts, and the download page lists builds for Windows, macOS and Linux. Installed acceptance remains in progress.',
      },
      {
        title: 'From request to a result you can inspect.',
        summary: 'Shared work discovery, local previews, and a clear delivery handoff.',
        detail:
          "Work combines conversations and the shared work list with explicit project scope, remembered views, and command search. Each row shows the assigned agent, live or next-action status, and the next useful step. Isolated results keep review, merge into the target branch, and workspace cleanup together: Review and merge opens with the merge already prepared, and merging counts as your approval. Each project can instead work on a new branch, the current branch, or ask each time. Routine agent requests are approved automatically and listed in activity, while risky actions such as deletes, force pushes, deploys and credential access still ask. Project overview helps you resume unfinished work. Short task titles keep full instructions in Details. Results lead with output, and review keeps readiness, checks, evidence and the diff on one page, with the reply box still under it. Compact follow-up and visible action buttons keep the next step clear. Queue a follow-up or explicitly stop current work and send; saved queues pause after failures and restart. Local previews remember setup and can capture fresh browser evidence for corrections. Delivery reads local Git and optional GitHub, GitLab or Bitbucket pull request and CI state, then prepares editable handoff drafts. A pull request a task opens is followed afterwards: the work list shows whether it is waiting on checks or review, needs a fix, or is ready to merge, and one click drafts the fix for the task's own agent. Publishing and deployment remain explicit steps. Installed acceptance and usability validation are still in progress.",
      },
      {
        title: 'Keep the ideas coming.',
        summary: 'A running conversation with a compact window you can pin.',
        detail:
          'Open Work and send a message to start. Sessions keep your messages in one isolated workspace. Pause work, review the changes, run checks, and explicitly merge the latest result into your target branch. Queued messages must run or be canceled first. Saved integration receipts prevent work from restarting in the old workspace; continue in a new chat with the result attached. Pop out and pin conversations, preserve drafts, and pause later batches at optional batch or estimated-cost thresholds. Those thresholds are not billing caps. Installed-provider and window validation remain in progress.',
      },
      {
        title: 'A clearer path through daily work.',
        summary: 'Faster project setup, review checkpoints, and reusable task starters.',
        detail:
          'Project setup asks for your repository, its agents, and an optional first task, and offers an API key when no agent is installed. On first run, the task you type starts as soon as setup ends. Routing, Git behavior and colors start from defaults you can change later. Setup detects project commands automatically and preserves your saved choices. The Work sidebar surfaces work waiting for you, and results remember the section you were reading. Track reviewed files, approve outcomes, and prepare a review request for another agent from the diff toolbar. Compare changes since your last review, inspect why lessons were included, and prepare editable issue, PR-feedback, CI-repair, or dependency-update requests. GitHub imports are read-only. Optional usefulness ratings and review minutes stay local to each task. Installed testing and observed daily-use trials remain open.',
      },
      {
        title: 'Your agents. One workspace.',
        summary: 'Projects, accounts, and context that stay with the task.',
        detail:
          'Codex, Claude Code, Grok Build, OpenCode, Kimi Code, Antigravity, and Gemini CLI adapters are implemented, with provider-specific limits. The Agents page is a setup checklist: each agent shows one status and the one step that fixes it, installs and updates run inside the app, and you can see what each agent gets in Jackalope. Gemini CLI receives the Jackalope tools directly, and Grok and Antigravity accept the effort level you choose. Kimi supports routing, structured questions, task tokens, and membership quota. Kimi and OpenCode accept direct project tools. Connect DeepSeek, OpenRouter and other supported API providers directly in Jackalope with protected keys and discovered models. A local OpenAI-compatible server on this computer can be saved after its model list is read, and an ACP CLI can be added by path. A schedule webhook on this computer shows its token once and skips a call while an earlier run is still active. Jackalope can prepare a private OpenCode runner on first connection, so a separate OpenCode installation or account is not required. That runner also serves configured helpers and local models. Account model preferences, integrity checks, repair and cleanup of idle runner versions are implemented; platform installation checks remain open. Grok models and Antigravity subscription quota are detected through their CLIs. Antigravity remains a worker. Antigravity named profiles use Gemini API keys with separate billing; its subscription login is shared. Named accounts, project preferences, saved ideas, and persistent task history keep work organized. Archive old tasks individually or in bulk, then undo or restore them while keeping results and workspaces. App-wide usage charts connect task, project, and agent spending to saved outcomes, with routing overhead and missing reports visible. Project decision preferences can use local rules, an agent, or Jev with a securely stored TypeSafe key. Jev fallback uses local rules by default, with an optional agent attempt that uses agent capacity. Optional Jev discovery ranks bounded tool descriptions, and local field selection can keep large tool results concise. A public benchmark methodology separates measured fixture results from unproven general savings. Queries over captured results, reusable source context, agent-callable Jev questions with direct evidence reads, and shadow Jev decisions have separate evaluation controls. End-to-end cost and quality improvements remain to be demonstrated. Installed-agent acceptance is still in progress.',
      },
      {
        title: 'A local way to get started.',
        summary: 'Optional models, clear download choices, and guided setup.',
        detail:
          "Local setup guides you through your computer's requirements, OpenCode and Ollama installation, and an optional model download. A file edit and session check must pass before connection. Jackalope bundles no model weights. Help retrieves relevant documentation locally, while routing keeps every eligible model in consideration. Real-model quality, token savings, and installed setup still need validation.",
      },
      {
        title: 'One request, a reviewed approach.',
        summary: 'Project decision preferences guide task assessment and planning.',
        detail:
          'Substantial requests split into parallel subtasks automatically, or you can review the plan first, then follow Plan, Work, Check and Review in one task. Jackalope combines completed assignments, resolves overlapping changes in isolated workspaces and can repair failed checks within a bounded allowance. Review the complete result, preview and checks before applying changes. Local fast paths and reused assessments avoid extra model calls; usage includes planning and repair work. Codex speed controls, workspace context freshness, dependency scheduling and check capacity help reduce repeated work. Task timings show waits and execution. Plan mode reads the code first, asks a few targeted questions and drafts one plan with its assumptions, tasks and acceptance criteria for you to approve, edit or save to the repository, or you can write the plan yourself. Approved plans run as one agent, planned subtasks or a swarm and end with a review against the plan. A swarm, in beta, keeps running rounds until an orchestrator finds every acceptance criterion met. You can let agents decide routine questions, checked rounds and small in-scope changes for you; sign-ins, payment, secrets and changes of direction still come to you, and every agent decision shows its reason and can be overridden. Installed-provider testing and comparisons including review and corrections remain in progress.',
      },
      {
        title: 'Room to work in parallel.',
        summary: 'Useful delegation, separate worktrees, and shared context.',
        detail:
          "Lead agents decide when available subagent tools can help and remain responsible for the combined result. Repository-aware plans preserve the full request. Parallel queues prioritize dependencies and share capacity across projects. Optional verified snapshots let dependent tasks continue before final review, with structured progress reports and recorded execution timings. Saved ownership handoffs, interface agreements, and changed-file reviews help agents coordinate across worktrees and block unresolved work before integration. Projects can opt into agent conflict resolution and verified local merging, with source worktrees retained. Installed acceptance and repeated quality evaluations remain in progress. Tasks save checkpoints with project-level commit attribution. Review the patch and message, then merge as one commit, or as smaller ordered commits an agent proposes and you approve, and clean up finished worktrees and branches. Worktrees separate changes; they do not sandbox an agent's access to your computer.",
      },
      {
        title: 'Tools that travel with the work.',
        summary:
          'In-app help, MCP connections, plugins, skills, browser sessions, and recurring tasks.',
        detail:
          'Install Claude Code plugins from Claude Code marketplaces as they are: a consent sheet lists every command a plugin can run before you install it, Claude Code gets the plugin for each session, and other agents get its skills and tool connections. Jackalope keeps its own open plugin directory in its repository, with ready-made plugins for review, testing, security and documentation, and a folder on your computer can be a marketplace too. Testing against real marketplaces is in progress. Browser and computer-use tools tell agents what each action changed, run several steps in one call, and wait for you to allow any click that pays, sends or deletes. Ask Jackalope connects your default agent to official help and reviewed changes to appearance, preferences, and tasks. External agents can use the same tools through an opt-in local MCP connection. Automatic project lessons learn from explicit preferences, resolved review feedback with matching checks, and repository patterns, with editable sources in Project context. Background learning works with every agent: it saves your stated preferences, corrections and passing checks while work runs, keeps new lessons on probation until tasks use them, archives unused ones, folds duplicates, and records why each lesson changed. Optional per-project extensions can ask your default agent to reflect too, write active lessons into AGENTS.md and a Claude Code skill, and sync learned lessons through your account. The Skills page shows the personal and project skills your agents use, and Skill Sync keeps the ones you choose the same on each of your computers without committing them; when a skill changed on two computers, you pick which copy to keep. Testing across two installed computers is in progress. Usage & quota brings account limits, reported tokens, task breakdowns, and export together on one page. When an agent hits a usage limit, work shows when it resets and can resume then or move to another account. The MCP marketplace starts with curated publisher tools, guided setup and connection checks; service sign-in remains account-specific. Codebase maps, task-owned browsers, hourly recurring tasks, and capacity-aware routing keep work connected. Local change-only monitors check committed content without model calls by default. With a connected key, optional Jev assistance can select relevant context, assess result coverage, prioritize review, filter unrelated changes and match Automatic assignments. Repository and model evidence, routing goals and separate assessment usage are implemented; savings and quality need live calibration.',
      },
    ],
  },
  {
    id: 'now',
    label: 'In progress',
    caption: 'Ready for everyday work',
    status: 'Current focus · In development',
    title: 'Make it feel like home.',
    description:
      "The next step is confidence: from the first sign-in to coming back to unfinished work. Native sleep prevention, macOS menus and Dock badges, and pairing with an existing WSL Linux host need installed validation. We're making Jackalope dependable for real projects and everyday use.",
    next: 'A dependable local workspace comes before remote and team features.',
    link: { label: 'Follow the development changelog', href: '/changelog/' },
    items: [
      {
        title: 'Continue from another device.',
        summary:
          'Phone pairing and trusted hosts are in the app for testing; phone apps are not in the stores yet.',
        detail:
          'Pairing is in the desktop app today: Remote access shows a QR code or a short code, and a paired phone or computer can check tasks, answer questions, send follow-ups or review changes in the projects you share. Desktop hosts connect over SSH or HTTPS; phones use HTTPS with optional private Tailscale setup. Work stays on its host when a client disconnects. The phone companion is still in testing. Android and iOS apps that show work from all your paired computers in one list are in development and not in the App Store or Google Play. They show whole conversations with live activity, answer every kind of question, review changes file by file, merge or open a pull request after you confirm, retry work, choose the agent and model, attach photos, show how much each result changed and usage limits for each computer, and let you undo a one-tap answer; these screens have not been tested on real devices yet. Notifications when work needs you are not built yet. Native multi-device and platform acceptance remain in progress; this is not a released hosting service.',
      },
      {
        title: 'Pair a phone without network setup.',
        summary: 'A private relay so your phone reaches your computer anywhere, in development.',
        detail:
          "Today a phone reaches your computer over an HTTPS address or Tailscale, which takes setup. We're building a relay that connects the two without it. Everything between your phone and your computer is encrypted end to end with a key from the pairing code, so the relay can't read your work, and it is designed to carry notifications when work needs you. The desktop and phone apps can now pair and work through the relay in our own testing; the relay is not running yet, so no released build uses it, and notifications through it are not built. This is the first piece of Jackalope Cloud. We haven't announced a release date.",
      },
      {
        title: 'Build iOS apps, not just websites.',
        summary: 'Simulators, devices and TestFlight for iOS projects, in validation.',
        detail:
          "On a Mac, Jackalope finds Xcode even when xcode-select points at the Command Line Tools and suggests setup and checks for Xcode, XcodeGen, Tuist, CocoaPods and Swift package projects. Each iOS task gets its own Simulator, and agents can launch your app there, read the screen, tap, type and take screenshots for review while you watch. New task workspaces reuse resolved Swift packages and Pods, and parallel tasks that add files no longer conflict in the Xcode project file. Attach your own iPhone or iPad to a conversation to run a task's build on it, upload a finished task to TestFlight after you confirm the build, or pair a Mac you own so iOS work runs there. Installed-app, physical-device and TestFlight testing are in progress.",
      },
      {
        title: 'Your agents, from the terminal.',
        summary: 'A jackalope command that picks up where the app leaves off.',
        detail:
          'Run jackalope in the current directory to describe work, let Jackalope choose the agent, and watch progress in a terminal conversation. A Git repository keeps each conversation in its own worktree. A folder that is not a repository is edited directly, or becomes a repository after you confirm or pass --init. It shares sessions with the app and can start it in the background. Run shell commands inline, mention files, queue follow-ups while agents work, or send a single message from scripts with jackalope -p. Open it from the status bar, then move the conversation to your own terminal. Answer agent questions without leaving the terminal. See every open conversation on a board, peek at one and answer it, and jump to the next one that needs you. Rewind a conversation and undo it, find text, attach files or paste an image, write a long message in your own editor, and get a desktop notification when work finishes. jackalope doctor checks your setup and suggests a fix for each problem. Installed setup on each platform is still in progress.',
      },
      {
        title: 'Bots that work on their own.',
        summary: 'Saved agents that wake up, work together and bring you decisions.',
        detail:
          "Save a bot with a name, its own character and colour, standing instructions, an agent and model, the projects it works in and the connections it may use, or start from templates for review, research, testing, docs, security and more. The Bots page shows each project with the bots working in it. Message it to start or continue a conversation that stays on the Bots page; quick questions skip workspace setup. Bots remember notes and how recent conversations ended, can search their earlier conversations, follow edits to their instructions, and show when they are working or have replies you have not read. Bots can wake up on a schedule, when the project changes or when a connected app has new data, ask other bots for help, and bring you decisions, questions and sources to answer. They can also suggest new bots for you to create. Every wake-up and message between bots appears in their conversations. Connect apps such as GitHub, Slack and Gmail once through your own Composio project, and every agent can use them as tools. The Screen view shows the task browser's current page and any window you allowed an agent to control, and lets you stop either. Each project, and any bot, can keep its own agent browser that stays signed in: you sign in once in a separate window, agents ask before using each site, and your everyday browser is never touched. A bot can also have its own computer, a Linux desktop with a browser running in Docker on your machine, on a cloud machine you run, on your own Agent37 or Boat account, in a GitHub codespace, or as a Sprite on your own Fly.io Sprites organization that sleeps when idle. Connect as many of these accounts as you like, each with its prices shown; local machines, paired machines and codespaces can be watched or taken over. A project can run its Claude Code and Codex agents on such a computer while review and merging stay on your machine, and a swarm can spread its tasks across your machine and your computers, each going where it can run and there is room. Local sandboxes start when needed and stop when idle; hosted computers are planned. Choose an agent and model from a picker that lists every agent and why unavailable ones cannot run. Installed testing with real accounts is in progress.",
      },
      {
        title: 'Work you can trust at a glance.',
        summary: 'Evidence, challenges and catch-ups, in validation.',
        detail:
          'Review shows how strong the evidence is for each expected outcome, and Jackalope lowers claims it cannot back up with real files, command output or screenshots. Ask other agents to break a result and keep only the failures they reproduced, or have a different agent judge compared attempts and combine the best parts into the one you keep. Plan mode checks facts in your code instead of asking about them. Long work leaves a decision log, coming back shows what needs you and what finished while you were away, and Sharpen turns a draft into a deeper version of the same request. Lessons agents keep missing can become checks the repository enforces or rules that warn about or block matching commands and file changes as agents make them, and a feature map points review screenshots at the pages your change touched. Real-agent and installed-app testing are in progress.',
      },
      {
        title: 'Repositories built for agents.',
        summary: 'Cloudflare Artifacts projects, in beta.',
        detail:
          'Connect your own Cloudflare account to create a project backed by an Artifacts repository or move an existing repository there. Push branches and tags with short-lived tokens, and share a read-only review snapshot with a link that expires. Tasks still run in local worktrees. Live account testing and installed validation are in progress; a hosted option is not available yet.',
      },
      {
        title: 'A first run worth coming back to.',
        summary: 'Setup, agent sign-in, and a clear path to your first task.',
        detail:
          "We're validating project setup, account switching, helper actions, tool permissions, and real-agent task flows in the installed app. Clear retry and recovery paths should make it easy to pick up where you left off.",
      },
      {
        title: 'Ready for your everyday machine.',
        summary: 'Installation, updates, and recovery of saved work.',
        detail:
          "Jackalope runs on macOS, Windows, and Linux, with agent detection, browsers, secure account storage, task notifications, and process cleanup ready for native testing. Account connections and settings sync are enabled across platforms. Desktop control can use one window, one app such as your signed-in browser, or the whole desktop on Windows and macOS; Linux X11 and Ubuntu's GNOME 46 Wayland desktop support single windows, GNOME through an optional extension. KDE Plasma and other Wayland desktops with the standard remote desktop portal support one app or the whole desktop after you approve the system prompt. Beta and stable release automation uses Microsoft Store for Windows and direct downloads for Mac and Linux. In-app Store update controls are prepared for testing. Downloads are public for all three platforms, and anyone can sign up free. Device testing, signed installation and upgrades still need acceptance.",
      },
      {
        title: 'The small things that earn trust.',
        summary: 'Keyboard access, performance, and feedback from people using it.',
        detail:
          'Task updates, history loading, and rich rendering have local performance improvements. A reply that is streaming no longer redraws the sidebar or finished messages, and the app loads less code before its first screen. Concurrent account checks, focused codebase maps, scoped task guidance and reusable context help avoid repeated work. Ordinary tasks use concise instructions and final automatic saved checks, with local syntax caching. Connected tools can return selected data while keeping complete responses recoverable without repeating the remote call. OpenCode tasks compact recognized passing-test output while keeping diagnostics and full recovery files; fresh-profile setup and broader task benefits remain in validation. Local agents can use a separately checked title model, and local helpers can reuse short-lived servers. Further evaluation covers loading optional OpenCode tools only when requested and reusing source context across longer tasks. Matched tool and continuation comparisons retain correctness, complete-attempt usage, latency and missing measurements. Repository-derived repair fixtures, randomized review sets and an external repository benchmark adapter support testing. Comparisons preserve upstream grading and use the same agent with and without Jackalope. OpenCode tasks can surface permission requests and structured questions through a task-owned server. Provider effort and output filtering retain separate validation; broader savings claims still need independent confirmation. Installed startup, memory, accessibility and saved-data recovery checks continue. Account access, optional settings sync, and feedback flows also need more installed-app and delivery checks.',
      },
    ],
  },
  {
    id: 'next',
    label: 'Up next',
    caption: 'A more capable companion',
    status: 'Planned · Not available yet',
    title: 'Less juggling. More doing.',
    description:
      'Give your agents a better understanding of the work, connect more of your workflow, and make the choices around usage easier to understand.',
    next: 'These priorities will change as we learn from people using Jackalope.',
    link: { label: "See today's connected workspace", href: '/knowledge/' },
    items: [
      {
        title: 'More agents at the table.',
        summary: 'Broader execution support and measured workflow improvements.',
        detail:
          'We plan richer questions, permissions, and account controls for supported providers.',
      },
      {
        title: 'Carry reviewed work further.',
        summary: 'Deeper GitHub delivery and opt-in suggestions.',
        detail:
          'Build on read-only issue, review, and CI imports with guarded publication and review actions. Deeper repository understanding and opt-in proactive proposals should help you choose the next useful action, with destinations and authorization kept explicit.',
      },
      {
        title: 'A clearer picture of your limits.',
        summary: 'Richer usage coverage, measured budgets, and routing guidance.',
        detail:
          'Build on current capacity-aware routing, session pause thresholds, Codex/Claude effort requests, and usage attribution with broader provider reporting and enforced monetary budgets. Direct-CLI comparisons and offline routing evaluations are implemented; representative independent review remains open. Reported, estimated, stale, and unavailable usage should remain distinct. Recovery and failover will need clear ownership so unfinished work is never silently replayed.',
      },
    ],
  },
  {
    id: 'horizon',
    label: 'Further out',
    caption: 'Beyond one desktop',
    status: 'Exploring · No committed scope',
    title: 'Your next idea could start anywhere.',
    description:
      "A task shouldn't lose its thread when you step away. We're exploring how to bring the same continuity and control to work across machines.",
    next: 'Validate individual remote workflows before extending them to teams.',
    link: { label: 'Explore the local workflow', href: '/tour/' },
    items: [
      {
        title: 'Jackalope Cloud.',
        summary: 'An always-on home for your work.',
        detail:
          "Today your phone and other computers reach work through the computer running it, so closing your laptop pauses what they can see. We're exploring an always-on Jackalope, on a workstation or in the cloud, that keeps coordinating work while your laptop is away, with your laptop and phone as equal clients. Its first piece, a relay for pairing a phone without network setup, is in progress. The always-on host is exploratory, and we haven't announced pricing or a release date.",
      },
      {
        title: 'More ways to work together.',
        summary: 'Shared workflows, team spaces, and hosting choices.',
        detail:
          'We intend to explore team collaboration, managed or self-hosted remote services, and hosted Artifacts repositories that let many agents fork, review and check work in parallel, after validating individual remote workflows. Shared remote workspaces are future work. We have not announced pricing or a release date for these plans.',
      },
      {
        title: 'A place to find skills.',
        summary: 'Browse and share agent skills.',
        detail:
          "Today you share a skill by exporting its folder from the Skills page. We're considering a directory where you can browse skills other people have shared and submit your own. This is exploratory, and we haven't announced a release date.",
      },
    ],
  },
] as const;
