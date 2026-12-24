import { useExecutionStore } from '../stores/executionStore';
import { useExternalSessionStore } from '../stores/externalSessionStore';
import { useImportedConversationStore } from '../stores/importedConversationStore';
import { useLiveSessionStore } from '../stores/liveSessionStore';
import { useManagedTaskStore } from '../stores/managedTaskStore';
import { useProjectStore } from '../stores/projectStore';
import { usePullRequestStore } from '../stores/pullRequestStore';
import { useTaskStore } from '../stores/taskStore';
import { useWorkViewStore } from '../stores/workViewStore';
import type { TaskRun } from './run-types';
import { collectWorkspaceWork, type WorkItem } from './task-collection';

/**
 * What the Work page shows: one task, one conversation, or one plan with
 * optionally one of its tasks. Each shape keeps its own store for saved-state
 * compatibility, so selection always goes through here and the others clear.
 */
export interface WorkTarget {
  task?: string;
  conversation?: string;
  plan?: string;
  /** A conversation from outside Jackalope, by its key; read-only until continued. */
  external?: string;
  /** A conversation imported from Claude Code or Codex; read-only until continued. */
  imported?: string;
}

export function selectWork(target: WorkTarget = {}) {
  useExecutionStore.getState().select(target.task ?? null);
  useLiveSessionStore.getState().select(target.conversation ?? null);
  useManagedTaskStore.getState().select(target.plan ?? null);
  useExternalSessionStore.getState().select(target.external ?? null);
  useImportedConversationStore.getState().select(target.imported ?? null);
}

/** The selection that opens a work-list item; a draft selects nothing. */
export function workTarget(item: WorkItem): WorkTarget {
  if (item.managed) return { plan: item.managed.id };
  if (item.session) return { conversation: item.session.id };
  if (item.run) return { task: item.run.id };
  return {};
}

export function workProjectId(item: WorkItem) {
  return (
    item.run?.projectId ??
    item.session?.request.projectId ??
    item.managed?.request.projectId ??
    item.idea?.projectId
  );
}

/** Opens a work item in the main view and focuses its project. */
export function openWork(item: WorkItem) {
  selectWork(workTarget(item));
  const projectId = workProjectId(item);
  if (projectId) useProjectStore.getState().selectProject(projectId);
}

/** Opens a work item on the Work page; a task opens at `section` of its view. */
export function showWork(item: WorkItem, section?: string) {
  openWork(item);
  if (item.run && !item.session && !item.managed)
    useWorkViewStore.getState().open(item.run.id, section);
}

/** Opens a conversation from outside Jackalope, focusing its project. */
export function openExternalSession(key: string, projectId: string) {
  selectWork({ external: key });
  useProjectStore.getState().selectProject(projectId);
}

/** Opens an imported conversation, focusing its project. */
export function openImportedConversation(id: string, projectId: string) {
  selectWork({ imported: id });
  useProjectStore.getState().selectProject(projectId);
}

/** Opens one task run by id, focusing the project it belongs to when it is loaded. */
export function openRun(runId: string) {
  const run = allRuns().find((item) => item.id === runId);
  selectWork({ task: runId });
  if (run) useProjectStore.getState().selectProject(run.projectId);
}

/** Opens a conversation by id, focusing its project when it is loaded. */
export function openConversation(sessionId: string) {
  const session = useLiveSessionStore.getState().sessions.find((item) => item.id === sessionId);
  selectWork({ conversation: sessionId });
  if (session) useProjectStore.getState().selectProject(session.request.projectId);
}

/** A trimmed conversation run filled out from the task list, kept per pair of sources. */
const filledRuns = new WeakMap<TaskRun, { task: TaskRun; merged: TaskRun }>();

/**
 * Task runs and conversation turns live in separate stores; a run in both is listed once.
 * The conversation's copy wins, except one it trimmed, where the task list's full
 * summary keeps every field and only the reply comes from the conversation.
 * A run neither store changed keeps its object, so lists built from the result can tell
 * which rows changed.
 */
function mergeRuns(runs: TaskRun[], sessionRuns: TaskRun[]) {
  const byId = new Map(runs.map((run) => [run.id, run]));
  for (const run of sessionRuns) {
    const task = byId.get(run.id);
    if (!run.summaryOmitted || !task) {
      byId.set(run.id, run);
      continue;
    }
    let filled = filledRuns.get(run);
    if (filled?.task !== task) {
      filled = {
        task,
        merged: {
          ...task,
          result: run.result,
          resultOmitted: run.resultOmitted,
          resultChars: run.resultChars,
        },
      };
      filledRuns.set(run, filled);
    }
    byId.set(run.id, filled.merged);
  }
  return [...byId.values()];
}

let mergedRuns: { runs: TaskRun[]; sessionRuns: TaskRun[]; value: TaskRun[] } | undefined;

/** One merge per change of either store, shared by every reader. */
function mergedRunList(runs: TaskRun[], sessionRuns: TaskRun[]) {
  if (mergedRuns?.runs !== runs || mergedRuns.sessionRuns !== sessionRuns)
    mergedRuns = { runs, sessionRuns, value: mergeRuns(runs, sessionRuns) };
  return mergedRuns.value;
}

function allRuns() {
  return mergedRunList(useExecutionStore.getState().runs, useLiveSessionStore.getState().runs);
}

export function useAllRuns() {
  const runs = useExecutionStore((state) => state.runs);
  const sessionRuns = useLiveSessionStore((state) => state.runs);
  return mergedRunList(runs, sessionRuns);
}

export interface WorkFilter {
  /** One project's work, `''` for work without a project, or every project when omitted. */
  projectId?: string | null;
  archived?: boolean;
  /** Leave saved drafts out. */
  withoutDrafts?: boolean;
  /**
   * Also list plan worker runs, agent reviews and bot conversations as items of their
   * own, as command search does, rather than inside the work they belong to.
   */
  nested?: boolean;
}

function sameWorkItem(a: WorkItem, b: WorkItem) {
  const keys = Object.keys(a) as (keyof WorkItem)[];
  return keys.length === Object.keys(b).length && keys.every((key) => a[key] === b[key]);
}

/**
 * Keeps the previous object for every item whose fields are all unchanged, and the
 * previous list when nothing changed, so a reply streaming into one conversation
 * re-renders that row and leaves the rest of the list alone.
 */
function shareWorkItems(previous: readonly WorkItem[] | undefined, next: WorkItem[]) {
  if (!previous?.length) return next;
  const known = new Map(previous.map((item) => [item.id, item]));
  let same = previous.length === next.length;
  const shared = next.map((item, index) => {
    const before = known.get(item.id);
    const kept = before && sameWorkItem(before, item) ? before : item;
    if (kept !== previous[index]) same = false;
    return kept;
  });
  return same ? (previous as WorkItem[]) : shared;
}

type WorkInputs = readonly [
  runs: TaskRun[],
  sessions: unknown,
  queue: unknown,
  ideas: unknown,
  pullRequests: unknown,
];
/** The latest list per filter: every surface asking for the same work shares one. */
const workLists = new Map<string, { inputs: WorkInputs; value: WorkItem[] }>();

/** The work list every surface reads: sidebar, Work page, tabs, status bar and search. */
export function useWorkspaceWork({
  projectId = null,
  archived = false,
  withoutDrafts = false,
  nested = false,
}: WorkFilter = {}) {
  const runs = useAllRuns();
  const sessions = useLiveSessionStore((state) => state.sessions);
  const queue = useManagedTaskStore((state) => state.queue);
  const savedIdeas = useTaskStore((state) => state.tasks);
  const ideas = withoutDrafts ? noIdeas : savedIdeas;
  const pullRequests = usePullRequestStore((state) => state.tracked);
  const key = JSON.stringify([projectId, archived, withoutDrafts, nested]);
  const inputs: WorkInputs = [runs, sessions, queue, ideas, pullRequests];
  const cached = workLists.get(key);
  if (cached?.inputs.every((input, index) => input === inputs[index])) return cached.value;
  const value = shareWorkItems(
    cached?.value,
    collectWorkspaceWork(projectId, runs, {
      ideas,
      sessions,
      queue,
      archived,
      nested,
      pullRequests,
    }),
  );
  // One entry per filter in use; project filters come and go with the pages that ask.
  if (!cached && workLists.size >= 24) workLists.delete(workLists.keys().next().value as string);
  workLists.set(key, { inputs, value });
  return value;
}

const noIdeas: never[] = [];

/**
 * Opens the work waiting on the person that follows the open one, in work-list order and
 * wrapping to the first. Reads the stores when called, so nothing subscribes for it.
 * Returns false when nothing is waiting.
 */
export function openNextNeedingYou() {
  const waiting = collectWorkspaceWork(null, allRuns(), {
    sessions: useLiveSessionStore.getState().sessions,
    queue: useManagedTaskStore.getState().queue,
    pullRequests: usePullRequestStore.getState().tracked,
  }).filter((item) => item.stage === 'attention' || item.stage === 'review');
  if (!waiting.length) return false;
  const task = useExecutionStore.getState().selectedId;
  const conversation = useLiveSessionStore.getState().selectedId;
  const plan = useManagedTaskStore.getState().selectedId;
  const current = waiting.findIndex((item) => {
    const target = workTarget(item);
    return target.plan
      ? target.plan === plan
      : target.conversation
        ? target.conversation === conversation
        : !!target.task && target.task === task;
  });
  openWork(waiting[(current + 1) % waiting.length]);
  return true;
}
