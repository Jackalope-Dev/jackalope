import { isActive } from '@jackalope/contracts/runs';
import { Badge, Button, IconButton, Select, SelectItem } from '@jackalope/ui';
import {
  AlertTriangle,
  ArrowRight,
  Bell,
  CheckCheck,
  CheckCircle2,
  ChevronDown,
  CircleAlert,
  GitPullRequest,
  LifeBuoy,
  type LucideIcon,
  MessageCircleQuestion,
  PauseCircle,
  Plus,
  Sparkles,
  StopCircle,
} from 'lucide-react';
import { useEffect, useId, useMemo, useRef, useState } from 'react';
import { useResolvedKeybindings } from '../../hooks/useKeybindings';
import { navigateWorkspace } from '../../lib/app-events';
import { buildCatchUp, type CatchUpDecision, catchUpHeadline } from '../../lib/catch-up';
import { displayBinding } from '../../lib/keybindings';
import { liveWork } from '../../lib/live-work';
import { pullRequestPhaseView } from '../../lib/pull-requests';
import type { TaskRun } from '../../lib/run-types';
import { type WorkItem, workPresence } from '../../lib/task-collection';
import { openWork, useAllRuns, useWorkspaceWork, workProjectId } from '../../lib/work-selection';
import { compactElapsed, signalKey } from '../../lib/work-signals';
import { projectSummaries } from '../../lib/workspace-overview';
import { useActivityStore } from '../../stores/activityStore';
import { useAgentConfigStore } from '../../stores/agentConfigStore';
import { useCapacityStore } from '../../stores/capacityStore';
import { type CompanionNotice, sortNotices, useCompanionStore } from '../../stores/companionStore';
import { useLiveSessionStore } from '../../stores/liveSessionStore';
import { useManagedTaskStore } from '../../stores/managedTaskStore';
import {
  isAgentAllowedForProject,
  isGeneralProject,
  type Project,
  useProjectStore,
} from '../../stores/projectStore';
import { usePullRequestStore } from '../../stores/pullRequestStore';
import { useChangeStats, useWorkSignalsStore } from '../../stores/workSignalsStore';
import { useWorkViewStore } from '../../stores/workViewStore';
import { AgentStack, LatestAgent } from '../agents/AgentAvatar';
import { LiveWorkRow } from '../overview/LiveWorkRow';
import { ProjectStatusList } from '../overview/ProjectStatusList';
import { ProjectMark } from '../projects/ProjectMark';
import { UserPromptCard } from '../tasks/UserPromptCard';
import { Picture } from '../tasks/WorkCatchUp';
import { WorkspaceHeading } from '../ui/WorkspaceHeading';
import { WorkspacePage } from '../ui/WorkspacePage';
import { allowanceAlerts, companionAlerts } from './inbox-alerts';
import './inbox.css';

/** Results from the last few days that the person has not opened yet. */
const RECENT_MS = 3 * 24 * 60 * 60_000;
const PICTURE_LIMIT = 4;
/** Running rows the rail lists before the rest fold behind "N more running". */
const RUNNING_LIMIT = 5;
/** How long a card that stopped waiting stays to fold away; matches --motion-slow. */
const LEAVE_MS = 320;

const decisionKinds: Record<
  CatchUpDecision['kind'],
  { label: string; icon: LucideIcon; tone: 'accent' | 'warning' | 'success' }
> = {
  question: { label: 'Question', icon: MessageCircleQuestion, tone: 'accent' },
  review: { label: 'Ready to review', icon: CheckCheck, tone: 'success' },
  'failed-check': { label: 'Check failed', icon: AlertTriangle, tone: 'warning' },
  'pull-request': { label: 'Pull request', icon: GitPullRequest, tone: 'warning' },
  recovery: { label: 'Needs recovery', icon: LifeBuoy, tone: 'warning' },
  stopped: { label: 'Stopped', icon: StopCircle, tone: 'warning' },
  paused: { label: 'Paused', icon: PauseCircle, tone: 'accent' },
  other: { label: 'Needs you', icon: CircleAlert, tone: 'accent' },
};

const riskBadge = { medium: 'warning', high: 'danger' } as const;
const riskLabel = { medium: 'Medium risk', high: 'High risk' } as const;

const alertIcon: Record<CompanionNotice['kind'], LucideIcon> = {
  attention: CircleAlert,
  success: Sparkles,
  info: Bell,
};

/** When the item last produced something: a finished run, a conversation reply or its date. */
function activityTime(item: WorkItem) {
  return item.run?.endedAt ?? item.session?.updatedAt ?? item.date;
}

function ago(time: string | undefined, now: number) {
  if (!time) return '';
  const elapsed = compactElapsed(time, now);
  return elapsed ? (elapsed === '<1m' ? 'just now' : `${elapsed} ago`) : '';
}

function ProjectTag({ project }: { project?: Project }) {
  if (!project) return null;
  return (
    <span className="inbox-project">
      <ProjectMark project={project} />
      <span>{project.name}</span>
    </span>
  );
}

/**
 * One call waiting on the person. Every card is the same height at a given width: one
 * line each for what it is and its title, and two for the call; the rest opens in place.
 * A question the agent is still waiting on is answered here with the conversation's own
 * question component.
 */
function DecisionCard({
  decision,
  project,
  now,
  run,
  leaving,
}: {
  decision: CatchUpDecision;
  project?: Project;
  now: number;
  /** The attempt a waiting question belongs to. */
  run?: TaskRun;
  /** Stopped waiting: folds away, then leaves the list. */
  leaving?: boolean;
}) {
  const id = useId();
  const [open, setOpen] = useState(false);
  const kind = decisionKinds[decision.kind];
  const KindIcon = kind.icon;
  const presence = workPresence(decision.item);
  const question = decision.question;
  // An ended attempt takes its answer with the follow-up that continues it, in the work.
  const answerHere = !!question && !!run && isActive(run);
  const facts = [decision.changes, ...decision.evidence].filter(Boolean);
  const risk = decision.risk.level === 'medium' || decision.risk.level === 'high';
  return (
    <li
      className="inbox-decision-slot"
      data-leaving={leaving || undefined}
      aria-hidden={leaving || undefined}
      inert={leaving || undefined}
    >
      <div className="inbox-decision-clip">
        <article
          className="inbox-decision"
          data-tone={
            decision.kind === 'pull-request' && decision.item.stage === 'review'
              ? 'success'
              : kind.tone
          }
          data-open={open || undefined}
          aria-labelledby={`${id}-title`}
        >
          <div className="inbox-decision-row">
            <span className="inbox-decision-kind" title={decision.label ?? kind.label}>
              <KindIcon size={16} aria-hidden="true" />
            </span>
            <div className="inbox-decision-text">
              {/* The title opens the work; the button beside it is the one call to act on. */}
              <h3 id={`${id}-title`}>
                <button
                  type="button"
                  className="inbox-decision-title"
                  onClick={() => openWork(decision.item)}
                >
                  {decision.title}
                </button>
              </h3>
              <p className="inbox-decision-summary">
                <span className="inbox-decision-meta">
                  <span className="inbox-kind">{decision.label ?? kind.label}</span>
                  <ProjectTag project={project} />
                  <time dateTime={activityTime(decision.item)}>
                    {ago(activityTime(decision.item), now)}
                  </time>
                </span>
                <span className="inbox-decision-line">
                  {decision.decision} <span>{facts.join(' · ')}</span>
                </span>
              </p>
            </div>
            <div className="inbox-decision-actions">
              <LatestAgent agents={presence.agents} state={presence.state} size="xs" />
              {answerHere ? (
                <Button
                  variant="secondary"
                  size="sm"
                  className="inbox-decision-action"
                  aria-expanded={open}
                  aria-controls={`${id}-more`}
                  onClick={() => setOpen((current) => !current)}
                >
                  {decision.action}
                  <ChevronDown size={14} aria-hidden="true" className="inbox-decision-chevron" />
                </Button>
              ) : (
                <>
                  <Button
                    variant="secondary"
                    size="sm"
                    className="inbox-decision-action"
                    onClick={() => openWork(decision.item)}
                  >
                    {question ? 'Open to answer' : decision.action}
                  </Button>
                  <IconButton
                    variant="ghost"
                    className="inbox-decision-toggle"
                    label="Details"
                    aria-expanded={open}
                    aria-controls={`${id}-more`}
                    onClick={() => setOpen((current) => !current)}
                  >
                    <ChevronDown size={14} aria-hidden="true" className="inbox-decision-chevron" />
                  </IconButton>
                </>
              )}
            </div>
          </div>
          {open && (
            <div id={`${id}-more`} className="inbox-decision-more">
              {answerHere && question ? (
                <UserPromptCard runId={question.runId} prompt={question.prompt} active />
              ) : (
                <>
                  <p className="inbox-decision-call">{decision.decision}</p>
                  <ul className="inbox-decision-facts">
                    {facts.map((fact) => (
                      <li key={fact}>{fact}</li>
                    ))}
                  </ul>
                </>
              )}
              {/* Low risk is the usual case and goes unsaid; a known risk is named with its reason. */}
              {risk && (
                <p className="inbox-risk">
                  <Badge variant={riskBadge[decision.risk.level as 'medium' | 'high']}>
                    {riskLabel[decision.risk.level as 'medium' | 'high']}
                  </Badge>
                  <span>{decision.risk.reason}</span>
                </p>
              )}
              {decision.suggestion && !answerHere && (
                <p className="inbox-suggestion">
                  <Sparkles size={14} aria-hidden="true" />
                  {decision.suggestion}
                </p>
              )}
            </div>
          )}
        </article>
      </div>
    </li>
  );
}

/**
 * The waiting list with the cards that just stopped waiting kept in place for one exit
 * animation, whatever resolved them: an answer sent here, a merge, or the agent moving on.
 * `scope` changing (another project filter) swaps the list without animating.
 */
function useResolvingDecisions(decisions: CatchUpDecision[], scope: string) {
  const previous = useRef({ decisions, scope });
  const timers = useRef(new Set<ReturnType<typeof setTimeout>>());
  const [leaving, setLeaving] = useState<{ decision: CatchUpDecision; index: number }[]>([]);
  useEffect(() => {
    const before = previous.current;
    previous.current = { decisions, scope };
    if (before.scope !== scope) {
      setLeaving([]);
      return;
    }
    const waiting = new Set(decisions.map((decision) => decision.item.id));
    const gone = before.decisions.flatMap((decision, index) =>
      waiting.has(decision.item.id) ? [] : [{ decision, index }],
    );
    if (!gone.length || window.matchMedia('(prefers-reduced-motion: reduce)').matches) return;
    setLeaving((current) => [
      ...current.filter((entry) => !waiting.has(entry.decision.item.id)),
      ...gone,
    ]);
    const timer = setTimeout(() => {
      timers.current.delete(timer);
      setLeaving((current) => current.filter((entry) => !gone.includes(entry)));
    }, LEAVE_MS);
    timers.current.add(timer);
  }, [decisions, scope]);
  useEffect(() => {
    const pending = timers.current;
    return () => {
      for (const timer of pending) clearTimeout(timer);
    };
  }, []);
  return useMemo(() => {
    const waiting = new Set(decisions.map((decision) => decision.item.id));
    const list = decisions.map((decision) => ({ decision, leaving: false }));
    for (const entry of [...leaving].sort((a, b) => a.index - b.index))
      if (!waiting.has(entry.decision.item.id))
        list.splice(Math.min(entry.index, list.length), 0, {
          decision: entry.decision,
          leaving: true,
        });
    return list;
  }, [decisions, leaving]);
}

function AlertRow({
  notice,
  unread,
  onRead,
}: {
  notice: CompanionNotice;
  unread: boolean;
  onRead: () => void;
}) {
  const Icon = alertIcon[notice.kind];
  return (
    <li className="inbox-alert" data-kind={notice.kind} data-unread={unread || undefined}>
      <span className="inbox-alert-icon" aria-hidden="true">
        <Icon size={16} />
      </span>
      <div className="inbox-alert-text">
        <p className="inbox-alert-title">
          {notice.title}
          {unread && <Badge variant="accent">New</Badge>}
        </p>
        {notice.detail && <p className="inbox-alert-detail">{notice.detail}</p>}
        {(notice.onOpen || notice.onDismiss) && (
          <div className="inbox-alert-actions">
            {notice.onOpen && (
              <Button
                size="sm"
                variant="outline"
                onClick={() => {
                  onRead();
                  notice.onOpen?.();
                }}
              >
                {notice.actionLabel ?? 'Open'}
              </Button>
            )}
            {notice.onDismiss && (
              <Button size="sm" variant="ghost" onClick={notice.onDismiss}>
                Dismiss
              </Button>
            )}
          </div>
        )}
      </div>
    </li>
  );
}

function WorkRow({ item, project, detail }: { item: WorkItem; project?: Project; detail: string }) {
  const presence = workPresence(item);
  return (
    <li>
      <button type="button" className="inbox-work-row" onClick={() => openWork(item)}>
        <AgentStack agents={presence.agents} state={presence.state} />
        <span className="inbox-work-text">
          <span className="inbox-work-title">{item.title}</span>
          <span className="inbox-work-detail">
            {project && (
              <span className="inbox-work-project">
                <ProjectMark project={project} />
                {project.name}
              </span>
            )}
            {detail}
          </span>
        </span>
        <ArrowRight size={14} aria-hidden="true" className="inbox-work-arrow" />
      </button>
    </li>
  );
}

/**
 * Inbox: the workspace's home. Everything waiting on the person across projects, with
 * what is running and how each project stands beside it. Decisions come from recorded
 * work (questions, failed checks, results to review), alerts from the app's own notices
 * and account allowances. Nothing here is synthesised; empty sections are left out.
 */
export function InboxPage({ onNewWork }: { onNewWork: () => void }) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 60_000);
    return () => clearInterval(timer);
  }, []);
  // Needs-you work is listed here, so the companion does not pop up about it too.
  useEffect(() => {
    useCompanionStore.getState().setOnWorkList(true);
    return () => useCompanionStore.getState().setOnWorkList(false);
  }, []);
  const fetchCapacity = useCapacityStore((state) => state.fetch);
  useEffect(() => {
    void fetchCapacity();
  }, [fetchCapacity]);

  const [projectFilter, setProjectFilter] = useState('all');
  const projects = useProjectStore((state) => state.projects);
  const allWork = useWorkspaceWork();
  const queue = useManagedTaskStore((state) => state.queue);
  const seen = useWorkSignalsStore((state) => state.seen);
  const signalsSince = useWorkSignalsStore((state) => state.since);
  const allRuns = useAllRuns();
  const sources = useCompanionStore((state) => state.sources);
  const readIds = useCompanionStore((state) => state.readIds);
  const records = useCapacityStore((state) => state.records);
  const sessions = useLiveSessionStore((state) => state.sessions);
  const schedules = useActivityStore((state) => state.schedules);
  const enabledAgents = useAgentConfigStore((state) => state.enabledAgents);
  const pullRequests = usePullRequestStore((state) => state.tracked);
  const previews = useActivityStore((state) => state.previews);
  const [allRunning, setAllRunning] = useState(false);

  const projectById = useMemo(() => new Map(projects.map((p) => [p.id, p])), [projects]);
  const projectOf = (item: WorkItem) => {
    const id = workProjectId(item);
    return id ? projectById.get(id) : undefined;
  };
  const work = useMemo(
    () =>
      projectFilter === 'all'
        ? allWork
        : allWork.filter((item) => workProjectId(item) === projectFilter),
    [allWork, projectFilter],
  );

  const waitingRuns = work
    .filter((item) => item.stage === 'attention' || item.stage === 'review')
    .map((item) => item.run);
  const stats = useChangeStats(waitingRuns);
  const changedFiles = useMemo(
    () => Object.fromEntries(Object.entries(stats).map(([id, entry]) => [id, entry.value.files])),
    [stats],
  );
  const since = useMemo(() => {
    return new Date(Math.max(Date.parse(signalsSince) || 0, now - RECENT_MS)).toISOString();
  }, [now, signalsSince]);
  // The catch-up summary is empty unless something is new; reading it from the start of
  // time lists every decision still waiting, and the recent window gives unread results.
  const catchUp = useMemo(() => {
    const input = {
      items: work,
      runs: allRuns,
      queue,
      seen,
      changedFiles,
    };
    return {
      waiting: buildCatchUp({ ...input, since: '', always: true })?.waiting ?? [],
      recent: buildCatchUp({ ...input, since }),
    };
  }, [work, allRuns, queue, since, seen, changedFiles]);
  const decisions = catchUp.waiting;
  const cards = useResolvingDecisions(decisions, projectFilter);
  const runById = useMemo(() => new Map(allRuns.map((run) => [run.id, run])), [allRuns]);
  const happened = catchUp.recent?.happened ?? [];
  const moreHappened = catchUp.recent?.moreHappened ?? 0;
  const live = useMemo(
    () => liveWork({ items: allWork, runs: allRuns, sessions, queue, schedules }),
    [allWork, allRuns, sessions, queue, schedules],
  );
  // Running work waiting on an answer is listed under Needs you instead.
  const running = useMemo(
    () =>
      live.filter(
        (entry) => !entry.waiting && (projectFilter === 'all' || entry.projectId === projectFilter),
      ),
    [live, projectFilter],
  );
  // Previews start and stop with the work around them, so re-read them when that changes.
  const liveKey = live.map((entry) => entry.key).join();
  useEffect(() => {
    void liveKey;
    void useActivityStore.getState().refreshPreviews();
  }, [liveKey]);
  // General holds work without a project; it is listed only once it has some.
  const summaries = useMemo(
    () =>
      projectSummaries({ projects, items: allWork, live, runs: allRuns, pullRequests, previews })
        .filter((entry) => !isGeneralProject(entry.project) || entry.lastActivity || entry.drafts)
        .filter((entry) => projectFilter === 'all' || entry.project.id === projectFilter),
    [projects, allWork, live, allRuns, pullRequests, previews, projectFilter],
  );
  const othersTurn = work.filter((item) => item.stage === 'inReview');

  const alerts = useMemo(() => {
    const enabled = (agent: string) =>
      (enabledAgents[agent] ?? true) &&
      (projectFilter === 'all' || isAgentAllowedForProject(projectById.get(projectFilter), agent));
    return sortNotices([
      ...companionAlerts(sources),
      ...allowanceAlerts(records, enabled, now, () => navigateWorkspace('usage')),
    ]);
  }, [sources, records, enabledAgents, projectFilter, projectById, now]);
  const unreadAlerts = alerts.filter((notice) => !readIds.includes(notice.id));
  const markAlertsRead = (ids: string[]) => useCompanionStore.getState().markRead(ids);
  const markResultsRead = () => {
    const { markSeen } = useWorkSignalsStore.getState();
    for (const event of happened) markSeen(signalKey(event.item), false);
  };

  const bindings = useResolvedKeybindings();
  const nextKey = bindings.nextNeedsYou ? displayBinding(bindings.nextNeedsYou) : '';
  const caughtUp = decisions.length === 0 && unreadAlerts.length === 0;
  const scopeName = projectFilter === 'all' ? '' : projectById.get(projectFilter)?.name;
  const headline = caughtUp
    ? `You're all caught up${scopeName ? ` in ${scopeName}` : ''}.`
    : [
        decisions.length ? catchUpHeadline(decisions) : '',
        unreadAlerts.length
          ? `${unreadAlerts.length} new ${unreadAlerts.length === 1 ? 'alert' : 'alerts'}.`
          : '',
      ]
        .filter(Boolean)
        .join(' ');
  const pictures = happened.filter((event) => event.picture).slice(0, PICTURE_LIMIT);

  const needsSection = cards.length > 0 && (
    <section key="needs" className="inbox-section" aria-labelledby="inbox-needs">
      <div className="inbox-section-heading">
        <h2 id="inbox-needs" className="inbox-section-title">
          Needs you <span className="inbox-count">{decisions.length}</span>
        </h2>
        {nextKey && (
          <p className="inbox-key-hint">
            <kbd>{nextKey}</kbd> opens the next one
          </p>
        )}
      </div>
      <ol className="inbox-decisions">
        {cards.map(({ decision, leaving }) => (
          <DecisionCard
            key={decision.item.id}
            decision={decision}
            project={projectOf(decision.item)}
            now={now}
            run={decision.question ? runById.get(decision.question.runId) : undefined}
            leaving={leaving}
          />
        ))}
      </ol>
    </section>
  );

  const resultsSection = happened.length > 0 && (
    <section key="results" className="inbox-section" aria-labelledby="inbox-results">
      <div className="inbox-section-heading">
        <h2 id="inbox-results" className="inbox-section-title">
          New results <span className="inbox-count">{happened.length}</span>
        </h2>
        <Button size="sm" variant="ghost" onClick={markResultsRead}>
          Mark all read
        </Button>
      </div>
      {pictures.length > 0 && (
        <div className="inbox-pictures catch-up-pictures">
          {pictures.map((event) =>
            event.picture ? (
              <Picture
                key={event.item.id}
                picture={event.picture}
                title={event.title}
                onOpen={() => openWork(event.item)}
              />
            ) : null,
          )}
        </div>
      )}
      <ol className="inbox-timeline">
        {happened.map((event) => (
          <li key={event.item.id} data-tone={event.tone}>
            <button type="button" onClick={() => openWork(event.item)}>
              <span className="inbox-timeline-line">
                <strong>{event.title}</strong>
                <time dateTime={activityTime(event.item)}>
                  {ago(activityTime(event.item), now)}
                </time>
              </span>
              <span className="inbox-timeline-outcome">
                {/[.!?…]$/.test(event.outcome) ? event.outcome : `${event.outcome}.`}
                {event.detail ? ` ${event.detail}` : ''}
              </span>
              <ProjectTag project={projectOf(event.item)} />
            </button>
          </li>
        ))}
      </ol>
      {moreHappened > 0 && (
        <p className="inbox-note">
          {moreHappened} more in{' '}
          <Button
            size="sm"
            variant="ghost"
            onClick={() => useWorkViewStore.getState().setScope('all')}
          >
            All work
          </Button>
        </p>
      )}
    </section>
  );

  const alertsSection = alerts.length > 0 && (
    <section key="alerts" className="inbox-section" aria-labelledby="inbox-alerts">
      <div className="inbox-section-heading">
        <h2 id="inbox-alerts" className="inbox-section-title">
          Alerts <span className="inbox-count">{alerts.length}</span>
        </h2>
        {unreadAlerts.length > 0 && (
          <Button
            size="sm"
            variant="ghost"
            onClick={() => markAlertsRead(unreadAlerts.map((notice) => notice.id))}
          >
            Mark all read
          </Button>
        )}
      </div>
      <div className="inbox-panel">
        <ul className="inbox-alerts">
          {alerts.map((notice) => (
            <AlertRow
              key={notice.id}
              notice={notice}
              unread={!readIds.includes(notice.id)}
              onRead={() => markAlertsRead([notice.id])}
            />
          ))}
        </ul>
      </div>
    </section>
  );

  const shownRunning = allRunning ? running : running.slice(0, RUNNING_LIMIT);
  const moreRunning = running.length - shownRunning.length;
  const runningSection = (
    <section key="running" className="inbox-section" aria-labelledby="inbox-running">
      <h2 id="inbox-running" className="inbox-section-title">
        Running now <span className="inbox-count">{running.length}</span>
      </h2>
      <div className="inbox-panel">
        {running.length > 0 ? (
          <ul className="inbox-work">
            {shownRunning.map((entry) => (
              <LiveWorkRow
                key={entry.key}
                entry={entry}
                project={entry.projectId ? projectById.get(entry.projectId) : undefined}
                now={now}
              />
            ))}
          </ul>
        ) : (
          <p className="inbox-panel-quiet">Nothing is running right now.</p>
        )}
        {moreRunning > 0 && (
          <button type="button" className="inbox-panel-more" onClick={() => setAllRunning(true)}>
            <span>{moreRunning} more running</span>
            <ChevronDown size={14} aria-hidden="true" />
          </button>
        )}
      </div>
    </section>
  );

  const projectsSection = summaries.length > 0 && (
    <section key="projects" className="inbox-section" aria-labelledby="inbox-projects">
      <h2 id="inbox-projects" className="inbox-section-title">
        Projects <span className="inbox-count">{summaries.length}</span>
      </h2>
      <ProjectStatusList summaries={summaries} now={now} />
    </section>
  );

  const othersSection = othersTurn.length > 0 && (
    <section key="others" className="inbox-section" aria-labelledby="inbox-others">
      <h2 id="inbox-others" className="inbox-section-title">
        <GitPullRequest size={16} aria-hidden="true" />
        Waiting on others <span className="inbox-count">{othersTurn.length}</span>
      </h2>
      <div className="inbox-panel">
        <ul className="inbox-work">
          {othersTurn.map((item) => (
            <WorkRow
              key={item.id}
              item={item}
              project={projectOf(item)}
              detail={
                item.pullRequest
                  ? pullRequestPhaseView(item.pullRequest.phase, item.pullRequest.provider).label
                  : item.statusLabel || 'In review'
              }
            />
          ))}
        </ul>
      </div>
    </section>
  );

  const calm = (
    <div key="calm" className="inbox-calm" role="status">
      <span className="inbox-calm-mark" aria-hidden="true">
        <CheckCircle2 size={28} />
      </span>
      <div>
        <h2>Nothing waiting on you{scopeName ? ` in ${scopeName}` : ''}</h2>
        <p>Questions, results to review and alerts from every project collect here.</p>
      </div>
      <Button onClick={onNewWork}>
        <Plus size={16} aria-hidden="true" />
        New work
      </Button>
    </div>
  );
  const waiting = [needsSection, resultsSection].filter(Boolean);
  const main = waiting.length ? waiting : [calm];
  const aside = [alertsSection, runningSection, projectsSection, othersSection].filter(Boolean);

  return (
    <WorkspacePage className="inbox-page" aria-labelledby="inbox-title">
      <WorkspaceHeading
        title={<span id="inbox-title">Inbox</span>}
        description={headline}
        action={
          projects.length > 1 && (
            <Select
              value={projectFilter}
              onValueChange={setProjectFilter}
              aria-label="Project"
              className="inbox-project-filter"
            >
              <SelectItem value="all">All projects</SelectItem>
              {projects.map((project) => (
                <SelectItem key={project.id} value={project.id}>
                  {project.name}
                </SelectItem>
              ))}
            </Select>
          )
        }
      />

      <div className="inbox-grid">
        <div className="inbox-main">{main}</div>
        <div className="inbox-aside">{aside}</div>
      </div>
    </WorkspacePage>
  );
}
