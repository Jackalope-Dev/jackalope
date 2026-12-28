import { parseDispatchPaused, pausedDispatchMessages } from '../../lib/dispatch-paused';
import { openWork, selectWork, useAllRuns, useWorkspaceWork } from '../../lib/work-selection';
import { WorkspacePage } from '../ui/WorkspacePage';
import { WorkspaceSectionHeading } from '../ui/WorkspaceSectionHeading';
import './core-workflow.css';
import { describeError } from '@jackalope/contracts/errors';
import {
  Button,
  EmptyState,
  InlineNotice,
  LoadingState,
  DropdownMenu as Menu,
} from '@jackalope/ui';
import { Compass, FolderOpen, ListTodo, MoreHorizontal, Workflow } from 'lucide-react';
import { lazy, Suspense, useCallback, useEffect, useRef, useState } from 'react';
import { useShallow } from 'zustand/react/shallow';
import { navigateWorkspace } from '../../lib/app-events';
import { invokeNative } from '../../lib/native/transport';
import { selectedManagedTask, type WorkItem } from '../../lib/task-collection';
import { useCompanionStore } from '../../stores/companionStore';
import { useExecutionStore } from '../../stores/executionStore';
import { useExternalSessionStore } from '../../stores/externalSessionStore';
import { useImportedConversationStore } from '../../stores/importedConversationStore';
import { useLiveSessionStore } from '../../stores/liveSessionStore';
import { useManagedTaskStore } from '../../stores/managedTaskStore';
import { useOnboardingStore } from '../../stores/onboardingStore';
import { isGeneralProject, useProjectStore } from '../../stores/projectStore';
import { useTaskStore } from '../../stores/taskStore';
import { defaultWorkView, useWorkViewStore } from '../../stores/workViewStore';
import { type ComposerSeed, SessionStart } from '../sessions/SessionStart';
import { ActionError } from '../ui/ActionError';
import { DismissButton } from '../ui/DismissButton';
import { DispatchPausedNotices } from './DispatchPausedNotice';
import { ProjectLaunchpad } from './ProjectLaunchpad';
import { WorkCatchUp } from './WorkCatchUp';
import { WorkHeader } from './WorkHeader';

const ManagedTaskView = lazy(() =>
  import('./ManagedTaskView').then((m) => ({ default: m.ManagedTaskView })),
);
const LiveSessionView = lazy(() =>
  import('../sessions/LiveSessionView').then((m) => ({ default: m.LiveSessionView })),
);
const ExternalSessionView = lazy(() =>
  import('../sessions/ExternalSessionView').then((m) => ({ default: m.ExternalSessionView })),
);
const ImportedConversationView = lazy(() =>
  import('../sessions/ImportedConversationView').then((m) => ({
    default: m.ImportedConversationView,
  })),
);
const TaskDetail = lazy(() => import('./TaskDetail').then((m) => ({ default: m.TaskDetail })));
const ProjectQueue = lazy(() =>
  import('./ProjectQueue').then((m) => ({ default: m.ProjectQueue })),
);
const TaskCollection = lazy(() =>
  import('./TaskCollection').then((m) => ({ default: m.TaskCollection })),
);
const ArchivedHistory = lazy(() =>
  import('../settings/ArchivedHistory').then((m) => ({ default: m.ArchivedHistory })),
);

export function TaskWorkspace({
  onCapture,
  onSchedule,
  composerFocus = 0,
  composerSeed,
  onComposerSeedApplied,
}: {
  onCapture: (ideaId?: string) => void;
  onSchedule: (runId: string) => void;
  composerFocus?: number;
  composerSeed?: ComposerSeed | null;
  onComposerSeedApplied?: (seed: ComposerSeed) => void;
}) {
  const { projects, activeProjectId } = useProjectStore(
    useShallow((s) => ({ projects: s.projects, activeProjectId: s.activeProjectId })),
  );
  const managed = useManagedTaskStore(
    useShallow((s) => ({
      error: s.error,
      queue: s.queue,
      selectedId: s.selectedId,
      select: s.select,
    })),
  );
  const runs = useExecutionStore((state) => state.runs);
  const sessions = useLiveSessionStore((state) => state.sessions);
  const selectedSessionId = useLiveSessionStore((state) => state.selectedId);
  const external = useExternalSessionStore((state) =>
    state.sessions.find((session) => session.key === state.selectedKey),
  );
  const imported = useImportedConversationStore((state) =>
    state.conversations.find((conversation) => conversation.id === state.selectedId),
  );
  const sessionRuns = useLiveSessionStore((state) => state.runs);
  const allRuns = useAllRuns();
  const selectedId = useExecutionStore((state) => state.selectedId);
  const select = useExecutionStore((state) => state.select);
  const loading = useExecutionStore((state) => state.loading);
  // Paused dispatches have their own notices; other queue errors show as they are.
  const pausedMessages = pausedDispatchMessages(managed.queue?.pausedIntegrations, managed.error);
  /** Why General could not be opened from the switcher. */
  const [generalError, setGeneralError] = useState('');
  const error =
    useExecutionStore((state) => state.error) ||
    (parseDispatchPaused(managed.error) ? null : managed.error);
  const ideas = useTaskStore((state) => state.tasks);
  const {
    scope,
    setScope,
    views,
    setView: saveView,
    listRequest,
    clearListRequest,
    hiddenLaunchpads,
    setLaunchpadHidden,
  } = useWorkViewStore(
    useShallow((s) => ({
      hiddenLaunchpads: s.hiddenLaunchpads,
      setLaunchpadHidden: s.setLaunchpadHidden,
      scope: s.scope,
      setScope: s.setScope,
      views: s.views,
      setView: s.setView,
      listRequest: s.listRequest,
      clearListRequest: s.clearListRequest,
    })),
  );
  const projectFilter = scope === 'all' ? 'all' : (activeProjectId ?? 'unassigned');
  const [archived, setArchived] = useState(false);
  const [parallel, setParallel] = useState(false);
  /** A launchpad starting point, handed to the composer like any other seed. */
  const [starterSeed, setStarterSeed] = useState<ComposerSeed | null>(null);
  // The sidebar already lists the work, so the page leads with the composer alone; the
  // full list and board open on request, and take over while the sidebar is folded away.
  const browsing = useWorkViewStore((state) => state.homeList);
  const setBrowsing = useWorkViewStore((state) => state.setHomeList);
  const navCollapsed = useWorkViewStore((state) => state.navCollapsed);
  const hasWork = !!(
    runs.length ||
    ideas.length ||
    sessions.length ||
    managed.queue.managedTasks?.length
  );
  // The mascot stays quiet about work this list already shows.
  useEffect(() => {
    useCompanionStore.getState().setOnWorkList(true);
    return () => useCompanionStore.getState().setOnWorkList(false);
  }, []);
  const previousList = useRef(projectFilter);
  useEffect(() => {
    if (previousList.current === projectFilter) return;
    previousList.current = projectFilter;
    setArchived(false);
    setParallel(false);
  }, [projectFilter]);
  useEffect(() => {
    if (!composerFocus) return;
    setArchived(false);
    setParallel(false);
    const frame = requestAnimationFrame(() => {
      const input = document.querySelector<HTMLTextAreaElement>('.task-home textarea');
      input?.focus();
      input?.scrollIntoView({ block: 'center' });
    });
    return () => cancelAnimationFrame(frame);
  }, [composerFocus]);
  const legacyViewKey = `${projectFilter}:${archived ? 'archive' : 'current'}`;
  // Filters saved while workspace layouts existed keep the Build layout's key.
  const viewKey = `${legacyViewKey}:build`;
  const view = views[viewKey] ?? views[legacyViewKey] ?? defaultWorkView;
  const setView = (value: typeof view) => saveView(viewKey, value);
  useEffect(() => {
    if (!listRequest) return;
    useWorkViewStore.getState().setHomeList(true);
    const key = `${projectFilter}:current:build`;
    const saved = useWorkViewStore.getState().views[key];
    saveView(key, { ...defaultWorkView, ...saved, filter: listRequest, query: '' });
    setArchived(false);
    setParallel(false);
    clearListRequest();
  }, [listRequest, projectFilter, saveView, clearListRequest]);
  const integratedIds = managed.queue.mergedRunIds;
  const lastOpened = useRef<string | null>(null);
  const openItem = useCallback(
    (item: WorkItem) => {
      lastOpened.current = item.id;
      if (item.managed || item.session || item.run) openWork(item);
      else if (item.idea) {
        // A draft opens in the composer over whichever task was open.
        selectWork({ task: useExecutionStore.getState().selectedId ?? undefined });
        onCapture(item.idea.id);
      }
    },
    [onCapture],
  );
  useEffect(() => {
    if (selectedId || !lastOpened.current) return;
    const row = document.getElementById(`work-item-${lastOpened.current}`);
    const group = row?.closest('details');
    if (group) group.open = true;
    row?.focus();
  }, [selectedId]);
  const selected = runs.find((run) => run.id === selectedId);
  const project = projects.find(
    (p) => p.id === (projectFilter === 'all' ? activeProjectId : projectFilter),
  );
  const items = useWorkspaceWork({
    projectId: projectFilter === 'all' ? null : projectFilter === 'unassigned' ? '' : projectFilter,
    archived,
  });
  const archiveItems = async (selected: WorkItem[], archive: boolean) => {
    const failures: string[] = [];
    const updatedRuns: string[] = [];
    for (const item of selected) {
      try {
        if (item.run) {
          await invokeNative('task_set_archived', { id: item.run.id, archived: archive });
          updatedRuns.push(item.run.id);
        } else if (item.idea) {
          useTaskStore.getState().setArchived(item.idea.id, archive);
        }
      } catch (cause) {
        failures.push(`${item.title}: ${describeError(cause)}`);
      }
    }
    await useExecutionStore.getState().refresh();
    if (
      useExecutionStore
        .getState()
        .runs.some((run) => updatedRuns.includes(run.id) && !!run.archivedAt !== archive)
    ) {
      await useExecutionStore.getState().refresh();
    }
    if (useExecutionStore.getState().historyError) {
      failures.push('The task list could not refresh. Retry loading history to see saved changes.');
    }
    if (failures.length) throw new Error(failures.join('\n'));
  };
  const managedTask = selectedManagedTask(
    managed.queue,
    allRuns,
    managed.selectedId,
    selectedId,
    projectFilter === 'all' ? null : projectFilter,
  );
  useEffect(() => {
    if (managed.selectedId && !managedTask) useManagedTaskStore.getState().select(null);
  }, [managed.selectedId, managedTask]);
  // Session-owned attempts continue only from their chat, so open that chat instead of the
  // standalone task page (for example when arriving from a notification).
  const owningSession = selected?.liveSessionId
    ? sessions.find((session) => session.id === selected.liveSessionId)
    : undefined;
  useEffect(() => {
    if (!owningSession) return;
    selectWork({ conversation: owningSession.id });
  }, [owningSession]);
  if (managedTask)
    return (
      <Suspense fallback={<LoadingState label="Loading task…" />}>
        <ManagedTaskView key={managedTask.id} task={managedTask} />
      </Suspense>
    );
  if (owningSession)
    return (
      <Suspense fallback={<LoadingState label="Loading conversation…" />}>
        <LiveSessionView key={owningSession.id} session={owningSession} runs={sessionRuns} />
      </Suspense>
    );
  if (selected)
    return (
      <Suspense fallback={<LoadingState label="Loading task details…" />}>
        <TaskDetail
          key={selected.id}
          run={selected}
          onBack={() => select(null)}
          onSchedule={() => onSchedule(selected.id)}
          onCapture={onCapture}
          integrated={integratedIds.includes(selected.id)}
        />
      </Suspense>
    );
  const selectedSession = sessions.find(
    (session) =>
      session.id === selectedSessionId &&
      (projectFilter === 'all' || session.request.projectId === projectFilter),
  );
  if (selectedSession)
    return (
      <Suspense fallback={<LoadingState label="Loading conversation…" />}>
        <LiveSessionView key={selectedSession.id} session={selectedSession} runs={sessionRuns} />
      </Suspense>
    );
  if (external && (projectFilter === 'all' || external.projectId === projectFilter))
    return (
      <Suspense fallback={<LoadingState label="Loading conversation…" />}>
        <ExternalSessionView key={external.key} session={external} />
      </Suspense>
    );
  if (imported && (projectFilter === 'all' || imported.projectId === projectFilter))
    return (
      <Suspense fallback={<LoadingState label="Loading conversation…" />}>
        <ImportedConversationView key={imported.id} conversation={imported} />
      </Suspense>
    );
  if (parallel && project)
    return (
      <Suspense fallback={<LoadingState label="Loading queue…" />}>
        <ProjectQueue project={project} onBack={() => setParallel(false)} />
      </Suspense>
    );

  // The page's commands share the work list's menu; without a list they get their own.
  // New work is the composer bar, and Repo TODOs is a project page view.
  // Its starting points are code work, which General never holds.
  const general = isGeneralProject(project);
  const hasLaunchpad = !!project && projectFilter !== 'all' && !general;
  const launchpadHidden = !!project && !!hiddenLaunchpads[project.id];
  const startWith = (text: string) => setStarterSeed({ id: crypto.randomUUID(), text });
  const launchpad = hasLaunchpad && <ProjectLaunchpad project={project} onStart={startWith} />;
  // Below a project's work it can be hidden; an empty project still leads with it.
  const launchpadBelow = hasLaunchpad && !archived && items.length > 0 && !launchpadHidden && (
    <div className="launchpad-below">
      <ProjectLaunchpad
        project={project}
        onStart={startWith}
        onHide={() => setLaunchpadHidden(project.id, true)}
      />
    </div>
  );
  const listed = browsing || navCollapsed || archived;
  const pageMenuItems = project && (
    <>
      {browsing && !navCollapsed && (
        <Menu.Item className="workspace-menu-item" onSelect={() => setBrowsing(false)}>
          <ListTodo size={16} aria-hidden="true" />
          Hide work list
        </Menu.Item>
      )}
      <Menu.Item className="workspace-menu-item" onSelect={() => setParallel(true)}>
        <Workflow size={16} aria-hidden="true" />
        Plan feature work
      </Menu.Item>
      {hasLaunchpad && launchpadHidden && (
        <Menu.Item
          className="workspace-menu-item"
          onSelect={() => setLaunchpadHidden(project.id, false)}
        >
          <Compass size={16} aria-hidden="true" />
          Show starting points
        </Menu.Item>
      )}
    </>
  );
  return (
    <WorkspacePage className="task-home" data-focus={(hasWork && !listed) || undefined}>
      <WorkHeader
        scope={scope}
        project={project}
        onScopeChange={(next) => {
          setGeneralError('');
          setScope(next);
        }}
        onError={setGeneralError}
      />
      {generalError && (
        <InlineNotice tone="error" action={<DismissButton onDismiss={() => setGeneralError('')} />}>
          {generalError}
        </InlineNotice>
      )}
      <SessionStart
        embedded
        seed={starterSeed ?? composerSeed}
        onSeedApplied={(seed) => {
          if (seed.id === starterSeed?.id) setStarterSeed(null);
          else onComposerSeedApplied?.(seed);
        }}
        key={project?.id ?? 'none'}
        project={project}
        starters={!hasWork && !launchpad && !general}
        onOpenProject={() => useOnboardingStore.getState().begin()}
      />
      {(runs.length > 0 || ideas.length > 0 || sessions.length > 0) && (
        <div className="sr-only">
          <WorkspaceSectionHeading titleId="task-work" title="Your work" />
        </div>
      )}
      {loading && <LoadingState label={'Loading task history…'} />}
      <ActionError error={error} />
      <DispatchPausedNotices
        messages={pausedMessages}
        onShowProject={(projectId) => {
          useProjectStore.getState().selectProject(projectId);
          setScope('project');
        }}
      />
      {hasWork && listed && !archived && <WorkCatchUp />}
      {hasWork && !listed ? (
        <div className="task-home-browse">
          <Button variant="ghost" onClick={() => setBrowsing(true)}>
            <ListTodo size={16} aria-hidden="true" />
            All work
            <span className="task-home-browse-count">{items.length}</span>
          </Button>
        </div>
      ) : hasWork ? (
        <Suspense fallback={<LoadingState label="Loading work list…" />}>
          <TaskCollection
            key={String(archived)}
            archived={archived}
            onArchive={archiveItems}
            onArchivedChange={setArchived}
            menuItems={pageMenuItems}
            emptyState={
              !archived && launchpad && !launchpadBelow ? (
                launchpad
              ) : (
                <EmptyState
                  icon={FolderOpen}
                  title={
                    archived
                      ? 'No archived tasks'
                      : projectFilter === 'all'
                        ? 'No current tasks'
                        : 'No tasks in this project'
                  }
                  description={
                    archived
                      ? 'Tasks you archive will appear here.'
                      : 'Start new work, or browse repository TODOs to find tasks.'
                  }
                  action={
                    projectFilter !== 'all' && projects.length > 1 ? (
                      <Button variant="outline" onClick={() => setScope('all')}>
                        Show all projects
                      </Button>
                    ) : archived ? undefined : (
                      <Button variant="outline" onClick={() => navigateWorkspace('repo-todos')}>
                        <ListTodo size={16} />
                        Browse Repo TODOs
                      </Button>
                    )
                  }
                />
              )
            }
            view={view}
            onViewChange={setView}
            items={items}
            onOpen={openItem}
          />
        </Suspense>
      ) : (
        <>
          {pageMenuItems && (
            <div className="work-toolbar work-toolbar-solo">
              <Menu.Root>
                <Menu.Trigger asChild>
                  <Button variant="ghost" aria-label="Work actions">
                    <MoreHorizontal size={18} />
                  </Button>
                </Menu.Trigger>
                <Menu.Portal>
                  <Menu.Content className="workspace-menu" align="end" sideOffset={8}>
                    {pageMenuItems}
                  </Menu.Content>
                </Menu.Portal>
              </Menu.Root>
            </div>
          )}
          {launchpad}
        </>
      )}
      {launchpadBelow}
      {archived && (
        <Suspense fallback={<LoadingState label="Loading archive…" />}>
          <ArchivedHistory />
        </Suspense>
      )}
    </WorkspacePage>
  );
}
