import {
  Check,
  Clock,
  CloudOff,
  FileDiff,
  MessageCircleQuestion,
  Pause,
  Square,
  TriangleAlert,
} from 'lucide-react';
import type { StatusKind } from './status';

/** Offline is this phone's view of a computer, not a state of the work itself. */
type MarkKind = StatusKind | 'offline';

const icons = {
  question: MessageCircleQuestion,
  attention: TriangleAlert,
  review: FileDiff,
  done: Check,
  stopped: Square,
  paused: Pause,
  queued: Clock,
  offline: CloudOff,
};

/**
 * A status as a row's leading tile: an icon in the status colour, so a list scans by shape
 * and colour before any word is read. Working shows a dot that pulses only while it is true.
 */
export function StatusMark({ kind }: { kind: MarkKind }) {
  if (kind === 'working')
    return (
      <span className="mobile-mark" data-kind={kind} aria-hidden="true">
        <span className="mobile-mark-dot" />
      </span>
    );
  const Icon = icons[kind];
  return (
    <span className="mobile-mark" data-kind={kind} aria-hidden="true">
      <Icon size={18} />
    </span>
  );
}

/** A status as a short coloured label with its dot, for a header or a row's second line. */
export function StatusPill({ kind, label }: { kind: MarkKind; label: string }) {
  return (
    <span className="mobile-pill" data-kind={kind}>
      <span className="mobile-pill-dot" aria-hidden="true" />
      <span className="mobile-pill-label">{label}</span>
    </span>
  );
}
