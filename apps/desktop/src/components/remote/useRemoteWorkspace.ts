import { describeError } from '@jackalope/contracts/errors';
import {
  conversationTurns,
  isModern,
  isUnchanged,
  draftKey as itemDraftKey,
  latestTasks,
  mergeTurns,
  pollDelay,
  prepareRemoteRequest,
  type RemoteAction,
  type RemoteMergePlan,
  type RemoteModel,
  type RemoteRequest,
  type RemoteTask,
  type RemoteTurn,
  requestKey,
  type Snapshot,
  type Unchanged,
  waitingSessions,
} from '@jackalope/contracts/remote';
import { isActive, type Review } from '@jackalope/contracts/runs';
import { useCallback, useEffect, useRef, useState } from 'react';

/** A photo saved on the host for the next message, with a local preview. */
export interface RemoteAttachment {
  name: string;
  preview: string;
}

/** How many opened items keep their last detail for an instant reopen. */
const RECENT_DETAILS = 16;
/** The last detail each opened item showed, by workspace and item, newest last. */
const recentDetails = new Map<string, RemoteTask>();

function rememberDetail(key: string, detail: RemoteTask) {
  recentDetails.delete(key);
  recentDetails.set(key, detail);
  const oldest = recentDetails.keys().next().value;
  if (recentDetails.size > RECENT_DETAILS && oldest !== undefined) recentDetails.delete(oldest);
}

const heldDetail = (detail: RemoteTask | null | undefined) =>
  detail?.revision ? { runId: detail.id, revision: detail.revision } : undefined;

/**
 * A paired host's work as the companion screens show it: the polled snapshot, the
 * selected task or conversation with its detail and review, and the actions on them.
 * Drafts are kept per item in local storage, and sends carry a saved request id so a
 * retried send after a lost response is not run twice. A host with API 2 is polled with
 * the revision last seen, so an unchanged host answers without its lists; older hosts
 * are asked the way they always were and never sent a field they would refuse.
 *
 * A list the caller already holds (`initial.snapshot`) and the detail an item last showed
 * are displayed at once and then refreshed, so opening an item never starts from nothing.
 */
export function useRemoteWorkspace(
  request: RemoteRequest,
  storageKey: string,
  initial?: {
    selected?: string;
    composing?: boolean;
    snapshot?: Snapshot | null;
    projectId?: string;
  },
) {
  const detailKey = (item: string) => `${storageKey}\n${item}`;
  const [snapshot, setSnapshot] = useState<Snapshot | null>(initial?.snapshot ?? null);
  const [selected, setSelected] = useState(initial?.selected ?? '');
  const [detail, setDetail] = useState<RemoteTask | null>(
    () => recentDetails.get(detailKey(initial?.selected ?? '')) ?? null,
  );
  const [projectId, setProject] = useState(initial?.projectId ?? '');
  const [agent, setAgent] = useState('');
  const [model, setModel] = useState('');
  const [models, setModels] = useState<RemoteModel[]>([]);
  const [loadedReview, setReview] = useState<{ runId: string; value: Review } | null>(null);
  const [error, setError] = useState('');
  const [connectionError, setConnectionError] = useState('');
  const [status, setStatus] = useState('Connecting…');
  const [busy, setBusy] = useState(false);
  const [composing, setComposing] = useState(initial?.composing ?? false);
  const [draft, setDraft] = useState('');
  // The message on its way to the host, shown in the thread before the host confirms it.
  const [sending, setSending] = useState('');
  const [attached, setAttached] = useState<{ key: string; items: RemoteAttachment[] }>({
    key: '',
    items: [],
  });
  const [attaching, setAttaching] = useState(false);
  // Pages of earlier turns the person asked for, kept across refreshes of the newest page.
  const [earlier, setEarlier] = useState<{
    key: string;
    turns: RemoteTurn[];
    cursor: string | null;
  } | null>(null);
  const [loadingOlder, setLoadingOlder] = useState(false);
  const inFlight = useRef(false);
  const revision = useRef(0);
  // What the host last sent, so the next poll can say what this client already holds.
  const held = useRef<{
    snapshot: Snapshot | null;
    detail?: { runId: string; revision: string };
  }>({ snapshot: initial?.snapshot ?? null, detail: heldDetail(detail) });
  const selectedRef = useRef(selected);
  selectedRef.current = selected;
  const modern = isModern(snapshot);
  const selectedSession = snapshot?.sessions.find((s) => s.id === selected);
  const latest = latestTasks(snapshot);
  const selectedTask = snapshot?.tasks.find((task) => (task.sessionId || task.taskId) === selected);
  const review = loadedReview?.runId === selectedTask?.id ? loadedReview?.value : null;
  const draftKey = itemDraftKey(storageKey, composing ? { newWork: true } : selected);
  const legacyDraftKey =
    selectedTask && !selectedTask.sessionId && !composing
      ? itemDraftKey(storageKey, selectedTask.id)
      : undefined;
  const attachments = attached.key === draftKey ? attached.items : [];
  useEffect(() => {
    try {
      let saved = localStorage.getItem(draftKey);
      if (saved === null && legacyDraftKey) {
        const legacy = legacyDraftKey;
        saved = localStorage.getItem(legacy);
        if (saved !== null && legacy !== draftKey) {
          localStorage.setItem(draftKey, saved);
          const receipt = localStorage.getItem(requestKey(legacy));
          if (receipt) localStorage.setItem(requestKey(draftKey), receipt);
          localStorage.removeItem(legacy);
          localStorage.removeItem(requestKey(legacy));
        }
      }
      setDraft(saved ?? '');
    } catch {
      setDraft('');
      setError('Draft storage is unavailable. Keep this view open until you send your message.');
    }
  }, [draftKey, legacyDraftKey]);
  const editDraft = (value: string) => {
    setDraft(value);
    try {
      if (value) localStorage.setItem(draftKey, value);
      else localStorage.removeItem(draftKey);
    } catch {
      setError('This draft could not be saved. Keep this view open until you send it.');
    }
  };
  const refresh = useCallback(async () => {
    const current = ++revision.current;
    try {
      const known = held.current.snapshot;
      const since = isModern(known) ? known?.revision : undefined;
      const runOf = (list: Snapshot | null) =>
        list?.tasks.find((task) => (task.sessionId || task.taskId) === selected);
      const detailOf = (run: RemoteTask, modernHost: boolean) => {
        const mine = held.current.detail;
        const seen = modernHost && mine?.runId === run.id ? mine.revision : undefined;
        return request<RemoteTask | Unchanged>({
          action: 'detail',
          runId: run.id,
          ...(seen ? { since: seen } : {}),
        });
      };
      // The list already held usually names the open item's latest attempt, so its detail
      // is asked for alongside the list instead of after it.
      const guess = runOf(known);
      const early = guess
        ? detailOf(guess, isModern(known)).catch((failed: unknown) => ({ failed }))
        : undefined;
      const answer = await request<Snapshot | Unchanged>({
        action: 'snapshot',
        ...(since ? { since } : {}),
      });
      const next = isUnchanged(answer) ? known : answer;
      if (!next) throw new Error('The computer sent no work list. Try again.');
      const run = runOf(next);
      // `undefined` keeps the detail already shown.
      let loaded: RemoteTask | null | undefined = null;
      if (run) {
        const reply = await (early && guess?.id === run.id ? early : detailOf(run, isModern(next)));
        if ('failed' in reply) throw reply.failed;
        loaded = isUnchanged(reply) ? undefined : reply;
      }
      if (revision.current !== current) return;
      held.current.snapshot = next;
      if (loaded !== undefined) {
        held.current.detail = run ? heldDetail(loaded) : undefined;
        if (loaded) rememberDetail(`${storageKey}\n${selected}`, loaded);
        setDetail(loaded);
      }
      if (!isUnchanged(answer)) setSnapshot(answer);
      setStatus('Connected');
      setConnectionError('');
    } catch (cause) {
      if (revision.current === current) {
        setStatus('Disconnected');
        setConnectionError(describeError(cause));
      }
    }
  }, [request, selected, storageKey]);
  useEffect(() => {
    let canceled = false;
    let polling = false;
    let timer: ReturnType<typeof setTimeout>;
    const delay = () => {
      const tasks = held.current.snapshot?.tasks ?? [];
      return pollDelay({
        modern: isModern(held.current.snapshot),
        working: tasks.some(isActive),
        watching: tasks.some(
          (task) => (task.sessionId || task.taskId) === selectedRef.current && isActive(task),
        ),
      });
    };
    const poll = async () => {
      if (polling) return;
      polling = true;
      if (document.visibilityState === 'visible') await refresh();
      polling = false;
      if (!canceled) timer = setTimeout(poll, delay());
    };
    void poll();
    // Returning to the app asks at once instead of waiting out the idle delay.
    const resume = () => {
      if (document.visibilityState !== 'visible' || polling) return;
      clearTimeout(timer);
      void poll();
    };
    document.addEventListener('visibilitychange', resume);
    return () => {
      canceled = true;
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', resume);
      revision.current++;
    };
  }, [refresh]);
  const listsModels = modern && !!snapshot?.agents?.find((item) => item.id === agent)?.models;
  useEffect(() => {
    setModel('');
    setModels([]);
    if (!agent || !listsModels) return;
    let current = true;
    request<{ models?: RemoteModel[] }>({ action: 'models', agent })
      .then((reply) => current && setModels(reply.models ?? []))
      // Without a list the agent uses its own default model.
      .catch(() => {});
    return () => {
      current = false;
    };
  }, [agent, listsModels, request]);
  /** Runs one action while holding the send lock; returns whether it went through. */
  const guarded = async <T>(work: () => Promise<T>): Promise<T | undefined> => {
    if (inFlight.current) return undefined;
    inFlight.current = true;
    setBusy(true);
    setError('');
    try {
      return await work();
    } catch (cause) {
      setError(describeError(cause));
      return undefined;
    } finally {
      inFlight.current = false;
      setBusy(false);
    }
  };
  const act = async (action: RemoteAction) => {
    await guarded(async () => {
      await request(action);
      await refresh();
    });
  };
  const setProjectId = (id: string) => {
    setProject(id);
    // A photo is saved in the project it was attached for.
    setAttached({ key: '', items: [] });
  };
  /** Saves one photo (base64) on the host for the message being written. */
  const attach = async (data: string, preview: string) => {
    const project = composing
      ? projectId || snapshot?.projects[0]?.id
      : (selectedTask?.projectId ?? selectedSession?.projectId);
    if (!project || !modern || attaching) return;
    setAttaching(true);
    setError('');
    try {
      const saved = await request<{ attachment: string }>({
        action: 'attach',
        projectId: project,
        data,
      });
      setAttached((current) => ({
        key: draftKey,
        items: [
          ...(current.key === draftKey ? current.items : []),
          { name: saved.attachment, preview },
        ],
      }));
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setAttaching(false);
    }
  };
  const removeAttachment = (name: string) =>
    setAttached((current) => ({
      ...current,
      items: current.items.filter((item) => item.name !== name),
    }));
  const submit = async () => {
    if (inFlight.current || !draft.trim()) return;
    const text = draft.trim();
    if ([...text].length > 12000) {
      setError('Shorten this message to 12,000 characters. Your draft is saved.');
      return;
    }
    const photos = attachments.length ? { attachments: attachments.map((item) => item.name) } : {};
    let action: RemoteAction = composing
      ? {
          action: 'start',
          projectId: projectId || snapshot?.projects[0]?.id,
          text,
          ...(modern && agent ? { agent } : {}),
          ...(modern && agent && model ? { model } : {}),
          ...photos,
        }
      : {
          action: 'followup',
          sessionId: selectedSession?.id || selectedTask?.sessionId || undefined,
          runId: selectedSession?.id || selectedTask?.sessionId ? undefined : selectedTask?.id,
          text,
          ...photos,
        };
    try {
      action = prepareRemoteRequest(localStorage, requestKey(draftKey), action);
    } catch {
      setError(
        'Could not save this send request. Free browser storage before retrying; nothing was sent.',
      );
      return;
    }
    inFlight.current = true;
    setBusy(true);
    setError('');
    // The field empties at once; the saved draft stays until the host has the message.
    setSending(text);
    setDraft('');
    try {
      const response = await request<{ sessionId?: string }>(action);
      editDraft('');
      setAttached({ key: '', items: [] });
      try {
        localStorage.removeItem(requestKey(draftKey));
      } catch {
        setError('Message sent. This browser could not clear its saved request.');
      }
      if (response.sessionId) {
        setSelected(response.sessionId);
        setComposing(false);
      }
      await refresh();
    } catch (cause) {
      setDraft(text);
      setError(describeError(cause));
    } finally {
      setSending('');
      inFlight.current = false;
      setBusy(false);
    }
  };
  const loadReview = async () => {
    if (inFlight.current || !selectedTask) return;
    inFlight.current = true;
    setBusy(true);
    setError('');
    const runId = selectedTask.id;
    try {
      const next = await request<Review>({ action: 'review', runId });
      setReview({ runId, value: next });
      await refresh();
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      inFlight.current = false;
      setBusy(false);
    }
  };
  const answer = async (runId: string, promptId: string, text: string) => {
    await request({ action: 'answer', runId, promptId, text });
    await refresh();
  };
  /** Starts failed or stopped work again. The saved id makes a repeated request harmless. */
  const retry = async () => {
    const run = selectedTask;
    if (!run) return;
    await guarded(async () => {
      const key = `${storageKey}:retry:${run.id}`;
      await request(prepareRemoteRequest(localStorage, key, { action: 'retry', runId: run.id }));
      try {
        localStorage.removeItem(key);
      } catch {
        // The receipt only matters for a repeat of this same request.
      }
      await refresh();
    });
  };
  /** What merging the selected work would do. Errors are the caller's to show. */
  const prepareMerge = () => {
    if (!selectedTask) return Promise.reject(new Error('Choose finished work to merge.'));
    return request<RemoteMergePlan>({ action: 'mergePrepare', runId: selectedTask.id });
  };
  const applyMerge = async (plan: RemoteMergePlan) => {
    if (!selectedTask) throw new Error('Choose finished work to merge.');
    const merged = await request<{ targetBranch: string; files: number; cleanupErrors?: string[] }>(
      { action: 'mergeApply', runId: selectedTask.id, planId: plan.planId },
    );
    await refresh();
    return merged;
  };
  /** A prepared merge that does not go ahead resumes the conversation it paused. */
  const cancelMerge = async (plan: RemoteMergePlan) => {
    const sessionId = selectedSession?.id ?? selectedTask?.sessionId;
    if (!plan.pausedHere || !sessionId) return;
    try {
      await request({ action: 'resume', sessionId });
      await refresh();
    } catch (cause) {
      setError(describeError(cause));
    }
  };
  const openPullRequest = async (title: string, asDraft: boolean) => {
    if (!selectedTask) throw new Error('Choose finished work first.');
    const opened = await request<{ url: string }>({
      action: 'pullRequest',
      runId: selectedTask.id,
      title,
      draft: asDraft,
    });
    await refresh();
    return opened.url;
  };
  /** Drops the open item's state; `next` names the item opening in its place. */
  const forget = (next = '') => {
    const known = recentDetails.get(detailKey(next)) ?? null;
    held.current.detail = heldDetail(known);
    setReview(null);
    setDetail(known);
    setEarlier(null);
    setError('');
  };
  const choose = (id: string) => {
    if (inFlight.current) return;
    setSelected(id);
    setComposing(false);
    forget(id);
  };
  const compose = () => {
    setComposing(true);
    setReview(null);
  };
  /** Leaves the open item or new-work form for the list. */
  const close = () => {
    if (inFlight.current) return;
    setSelected('');
    setComposing(false);
    forget();
  };
  const currentDetail = detail && detail.id === selectedTask?.id ? detail : null;
  const newest = currentDetail ? conversationTurns(currentDetail) : [];
  const loaded = earlier?.key === selected ? earlier : null;
  const turns = loaded ? mergeTurns(loaded.turns, newest) : newest;
  const olderCursor = loaded ? loaded.cursor : (currentDetail?.olderTurns ?? null);
  const loadOlder = async () => {
    if (!selectedTask || !olderCursor || loadingOlder) return;
    setLoadingOlder(true);
    try {
      const page = await request<{ turns: RemoteTurn[]; olderTurns?: string | null }>({
        action: 'turns',
        runId: selectedTask.id,
        before: olderCursor,
      });
      setEarlier({
        key: selected,
        turns: mergeTurns(page.turns, loaded?.turns ?? []),
        cursor: page.olderTurns ?? null,
      });
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setLoadingOlder(false);
    }
  };
  return {
    snapshot,
    status,
    error,
    setError,
    connectionError,
    busy,
    selected,
    selectedTask,
    selectedSession,
    currentDetail,
    review,
    closeReview: () => setReview(null),
    latestTasks: latest,
    waitingSessions: waitingSessions(snapshot, latest),
    composing,
    projectId,
    setProjectId,
    draft,
    /** The message being sent, until the host's own copy of it arrives. */
    sending,
    editDraft,
    refresh,
    act,
    submit,
    loadReview,
    answer,
    choose,
    compose,
    close,
    /** The host takes API 2 actions: turns, agents, photos, retry, merging, pull requests. */
    modern,
    turns,
    hasOlder: !!olderCursor,
    loadingOlder,
    loadOlder,
    agents: (snapshot?.agents ?? []).filter((item) => item.ready),
    agent,
    setAgent,
    models,
    model,
    setModel,
    attachments,
    attaching,
    attach,
    removeAttachment,
    retry,
    prepareMerge,
    applyMerge,
    cancelMerge,
    openPullRequest,
  };
}
