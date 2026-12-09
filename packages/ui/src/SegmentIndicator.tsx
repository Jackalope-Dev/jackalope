/** The sliding highlight of a segmented track, placed by useSegmentIndicator. */
export function SegmentIndicator() {
  return (
    <span className="ui-segmented-indicator" aria-hidden="true">
      <span className="ui-segmented-fill" />
      <span className="ui-segmented-cap-start" />
      <span className="ui-segmented-cap-end" />
    </span>
  );
}
