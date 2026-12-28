import { useEffect, useMemo, useState } from 'react';
import { buildCatchUp } from '../../lib/catch-up';
import { liveWork } from '../../lib/live-work';
import type { WorkItem } from '../../lib/task-collection';
import { useAllRuns, useWorkspaceWork, workProjectId } from '../../lib/work-selection';
import { useActivityStore } from '../../stores/activityStore';
import { useLiveSessionStore } from '../../stores/liveSessionStore';
import { useManagedTaskStore } from '../../stores/managedTaskStore';
import { useProjectStore } from '../../stores/projectStore';
import { useChangeStats, useWorkSignalsStore } from '../../stores/workSignalsStore';

/** Results from the last few days that the person has not opened yet. */
const RECENT_MS = 3 * 24 * 60 * 60_000;

/**
 * What Inbox lists, from recorded work only: the calls waiting on the person, unread
 * results, what is running and what waits on someone else. The Inbox page and the
 * sidebar queue read the same lists, so they never disagree. `projectFilter` narrows
 * every list to one project.
 */
export function useInboxWork(projectFilter = 'all') {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 60_000);
    return () => clearInterval(timer);
  }, []);
  const projects = useProjectStore((state) => state.projects);
  const allWork = useWorkspaceWork();
  const queue = useManagedTaskStore((state) => state.queue);
  const seen = useWorkSignalsStore((state) => state.seen);
  const signalsSince = useWorkSignalsStore((state) => state.since);
  const allRuns = useAllRuns();
  const sessions = useLiveSessionStore((state) => state.sessions);
  const schedules = useActivityStore((state) => state.schedules);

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
    const input = { items: work, runs: allRuns, queue, seen, changedFiles };
    return {
      waiting: buildCatchUp({ ...input, since: '', always: true })?.waiting ?? [],
      recent: buildCatchUp({ ...input, since }),
    };
  }, [work, allRuns, queue, since, seen, changedFiles]);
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
  const othersTurn = useMemo(() => work.filter((item) => item.stage === 'inReview'), [work]);

  return {
    now,
    projects,
    projectById,
    projectOf,
    allWork,
    allRuns,
    decisions: catchUp.waiting,
    recent: catchUp.recent,
    live,
    running,
    othersTurn,
  };
}
