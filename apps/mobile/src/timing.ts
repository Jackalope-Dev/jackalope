/** How long work has run: "42s", "3m 12s", "1h 04m". */
export function elapsed(startedAt: string, now = Date.now()) {
  const seconds = Math.max(0, Math.floor((now - Date.parse(startedAt)) / 1000));
  if (!Number.isFinite(seconds)) return '';
  if (seconds < 60) return `${seconds}s`;
  const minutes = Math.floor(seconds / 60);
  if (minutes < 60) return `${minutes}m ${String(seconds % 60).padStart(2, '0')}s`;
  return `${Math.floor(minutes / 60)}h ${String(minutes % 60).padStart(2, '0')}m`;
}

/** A thread follows new content only while its end is in view (or nearly). */
export function nearBottom(
  view: { scrollTop: number; clientHeight: number; scrollHeight: number },
  slack = 96,
) {
  return view.scrollHeight - view.scrollTop - view.clientHeight <= slack;
}

const clock = (date: Date, locale?: string) =>
  date.toLocaleTimeString(locale, { hour: 'numeric', minute: '2-digit' });

/**
 * When a usage limit resets, from the provider's time (Unix seconds): "Resets at 4:00 PM",
 * "Resets tomorrow at 9:00 AM", "Resets Jan 3 at 9:00 AM", or that it has reset already.
 */
export function resetLabel(resetsAt: number | null | undefined, now = Date.now(), locale?: string) {
  if (!resetsAt) return '';
  const reset = new Date(resetsAt * 1000);
  if (reset.getTime() <= now) return 'The limit has reset';
  const today = new Date(now);
  const days = Math.round(
    (new Date(reset.getFullYear(), reset.getMonth(), reset.getDate()).getTime() -
      new Date(today.getFullYear(), today.getMonth(), today.getDate()).getTime()) /
      86_400_000,
  );
  if (days === 0) return `Resets at ${clock(reset, locale)}`;
  if (days === 1) return `Resets tomorrow at ${clock(reset, locale)}`;
  const day = reset.toLocaleDateString(locale, { month: 'short', day: 'numeric' });
  return `Resets ${day} at ${clock(reset, locale)}`;
}

/** "2:14 PM" today, "Jan 3, 2:14 PM" on another day, for a marker between turns. */
export function turnTime(at: string, now = Date.now(), locale?: string) {
  const date = new Date(at);
  if (!Number.isFinite(date.getTime())) return '';
  const sameDay = new Date(now).toDateString() === date.toDateString();
  return sameDay
    ? clock(date, locale)
    : `${date.toLocaleDateString(locale, { month: 'short', day: 'numeric' })}, ${clock(date, locale)}`;
}

/** How far a pull has to travel before letting go refreshes. */
export const PULL_THRESHOLD = 72;

/** A pull follows the finger less and less, so it reads as resistance, capped a little past the threshold. */
export function pullDistance(dragged: number) {
  return dragged <= 0 ? 0 : Math.min(PULL_THRESHOLD * 1.5, dragged * 0.5);
}

/** The fullest allowance window of each agent a computer reports, fullest first. */
export function usageRows(
  usage: {
    name: string;
    windows: {
      name: string;
      window: string;
      usedPercent?: number | null;
      resetsAt?: number | null;
    }[];
  }[],
) {
  return usage
    .flatMap((record) => {
      const reported = record.windows.filter((window) => typeof window.usedPercent === 'number');
      if (!reported.length) return [];
      const fullest = reported.reduce((most, window) =>
        (window.usedPercent ?? 0) > (most.usedPercent ?? 0) ? window : most,
      );
      return [
        {
          name: record.name,
          window: fullest.window || fullest.name,
          used: Math.max(0, Math.min(100, Math.round(fullest.usedPercent ?? 0))),
          resetsAt: fullest.resetsAt ?? null,
        },
      ];
    })
    .sort((a, b) => b.used - a.used);
}

/** Turns this close together from one sender read as one run of messages. */
const RUN_GAP_MS = 5 * 60_000;

/**
 * Where each turn sits in a run of turns from the same sender: `first` shows who is
 * speaking and `last` shows when. Markers such as a retry always stand alone.
 */
export function turnRuns(
  turns: { kind: string; at: string; agent?: string; from?: string; queued?: boolean }[],
) {
  const sender = (turn: (typeof turns)[number]) =>
    turn.kind === 'note' ? null : `${turn.kind}:${turn.agent ?? ''}:${turn.from ?? ''}`;
  const joins = (a: (typeof turns)[number] | undefined, b: (typeof turns)[number] | undefined) => {
    if (!a || !b || sender(a) === null || sender(a) !== sender(b)) return false;
    if (a.queued !== b.queued) return false;
    const gap = Date.parse(b.at) - Date.parse(a.at);
    return !Number.isFinite(gap) || gap <= RUN_GAP_MS;
  };
  return turns.map((turn, index) => ({
    first: !joins(turns[index - 1], turn),
    last: !joins(turn, turns[index + 1]),
  }));
}
