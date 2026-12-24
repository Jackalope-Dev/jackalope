import { ChevronRight } from 'lucide-react';
import type { CSSProperties, ReactNode } from 'react';

/** Rows joined in one card, divided by hairlines. */
export function RowList({ children, label }: { children: ReactNode; label?: string }) {
  return (
    <ul className="mobile-list mobile-card mobile-glass" aria-label={label}>
      {children}
    </ul>
  );
}

/**
 * One list row whose whole width is the tap target: a leading mark, a one-line title over
 * a one-line detail, and a quiet trailing note. Rows keep one height however long the
 * text, and rise in a few frames apart the first time they appear (`index`).
 */
export function Row({
  leading,
  title,
  detail,
  trailing,
  label,
  index = 0,
  disabled,
  onPress,
  children,
}: {
  leading?: ReactNode;
  title: ReactNode;
  detail?: ReactNode;
  trailing?: ReactNode;
  /** The accessible name, when the visible text alone does not say what tapping does. */
  label?: string;
  index?: number;
  /** Readable but not openable, as last-known work of an unreachable computer is. */
  disabled?: boolean;
  onPress?: () => void;
  /** A control beside the row that is not part of its tap target, such as Remove. */
  children?: ReactNode;
}) {
  return (
    <li className="mobile-enter" style={{ '--enter': Math.min(index, 8) } as CSSProperties}>
      <button
        type="button"
        className="mobile-row"
        data-quiet={disabled || undefined}
        disabled={disabled || !onPress}
        aria-label={label}
        onClick={onPress}
      >
        {leading}
        <span className="mobile-row-body">
          <strong>{title}</strong>
          {detail && <span className="mobile-row-detail">{detail}</span>}
        </span>
        {trailing && <span className="mobile-row-trailing">{trailing}</span>}
        {onPress && !disabled && (
          <ChevronRight size={16} className="mobile-row-chevron" aria-hidden="true" />
        )}
      </button>
      {children}
    </li>
  );
}
