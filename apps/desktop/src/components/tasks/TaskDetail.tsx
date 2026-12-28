import { isActive, isDone, isRetryable, isRunning, statusLabel } from '@jackalope/contracts/runs';
import {
  Badge,
  Button,
  Checkbox,
  DialogCloseButton,
  DialogContent,
  DialogHeader,
  Disclosure,
  DisclosureSummary,
  IconButton,
  InlineNotice,
  DropdownMenu as Menu,
  Select,
  SelectItem,
  ThinkingOrb,
} from '@jackalope/ui';
import * as Dialog from '@radix-ui/react-dialog';
import {
  BookOpen,
  CalendarClock,
  Check,
  ChevronRight,
  Code,
  Copy,
  GitBranch,
  ListTree,
  MailPlus,
  Maximize2,
  Minimize2,
  MoreHorizontal,
  Square,
  SquareArrowOutUpRight,
  SquareTerminal,
  X,
} from 'lucide-react';
import { lazy, Suspense, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import { useShallow } from 'zustand/react/shallow';
import { listMcpServers, type McpServerConfig } from '../../lib/mcp-client';
import { projectConnections } from '../../lib/mcp-connection';
import { openInBrowser } from '../../lib/native/env';
import { recoveryHandoff } from '../../lib/project-return';
import { appendFeedbackDraft } from '../../lib/review-feedback';
import { PROMPT_MAX_CHARS, type TaskRun } from '../../lib/run-types';
import {
  markReviewed,
  releaseInterrupted,
  resumeAtReset,
  retryTask,
  stopAndSettle,
  stopPreview as stopPreviewTask,
  stopTask,
} from '../../lib/task-client';
import { taskTitle } from '../../lib/task-title';
import { latestAttempt, pullRequestDecision, taskDecision } from '../../lib/task-workflow';
import { usageLimitOf } from '../../lib/usage-limit';
import { useExecutionStore } from '../../stores/executionStore';
import { useProjectStore } from '../../stores/projectStore';
import { usePullRequestStore } from '../../stores/pullRequestStore';
import { useTaskStore } from '../../stores/taskStore';
import { useChangeStats, useWorkSignalsStore } from '../../stores/workSignalsStore';
import { useWorkViewStore } from '../../stores/workViewStore';
import { TaskLearning } from '../knowledge/TaskLearning';
import { WorkspaceHeading } from '../ui/WorkspaceHeading';
import { WorkspacePage } from '../ui/WorkspacePage';
import { WorkspaceTabs as Tabs } from '../ui/WorkspaceTabs';
import { AgentScreen } from './AgentScreen';
import { DecisionTrail } from './DecisionTrail';
import { DesktopPermissionNotice } from './DesktopPermissionNotice';
import { EditFromHereButton, RewindUndoNotice } from './EditFromHere';
import { FeedbackTouchpoint } from './FeedbackTouchpoint';
import { ReportedProblems } from './ReportedProblems';
import { ResultReview, type ReviewSection } from './ResultReview';
import { ResumeInterrupted, resumePrompt, StopInterrupted } from './ResumeInterrupted';
import { ScreenshotPreview } from './ScreenshotPreview';
import { SplitTaskButton } from './SplitTaskButton';
import { TaskActivity } from './TaskActivity';
import { TaskComparison } from './TaskComparison';
import { TaskDelivery } from './TaskDelivery';
import { TaskFailure } from './TaskFailure';
import { TaskFollowUpPanel } from './TaskFollowUpPanel';
import { TaskIntegration } from './TaskIntegration';
import { TaskOutcomes } from './TaskOutcomes';
import { TaskPreview } from './TaskPreview';
import { TaskProgress } from './TaskProgress';
import { TaskQuestions } from './TaskQuestions';
import { TaskRunDetails } from './TaskRunDetails';
import { TaskSaveRecovery } from './TaskSaveRecovery';
import { TurnAdvisorNotes } from './TurnAdvisorNotes';
import { UnderstoodAs } from './UnderstoodAs';
import { limitBannerDismissed, UsageLimitBanner } from './UsageLimitBanner';
import { UserPromptCard } from './UserPromptCard';
import { useLimitSwitchOptions } from './useLimitSwitch';
import { useManagedPreview } from './useManagedPreview';
import { useTaskFollowUps } from './useTaskFollowUps';
import { ValidationJourney } from './ValidationJourney';
import { useWorkSeen, WorkContextDetails } from './WorkContext';
import { WorkFeedbackInbox } from './WorkFeedbackInbox';
import { ChangeSize } from './WorkSignals';
import { WorkSourceLink } from './WorkSourceLink';
import { WorkspaceReadiness } from './WorkspaceReadiness';
import { isPopOutPane, PopOutButton, useWorkspaceActions } from './WorkTools';
import './task-detail.css';
import { describeError } from '@jackalope/contracts/errors';
import { ActionError } from '../ui/ActionError';

const TaskMarkdown = lazy(() => import('./TaskMarkdown'));
const TaskTerminal = lazy(() =>
  import('./TaskTerminal').then((module) => ({ default: module.TaskTerminal })),
);
// The tools panel pulls in the agent, connection and project editors; load it
// only when the user opens it.
const TaskTools = lazy(() => import('./TaskTools').then((m) => ({ default: m.TaskTools })));
const TaskReport = lazy(() => import('./TaskReport').then((m) => ({ default: m.TaskReport })));
const TaskReportLink = lazy(() =>
  import('./TaskReport').then((m) => ({ default: m.TaskReportLink })),
);

export function TaskDetail({
  run,
  onBack,
  onSchedule,
  onCapture,
  integrated: alreadyIntegrated = false,
}: {
  integrated?: boolean;
  run: TaskRun;
  onBack: () => void;
  onSchedule: () => void;
  onCapture: (ideaId?: string) => void;
}) {
  const { runs, start, submitting, refresh, drafts, draft } = useExecutionStore(
    useShallow((s) => ({
      runs: s.runs,
      start: s.start,
      submitting: s.submitting,
      refresh: s.refresh,
      drafts: s.drafts,
      draft: s.draft,
    })),
  );
  const heading = useRef<HTMLHeadingElement>(null);
  useEffect(() => {
    if (!run.detailsOmitted) heading.current?.focus();
  }, [run.detailsOmitted]);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [acting, setActing] = useState(false);
  const [retrying, setRetrying] = useState(false);
  const workRequest = useWorkViewStore((state) => state.request);
  // A section opened beside the conversation can take the full width, for a long review.
  const [panelFull, setPanelFull] = useState(false);
  const savedTab = useWorkViewStore.getState().reading[run.taskId];
  const [tab, setTab] = useState(
    savedTab === 'context'
      ? 'activity'
      : savedTab === 'delivery'
        ? 'changes'
        : savedTab === 'terminal'
          ? 'result'
          : (savedTab ?? 'result'),
  );
  // The terminal is a drawer under the open view; a task last left on it reopens it.
  const [terminalOpen, setTerminalOpen] = useState(savedTab === 'terminal');
  const [terminalSeen, setTerminalSeen] = useState(terminalOpen);
  if (terminalOpen && !terminalSeen) setTerminalSeen(true);
  const [detailsOpen, setDetailsOpen] = useState(savedTab === 'context');
  const [reviewSection, setReviewSection] = useState<ReviewSection>(
    savedTab === 'delivery' ? 'delivery' : 'changes',
  );
  useEffect(() => {
    useWorkViewStore.getState().remember(run.taskId, tab);
  }, [run.taskId, tab]);
  useEffect(() => {
    if (workRequest?.id !== run.id) return;
    const section = workRequest.section;
    if (section === 'resume') {
      document.getElementById('task-resume')?.focus();
    } else if (section === 'question' || section === 'recovery') {
      document
        .getElementById(section === 'question' ? 'task-questions' : 'task-recovery')
        ?.querySelector<HTMLElement>('button, input, textarea')
        ?.focus();
    } else {
      setTab(
        ['verify', 'integrate', 'delivery'].includes(section)
          ? 'changes'
          : section === 'context'
            ? 'activity'
            : section,
      );
      if (section === 'context') setDetailsOpen(true);
      if (section === 'delivery') setReviewSection('delivery');
      if (section === 'verify') setReviewSection('checks');
      if (section === 'integrate') {
        setIntegrating(true);
        setReviewSection('delivery');
        requestAnimationFrame(() =>
          document.getElementById('task-merge')?.scrollIntoView({ block: 'start' }),
        );
      }
    }
  }, [workRequest, run.id]);
  const [integrating, setIntegrating] = useState(false);
  const [appliedHere, setIntegrated] = useState(false);
  const integrated = alreadyIntegrated || appliedHere;
  const [imageAttempt, setImageAttempt] = useState(0);
  const [toolsOpen, setToolsOpen] = useState(false);
  const [connections, setConnections] = useState<McpServerConfig[] | null>(null);
  const applied = useCallback(() => setIntegrated(true), []);
  const key = `reply:${run.taskId}`;
  // Each tab takes the whole canvas so the result, review or terminal stays readable.
  const [contextOpen, setContextOpen] = useState(false);
  useWorkSeen(run);
  const workspaceActions = useWorkspaceActions(run);
  const reply = drafts[key]?.prompt ?? '';
  const active = isActive(run);
  const previewRunning = useManagedPreview(run.id, !active && !integrated);
  const attempts = runs
    .filter((r) => r.taskId === run.taskId)
    .sort((a, b) => Date.parse(a.startedAt) - Date.parse(b.startedAt));
  const latest = latestAttempt(runs, run.taskId);
  const isLatest = latest?.id === run.id;
  // A retry of a turn a rewind undid would hand its work back to the agent.
  const retryable = isLatest && isRetryable(run) && !integrated && !run.rewind?.rewound;
  /** Resuming and switching start a new attempt, so only the latest unmerged task attempt offers them. */
  const limitActions = retryable && !run.liveSessionId;
  const sourceIdea = useTaskStore((state) =>
    state.tasks.find(
      (idea) =>
        idea.projectId === run.projectId && attempts.some((attempt) => attempt.id === idea.runId),
    ),
  );
  const currentProject = useProjectStore((s) => s.projects.find((p) => p.id === run.projectId));
  const limit = useMemo(() => usageLimitOf(run), [run]);
  const [limitHidden, setLimitHidden] = useState(() => limitBannerDismissed(run.id));
  useEffect(() => setLimitHidden(limitBannerDismissed(run.id)), [run.id]);
  const switchOptions = useLimitSwitchOptions(limit, currentProject);
  const title = taskTitle(
    sourceIdea?.rawPrompt ?? attempts[0]?.prompt ?? run.prompt,
    sourceIdea?.title,
    [run.projectPath, run.workspace],
  );
  /** Adds review or preview feedback to the follow-up draft, keeping what is typed. */
  const addToReply = (text: string, focus = false) => {
    const current = useExecutionStore.getState().drafts[key]?.prompt ?? '';
    draft(key, { prompt: appendFeedbackDraft(current, text, PROMPT_MAX_CHARS) });
    if (focus) document.getElementById('task-reply')?.focus();
  };
  // Questions an agent is deciding stay visible so the person can answer first.
  const pending = run.prompts?.filter((p) => p.status !== 'answered') ?? [];
  const isolated =
    !!run.workspace &&
    run.workspace.replaceAll('\\', '/').toLowerCase() !==
      run.projectPath.replaceAll('\\', '/').toLowerCase();
  const finished = !active && isDone(run);
  // The report covers every attempt, so it waits until the task's latest attempt ends.
  const reported = !active && isLatest && !!run.endedAt;
  useEffect(() => {
    if (tab === 'report' && !reported) setTab('result');
  }, [tab, reported]);
  const canContinue = isLatest && !!run.sessionId && run.status !== 'interrupted' && !integrated;
  const changes = useChangeStats([run])[run.id]?.value;
  const changedFiles = changes?.files;
  useEffect(() => {
    useWorkViewStore.getState().setViewing(run.id);
    return () => {
      if (useWorkViewStore.getState().viewing === run.id)
        useWorkViewStore.getState().setViewing(null);
    };
  }, [run.id]);
  const pullRequest = usePullRequestStore((state) => state.tracked[run.taskId]);
  const decision = pullRequestDecision(
    taskDecision(run, integrated, changedFiles),
    isLatest ? pullRequest : undefined,
  );
  const { followups, queueError, queueing, queueFollowUp, updateFollowUp } = useTaskFollowUps({
    run,
    draftKey: key,
    reply,
    canContinue,
    blocked: acting || submitting,
    busy: active,
    onError: setError,
  });
  const inspect = (section: string) => {
    if (section === 'resume') {
      document.getElementById('task-resume')?.focus();
    } else if (section === 'question' || section === 'recovery') {
      document
        .getElementById(section === 'question' ? 'task-questions' : 'task-recovery')
        ?.scrollIntoView({ block: 'center' });
      document
        .getElementById(section === 'question' ? 'task-questions' : 'task-recovery')
        ?.querySelector<HTMLElement>('button, input, textarea')
        ?.focus();
    } else {
      if (section === 'terminal') setTerminalOpen(true);
      else setTab(['integrate', 'verify', 'delivery'].includes(section) ? 'changes' : section);
      if (section === 'verify') setReviewSection('checks');
      if (section === 'delivery') setReviewSection('delivery');
      if (section === 'integrate') {
        setIntegrating(true);
        setReviewSection('delivery');
        requestAnimationFrame(() =>
          document.getElementById('task-merge')?.scrollIntoView({ block: 'start' }),
        );
      }
    }
  };
  const primaryAction = () => inspect(decision.section);
  // Review carries its own approve and merge actions, so a heading action that only leads
  // there steps aside while Review is open.
  const leadsToReview = ['changes', 'integrate', 'verify', 'delivery'].includes(decision.section);

  useEffect(() => {
    if (tab !== 'activity' || !detailsOpen || !isLatest || connections !== null) return;
    let alive = true;
    void listMcpServers(run.projectId)
      .then((servers) => {
        if (alive) setConnections(projectConnections(servers, run.projectId));
      })
      .catch((cause) => {
        if (alive) setError(describeError(cause));
      });
    return () => {
      alive = false;
    };
  }, [tab, detailsOpen, isLatest, connections, run.projectId]);
  const act = async (work: () => Promise<unknown>) => {
    if (acting) return;
    setActing(true);
    setError('');
    try {
      await work();
      await refresh();
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setActing(false);
    }
  };
  /** Start a fresh attempt at this task and follow it. */
  /** Picks up an interrupted attempt the person checked: its conversation, or a fresh attempt. */
  const resumeInterrupted = async (instructions: string) => {
    await releaseInterrupted(run.id);
    await refresh();
    if (run.sessionId) {
      await startContinuation(resumePrompt(instructions));
      return;
    }
    const id = await retryTask(run.id);
    await refresh();
    useExecutionStore.getState().select(id);
  };
  const retry = async (focus?: string, switchTo?: { agent: string; profileId: string | null }) => {
    if (retrying || submitting) return;
    setRetrying(true);
    setError('');
    try {
      const id = await retryTask(run.id, focus, switchTo);
      await refresh();
      useExecutionStore.getState().select(id);
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setRetrying(false);
    }
  };

  /** Starts the next attempt from this one with `prompt`; throws when it cannot. */
  const startContinuation = async (prompt: string, stopPreview = false) => {
    if (stopPreview) await stopPreviewTask(run.id);
    if (active)
      await stopAndSettle(
        run.id,
        async () => {
          await refresh();
          return useExecutionStore.getState().runs.find((r) => r.id === run.id);
        },
        { saved: 'follow-up', resumable: true },
      );
    if (latestAttempt(useExecutionStore.getState().runs, run.taskId)?.id !== run.id)
      throw new Error('A newer attempt exists. Open the latest result before continuing.');
    await start({
      projectId: run.projectId,
      projectName: run.projectName,
      projectPath: run.projectPath,
      agent: run.agent,
      prompt,
      isolated: false,
      previousRunId: run.id,
      connectionIds: drafts[key]?.connectionIds,
      reasoningEffort: drafts[key]?.reasoningEffort ?? undefined,
    });
  };
  const continueTask = async (stopPreview = false) => {
    if (!reply.trim() || acting || submitting || !canContinue) return;
    setActing(true);
    setError('');
    const prompt = reply.trim();
    try {
      await startContinuation(prompt, stopPreview);
      if (useExecutionStore.getState().drafts[key]?.prompt.trim() === prompt)
        draft(key, { prompt: '' });
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setActing(false);
    }
  };
  const sendFollowUp = () =>
    active || followups.length ? queueFollowUp() : continueTask(previewRunning);
  /** Continues the task with a prompt Jackalope wrote, leaving the reply draft alone. */
  const continueWith = async (prompt: string) => {
    if (acting || submitting) throw new Error('The task is already continuing.');
    setActing(true);
    setError('');
    try {
      await startContinuation(prompt, previewRunning);
    } finally {
      setActing(false);
    }
  };
  /** After a rewind: the turn's prompt goes back into the follow-up, below any draft. */
  const rewound = async ({ prompt }: { prompt: string }) => {
    addToReply(prompt, true);
    await refresh();
    const next = latestAttempt(useExecutionStore.getState().runs, run.taskId);
    if (next) useExecutionStore.getState().select(next.id);
  };
  /** Answers a question the attempt ended on by continuing the task with it. */
  const continueWithAnswer = (question: string, answer: string) =>
    continueWith(`You asked: ${question}\nMy answer: ${answer}`);
  const openLink = useCallback(async (href: string) => {
    try {
      await openInBrowser(href);
    } catch (cause) {
      setError(describeError(cause));
    }
  }, []);
  const copyResult = async () => {
    try {
      await navigator.clipboard.writeText(run.result);
      setNotice('Result copied.');
    } catch (cause) {
      setError(`Could not copy the result: ${describeError(cause)}`);
    }
  };
  const captureRecovery = () => {
    const id = useTaskStore.getState().addTask({
      projectId: run.projectId,
      title: `Continue: ${title}`.slice(0, 160),
      rawPrompt: recoveryHandoff(
        run,
        sourceIdea?.rawPrompt ?? attempts[0]?.prompt ?? run.prompt,
        reply,
      ),
      contextSelection: {
        workflowId: run.contextReceipt?.entries.find((e) => e.kind === 'workflow')?.id,
        inputValues: run.contract?.inputs,
        outcomes: (run.contract?.requirements ?? [])
          .filter((r) => !r.checkpoint)
          .map((r) => r.title),
      },
      connectionIds: run.connectionIds ?? undefined,
      assignedAgent: run.agent,
      status: 'backlog',
    });
    onCapture(id);
  };
  const outcomes = !!run.contract?.requirements.length && (
    <section className="task-review-section">
      <h3 className="font-medium">Requirements · {run.contract.requirements.length}</h3>
      <TaskOutcomes
        key={`${run.id}:${run.verification?.checkedAt ?? 'unchecked'}`}
        run={run}
        canReview={finished && isLatest && !integrated}
        onCorrect={(prompt) => addToReply(prompt)}
        onAdvance={async () => {
          await start({
            projectId: run.projectId,
            projectName: run.projectName,
            projectPath: run.projectPath,
            agent: run.agent,
            prompt:
              'Continue with the next agreed workflow step. Preserve completed work and report evidence for this step.',
            isolated: false,
            previousRunId: run.id,
            contextSelection: { advanceWorkflow: true },
          });
        }}
      />
    </section>
  );
  const evidence = !!(run.validationSteps?.length || run.screenshots?.length) && (
    <section className="task-review-section">
      <h3 className="font-medium">Agent evidence</h3>
      <ValidationJourney
        runId={run.id}
        steps={run.validationSteps ?? []}
        screenshots={run.screenshots ?? []}
      />
    </section>
  );
  if (run.detailsOmitted)
    return (
      <WorkspacePage className="task-detail" aria-busy="true">
        <WorkspaceHeading title={title} />
        <p role="status">Loading task…</p>
      </WorkspacePage>
    );
  return (
    <WorkspacePage className="task-detail">
      <div className="task-detail-navigation">
        <WorkspaceHeading
          title={title}
          titleRef={heading}
          description={
            active && !changedFiles ? undefined : (
              <span className="task-detail-status">
                {!active && (
                  <Badge appearance="plain" variant={decision.tone}>
                    {decision.label}
                  </Badge>
                )}
                {changes && changes.files > 0 && <ChangeSize stats={changes} />}
              </span>
            )
          }
        />
        {isLatest && !integrated && (
          <WorkFeedbackInbox
            key={`feedback:${run.taskId}`}
            taskId={run.taskId}
            onFeedback={(text) => addToReply(text)}
          />
        )}
        <div className="task-detail-utilities">
          {!active && isLatest && run.status === 'interrupted' && !integrated ? (
            <>
              <ResumeInterrupted
                id="task-resume"
                run={run}
                disabled={acting || submitting}
                onResume={resumeInterrupted}
              />
              <StopInterrupted run={run} disabled={acting || submitting} onStopped={refresh} />
            </>
          ) : !active && isLatest && !(tab === 'changes' && leadsToReview) ? (
            <Button
              disabled={acting || submitting}
              loading={acting}
              loadingLabel="Working…"
              onClick={() => void primaryAction()}
            >
              {decision.action}
            </Button>
          ) : null}
          <WorkSourceLink prompts={attempts.map((attempt) => attempt.prompt)} />
          {attempts.length > 1 && (
            <Select
              aria-label="Attempt history"
              value={run.id}
              onValueChange={(id) => useExecutionStore.getState().select(id)}
            >
              {attempts.map((attempt, index) => (
                <SelectItem key={attempt.id} value={attempt.id}>
                  Attempt {index + 1} · {statusLabel[attempt.status]}
                </SelectItem>
              ))}
            </Select>
          )}
          <Menu.Root>
            <Menu.Trigger asChild>
              <Button variant="outline" aria-label="More task actions">
                <MoreHorizontal size={20} />
              </Button>
            </Menu.Trigger>
            <Menu.Portal>
              <Menu.Content
                className="workspace-menu"
                align="end"
                sideOffset={8}
                collisionPadding={12}
              >
                {workspaceActions.editor && (
                  <Menu.Item
                    className="workspace-menu-item"
                    onSelect={workspaceActions.editor.onSelect}
                  >
                    <Code size={16} aria-hidden="true" />
                    {workspaceActions.editor.label}
                  </Menu.Item>
                )}
                {!!workspaceActions.more.length && (
                  <Menu.Sub>
                    <Menu.SubTrigger className="workspace-menu-item workspace-menu-sub">
                      <SquareArrowOutUpRight size={16} aria-hidden="true" />
                      Open in…
                      <ChevronRight size={14} aria-hidden="true" />
                    </Menu.SubTrigger>
                    <Menu.Portal>
                      <Menu.SubContent className="workspace-menu">
                        {workspaceActions.more.map((entry) => {
                          const Icon =
                            entry.id === 'copy-branch'
                              ? GitBranch
                              : entry.id === 'copy-path'
                                ? Copy
                                : Code;
                          return (
                            <Menu.Item
                              key={entry.id}
                              className="workspace-menu-item"
                              onSelect={entry.onSelect}
                            >
                              <Icon size={16} aria-hidden="true" />
                              {entry.label}
                            </Menu.Item>
                          );
                        })}
                      </Menu.SubContent>
                    </Menu.Portal>
                  </Menu.Sub>
                )}
                {!!run.result && (
                  <Menu.Item className="workspace-menu-item" onSelect={() => void copyResult()}>
                    <Copy size={16} aria-hidden="true" />
                    Copy output
                  </Menu.Item>
                )}
                <Menu.Item
                  className="workspace-menu-item"
                  onSelect={() => {
                    useWorkSignalsStore.getState().markUnread(run.taskId);
                    onBack();
                  }}
                >
                  <MailPlus size={16} aria-hidden="true" /> Mark unread
                </Menu.Item>
                <Menu.Separator className="menu-separator" />
                {finished && isLatest && (
                  <Menu.Item className="workspace-menu-item" onSelect={onSchedule}>
                    <CalendarClock size={16} aria-hidden="true" />
                    Make recurring…
                  </Menu.Item>
                )}
                <Menu.Item className="workspace-menu-item" onSelect={() => setContextOpen(true)}>
                  <BookOpen size={16} aria-hidden="true" />
                  Context…
                </Menu.Item>
                <Menu.Item
                  className="workspace-menu-item"
                  onSelect={() => {
                    setTab('activity');
                    setDetailsOpen(true);
                  }}
                >
                  <ListTree size={16} aria-hidden="true" />
                  Activity details
                </Menu.Item>
                {finished && isLatest && run.status === 'review' && (
                  <Menu.Item
                    className="workspace-menu-item"
                    disabled={acting || !!run.persistenceError}
                    onSelect={() => void act(() => markReviewed(run.id))}
                  >
                    <Check size={16} aria-hidden="true" /> Mark reviewed without opening
                  </Menu.Item>
                )}
              </Menu.Content>
            </Menu.Portal>
          </Menu.Root>
          <Dialog.Root open={contextOpen} onOpenChange={setContextOpen}>
            <DialogContent aria-describedby={undefined}>
              <DialogCloseButton />
              <DialogHeader title="Task context" />
              <WorkContextDetails run={run} />
            </DialogContent>
          </Dialog.Root>
        </div>
      </div>
      <div className="task-status-stack">
        <TaskComparison run={run} />
        <UnderstoodAs understanding={run.understanding} />
        <ReportedProblems problems={run.problems} />
        {active && (
          <TaskProgress
            run={run}
            integrated={integrated}
            pending={pending.length}
            onActivity={() => setTab('activity')}
            action={
              active ? (
                <div className="task-detail-utilities">
                  <SplitTaskButton
                    run={run}
                    onResult={(message, failed) => (failed ? setError : setNotice)(message)}
                  />
                  <Button
                    variant="outline"
                    disabled={acting || run.status === 'stopping'}
                    onClick={() => void act(() => stopTask(run.id))}
                  >
                    <Square size={14} />
                    Stop
                  </Button>
                </div>
              ) : undefined
            }
          />
        )}
      </div>
      <ActionError error={error || workspaceActions.error} />
      {notice && (
        <p role="status" className="task-muted">
          {notice}
        </p>
      )}
      {!run.liveSessionId && (
        <RewindUndoNotice runs={runs} taskId={run.taskId} onChanged={refresh} />
      )}
      {run.rewind?.rewound && (
        <InlineNotice>A rewind undid this turn. It stays here for reference.</InlineNotice>
      )}
      {!isLatest && latest && (
        <div className="task-notice">
          <span>You’re viewing an earlier attempt.</span>
          <Button variant="outline" onClick={() => useExecutionStore.getState().select(latest.id)}>
            Open latest result
          </Button>
        </div>
      )}
      <div id="task-recovery">
        <TaskSaveRecovery run={run} />
      </div>
      {run.dependencyInvalidated && (
        <InlineNotice tone="error">
          A predecessor was retried. Preserve this work and create a fresh feature plan before
          continuing or integrating.
        </InlineNotice>
      )}
      {run.error && limit && !limitHidden ? (
        <UsageLimitBanner
          runId={run.id}
          limit={limit}
          scheduledAt={run.resumeAtReset ? run.resumeAtReset.at * 1000 : null}
          scheduleError={run.resumeAtReset?.error}
          onResumeAtReset={
            limitActions ? () => void act(() => resumeAtReset(run.id, true)) : undefined
          }
          onCancelResume={
            run.resumeAtReset ? () => void act(() => resumeAtReset(run.id, false)) : undefined
          }
          accounts={limitActions ? switchOptions.accounts : []}
          agents={limitActions ? switchOptions.agents : []}
          onSwitch={(option) =>
            void retry(undefined, { agent: option.agent, profileId: option.profileId })
          }
          onRetry={limitActions && !run.resumeAtReset ? () => void retry() : undefined}
          onDismiss={() => setLimitHidden(true)}
          busy={acting || retrying}
        />
      ) : (
        run.error && (
          <TaskFailure
            message={run.error}
            kind={run.failureKind}
            agent={run.agent}
            preparation={run.preparation}
            retrying={retrying}
            onRetry={retryable ? (focus) => void retry(focus) : undefined}
            continuesProgress={
              !!run.quotaFailure && !!run.workspace && run.workspace !== run.projectPath
            }
            onInspect={() => setTab('activity')}
          />
        )
      )}
      <DesktopPermissionNotice key={run.id} run={run} />
      {!!pending.length && (
        <TaskQuestions>
          <h2 className="text-base">{active ? 'A decision needs you' : 'Questions left open'}</h2>
          {pending.map((p) => (
            <UserPromptCard
              key={p.id}
              runId={run.id}
              prompt={p}
              active={isRunning(run)}
              accountShown={active}
              onContinue={
                canContinue && !active
                  ? (answer) => continueWithAnswer(p.question, answer)
                  : undefined
              }
            />
          ))}
        </TaskQuestions>
      )}
      {/* The conversation stays on screen: any other section opens beside it as a panel
          where there is room, and takes its place where there is not. */}
      <Tabs.Root
        className="task-working-area"
        data-panel={tab !== 'result' || undefined}
        data-full={(tab !== 'result' && panelFull) || undefined}
        value={tab}
        onValueChange={setTab}
      >
        <div className="task-view-controls">
          <Tabs.List aria-label="Task sections">
            {[
              { value: 'result', label: 'Result' },
              { value: 'changes', label: 'Review' },
              { value: 'preview', label: 'Preview' },
              // What the work produced leads; the agent's screen follows, quieter. Activity
              // and Report open from the conversation and show as a tab only while open;
              // the terminal is a drawer under all of them.
              { value: 'screen', label: 'Screen', tool: true },
              ...(tab === 'activity' ? [{ value: 'activity', label: 'Activity', tool: true }] : []),
              ...(tab === 'report' && reported
                ? [{ value: 'report', label: 'Report', tool: true }]
                : []),
            ].map(({ value, label, tool }: { value: string; label: string; tool?: boolean }) => (
              <Tabs.Trigger key={value} value={value} data-tool={tool || undefined}>
                {label}
              </Tabs.Trigger>
            ))}
          </Tabs.List>
          <div className="task-view-actions">
            <Button
              variant="ghost"
              size="sm"
              className="task-terminal-toggle"
              aria-pressed={terminalOpen}
              aria-controls="task-terminal-drawer"
              onClick={() => setTerminalOpen((open) => !open)}
            >
              <SquareTerminal size={15} aria-hidden="true" />
              Terminal
            </Button>
            {tab !== 'result' && (
              <IconButton
                variant="ghost"
                className="task-panel-focus"
                label={panelFull ? 'Show the conversation beside this' : 'Give this the full width'}
                aria-pressed={panelFull}
                onClick={() => setPanelFull((current) => !current)}
              >
                {panelFull ? <Minimize2 size={16} /> : <Maximize2 size={16} />}
              </IconButton>
            )}
            {workspaceActions.popOut && isPopOutPane(tab) && (
              <PopOutButton pane={tab} onPopOut={workspaceActions.popOut} />
            )}
          </div>
        </div>
        <div className="result-canvas">
          <Tabs.Content value="result" forceMount className="task-result-column">
            {attempts
              .filter((attempt) => Date.parse(attempt.startedAt) < Date.parse(run.startedAt))
              .map((attempt, index) => (
                <Disclosure
                  key={attempt.id}
                  className={`my-3 task-exchange${attempt.rewind?.rewound ? ' rewound-turns-body' : ''}`}
                >
                  <DisclosureSummary>
                    Earlier exchange {index + 1} · {statusLabel[attempt.status]}
                    {attempt.rewind?.rewound ? ' · Rewound' : ''}
                  </DisclosureSummary>
                  <p className="task-request whitespace-pre-wrap">{attempt.prompt}</p>
                  <div className="task-turn-actions">
                    <EditFromHereButton
                      runs={runs}
                      run={attempt}
                      className="task-turn-action"
                      onRewound={rewound}
                    />
                  </div>
                  <Suspense fallback={<p>{attempt.result}</p>}>
                    <TaskMarkdown
                      content={attempt.result || 'No result recorded.'}
                      active={false}
                      onOpenLink={openLink}
                    />
                  </Suspense>
                  <TurnAdvisorNotes review={attempt.advisor} />
                </Disclosure>
              ))}
            <div className="task-exchange">
              {attempts.length > 1 && (
                <p className="task-request whitespace-pre-wrap">{run.prompt}</p>
              )}
              <div className="task-turn-actions">
                <EditFromHereButton
                  runs={runs}
                  run={run}
                  className="task-turn-action"
                  onRewound={rewound}
                />
              </div>
            </div>
            {!!run.screenshots?.length && (
              <figure className="result-preview">
                <ScreenshotPreview
                  key={`${run.screenshots.at(-1)?.id}:${imageAttempt}`}
                  runId={run.id}
                  screenshot={run.screenshots[run.screenshots.length - 1]}
                  onRetry={() => setImageAttempt((n) => n + 1)}
                />
                <figcaption className="task-muted">
                  {run.screenshots.at(-1)?.name} · Recorded by the agent
                </figcaption>
              </figure>
            )}
            {decision.action === 'Review plan' && canContinue && (
              <InlineNotice
                className="task-plan-notice"
                action={
                  <Button
                    variant="outline"
                    onClick={() => addToReply('Implement this plan.', true)}
                  >
                    Implement this plan
                  </Button>
                }
              >
                This is a plan. Nothing in the project has changed yet.
              </InlineNotice>
            )}
            {run.result ? (
              <div className="task-result-text">
                <Suspense
                  fallback={
                    <p role="status" className="task-muted">
                      Opening result…
                    </p>
                  }
                >
                  <TaskMarkdown content={run.result} active={active} onOpenLink={openLink} />
                </Suspense>
              </div>
            ) : active ? (
              <p className="task-muted ui-thinking-status" role="status">
                <ThinkingOrb state="breathing" size={20} aria-hidden="true" />
                Waiting for the agent’s output…
              </p>
            ) : (
              <p className="task-muted">
                No final output recorded. Review the workspace or activity to see where this attempt
                ended.
              </p>
            )}
            <TurnAdvisorNotes review={run.advisor} />
            {reported && (
              <Suspense fallback={null}>
                <TaskReportLink attempts={attempts} onOpen={() => setTab('report')} />
              </Suspense>
            )}
            <button type="button" className="task-activity-link" onClick={() => setTab('activity')}>
              See what the agent did
              <ChevronRight size={14} aria-hidden="true" />
            </button>
          </Tabs.Content>
          {((!active && run.workspace) || tab === 'changes') && (
            <Tabs.Content value="changes" forceMount hidden={tab !== 'changes'}>
              <ResultReview
                canApprove={isLatest && finished}
                visible={tab === 'changes'}
                section={reviewSection}
                onSectionChange={setReviewSection}
                onOpenPreview={() => setTab('preview')}
                outcomes={outcomes}
                evidence={evidence}
                key={run.id}
                run={run}
                unavailable={
                  integrated || active || !run.workspace ? (
                    <p className="task-muted">
                      {integrated
                        ? 'The reviewed patch and cleanup results are saved in the merge receipt.'
                        : active
                          ? 'Changes become available for review after this attempt stops.'
                          : 'No workspace was recorded for this attempt. Inspect its result and activity.'}
                    </p>
                  ) : undefined
                }
                onCorrect={canContinue ? (text) => addToReply(text, true) : undefined}
                onContinue={canContinue ? continueWith : undefined}
                delivery={
                  finished && (
                    <>
                      {isLatest && isolated && <TaskIntegration run={run} onApplied={applied} />}
                      <TaskDelivery
                        key={run.id}
                        run={run}
                        integrated={integrated}
                        allowSave={isLatest}
                        onFollowUp={canContinue ? (text) => addToReply(text, true) : undefined}
                        onHandoff={(text) => {
                          const id = useTaskStore.getState().addTask({
                            projectId: run.projectId,
                            title: `Deliver: ${title}`.slice(0, 160),
                            rawPrompt: text,
                            status: 'backlog',
                          });
                          onCapture(id);
                        }}
                      />
                    </>
                  )
                }
              />
            </Tabs.Content>
          )}
          {reported && (
            <Tabs.Content value="report">
              <Suspense
                fallback={
                  <p role="status" className="task-muted">
                    Opening report…
                  </p>
                }
              >
                <TaskReport attempts={attempts} changes={changes} />
              </Suspense>
            </Tabs.Content>
          )}
          <Tabs.Content value="activity">
            <DecisionTrail attempts={attempts} currentId={run.id} />
            <TaskActivity entries={run.activity} active={active} />
            <Disclosure
              open={detailsOpen}
              onToggle={(event) => setDetailsOpen(event.currentTarget.open)}
              className="my-4"
            >
              <DisclosureSummary>Task details</DisclosureSummary>
              <TaskRunDetails run={run} attempts={attempts} active={active} />
              {isLatest && (
                <Disclosure className="my-4">
                  <DisclosureSummary>Connections for the next step</DisclosureSummary>
                  <p className="task-muted">Changes apply to the next continuation.</p>
                  {connections?.map((server) => (
                    <label key={server.id} className="flex items-center gap-3 min-h-11">
                      <Checkbox
                        checked={(
                          drafts[key]?.connectionIds ??
                          run.connectionIds ??
                          connections.map((s) => s.id)
                        ).includes(server.id)}
                        onChange={(event) => {
                          const ids =
                            drafts[key]?.connectionIds ??
                            run.connectionIds ??
                            connections.map((s) => s.id);
                          draft(key, {
                            connectionIds: event.target.checked
                              ? [...ids, server.id]
                              : ids.filter((id) => id !== server.id),
                          });
                        }}
                      />
                      {server.name}
                    </label>
                  ))}
                  <Button
                    variant="outline"
                    onClick={() => {
                      useProjectStore.getState().selectProject(run.projectId);
                      setToolsOpen(true);
                    }}
                  >
                    Manage task connections
                  </Button>
                </Disclosure>
              )}
              {!active && !run.detailsOmitted && (
                <FeedbackTouchpoint
                  key={run.id}
                  runId={run.id}
                  paused={acting || integrating || !!reply.trim() || pending.length > 0}
                />
              )}
              {run.status === 'reviewed' && <TaskLearning key={`learning:${run.id}`} run={run} />}
              {!active && currentProject && (
                <WorkspaceReadiness
                  key={`readiness:${run.id}`}
                  project={currentProject}
                  path={run.workspace || run.projectPath}
                />
              )}
            </Disclosure>
          </Tabs.Content>
          <Tabs.Content value="screen">
            <AgentScreen run={run} visible={tab === 'screen'} />
          </Tabs.Content>
          <Tabs.Content value="preview">
            {!active && run.status !== 'interrupted' && run.workspace && !integrated ? (
              <TaskPreview
                key={`preview:${run.id}`}
                run={run}
                onFeedback={canContinue ? (text) => addToReply(text, true) : undefined}
              />
            ) : (
              <p className="task-muted">
                {integrated
                  ? 'These changes are integrated. Start a new task from the updated project to preview further changes.'
                  : 'Finish or stop work before trying this result.'}
              </p>
            )}
          </Tabs.Content>
        </div>
        {/* The terminal sits under whichever view is open, so a command runs beside the
            conversation or the review. Once opened it stays mounted, so closing the drawer
            does not end its session. */}
        {terminalSeen && (
          <section
            id="task-terminal-drawer"
            className="task-terminal-drawer"
            aria-label="Terminal"
            hidden={!terminalOpen}
          >
            <header>
              <h3>Terminal</h3>
              {workspaceActions.popOut && (
                <PopOutButton pane="terminal" onPopOut={workspaceActions.popOut} />
              )}
              <IconButton
                variant="ghost"
                label="Close terminal"
                onClick={() => setTerminalOpen(false)}
              >
                <X size={16} />
              </IconButton>
            </header>
            <Suspense fallback={<p>Loading terminal…</p>}>
              <TaskTerminal run={run} />
            </Suspense>
          </section>
        )}
      </Tabs.Root>
      {isLatest && (
        <TaskFollowUpPanel
          run={run}
          active={active}
          integrated={integrated}
          canContinue={canContinue}
          previewRunning={previewRunning}
          reply={reply}
          followups={followups}
          queueError={queueError}
          queueing={queueing}
          acting={acting}
          submitting={submitting}
          onReply={(text) => draft(key, { prompt: text })}
          effort={drafts[key]?.reasoningEffort ?? null}
          onEffort={(value) => draft(key, { reasoningEffort: value })}
          onSend={() => void sendFollowUp()}
          onStopAndSend={() => void queueFollowUp(true)}
          onUpdate={(id, action) => void updateFollowUp(id, action)}
          onRecover={captureRecovery}
        />
      )}
      {toolsOpen && (
        <Suspense fallback={null}>
          <TaskTools
            onClose={() => {
              setToolsOpen(false);
              void listMcpServers(run.projectId)
                .then((servers) => setConnections(projectConnections(servers, run.projectId)))
                .catch((cause) => setError(describeError(cause)));
            }}
          />
        </Suspense>
      )}
    </WorkspacePage>
  );
}
