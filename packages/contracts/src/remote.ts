import { isActive, needsAttention, type PendingUserPrompt } from './runs.ts';

/** One request a companion sends to a paired host's `/api/request`. */
export interface RemoteAction {
  action: string;
  id?: string;
  projectId?: string;
  runId?: string;
  sessionId?: string;
  promptId?: string;
  text?: string;
  // The fields below exist from host API 2. An older host refuses a request that carries
  // a field it does not know, so send them only when `isModern(snapshot)`.
  /** The revision this client holds; an unchanged host answers `{ unchanged: true }`. */
  since?: string;
  /** The oldest turn this client holds, to load the page before it. */
  before?: string;
  agent?: string;
  model?: string;
  /** Names the `attach` action returned. */
  attachments?: string[];
  title?: string;
  draft?: boolean;
  planId?: string;
  /** One image as base64, for `attach`. */
  data?: string;
}
export type RemoteRequest = <T>(action: RemoteAction) => Promise<T>;
/** One message, reply or marker of a conversation, oldest first in a detail's `turns`. */
export interface RemoteTurn {
  id: string;
  /** `you`: a message sent to the agent. `reply`: an attempt's answer. `note`: a marker such as a retry. */
  kind: 'you' | 'reply' | 'note';
  text: string;
  at: string;
  /** A message waiting for the agent to pick it up. */
  queued?: boolean;
  /** Who sent a message that did not come from the person, such as a wake-up. */
  from?: string;
  /** For a reply: the attempt that wrote it and how that attempt ended. */
  runId?: string;
  agent?: string;
  status?: string;
  error?: string | null;
}
/** What an attempt changed in its workspace, not counting files workspace preparation wrote. */
export interface RemoteChanges {
  files: number;
  added: number;
  removed: number;
}
export interface RemoteTask {
  id: string;
  taskId: string;
  sessionId: string | null;
  projectId: string;
  projectName: string;
  /** Hosts before this field was added omit it. */
  agent?: string;
  title: string;
  status: string;
  result: string;
  error: string | null;
  /** Where the agent runs, in a task's detail; older hosts omit it. */
  host?: string | null;
  /** A conversation attempt's messages, in a task's detail; older hosts omit it. */
  messages?: string[];
  startedAt: string;
  prompts: PendingUserPrompt[];
  activity: string[];
  /** Set when a usage limit stopped the attempt; `resetsAt` (Unix seconds) when the provider said. */
  limit?: { resetsAt?: number | null };
  /** In a detail from host API 2: when the attempt ended. */
  endedAt?: string | null;
  /** The end of the reply the agent is writing right now. */
  streaming?: string;
  /** The newest turns of the conversation or task, and the cursor for the page before them. */
  turns?: RemoteTurn[];
  olderTurns?: string | null;
  revision?: string;
  /**
   * What the ended attempt changed. Absent means unknown, never "nothing": a host before
   * this field, work still running, a count the host has not finished, or a list row that
   * is not waiting for review. A detail carries it for any ended attempt.
   */
  changes?: RemoteChanges;
}
/** An agent a host can start work with. `models` says its model list can be asked for. */
export interface RemoteAgent {
  id: string;
  name: string;
  ready: boolean;
  models?: boolean;
}
export interface RemoteModel {
  id: string;
  name: string;
  isDefault?: boolean;
}
/** One account allowance window as the desktop status bar shows it. */
export interface RemoteUsage {
  agent: string;
  name: string;
  status: string;
  windows: {
    name: string;
    window: string;
    usedPercent?: number | null;
    resetsAt?: number | null;
  }[];
}
/** What `mergePrepare` found; applying `planId` merges exactly these files. */
export interface RemoteMergePlan {
  planId: string;
  targetBranch: string;
  files: string[];
  conflicts: string[];
  commitMessage: string;
  /** The worktree is removed after merging, as the project's commit settings ask. */
  cleanup: boolean;
  /** Preparing paused the conversation; a merge that does not go ahead resumes it. */
  pausedHere: boolean;
}
export interface RemoteSession {
  id: string;
  title: string;
  projectId: string;
  paused: boolean;
  error: string | null;
  pending: number;
}
/** A project a host shares. Hosts before `hint` and the icon fields send only id and name. */
export interface RemoteProject {
  id: string;
  name: string;
  /** Parent folders that tell projects with the same name apart. */
  hint?: string;
  /** The host's sidebar icon key, such as "rocket" or "website". */
  icon?: string;
  /** Changes when the project's icon image does; fetch it with the `projectIcons` action. */
  iconVersion?: string;
  /** The agent new work starts with unless another is chosen. */
  agent?: string;
}
export interface Snapshot {
  projects: RemoteProject[];
  tasks: RemoteTask[];
  sessions: RemoteSession[];
  /** The host's companion API; hosts before 2 send none. */
  api?: number;
  /** Send back as `since`; the host answers `Unchanged` while nothing differs. */
  revision?: string;
  agents?: RemoteAgent[];
}
/** A host's answer to a `snapshot` or `detail` whose `since` is still current. */
export interface Unchanged {
  unchanged: true;
  revision: string;
}
export const isUnchanged = (value: unknown): value is Unchanged =>
  typeof value === 'object' && value !== null && (value as Unchanged).unchanged === true;

/** Whether a host takes the API 2 fields and actions. Unknown until its first snapshot. */
export const isModern = (snapshot: Pick<Snapshot, 'api'> | null | undefined) =>
  (snapshot?.api ?? 1) >= 2;

/**
 * How long to wait before asking a host again. A modern host answers an unchanged poll
 * with a few bytes, so it is asked often while something is working; an older one sends
 * its whole list every time and keeps the original pace.
 */
export function pollDelay(state: { modern: boolean; working: boolean; watching?: boolean }) {
  if (!state.modern) return 4000;
  if (state.watching) return 1500;
  return state.working ? 3000 : 12000;
}

/**
 * A conversation's turns from its detail. Hosts before `turns` send one request and the
 * latest result, which read as one message and one reply.
 */
export function conversationTurns(detail: RemoteTask): RemoteTurn[] {
  if (detail.turns) return detail.turns;
  const asked = askedText(detail);
  const turns: RemoteTurn[] = [];
  if (asked) turns.push({ id: `${detail.id}:ask`, kind: 'you', text: asked, at: detail.startedAt });
  if (detail.result)
    turns.push({
      id: `${detail.id}:reply`,
      kind: 'reply',
      text: detail.result,
      at: detail.startedAt,
      runId: detail.id,
      agent: detail.agent,
      status: detail.status,
      error: detail.error,
    });
  return turns;
}

/**
 * Earlier pages a person loaded, kept in front of the newest page a refresh brings. A
 * turn in both takes the refreshed copy; earlier turns the refresh no longer reaches stay.
 */
export function mergeTurns(earlier: RemoteTurn[], newest: RemoteTurn[]) {
  const fresh = new Set(newest.map((turn) => turn.id));
  return [...earlier.filter((turn) => !fresh.has(turn.id)), ...newest];
}

/** One row per conversation or task: the latest attempt stands for its thread. */
export function latestTasks(snapshot: Snapshot | null) {
  return [
    ...new Map(
      [...(snapshot?.tasks ?? [])].reverse().map((task) => [task.sessionId || task.taskId, task]),
    ).values(),
  ].reverse();
}

/** Conversations with nothing run yet have no task row of their own. */
export function waitingSessions(snapshot: Snapshot | null, latest = latestTasks(snapshot)) {
  return (
    snapshot?.sessions.filter((session) => !latest.some((task) => task.sessionId === session.id)) ??
    []
  );
}

/** Where a workspace keeps the draft for one item, or for new work. */
export const draftKey = (workspace: string, item: string | { newWork: true }) =>
  `${workspace}:draft:${typeof item === 'string' ? item : 'new'}`;

/** Where a draft's pending send request is saved beside it. */
export const requestKey = (draft: string) => `${draft}:request`;

/**
 * The send request for `action`, with an id saved under `key`. Sending the same request
 * again (after a lost response) reuses the id, so the host does not run it twice; a
 * follow-up keeps the run it was first aimed at.
 */
export function prepareRemoteRequest<T extends { action: string; runId?: string }>(
  storage: Pick<Storage, 'getItem' | 'setItem'>,
  key: string,
  action: T,
): T & { id: string } {
  const signature = JSON.stringify(action);
  const saved = storage.getItem(key);
  if (saved) {
    const receipt = JSON.parse(saved);
    if (typeof receipt.signature !== 'string' || typeof receipt.id !== 'string')
      throw new Error('The saved request could not be read.');
    const previous = JSON.parse(receipt.signature);
    const identity = (value: T) =>
      JSON.stringify(value.action === 'followup' ? { ...value, runId: undefined } : value);
    if (identity(previous) === identity(action))
      return { ...action, runId: previous.runId, id: receipt.id };
  }
  const id = crypto.randomUUID();
  storage.setItem(key, JSON.stringify({ id, signature }));
  return { ...action, id };
}

export interface WorkStatus {
  label: string;
  variant: 'default' | 'accent' | 'success' | 'warning' | 'danger';
  /** Work waiting on the person sorts first and counts toward its computer's summary. */
  needsYou: boolean;
  working: boolean;
}

/** One label per state, in the desktop's words, so a companion reads like the sidebar. */
export function taskStatus(task: RemoteTask): WorkStatus {
  const active = isActive(task);
  // A question left by an attempt that ended can no longer be answered there. Hosts that
  // predate unanswered questions in their lists send none, so those rows read Working.
  if (active && task.prompts.some((prompt) => prompt.status === 'pending'))
    return { label: 'Needs your answer', variant: 'warning', needsYou: true, working: false };
  if (active) return { label: 'Working', variant: 'accent', needsYou: false, working: true };
  if (task.status === 'review')
    return { label: 'Ready to review', variant: 'success', needsYou: true, working: false };
  if (task.status === 'reviewed')
    return { label: 'Done', variant: 'default', needsYou: false, working: false };
  if (task.error || needsAttention(task))
    return { label: 'Needs attention', variant: 'danger', needsYou: true, working: false };
  if (task.status === 'stopped')
    return { label: 'Stopped', variant: 'default', needsYou: false, working: false };
  return { label: 'Queued', variant: 'default', needsYou: false, working: false };
}

export function sessionStatus(session: RemoteSession): WorkStatus {
  if (session.error)
    return { label: 'Needs attention', variant: 'danger', needsYou: true, working: false };
  if (session.paused)
    return { label: 'Paused', variant: 'default', needsYou: false, working: false };
  return { label: 'Queued', variant: 'default', needsYou: false, working: false };
}

const LIVE_SESSION = /^\s*Live session:\s*/;
/** The line a live session's batch puts before each message: its author, then its id. */
const BATCH_MESSAGE =
  /^(?:User message|User answer \(.*\)|Wake-up \(.*\)|(?:Message from|Reply from) bot .*) [0-9a-f-]{36}:$/i;

/**
 * What the person asked. A live session's prompt is its title, the host's batch
 * instructions, then each message, so only the messages are kept; the short list title
 * stops before them, so it falls back to the session title.
 */
export function requestText(prompt: string) {
  if (!LIVE_SESSION.test(prompt)) return prompt.trim();
  const messages: string[][] = [];
  for (const line of prompt.split(/\r?\n/)) {
    if (BATCH_MESSAGE.test(line)) messages.push([]);
    else messages.at(-1)?.push(line);
  }
  const asked = messages
    .map((lines) => lines.join('\n').trim())
    .filter(Boolean)
    .join('\n\n');
  return asked || (prompt.replace(LIVE_SESSION, '').split(/\r?\n/)[0] ?? '').trim();
}

/**
 * What the person asked of a task: the messages a conversation attempt handled when the
 * host sends them, else read from its prompt (hosts before `messages`).
 */
export function askedText(task: Pick<RemoteTask, 'title' | 'messages'>) {
  const messages = task.messages?.map((text) => text.trim()).filter(Boolean);
  return messages?.length ? messages.join('\n\n') : requestText(task.title);
}

/** Markdown that opens a line (headings, quotes, bullets) and bold or code markers. */
const LINE_START = /^\s*(?:#{1,6}\s+|>\s*|[-*+]\s+|\d+[.)]\s+)+/;
const INLINE_MARKS = /\*\*|`/g;

/**
 * A short title from the request's first line. A heading such as "### Objective" names a
 * section rather than the work, so the line after it is used when there is one.
 */
export function workTitle(prompt: string) {
  const lines = prompt
    .replace(LIVE_SESSION, '')
    .split(/\r?\n/)
    .filter((line) => line.trim());
  const first = lines[0] ?? '';
  const chosen = /^\s*#{1,6}\s/.test(first) && lines[1] ? lines[1] : first;
  return chosen.replace(LINE_START, '').replace(INLINE_MARKS, '').trim() || 'Untitled work';
}
