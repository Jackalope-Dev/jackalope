import { ChevronRight } from 'lucide-react';
import type { CSSProperties, ReactNode } from 'react';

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
  return (
    <li className="mobile-enter" style={{ '--enter': Math.min(index, 8) } as CSSProperties}>
      {onPress || disabled ? (
        <button
          type="button"
          className="mobile-row"
          data-quiet={disabled || undefined}
          data-tone={tone}
          disabled={disabled}
          aria-label={label}
          onClick={onPress}
        >
          {body}
        </button>
      ) : (
        <div className="mobile-row" data-tone={tone}>
          {body}
        </div>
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
