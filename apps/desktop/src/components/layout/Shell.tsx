import { describeError } from '@jackalope/contracts/errors';
import { InlineNotice, LoadingState, SearchIcon, Tooltip } from '@jackalope/ui';
import {
  FolderPlus,
  FolderTree,
  Images,
  Inbox,
  PanelLeftClose,
  PanelLeftOpen,
  Plus,
  Settings2,
} from 'lucide-react';
import {
  type CSSProperties,
  lazy,
  Suspense,
  useCallback,
  useEffect,
  useRef,
  useState,
} from 'react';
import {
  type KeybindingHandler,
  useKeybindingHandlers,
  useResolvedKeybindings,
} from '../../hooks/useKeybindings';
import { useProjectLogos } from '../../hooks/useProjectLogos';
import { useTauriEvent } from '../../hooks/useTauriEvent';
import {
  navigateWorkspace,
  openFeedback,
  openProjectSettings,
  openShortcuts,
  useAppEvent,
} from '../../lib/app-events';
import { unreadBotConversations } from '../../lib/bot-conversations';
import { needsYou, useBotHubStore } from '../../lib/bot-hub';
import { observeBots } from '../../lib/bot-hub-sync';
import { editorName, openProjectInEditor } from '../../lib/editor';
import { openGeneralProject } from '../../lib/general-project';
import { helperTheme } from '../../lib/helper-actions';
import { useIdleEffect } from '../../lib/idle';
import { displayBinding, type KeybindingId, withShortcut } from '../../lib/keybindings';
import type { LiveSession } from '../../lib/live-session';
import { fileManagerName, isTauriEnvironment, revealInFileManager } from '../../lib/native/env';
import { planningDraft } from '../../lib/planning';
import { swarmConnection } from '../../lib/swarm';
import { useFeatureTelemetry } from '../../lib/use-feature-telemetry';
import { useSavedActionsMigration } from '../../lib/use-saved-actions-migration';
import { useWorktreeRetention } from '../../lib/use-worktree-retention';
import { ATTACH_OPEN_DRAFT_EVENT } from '../../lib/window-attach';
import { WindowGlass } from '../../lib/window-glass';
import {
  openConversation,
  openNextNeedingYou,
  openRun,
  selectWork,
} from '../../lib/work-selection';
import { observeWorkbenchPerformance } from '../../lib/workbench-performance';
import { useAgentScopeStore } from '../../stores/agentScopeStore';
import { useBotStore } from '../../stores/botStore';
import { openChanges } from '../../stores/commitReviewStore';
import { useExecutionStore } from '../../stores/executionStore';
import { observeExternalSessions } from '../../stores/externalSessionStore';
import { observeHelper, useHelperStore } from '../../stores/helperStore';
import { useHostContextStore } from '../../stores/hostContextStore';
import { observeImportedConversations } from '../../stores/importedConversationStore';
import { observeLiveSessions, useLiveSessionStore } from '../../stores/liveSessionStore';
import { observeManagedTasks, useManagedTaskStore } from '../../stores/managedTaskStore';
import { useOnboardingStore } from '../../stores/onboardingStore';
import {
  mergeProjectRegistry,
  type Project,
  useActiveProject,
  useProjectStore,
} from '../../stores/projectStore';
import { observePullRequests } from '../../stores/pullRequestStore';
import { useTaskStore } from '../../stores/taskStore';
import { useThemeStore } from '../../stores/themeStore';
import { observeWorkbenchPreferences } from '../../stores/workbenchStore';
import { useWorkViewStore } from '../../stores/workViewStore';
import { AccessNoticeSlot } from '../account/AccessBoundary';
import { ConnectAccountEntry } from '../account/AccountPrompts';
import { InboxQueue } from '../inbox/InboxQueue';
import { useTrackOpenWork } from '../tasks/WorkSignals';
import { DeferredHost } from './DeferredHost';
import { useOpenWorkSwitching } from './useOpenWorkSwitching';
import { CollapsedProjects, NeedsYouCount, newProjectFolder, WorkSidebar } from './WorkSidebar';
import { WorkspaceStatusBar } from './WorkspaceStatusBar';
import './workspace-shell.css';
import { useShallow } from 'zustand/react/shallow';
import {
  type ActiveTab,
  DEFAULT_WORKSPACE_TAB,
  groupViews,
  highlightedView,
  isMoreView,
  type PageTab,
  PRIMARY_VIEWS,
  viewLabel,
  workspaceView,
} from '../../lib/navigation';
import {
  settingsCategory as categoryEntry,
  type SettingsCategory,
} from '../../lib/settings-categories';
import { CompanionSources } from '../mascot/CompanionSources';
import { ScheduleNotice } from '../schedules/ScheduleNotice';
import type { ComposerSeed } from '../sessions/SessionStart';
import { UpdateNotice } from '../settings/UpdateNotice';
import { HistoryRecoveryNotice } from '../tasks/HistoryRecoveryNotice';
import { UnsavedTasksNotice } from '../tasks/TaskSaveRecovery';
import { DismissButton } from '../ui/DismissButton';
import { PageErrorBoundary } from '../ui/PageErrorBoundary';
import { ResizeHandle } from '../ui/ResizeHandle';
import { WorkspaceHeading } from '../ui/WorkspaceHeading';
import { WorkspacePage } from '../ui/WorkspacePage';
import { WorkspaceSubnavigation } from '../ui/WorkspaceSubnavigation';
import { COMMANDS, type Command, type CommandContext, findCommand } from './commands';
import { ResizeHandles } from './ResizeHandles';
import { TitleBar } from './TitleBar';
import { useWorkspaceHistory } from './useWorkspaceHistory';
import { VIEW_PAGES, type ViewContext } from './workspace-views';

// The sidebar's default width matches workspace-shell.css; dragging keeps it in this range.
const SIDEBAR_WIDTH = 264;
const SIDEBAR_MIN = 200;
const SIDEBAR_MAX = 420;
const CommandPalette = lazy(() =>
  import('./CommandPalette').then((m) => ({ default: m.CommandPalette })),
);
const RemoveProjectAction = lazy(() =>
  import('../projects/RemoveProjectAction').then((m) => ({ default: m.RemoveProjectAction })),
);
// Dialogs load when first asked for, or once the page is idle where they open on their own.
const ShortcutSheet = lazy(() =>
  import('./ShortcutSheet').then((m) => ({ default: m.ShortcutSheet })),
);
const WhatsNewDialog = lazy(() =>
  import('./WhatsNewDialog').then((m) => ({ default: m.WhatsNewDialog })),
);
const FindProjectsHost = lazy(() =>
  import('../projects/FindProjectsDialog').then((m) => ({ default: m.FindProjectsHost })),
);
const HistoryImportHost = lazy(() =>
  import('../sessions/ImportHistoryDialog').then((m) => ({ default: m.HistoryImportHost })),
);
const InboxPage = lazy(() => import('../inbox/InboxPage').then((m) => ({ default: m.InboxPage })));

/** Swarm is a beta Cloudflare integration; its project tab appears once it is connected. */
function useSwarmConfigured() {
  const [configured, setConfigured] = useState(false);
  useEffect(() => {
    if (!isTauriEnvironment()) return;
    let alive = true;
    swarmConnection()
      .then((connection) => alive && setConfigured(connection.configured))
      .catch(() => {});
    return () => {
      alive = false;
    };
  }, []);
  return configured;
}

/** Bot conversations open on the Bots page, never in Work or Chat. */
function openInBots(session: LiveSession) {
  if (!session.persona) return false;
  useBotStore.getState().openConversation(session.id, session.persona.botId);
  navigateWorkspace('bots');
  return true;
}

export function Shell({
  initialTaskAgent,
  initialCapture,
  initialDraftKey,
  focusOnMount,
}: {
  initialTaskAgent?: string;
  initialCapture?: boolean;
  initialDraftKey?: string;
  focusOnMount?: boolean;
} = {}) {
  useEffect(observeLiveSessions, []);
  // Not part of the first paint of Work: these start one at a time once the page is idle.
  useIdleEffect(observeExternalSessions);
  useIdleEffect(observeImportedConversations);
  useIdleEffect(observeBots);
  const botsWaiting = useBotHubStore((state) => needsYou(state).count);
  const { seen, seenFloor } = useBotStore(
    useShallow((state) => ({ seen: state.seen, seenFloor: state.seenFloor })),
  );
  // Selected as a count: the shell re-renders when it changes, not on every streamed reply.
  const botsUnread = useLiveSessionStore((state) =>
    unreadBotConversations(state.sessions, state.runs, seen, seenFloor),
  );
  useEffect(observeManagedTasks, []);
  useIdleEffect(observePullRequests);
  const canvas = useRef<HTMLElement>(null);
  const removeReturnFocus = useRef<HTMLElement | null>(null);
  useEffect(() => {
    if (focusOnMount && !initialDraftKey && !initialTaskAgent && !initialCapture)
      canvas.current?.focus();
  }, [focusOnMount, initialDraftKey, initialTaskAgent, initialCapture]);
  const openProjectSetup = () => useOnboardingStore.getState().begin();
  const [activeTab, setActiveTab] = useState<ActiveTab>(DEFAULT_WORKSPACE_TAB);
  useTauriEvent<{ id: string; pane: string; sessionId?: string }>(
    'work-pane-open',
    async (payload) => {
      if (payload.sessionId) {
        await useLiveSessionStore.getState().refresh(payload.sessionId);
        const session = useLiveSessionStore
          .getState()
          .sessions.find((session) => session.id === payload.sessionId);
        if (session && openInBots(session)) return;
        openConversation(payload.sessionId);
        useWorkViewStore.getState().open(`session:${payload.sessionId}`, payload.pane);
        setActiveTab('kanban');
      } else {
        selectWork({ task: payload.id });
        await useExecutionStore.getState().refresh();
        openRun(payload.id);
        useWorkViewStore.getState().open(payload.id, payload.pane);
        setActiveTab('kanban');
      }
    },
  );
  // An attached window's badge asks to show the new-work composer it was attached from.
  useTauriEvent<string>(ATTACH_OPEN_DRAFT_EVENT, (projectId) => {
    if (!useProjectStore.getState().projects.some((project) => project.id === projectId)) return;
    useProjectStore.getState().selectProject(projectId);
    useWorkViewStore.getState().setScope('project');
    selectWork();
    setActiveTab('kanban');
  });
  useTauriEvent<string>('live-session-open', async (payload) => {
    await useLiveSessionStore.getState().refresh(payload);
    const session = useLiveSessionStore.getState().sessions.find((item) => item.id === payload);
    if (session && openInBots(session)) return;
    openConversation(payload);
    setActiveTab('kanban');
  });
  useEffect(observeHelper, []);
  useEffect(observeWorkbenchPreferences, []);
  useEffect(observeWorkbenchPerformance, []);
  useEffect(() => {
    useHelperStore.setState({ screen: activeTab });
  }, [activeTab]);
  const previousView = useRef<ActiveTab>(DEFAULT_WORKSPACE_TAB);
  useEffect(() => {
    if (activeTab !== 'preferences') previousView.current = activeTab;
  }, [activeTab]);
  const [configuredAgent, setConfiguredAgent] = useState<string>();
  useAppEvent('configure-agent', (agent) => {
    setConfiguredAgent(agent);
    setActiveTab('agent-settings');
  });
  const [settingsCategory, setSettingsCategory] = useState<SettingsCategory>('General');
  const [settingsProjectId, setSettingsProjectId] = useState<string>();
  const view = workspaceView(activeTab);
  useFeatureTelemetry(view.feature);
  const [commandsOpen, setCommandsOpen] = useState(false);
  const [removingProject, setRemovingProject] = useState<Project | null>(null);
  // Keep the command palette mounted after first use so close transitions can finish.
  const [commandsSeen, setCommandsSeen] = useState(false);
  useEffect(() => {
    if (commandsOpen) setCommandsSeen(true);
  }, [commandsOpen]);
  const [scheduleRunId, setScheduleRunId] = useState<string>();
  const [composerFocus, setComposerFocus] = useState(0);
  const focusComposer = useCallback(() => {
    selectWork();
    useWorkViewStore.getState().closeInbox();
    setActiveTab('kanban');
    setComposerFocus((value) => value + 1);
  }, []);
  const openInbox = useCallback(() => {
    selectWork();
    useWorkViewStore.getState().openInbox();
    setActiveTab('kanban');
  }, []);
  const [composerSeed, setComposerSeed] = useState<ComposerSeed | null>(null);
  /** Loads a saved draft, idea or agent choice into the Work composer. */
  const openInComposer = useCallback(
    ({
      ideaId,
      agent,
      draftKey,
      autoSend,
    }: {
      ideaId?: string;
      agent?: string;
      draftKey?: string;
      /** Start the work without a second press, when the draft holds a request. */
      autoSend?: boolean;
    }) => {
      const saved = draftKey ? useExecutionStore.getState().drafts[draftKey] : undefined;
      const idea = ideaId
        ? useTaskStore.getState().tasks.find((task) => task.id === ideaId)
        : undefined;
      const fromIdea = idea ? planningDraft(idea) : undefined;
      const projectId = saved?.projectId || idea?.projectId;
      const projects = useProjectStore.getState();
      if (
        projectId &&
        projectId !== projects.activeProjectId &&
        projects.projects.some((p) => p.id === projectId)
      )
        projects.selectProject(projectId);
      setComposerSeed({
        id: crypto.randomUUID(),
        text: saved?.prompt ?? fromIdea?.prompt ?? '',
        agent: saved?.agent || agent || fromIdea?.agent || undefined,
        contextSelection: saved?.contextSelection ?? fromIdea?.contextSelection,
        readOnly: saved?.readOnly,
        ideaId: idea?.id,
        draftKey,
        autoSend: autoSend && !!saved?.prompt?.trim(),
      });
      focusComposer();
    },
    [focusComposer],
  );
  const composerSeedApplied = useCallback((seed: ComposerSeed) => {
    if (seed.draftKey)
      useExecutionStore.setState((state) => {
        const drafts = { ...state.drafts };
        if (seed.draftKey) delete drafts[seed.draftKey];
        return { drafts };
      });
    setComposerSeed((current) => (current?.id === seed.id ? null : current));
  }, []);
  const initialEntry = useRef({ initialDraftKey, initialTaskAgent, initialCapture });
  useEffect(() => {
    const entry = initialEntry.current;
    if (entry.initialDraftKey || entry.initialTaskAgent)
      // The first task was typed and confirmed in setup, so it starts without a second press.
      openInComposer({
        draftKey: entry.initialDraftKey,
        agent: entry.initialTaskAgent,
        autoSend: !!entry.initialDraftKey,
      });
    else if (entry.initialCapture) focusComposer();
  }, [openInComposer, focusComposer]);
  // Helpers, conversation topics and lesson checks prepare a draft, then open it here.
  useAppEvent('helper-draft', (key) => {
    if (useExecutionStore.getState().drafts[key]) openInComposer({ draftKey: key });
  });
  useAppEvent('new-work', (projectId) => {
    const projects = useProjectStore.getState();
    if (projectId !== projects.activeProjectId && projects.projects.some((p) => p.id === projectId))
      projects.selectProject(projectId);
    focusComposer();
  });
  const { projects, activeProjectId, selectProject } = useProjectStore(
    useShallow((s) => ({
      projects: s.projects,
      activeProjectId: s.activeProjectId,
      selectProject: s.selectProject,
    })),
  );
  // `/diff` in the terminal: open Changes on that checkout, in its project.
  useTauriEvent<string>('jackalope:open-changes', (path) => {
    const owner = useProjectStore
      .getState()
      .projects.find((project) => path === project.path || path.startsWith(`${project.path}/`));
    if (owner) useProjectStore.getState().selectProject(owner.id);
    openChanges(path);
  });
  useTauriEvent('jackalope:projects-registered', () => void mergeProjectRegistry());
  // `/theme` in the terminal: a project with its own theme changes alone,
  // otherwise the app-wide accent changes.
  useTauriEvent<{ projectId: string; accent: string }>(
    'jackalope:set-accent',
    ({ projectId, accent }) => {
      const projects = useProjectStore.getState();
      const own = projects.projects.find((project) => project.id === projectId)?.preferences?.theme;
      if (own) {
        projects.updateProjectPreferences(projectId, {
          theme: helperTheme(own, { scope: 'project', accent }),
        });
      } else {
        const themes = useThemeStore.getState();
        themes.setAppTheme(helperTheme(themes.appTheme, { scope: 'app', accent }));
      }
    },
  );
  // `/feedback`, `/connections`, `/skills` and `/permissions` in the terminal.
  useTauriEvent<string>('jackalope:open-page', (page) => {
    if (page === 'feedback') openFeedback();
    else if (page === 'connections') navigateWorkspace('mcps');
    else if (page === 'skills') navigateWorkspace('skills');
    else if (page === 'permissions') {
      // Agent permissions are part of the focused project's settings.
      const projectId = useProjectStore.getState().activeProjectId;
      if (projectId) openProjectSettings(projectId);
      else navigateWorkspace('project-settings');
    }
  });
  useTauriEvent<string>('jackalope-tray-open-task', (taskId) =>
    useWorkViewStore.getState().open(taskId),
  );
  const switchProject = (id: string) => {
    if (id === activeProjectId) return;
    const project = projects.find((item) => item.id === id);
    if (!project) return;
    selectWork();
    selectProject(id);
  };
  /** A project row opens that project's work list, or one of its pages from its menu. */
  const openProject = (id: string, tab: ActiveTab) => {
    switchProject(id);
    if (tab === 'kanban') {
      selectWork();
      useWorkViewStore.getState().setScope('project');
    }
    setActiveTab(tab);
  };
  useTrackOpenWork();
  useOpenWorkSwitching();
  useSavedActionsMigration();
  useWorktreeRetention();
  useProjectLogos();
  const selectedTaskId = useExecutionStore((state) => state.selectedId);
  const selectedSessionId = useLiveSessionStore((state) => state.selectedId);
  const selectedManagedId = useManagedTaskStore((state) => state.selectedId);
  const workRequest = useWorkViewStore((state) => state.request);
  useEffect(() => {
    if (!workRequest) return;
    const session = useLiveSessionStore
      .getState()
      .sessions.find((item) => `session:${item.id}` === workRequest.id);
    if (session && openInBots(session)) return;
    if (session) {
      openConversation(session.id);
      setActiveTab('kanban');
      return;
    }
    const run = useExecutionStore.getState().runs.find((item) => item.id === workRequest.id);
    if (!run) return;
    const owner = useLiveSessionStore
      .getState()
      .sessions.find((item) => item.id === run.liveSessionId);
    if (owner && openInBots(owner)) return;
    if (run.liveSessionId) {
      selectProject(run.projectId);
      selectWork({ conversation: run.liveSessionId });
    } else openRun(run.id);
    setActiveTab('kanban');
  }, [workRequest, selectProject]);
  const project = useActiveProject();
  const swarmConfigured = useSwarmConfigured();
  const navigate = useCallback((tab: ActiveTab) => {
    const settings = workspaceView(tab).settings;
    if (tab === 'preferences' || settings) {
      setSettingsProjectId(undefined);
      setSettingsCategory(settings ?? 'General');
      setActiveTab('preferences');
    } else setActiveTab(tab);
  }, []);
  useAppEvent('navigate', navigate);
  useAppEvent('open-settings', (destination) => {
    // Search-only entries stand for a page outside Settings, so they open it.
    const entry = typeof destination === 'string' ? categoryEntry(destination) : undefined;
    if (entry?.page && entry.hidden) return navigate(entry.page);
    setSettingsCategory(typeof destination === 'string' ? destination : destination.category);
    setSettingsProjectId(typeof destination === 'string' ? undefined : destination.projectId);
    setActiveTab('preferences');
  });
  useAppEvent('open-agents', (scope) => {
    useAgentScopeStore.getState().setScope(scope);
    setActiveTab('agents');
  });
  useAppEvent('open-cloud-resources', (projectId) => {
    selectProject(projectId);
    setActiveTab('cloud-resources');
  });
  const history = useWorkspaceHistory(
    {
      tab: activeTab,
      projectId: activeProjectId,
      ...(activeTab === 'preferences' && { category: settingsCategory, settingsProjectId }),
    },
    (target) => {
      const known = projects.some((item) => item.id === target.projectId);
      const reached = { ...target, projectId: known ? target.projectId : activeProjectId };
      if (reached.projectId && reached.projectId !== activeProjectId) {
        selectWork();
        selectProject(reached.projectId);
      }
      if (reached.tab === 'preferences') {
        setSettingsCategory((reached.category as SettingsCategory | undefined) ?? 'General');
        setSettingsProjectId(reached.settingsProjectId);
      }
      setActiveTab(reached.tab as ActiveTab);
      return reached;
    },
  );
  const shortcuts = useResolvedKeybindings();
  const navCollapsed = useWorkViewStore((state) => state.navCollapsed);
  const toggleNav = useWorkViewStore((state) => state.toggleNav);
  const navWidth = useWorkViewStore((state) => state.sizes.sidebar);
  const inboxMode = useWorkViewStore((state) => state.inbox);
  const inboxOpen =
    inboxMode &&
    activeTab === 'kanban' &&
    !selectedTaskId &&
    !selectedSessionId &&
    !selectedManagedId;
  const shortcut = shortcuts.search ? displayBinding(shortcuts.search) : '';
  const remoteHost = useHostContextStore((state) => state.host);
  const toggleSettings = () =>
    activeTab === 'preferences' ? setActiveTab(previousView.current) : navigate('preferences');
  const commandContext: CommandContext = {
    focusComposer,
    setSearchOpen: setCommandsOpen,
    openSettings: () => navigate('preferences'),
    openInbox,
    openNextNeedsYou: () => {
      if (!openNextNeedingYou()) openInbox();
      else setActiveTab('kanban');
    },
    toggleSettings,
    toggleSidebar: () => useWorkViewStore.getState().toggleNav(),
    terminalProject: remoteHost ? undefined : project,
  };
  const [commandError, setCommandError] = useState('');
  const runCommand = (command: Command, shortcut = false) => {
    setCommandError('');
    const run = shortcut && command.onShortcut ? command.onShortcut : command.run;
    void Promise.resolve(run(commandContext)).catch((cause) =>
      setCommandError(describeError(cause)),
    );
  };
  const commandRef = useRef({ commandContext, runCommand });
  commandRef.current = { commandContext, runCommand };
  useTauriEvent<string>('desktop-action', (action) => {
    const command = findCommand(action);
    if (command) commandRef.current.runCommand(command);
  });
  useKeybindingHandlers({
    ...Object.fromEntries(
      COMMANDS.flatMap((command) =>
        command.shortcut
          ? [
              [
                command.shortcut,
                () => {
                  const { commandContext, runCommand } = commandRef.current;
                  if (!(command.available?.(commandContext) ?? true)) return false;
                  runCommand(command, true);
                },
              ],
            ]
          : [],
      ),
    ),
    // With no composer on screen, focusing one starts new work.
    focusComposer: () => commandRef.current.commandContext.focusComposer(),
  } as Partial<Record<KeybindingId, KeybindingHandler>>);

  const page = VIEW_PAGES[view.settings ? 'preferences' : (activeTab as PageTab)];
  const subnavigation = groupViews(view.group, activeTab, swarmConfigured);
  const viewContext: ViewContext = {
    activeProjectId,
    project,
    open: navigate,
    openProjectSetup,
    openInComposer,
    focusComposer,
    composer: { focus: composerFocus, seed: composerSeed, onSeedApplied: composerSeedApplied },
    schedule: {
      runId: scheduleRunId,
      open: (id) => {
        const run = useExecutionStore.getState().runs.find((r) => r.id === id);
        if (run) selectProject(run.projectId);
        setScheduleRunId(id);
        setActiveTab('schedules');
      },
      handled: () => setScheduleRunId(undefined),
    },
    settings: {
      category: settingsCategory,
      projectId: settingsProjectId,
      open: (category) => {
        setSettingsProjectId(undefined);
        setSettingsCategory(category);
        setActiveTab('preferences');
      },
      close: () => setActiveTab(previousView.current),
    },
    configuredAgent,
  };
  const projectActions = {
    onOpenProject: openProject,
    onNewWork: (id: string) => {
      switchProject(id);
      focusComposer();
    },
    onCopyPath: (item: Project) => {
      setCommandError('');
      void Promise.resolve()
        .then(() => navigator.clipboard.writeText(item.path))
        .catch((cause) =>
          setCommandError(`Could not copy the path of ${item.name}: ${describeError(cause)}`),
        );
    },
    onRevealPath: (item: Project) => {
      setCommandError('');
      void revealInFileManager(item.path).catch((cause) =>
        setCommandError(
          `Could not show ${item.name} in ${fileManagerName()}: ${describeError(cause)}`,
        ),
      );
    },
    onOpenInEditor: (item: Project, editor: 'vscode' | 'cursor') => {
      setCommandError('');
      void openProjectInEditor(item.id, editor).catch((cause) =>
        setCommandError(
          `Could not open ${item.name} in ${editorName(editor)}: ${describeError(cause)}`,
        ),
      );
    },
    onRemoveProject: (item: Project) => {
      removeReturnFocus.current = document.activeElement as HTMLElement | null;
      setRemovingProject(item);
    },
  };
  return (
    <div className="workspace-shell">
      <a className="skip-link" href="#workspace-content">
        Skip to workspace
      </a>
      <WindowGlass />
      <ResizeHandles />
      <TitleBar
        themePicker
        history={history}
        workspaceHelp={{
          feedback: openFeedback,
          // After the menu closes, so its focus return does not land behind the sheet.
          shortcuts: () => requestAnimationFrame(openShortcuts),
        }}
        settings={{
          open: toggleSettings,
          current: activeTab === 'preferences',
        }}
        center={
          <Tooltip content={withShortcut('Search work, projects and commands', shortcuts.search)}>
            <button
              type="button"
              onClick={() => setCommandsOpen(true)}
              onMouseDown={(event) => event.stopPropagation()}
              onDoubleClick={(event) => event.stopPropagation()}
              className="command-trigger command-jump"
              aria-label="Search commands"
            >
              <SearchIcon className="app-titlebar-search-icon" />
              <span>Search or jump to…</span>
              {shortcut && <kbd>{shortcut}</kbd>}
            </button>
          </Tooltip>
        }
      />
      <AccessNoticeSlot />
      <div className="workspace-body">
        <aside
          id="workspace-navigation"
          className="workspace-navigation"
          data-collapsed={navCollapsed || undefined}
          data-away={activeTab !== 'kanban' || undefined}
          style={
            navWidth === undefined
              ? undefined
              : ({ '--sidebar-width': `${navWidth}px` } as CSSProperties)
          }
        >
          <div className="workspace-navigation-top">
            <Tooltip side="right" content={withShortcut('New work', shortcuts.newWork)}>
              <button
                type="button"
                className="ui-button workspace-new-work"
                data-variant="primary"
                data-size="sm"
                onClick={focusComposer}
                aria-label="New work"
              >
                <Plus size={16} aria-hidden="true" />
                <span>New work</span>
              </button>
            </Tooltip>
            <Tooltip
              side="right"
              content={withShortcut(
                `${navCollapsed ? 'Expand' : 'Collapse'} sidebar`,
                shortcuts.sidebar,
              )}
            >
              <button
                type="button"
                className="workspace-nav-toggle"
                aria-label={navCollapsed ? 'Expand sidebar' : 'Collapse sidebar'}
                aria-expanded={!navCollapsed}
                onClick={toggleNav}
              >
                {navCollapsed ? <PanelLeftOpen size={16} /> : <PanelLeftClose size={16} />}
              </button>
            </Tooltip>
          </div>
          {/* The sidebar has two readings of the same work: Inbox orders it by what needs
              the person, across every project; Projects files it under each project. */}
          <div className="workspace-mode-row">
            <nav aria-label="Workspace" className="workspace-nav-list workspace-mode">
              <button
                type="button"
                onClick={openInbox}
                aria-current={inboxOpen ? 'page' : undefined}
                aria-label="Inbox"
                data-active={inboxMode || undefined}
                title={withShortcut(
                  'Inbox: what needs you across every project. Jump to the next',
                  shortcuts.nextNeedsYou,
                )}
                className="workspace-nav-item"
              >
                <Inbox aria-hidden="true" />
                <span>Inbox</span>
                <NeedsYouCount />
              </button>
              <button
                type="button"
                onClick={() => useWorkViewStore.getState().setScope('project')}
                aria-label="Projects"
                data-active={!inboxMode || undefined}
                title="Projects: your work filed under each project"
                className="workspace-nav-item"
              >
                <FolderTree aria-hidden="true" />
                <span>Projects</span>
              </button>
            </nav>
            {/* Adding sits beside the list it adds to, so the list needs no heading of its own. */}
            {!inboxMode && !navCollapsed && (
              <span className="workspace-mode-actions">
                <Tooltip side="right" content="New project folder">
                  <button
                    type="button"
                    className="project-tree-action"
                    aria-label="New project folder"
                    onClick={() => newProjectFolder()}
                  >
                    <FolderPlus size={14} aria-hidden="true" />
                  </button>
                </Tooltip>
                <Tooltip side="right" content="Add a project">
                  <button
                    type="button"
                    className="project-tree-action"
                    aria-label="Add a project"
                    onClick={openProjectSetup}
                  >
                    <Plus size={14} aria-hidden="true" />
                  </button>
                </Tooltip>
              </span>
            )}
          </div>
          {navCollapsed ? (
            <CollapsedProjects {...projectActions} />
          ) : inboxMode ? (
            <InboxQueue
              hint={shortcuts.nextNeedsYou ? displayBinding(shortcuts.nextNeedsYou) : ''}
              onOpen={() => setActiveTab('kanban')}
            />
          ) : (
            <WorkSidebar
              {...projectActions}
              activeTab={activeTab}
              onOpen={() => setActiveTab('kanban')}
              onAddProject={openProjectSetup}
              onOpenGeneral={() => {
                setCommandError('');
                void openGeneralProject()
                  .then(() => {
                    useWorkViewStore.getState().setScope('project');
                    focusComposer();
                  })
                  .catch((cause) =>
                    setCommandError(`Could not open General: ${describeError(cause)}`),
                  );
              }}
            />
          )}
          {/* Pages visited now and then sit under the list: what work produced, then Agents,
              which holds the installed agents, saved bots and what both can use. A bot
              waiting on the person opens Agents at Bots. */}
          <nav aria-label="More" className="workspace-nav-list workspace-setup">
            <button
              type="button"
              onClick={() => setActiveTab('library')}
              aria-current={view.group === 'library' ? 'page' : undefined}
              aria-label="Library"
              title="Library: screenshots, images and files your work created"
              className="workspace-nav-item"
            >
              <Images aria-hidden="true" />
              <span>Library</span>
            </button>
            {PRIMARY_VIEWS.filter((item) => item.id !== 'kanban').map((item) => (
              <button
                type="button"
                key={item.id}
                onClick={() => setActiveTab(botsWaiting > 0 || botsUnread > 0 ? 'bots' : item.id)}
                aria-current={view.group === item.group ? 'page' : undefined}
                aria-label={
                  item.id === 'agents' && (botsWaiting > 0 || botsUnread > 0)
                    ? [
                        item.label,
                        botsWaiting ? `${botsWaiting} waiting on you` : '',
                        botsUnread
                          ? `${botsUnread} new ${botsUnread === 1 ? 'reply' : 'replies'}`
                          : '',
                      ]
                        .filter(Boolean)
                        .join(', ')
                    : item.label
                }
                title={item.label}
                className="workspace-nav-item"
                data-unread={(item.id === 'agents' && !botsWaiting && botsUnread > 0) || undefined}
              >
                <item.icon aria-hidden="true" />
                <span>{item.label}</span>
                {item.id === 'agents' && botsWaiting > 0 && (
                  <small className="workspace-nav-count" aria-hidden="true">
                    {botsWaiting}
                  </small>
                )}
              </button>
            ))}
            <Tooltip side="right" content={withShortcut('Settings', shortcuts.settings)}>
              <button
                type="button"
                className="workspace-nav-item workspace-settings"
                aria-label="Settings"
                aria-current={activeTab === 'preferences' ? 'page' : undefined}
                onClick={() => navigate('preferences')}
              >
                <Settings2 aria-hidden="true" />
                <span>Settings</span>
              </button>
            </Tooltip>
          </nav>
          <ConnectAccountEntry />
        </aside>
        {!navCollapsed && (
          <ResizeHandle
            orientation="vertical"
            label="Resize sidebar"
            controls="workspace-navigation"
            className="workspace-navigation-resizer"
            value={navWidth ?? SIDEBAR_WIDTH}
            min={SIDEBAR_MIN}
            max={SIDEBAR_MAX}
            onResize={(width) => useWorkViewStore.getState().setSize('sidebar', width)}
            onReset={() => useWorkViewStore.getState().setSize('sidebar', null)}
          />
        )}
        <main
          ref={canvas}
          id="workspace-content"
          tabIndex={-1}
          className="workspace-canvas"
          aria-label={view.label}
        >
          {view.group !== 'settings' && view.group !== 'tasks' && subnavigation.length > 1 && (
            <WorkspaceSubnavigation
              label={`${view.group.charAt(0).toUpperCase()}${view.group.slice(1)} views`}
              value={highlightedView(activeTab)}
              onChange={navigate}
              items={subnavigation
                .filter((item) => !isMoreView(item) || item.id === highlightedView(activeTab))
                .map((item) => ({ id: item.id, label: viewLabel(item.id) }))}
              more={subnavigation
                .filter((item) => isMoreView(item) && item.id !== highlightedView(activeTab))
                .map((item) => ({ id: item.id, label: viewLabel(item.id) }))}
            />
          )}
          {commandError && (
            <InlineNotice
              tone="error"
              action={<DismissButton onDismiss={() => setCommandError('')} />}
            >
              {commandError}
            </InlineNotice>
          )}
          <PageErrorBoundary
            feature={view.feature}
            key={`${activeTab}:${activeProjectId}`}
            onBack={
              activeTab === DEFAULT_WORKSPACE_TAB
                ? undefined
                : () => setActiveTab(DEFAULT_WORKSPACE_TAB)
            }
          >
            <Suspense
              fallback={
                <WorkspacePage>
                  <WorkspaceHeading title={view.label} />
                  <LoadingState compact label={`Opening ${view.label}…`} />
                </WorkspacePage>
              }
            >
              {inboxOpen ? (
                <InboxPage onNewWork={focusComposer} queueBeside={!navCollapsed} />
              ) : (
                page(viewContext)
              )}
            </Suspense>
          </PageErrorBoundary>
        </main>
      </div>
      <UpdateNotice />
      {removingProject && (
        <Suspense fallback={null}>
          <RemoveProjectAction
            project={removingProject}
            open
            onOpenChange={(open) => {
              if (!open) {
                setRemovingProject(null);
                requestAnimationFrame(() => {
                  const target = removeReturnFocus.current;
                  (target?.isConnected ? target : canvas.current)?.focus();
                });
              }
            }}
          />
        </Suspense>
      )}

      <ScheduleNotice />
      <HistoryRecoveryNotice />
      <UnsavedTasksNotice />
      <CompanionSources />
      <WorkspaceStatusBar
        onSearch={() => setCommandsOpen(true)}
        onSettings={() => {
          setSettingsCategory('General');
          setActiveTab('preferences');
        }}
      />

      <Suspense fallback={null}>
        {commandsSeen && (
          <CommandPalette
            isOpen={commandsOpen}
            onClose={() => setCommandsOpen(false)}
            onNavigate={navigate}
            onOpenInbox={openInbox}
            onSelectProject={switchProject}
            context={commandContext}
            onCommand={(command) => runCommand(command)}
          />
        )}
      </Suspense>
      <DeferredHost event="open-history-import" idle>
        <HistoryImportHost />
      </DeferredHost>
      <DeferredHost event="open-project-discovery">
        <FindProjectsHost />
      </DeferredHost>
      <DeferredHost idle>
        <WhatsNewDialog />
      </DeferredHost>
      <DeferredHost event="open-shortcuts">
        <ShortcutSheet />
      </DeferredHost>
    </div>
  );
}
