import { CheckCircle2, GitPullRequest } from 'lucide-react';
import { type KeyboardEvent, type ReactNode, useEffect, useRef } from 'react';
import type { CatchUpDecision } from '../../lib/catch-up';
import type { LiveEntry } from '../../lib/live-work';
import { pullRequestPhaseView } from '../../lib/pull-requests';
import type { WorkItem } from '../../lib/task-collection';
import { openWork, workProjectId, workTarget } from '../../lib/work-selection';
import { compactElapsed } from '../../lib/work-signals';
import { useExecutionStore } from '../../stores/executionStore';
import { useLiveSessionStore } from '../../stores/liveSessionStore';
import { useManagedTaskStore } from '../../stores/managedTaskStore';
import { LatestAgent } from '../agents/AgentAvatar';
import { openLiveEntry } from '../overview/LiveWorkRow';
import { activityTime, ago, decisionKinds, decisionTone } from './decision-kinds';
import { useInboxWork } from './useInboxWork';
import './inbox-queue.css';

/** How long settled work stays up before the queue opens the next call. */
const ADVANCE_MS = 1200;

/** Arrow keys walk the queue's rows, so a run of decisions needs no pointer. */
function moveFocus(event: KeyboardEvent<HTMLElement>) {
  if (event.key !== 'ArrowDown' && event.key !== 'ArrowUp') return;
  const rows = [...event.currentTarget.querySelectorAll<HTMLButtonElement>('.queue-row')];
  const at = rows.indexOf(document.activeElement as HTMLButtonElement);
  const next = rows[at + (event.key === 'ArrowDown' ? 1 : -1)];
  if (at < 0 || !next) return;
  event.preventDefault();
  next.focus();
}

function Section({
  id,
  title,
  count,
  hint,
  children,
}: {
  id: string;
  title: string;
  count: number;
  hint?: ReactNode;
  children: ReactNode;
}) {
  return (
    <section className="queue-section" aria-labelledby={id}>
      <h2 id={id} className="queue-heading">
        <span>{title}</span>
        <span className="queue-count">{count}</span>
        {hint}
      </h2>
      <ul className="queue-rows">{children}</ul>
    </section>
  );
}

/**
 * The sidebar's Inbox reading: every project's work in the order it needs the person.
 * What waits on them leads, then what is running, then what waits on someone else. A row
 * opens its work beside the queue, so the list stays put while they work down it.
 */
export function InboxQueue({ hint, onOpen }: { hint?: string; onOpen: () => void }) {
  const { now, projectById, decisions, running, othersTurn } = useInboxWork();
  const selectedRun = useExecutionStore((state) => state.selectedId);
  const selectedSession = useLiveSessionStore((state) => state.selectedId);
  const selectedManaged = useManagedTaskStore((state) => state.selectedId);
  const isOpen = (item?: WorkItem) => {
    if (!item) return false;
    const target = workTarget(item);
    return target.plan
      ? target.plan === selectedManaged
      : target.conversation
        ? target.conversation === selectedSession
        : !!target.task && target.task === selectedRun;
  };
  const projectName = (item: WorkItem) => {
    const id = workProjectId(item);
    return id ? projectById.get(id)?.name : undefined;
  };
  const open = (item: WorkItem) => {
    openWork(item);
    onOpen();
  };
  // Working down the queue: once the open call is settled (answered, merged, or the agent
  // moved on), the one that took its place opens after a beat. Opening something else in
  // the meantime cancels it, and Back returns to the settled work.
  const openId = decisions.find((decision) => isOpen(decision.item))?.item.id;
  const selection = `${selectedRun}:${selectedSession}:${selectedManaged}`;
  const before = useRef<{ ids: string[]; openId?: string; selection: string }>({
    ids: [],
    selection,
  });
  const latest = useRef({ decisions, selection, open });
  latest.current = { decisions, selection, open };
  const ids = decisions.map((decision) => decision.item.id).join();
  useEffect(() => {
    const was = before.current;
    before.current = { ids: ids ? ids.split(',') : [], openId, selection };
    if (!was.openId || was.selection !== selection || before.current.ids.includes(was.openId))
      return;
    const at = was.ids.indexOf(was.openId);
    const timer = setTimeout(() => {
      const now = latest.current;
      if (now.selection !== selection) return;
      const next = now.decisions[Math.min(at, now.decisions.length - 1)];
      if (next) now.open(next.item);
    }, ADVANCE_MS);
    return () => clearTimeout(timer);
  }, [ids, openId, selection]);
  const decisionRow = (decision: CatchUpDecision) => {
    const kind = decisionKinds[decision.kind];
    const Icon = kind.icon;
    const meta = [projectName(decision.item), ago(activityTime(decision.item), now)].filter(
      Boolean,
    );
    return (
      <li key={decision.item.id}>
        <button
          type="button"
          className="queue-row"
          data-tone={decisionTone(decision)}
          aria-current={isOpen(decision.item) ? 'page' : undefined}
          title={decision.decision}
          onClick={() => open(decision.item)}
        >
          <span className="queue-mark" aria-hidden="true">
            <Icon size={14} />
          </span>
          <span className="queue-text">
            <span className="queue-title">{decision.title}</span>
            <span className="queue-meta">
              <span className="queue-kind">{decision.label ?? kind.label}</span>
              {meta.map((part) => (
                <span key={part}>{part}</span>
              ))}
            </span>
          </span>
        </button>
      </li>
    );
  };
  const runningRow = (entry: LiveEntry) => {
    const project = entry.projectId ? projectById.get(entry.projectId)?.name : undefined;
    const elapsed = compactElapsed(entry.since, now);
    return (
      <li key={entry.key}>
        <button
          type="button"
          className="queue-row"
          aria-current={isOpen(entry.item) ? 'page' : undefined}
          disabled={!entry.item && !entry.session}
          onClick={() => openLiveEntry(entry)}
        >
          <span className="queue-mark" data-plain aria-hidden="true">
            <LatestAgent agents={entry.agents} state="working" size="xs" />
          </span>
          <span className="queue-text">
            <span className="queue-title">{entry.title}</span>
            <span className="queue-meta">
              {project && <span>{project}</span>}
              <span>{entry.phase}</span>
            </span>
          </span>
          {elapsed && (
            <time className="queue-time" dateTime={entry.since}>
              {elapsed}
            </time>
          )}
        </button>
      </li>
    );
  };
  const othersRow = (item: WorkItem) => (
    <li key={item.id}>
      <button
        type="button"
        className="queue-row"
        data-tone="muted"
        aria-current={isOpen(item) ? 'page' : undefined}
        onClick={() => open(item)}
      >
        <span className="queue-mark" aria-hidden="true">
          <GitPullRequest size={14} />
        </span>
        <span className="queue-text">
          <span className="queue-title">{item.title}</span>
          <span className="queue-meta">
            {projectName(item) && <span>{projectName(item)}</span>}
            <span>
              {item.pullRequest
                ? pullRequestPhaseView(item.pullRequest.phase, item.pullRequest.provider).label
                : item.statusLabel || 'In review'}
            </span>
          </span>
        </span>
      </button>
    </li>
  );

  return (
    // biome-ignore lint/a11y/noStaticElementInteractions: arrow keys move between the rows' own buttons
    <div className="inbox-queue" onKeyDown={moveFocus}>
      {decisions.length > 0 ? (
        <Section
          id="queue-needs"
          title="Needs you"
          count={decisions.length}
          hint={hint && <kbd className="queue-kbd">{hint}</kbd>}
        >
          {decisions.map(decisionRow)}
        </Section>
      ) : (
        <p className="queue-calm" role="status">
          <CheckCircle2 size={16} aria-hidden="true" />
          Nothing needs you
        </p>
      )}
      {running.length > 0 && (
        <Section id="queue-running" title="Running" count={running.length}>
          {running.map(runningRow)}
        </Section>
      )}
      {othersTurn.length > 0 && (
        <Section id="queue-others" title="Waiting on others" count={othersTurn.length}>
          {othersTurn.map(othersRow)}
        </Section>
      )}
    </div>
  );
}
