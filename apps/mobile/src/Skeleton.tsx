/** Placeholder rows in a list's shape while a computer's first answer is on its way. */
export function SkeletonRows({ rows = 4, label }: { rows?: number; label: string }) {
  return (
    <div className="mobile-skeleton mobile-card mobile-glass" role="status" aria-label={label}>
      {Array.from({ length: rows }, (_, index) => (
        // biome-ignore lint/suspicious/noArrayIndexKey: identical placeholders never reorder.
        <span key={index} className="mobile-skeleton-row">
          <span className="mobile-skeleton-tile" />
          <span className="mobile-skeleton-lines">
            <span style={{ width: `${68 - index * 9}%` }} />
            <span style={{ width: `${44 + index * 6}%` }} />
          </span>
        </span>
      ))}
    </div>
  );
}

/** A reply's shape while a conversation's turns load. */
export function SkeletonReply({ label }: { label: string }) {
  return (
    <div className="mobile-skeleton-reply" role="status" aria-label={label}>
      <span style={{ width: '82%' }} />
      <span style={{ width: '94%' }} />
      <span style={{ width: '57%' }} />
    </div>
  );
}
