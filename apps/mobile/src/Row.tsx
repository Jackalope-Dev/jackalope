import { ChevronRight } from 'lucide-react';
import { type CSSProperties, type PointerEvent, type ReactNode, useRef } from 'react';
import { haptic } from './haptics';

/** How far a row must be dragged for its action to run, and how far it will follow. */
const SWIPE_COMMIT = 96;
const SWIPE_MAX = 168;

/** Rows joined in one inset card, divided by hairlines that start where the text does. */
export function RowList({ children, label }: { children: ReactNode; label?: string }) {
  return (
    <ul className="mobile-list" aria-label={label}>
      {children}
    </ul>
  );
}

/**
 * One list row whose whole width is the tap target: a leading mark, a one-line title with
 * an optional quiet note at its end (`meta`, such as a time), a one-line detail under it,
 * and a trailing value. Rows keep one height however long the text, and rise in a few
 * frames apart the first time they appear (`index`).
 */
export function Row({
  leading,
  title,
  meta,
  detail,
  trailing,
  label,
  index = 0,
  disabled,
  tone,
  chevron = true,
  onPress,
  swipe,
  children,
}: {
  leading?: ReactNode;
  title: ReactNode;
  meta?: ReactNode;
  detail?: ReactNode;
  trailing?: ReactNode;
  /** The accessible name, when the visible text alone does not say what tapping does. */
  label?: string;
  index?: number;
  /** Readable but not openable, as last-known work of an unreachable computer is. */
  disabled?: boolean;
  /** An action row: `accent` for one that adds, `danger` for one that removes. */
  tone?: 'accent' | 'danger';
  /** Leads somewhere else; action rows and rows with their own control leave it out. */
  chevron?: boolean;
  onPress?: () => void;
  /**
   * What dragging the row left does, named on the strip the drag uncovers. The same action
   * is a button after the row for a keyboard, switch or screen reader.
   */
  swipe?: { label: string; icon: ReactNode; onCommit: () => void };
  /** A control beside the row that is not part of its tap target. */
  children?: ReactNode;
}) {
  const body = (
    <>
      {leading}
      <span className="mobile-row-body">
        <span className="mobile-row-line">
          <strong className="mobile-row-title">{title}</strong>
          {meta && <span className="mobile-row-meta">{meta}</span>}
        </span>
        {detail && <span className="mobile-row-detail">{detail}</span>}
      </span>
      {trailing && <span className="mobile-row-trailing">{trailing}</span>}
      {onPress && !disabled && chevron && !tone && (
        <ChevronRight size={18} className="mobile-row-chevron" aria-hidden="true" />
      )}
    </>
  );
  const drag = useRef<{ x: number; y: number; dx: number; live: boolean } | null>(null);
  const swiped = useRef(false);
  const move = (target: HTMLElement, dx: number) => {
    target.style.setProperty('--swipe', `${dx}px`);
    target.toggleAttribute('data-armed', dx <= -SWIPE_COMMIT);
  };
  const end = (event: PointerEvent<HTMLLIElement>) => {
    const state = drag.current;
    drag.current = null;
    const target = event.currentTarget;
    target.removeAttribute('data-swiping');
    target.removeAttribute('data-armed');
    target.style.removeProperty('--swipe');
    if (!state?.live) return;
    swiped.current = true;
    if (event.type === 'pointerup' && state.dx <= -SWIPE_COMMIT) {
      haptic('success');
      swipe?.onCommit();
    }
  };
  const gestures = swipe && {
    onPointerDown: (event: PointerEvent<HTMLLIElement>) => {
      swiped.current = false;
      if (event.pointerType === 'mouse' && event.button !== 0) return;
      drag.current = { x: event.clientX, y: event.clientY, dx: 0, live: false };
    },
    onPointerMove: (event: PointerEvent<HTMLLIElement>) => {
      const state = drag.current;
      if (!state) return;
      const dx = event.clientX - state.x;
      const dy = event.clientY - state.y;
      if (!state.live) {
        // A drag that starts downward is the page scrolling, not this row.
        if (Math.abs(dy) > 10 && Math.abs(dy) > Math.abs(dx)) drag.current = null;
        if (Math.abs(dx) < 10 || Math.abs(dx) < Math.abs(dy)) return;
        state.live = true;
        event.currentTarget.setPointerCapture(event.pointerId);
        event.currentTarget.setAttribute('data-swiping', '');
      }
      state.dx = Math.max(Math.min(dx, 0), -SWIPE_MAX);
      move(event.currentTarget, state.dx);
    },
    onPointerUp: end,
    onPointerCancel: end,
  };
  return (
    <li
      className="mobile-enter"
      data-swipe={swipe ? '' : undefined}
      style={{ '--enter': Math.min(index, 8) } as CSSProperties}
      {...gestures}
    >
      {swipe && (
        <span className="mobile-swipe-action" aria-hidden="true">
          {swipe.icon}
          {swipe.label}
        </span>
      )}
      {onPress || disabled ? (
        <button
          type="button"
          className="mobile-row"
          data-quiet={disabled || undefined}
          data-tone={tone}
          disabled={disabled}
          aria-label={label}
          onClick={() => {
            // The tap that ends a drag is not a tap on the row.
            if (swiped.current) swiped.current = false;
            else onPress?.();
          }}
        >
          {body}
        </button>
      ) : (
        <div className="mobile-row" data-tone={tone}>
          {body}
        </div>
      )}
      {swipe && (
        <button type="button" className="mobile-swipe-button" onClick={swipe.onCommit}>
          {swipe.label}
        </button>
      )}
      {children}
    </li>
  );
}

/** A small rounded tile behind a row's icon, in one of the status or brand colours. */
export function Tile({ children, kind }: { children: ReactNode; kind: string }) {
  return (
    <span className="mobile-mark" data-kind={kind} aria-hidden="true">
      {children}
    </span>
  );
}
