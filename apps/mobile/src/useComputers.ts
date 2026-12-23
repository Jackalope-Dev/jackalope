import { describeError } from '@jackalope/contracts/errors';
import {
  isModern,
  isUnchanged,
  pollDelay,
  type RemoteUsage,
  type Snapshot,
  type Unchanged,
} from '@jackalope/contracts/remote';
import { isActive } from '@jackalope/contracts/runs';
import { useCallback, useEffect, useRef, useState } from 'react';
import { type Host, request } from './native';

export interface ComputerState {
  /** The last list this computer returned; kept while it is unreachable. */
  snapshot: Snapshot | null;
  error: string;
  /** When this phone last heard from it (ISO), kept across launches. */
  lastSeen?: string;
  /** Its agents' account allowances, when it reports them. */
  usage?: RemoteUsage[];
}

/** Allowances move slowly and reading them asks each provider, so they are read rarely. */
const USAGE_MS = 5 * 60_000;
const LAST_SEEN_KEY = 'jackalope-companion-last-seen-v1';

/** Last contact per computer id; storage can be unavailable, which only loses the time. */
function readLastSeen(): Record<string, string> {
  try {
    const saved = JSON.parse(localStorage.getItem(LAST_SEEN_KEY) ?? '{}');
    return saved && typeof saved === 'object' ? saved : {};
  } catch {
    return {};
  }
}

function rememberLastSeen(id: string, at: string, paired: Set<string>) {
  try {
    const kept = Object.entries(readLastSeen()).filter(([host]) => paired.has(host));
    localStorage.setItem(LAST_SEEN_KEY, JSON.stringify({ ...Object.fromEntries(kept), [id]: at }));
  } catch {
    // Without storage only the last-seen time is lost.
  }
}

/**
 * Every paired computer's work, each polled on its own so one unreachable computer never
 * holds up the rest. Polling stops while `active` is false (a single computer's screen
 * polls for itself) and resumes immediately when the app returns to the foreground. A
 * computer that can say "nothing changed" is asked more often while it has work running
 * and less often while it is idle.
 */
export function useComputers(hosts: Host[], active: boolean) {
  const [computers, setComputers] = useState<Record<string, ComputerState>>({});
  // A poll and a foreground refresh can overlap; only the latest request per computer
  // lands, so an older response never replaces a newer one.
  const latest = useRef(new Map<string, number>());
  const paired = useRef(new Set<string>());
  paired.current = new Set(hosts.map((host) => host.id));
  // What each computer last sent and when its allowances were read, for the next request.
  const held = useRef(new Map<string, { snapshot: Snapshot; usageAt: number }>());
  const load = useCallback(async (host: Host, everything = false) => {
    const sequence = (latest.current.get(host.id) ?? 0) + 1;
    latest.current.set(host.id, sequence);
    const settle = (next: (current?: ComputerState) => ComputerState) => {
      if (latest.current.get(host.id) !== sequence || !paired.current.has(host.id)) return;
      setComputers((current) => ({ ...current, [host.id]: next(current[host.id]) }));
    };
    try {
      const known = held.current.get(host.id);
      const since = isModern(known?.snapshot) ? known?.snapshot.revision : undefined;
      const answer = await request<Snapshot | Unchanged>(host.id, {
        action: 'snapshot',
        ...(since ? { since } : {}),
      });
      const snapshot = isUnchanged(answer) ? known?.snapshot : answer;
      if (!snapshot) throw new Error('The computer sent no work list. Try again.');
      const at = new Date().toISOString();
      let usage: RemoteUsage[] | undefined;
      const usageDue = everything || Date.now() - (known?.usageAt ?? 0) > USAGE_MS;
      if (isModern(snapshot) && usageDue) {
        // Allowances are extra: a computer that cannot read them still shows its work.
        usage = await request<{ usage?: RemoteUsage[] }>(host.id, { action: 'usage' })
          .then((reply) => reply.usage ?? [])
          .catch(() => undefined);
      }
      held.current.set(host.id, {
        snapshot,
        usageAt: usage ? Date.now() : (known?.usageAt ?? 0),
      });
      settle((current) =>
        // An unchanged answer from a computer already shown as reachable changes nothing.
        current && !current.error && current.snapshot === snapshot && !usage
          ? current
          : { snapshot, error: '', lastSeen: at, usage: usage ?? current?.usage },
      );
      rememberLastSeen(host.id, at, paired.current);
    } catch (cause) {
      settle((current) => ({
        snapshot: current?.snapshot ?? null,
        error: describeError(cause),
        lastSeen: current?.lastSeen ?? readLastSeen()[host.id],
        usage: current?.usage,
      }));
    }
  }, []);
  const refresh = useCallback(
    (everything = false) => Promise.all(hosts.map((host) => load(host, everything))),
    [hosts, load],
  );
  useEffect(() => {
    const ids = new Set(hosts.map((host) => host.id));
    setComputers((current) => {
      for (const id of held.current.keys()) if (!ids.has(id)) held.current.delete(id);
      const kept = Object.entries(current).filter(([id]) => ids.has(id));
      return kept.length === Object.keys(current).length ? current : Object.fromEntries(kept);
    });
  }, [hosts]);
  useEffect(() => {
    if (!active) return;
    let canceled = false;
    const timers = new Map<string, ReturnType<typeof setTimeout>>();
    const loops = hosts.map((host) => {
      const poll = async () => {
        if (document.visibilityState === 'visible') await load(host);
        const snapshot = held.current.get(host.id)?.snapshot;
        const delay = pollDelay({
          modern: isModern(snapshot),
          working: !!snapshot?.tasks.some(isActive),
        });
        if (!canceled) timers.set(host.id, setTimeout(poll, delay));
      };
      return poll;
    });
    for (const poll of loops) void poll();
    const resume = () => {
      if (document.visibilityState === 'visible') void refresh();
    };
    document.addEventListener('visibilitychange', resume);
    return () => {
      canceled = true;
      for (const timer of timers.values()) clearTimeout(timer);
      document.removeEventListener('visibilitychange', resume);
    };
  }, [active, hosts, load, refresh]);
  return {
    computers,
    retry: (host: Host) => load(host),
    /** Asks every computer now, allowances included, as a pull to refresh does. */
    refresh: () => refresh(true),
  };
}
