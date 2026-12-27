import {
  latestTasks,
  type RemoteChanges,
  type RemoteProject,
  type Snapshot,
  sessionStatus,
  taskStatus,
  type WorkStatus,
  waitingSessions,
  workTitle,
} from '@jackalope/contracts/remote';
import { isActive } from '@jackalope/contracts/runs';
import { withoutLeadingId } from '../../desktop/src/lib/task-title.ts';

/** "now", "5m", "3h", "2d": short enough for a list row. */
export function since(iso: string, now = Date.now()) {
  const minutes = Math.round((now - Date.parse(iso)) / 60_000);
  if (!Number.isFinite(minutes) || minutes < 1) return 'now';
  if (minutes < 60) return `${minutes}m`;
  const hours = Math.round(minutes / 60);
  if (hours < 24) return `${hours}h`;
  return `${Math.round(hours / 24)}d`;
}

/** One item of a computer's work as a list row; `id` is what that computer selects it by. */
export interface WorkRow {
  id: string;
  title: string;
  projectId: string;
  projectName: string;
  /** Parent folders telling this project apart from another of the same name. */
  projectHint?: string;
  agent?: string;
  /** Absent for conversations that have not run anything yet. */
  startedAt?: string;
  status: WorkStatus;
  /** A conversation opens to its thread; a task to its result. */
  conversation: boolean;
  /** What the agent is doing right now, while it works. */
  step?: string;
  /** What a result waiting for review changed, when its computer has said. */
  changes?: RemoteChanges;
}

/** "3 files · +120 −14", or "No changes" when the computer found none. */
export function changesLabel(changes: RemoteChanges) {
  if (!changes.files) return 'No changes';
  const lines = [
    changes.added > 0 && `+${changes.added}`,
    changes.removed > 0 && `−${changes.removed}`,
  ]
    .filter(Boolean)
    .join(' ');
  return [`${changes.files} file${changes.files === 1 ? '' : 's'}`, lines]
    .filter(Boolean)
    .join(' · ');
}

/**
 * Whether there may be changes to review. Only a computer that counted none rules it out;
 * one that has not said (an older version, or a count still running) may have some.
 */
export const mayHaveChanges = (changes: RemoteChanges | undefined) => changes?.files !== 0;

export function workRows(snapshot: Snapshot | null): WorkRow[] {
  const tasks = latestTasks(snapshot);
  const project = (id: string) => snapshot?.projects.find((item) => item.id === id);
  return [
    ...waitingSessions(snapshot, tasks).map((session) => ({
      id: session.id,
      title: withoutLeadingId(session.title),
      projectId: session.projectId,
      projectName: project(session.projectId)?.name ?? '',
      projectHint: project(session.projectId)?.hint,
      status: sessionStatus(session),
      conversation: true,
    })),
    ...tasks.map((task) => ({
      id: task.sessionId || task.taskId,
      title: withoutLeadingId(workTitle(task.title)),
      projectId: task.projectId,
      projectName: task.projectName,
      projectHint: project(task.projectId)?.hint,
      agent: task.agent,
      startedAt: task.startedAt,
      status: taskStatus(task),
      conversation: Boolean(task.sessionId),
      step: isActive(task) ? task.activity.at(-1) : undefined,
      changes: task.status === 'review' && !isActive(task) ? task.changes : undefined,
    })),
  ];
}

/** Conversations that have not run anything lead their group, then the newest work. */
function newestFirst(a: WorkRow, b: WorkRow) {
  if (!a.startedAt || !b.startedAt) return a.startedAt ? 1 : b.startedAt ? -1 : 0;
  return b.startedAt.localeCompare(a.startedAt);
}

/** Queued and paused work is still underway, as the desktop lists it, not finished. */
const UNDERWAY = new Set(['Queued', 'Paused']);

const GROUPS = ['Needs you', 'Working', 'Ready to review', 'Recent'] as const;
export type WorkGroup = (typeof GROUPS)[number];

/** A question or a failure blocks work until the person acts; a finished result can wait. */
function groupOf(status: WorkStatus): WorkGroup {
  if (status.label === 'Ready to review') return 'Ready to review';
  if (status.needsYou) return 'Needs you';
  return status.working || UNDERWAY.has(status.label) ? 'Working' : 'Recent';
}

/** Rows sorted and grouped by what they need from the person; empty groups are kept. */
export function groupWork<T extends WorkRow>(rows: T[]): [WorkGroup, T[]][] {
  const sorted = [...rows].sort(newestFirst);
  return GROUPS.map((group) => [group, sorted.filter((row) => groupOf(row.status) === group)]);
}

/** One shared project on one computer, with the work listed under it. */
export interface ProjectGroup<T> {
  hostId: string;
  project: RemoteProject;
  rows: T[];
}

/**
 * Work that asks nothing right now, under the project it belongs to. Every shared project
 * is listed, so work can start in one that has none yet; projects with the newest work
 * lead and the rest keep the computer's order. Rows whose project is no longer shared
 * come back as `other`.
 */
export function projectGroups<T extends WorkRow & { host: { id: string } }>(
  rows: T[],
  projects: { hostId: string; project: RemoteProject }[],
): { groups: ProjectGroup<T>[]; other: T[] } {
  const sorted = [...rows].sort(newestFirst);
  const placed = new Set<T>();
  const groups = projects.map(({ hostId, project }) => {
    const mine = sorted.filter((row) => row.host.id === hostId && row.projectId === project.id);
    for (const row of mine) placed.add(row);
    return { hostId, project, rows: mine };
  });
  const newest = (group: ProjectGroup<T>) =>
    group.rows
      .map((row) => row.startedAt ?? '')
      .sort()
      .at(-1) ?? '';
  return {
    groups: groups
      .map((group, index) => ({ group, index, at: newest(group) }))
      .sort((a, b) => b.at.localeCompare(a.at) || a.index - b.index)
      .map(({ group }) => group),
    other: sorted.filter((row) => !placed.has(row)),
  };
}

/** How a status reads at a glance: the kind picks its icon and colour, `short` is its label. */
export type StatusKind =
  | 'question'
  | 'attention'
  | 'working'
  | 'review'
  | 'done'
  | 'stopped'
  | 'paused'
  | 'queued';

const MARKS: Record<string, { kind: StatusKind; short: string }> = {
  'Needs your answer': { kind: 'question', short: 'Question' },
  'Needs attention': { kind: 'attention', short: 'Needs attention' },
  Working: { kind: 'working', short: 'Working' },
  'Ready to review': { kind: 'review', short: 'Review' },
  Done: { kind: 'done', short: 'Done' },
  Stopped: { kind: 'stopped', short: 'Stopped' },
  Paused: { kind: 'paused', short: 'Paused' },
};

export function statusMark(status: Pick<WorkStatus, 'label'>) {
  return MARKS[status.label] ?? { kind: 'queued' as const, short: status.label || 'Queued' };
}

/**
 * What tapping a row does, in the desktop's words, and whether its status adds anything
 * beside that verb and its group (an answer, a review or work in progress already say it).
 */
export function workAction(row: Pick<WorkRow, 'status' | 'conversation'>) {
  const { label } = row.status;
  const thing = row.conversation ? 'conversation' : 'task';
  if (label === 'Needs your answer') return { action: 'Answer question', showStatus: false };
  if (label === 'Ready to review')
    return { action: row.conversation ? 'Reply' : 'Review result', showStatus: false };
  if (label === 'Working') return { action: 'View activity', showStatus: false };
  if (label === 'Needs attention') return { action: `Inspect ${thing}`, showStatus: true };
  if (label === 'Done')
    return { action: row.conversation ? 'Open conversation' : 'Open result', showStatus: false };
  return { action: `Open ${thing}`, showStatus: true };
}

/** Work waiting on the person this long sits under "Older" in Needs you, as on the desktop. */
const OLDER_MS = 7 * 24 * 60 * 60 * 1000;

export function isOlder(row: Pick<WorkRow, 'startedAt'>, now = Date.now()) {
  return Boolean(row.startedAt && now - Date.parse(row.startedAt) > OLDER_MS);
}

/** "2 need you · 1 working", or nothing when the computer is idle. */
export function workSummary(rows: WorkRow[]) {
  const needsYou = rows.filter((row) => row.status.needsYou).length;
  const working = rows.filter((row) => row.status.working).length;
  return [
    needsYou && `${needsYou} need${needsYou === 1 ? 's' : ''} you`,
    working && `${working} working`,
  ]
    .filter(Boolean)
    .join(' · ');
}

/** The native error when a computer doesn't answer at all, as opposed to answering with an error. */
const UNREACHABLE = 'The host is unreachable';

/**
 * How an unreachable computer reads: "offline" when it doesn't answer at all, else that it
 * answered but couldn't be used (a removed device, a bad response); the real error stays
 * available beside this.
 */
export function connectionState(error: string) {
  return error.startsWith(UNREACHABLE) ||
    error.startsWith('Connection interrupted') ||
    error.startsWith('This computer is offline')
    ? 'offline'
    : "can't connect";
}

/** "last seen 2h ago", or that this phone hasn't reached it yet. */
export function lastSeen(iso: string | undefined, now = Date.now()) {
  if (!iso) return 'not reached from this phone yet';
  const ago = since(iso, now);
  return ago === 'now' ? 'last seen just now' : `last seen ${ago} ago`;
}

/** A fragment such as "last seen 2h ago" as the start of a sentence. */
export const sentence = (text: string) => text.charAt(0).toUpperCase() + text.slice(1);
