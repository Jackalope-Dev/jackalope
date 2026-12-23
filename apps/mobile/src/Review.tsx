import type { Review as ReviewData } from '@jackalope/contracts/runs';
import { ChevronRight, FileDiff } from 'lucide-react';
import { useMemo, useState } from 'react';
import { type DiffFile, diffTotals, reviewFiles, splitPath } from './diff';

const statusLabels = { added: 'New', deleted: 'Deleted', renamed: 'Renamed', modified: '' };

function Counts({ additions, deletions }: { additions: number; deletions: number }) {
  return (
    <span className="mobile-diff-counts">
      {additions > 0 && <span data-kind="add">+{additions}</span>}
      {deletions > 0 && <span data-kind="del">−{deletions}</span>}
    </span>
  );
}

/** One file: its name and line counts always; its lines when opened, scrolling sideways on their own. */
function FileCard({
  file,
  open,
  onToggle,
}: {
  file: DiffFile;
  open: boolean;
  onToggle: () => void;
}) {
  const { name, folder } = splitPath(file.path);
  const status = statusLabels[file.status];
  return (
    <li className="mobile-diff-file mobile-glass" id={`diff-${file.path}`}>
      <button type="button" className="mobile-diff-head" aria-expanded={open} onClick={onToggle}>
        <ChevronRight size={18} aria-hidden="true" className="mobile-diff-chevron" />
        <span className="mobile-diff-name">
          <strong>{name}</strong>
          {(folder || status) && <small>{[status, folder].filter(Boolean).join(' · ')}</small>}
        </span>
        <Counts additions={file.additions} deletions={file.deletions} />
      </button>
      {open &&
        (file.hunks.length ? (
          // Wide lines scroll here, never the page.
          <div className="mobile-diff-code">
            <div className="mobile-diff-lines">
              {file.hunks.map((hunk, index) => (
                // biome-ignore lint/suspicious/noArrayIndexKey: hunks of one parsed patch never reorder.
                <div key={index} className="mobile-diff-hunk">
                  {file.hunks.length > 1 && <p className="mobile-diff-hunk-head">{hunk.header}</p>}
                  {hunk.lines.map((line, row) => (
                    // biome-ignore lint/suspicious/noArrayIndexKey: lines of one parsed patch never reorder.
                    <div key={row} className="mobile-diff-line" data-kind={line.kind}>
                      <span className="mobile-diff-number">{line.new ?? line.old}</span>
                      <span className="mobile-diff-sign" aria-hidden="true">
                        {line.kind === 'add' ? '+' : line.kind === 'del' ? '−' : ' '}
                      </span>
                      <span className="mobile-diff-text">{line.text || ' '}</span>
                    </div>
                  ))}
                </div>
              ))}
            </div>
          </div>
        ) : (
          <p className="mobile-diff-none">
            {file.binary
              ? 'A binary file; there are no lines to show.'
              : 'No preview for this file. Open it on the computer to read it.'}
          </p>
        ))}
    </li>
  );
}

/** Changes few enough to read at once start open. */
const OPEN_FILES = 3;
const OPEN_LINES = 120;

/**
 * A finished attempt's changes: what changed in one line, then each file as a card that
 * opens to its lines.
 */
export function Review({ review }: { review: ReviewData }) {
  const files = useMemo(() => reviewFiles(review.files, review.diff), [review]);
  const totals = diffTotals(files);
  const [toggled, setToggled] = useState<ReadonlySet<string>>(new Set());
  const small = files.length <= OPEN_FILES && totals.additions + totals.deletions <= OPEN_LINES;
  const isOpen = (file: DiffFile) => toggled.has(file.path) !== small;
  const toggle = (path: string) =>
    setToggled((current) => {
      const next = new Set(current);
      if (!next.delete(path)) next.add(path);
      return next;
    });
  if (!files.length)
    return (
      <div className="mobile-review">
        <p className="mobile-diff-summary mobile-glass">
          <FileDiff size={18} aria-hidden="true" />
          <strong>No files changed</strong>
        </p>
        {review.note && <p className="mobile-note">{review.note}</p>}
      </div>
    );
  return (
    <div className="mobile-review">
      <p className="mobile-diff-summary mobile-glass">
        <FileDiff size={18} aria-hidden="true" />
        <strong>
          {totals.files} file{totals.files === 1 ? '' : 's'} changed
        </strong>
        <Counts additions={totals.additions} deletions={totals.deletions} />
      </p>
      {review.note && <p className="mobile-note">{review.note}</p>}
      <ul className="mobile-diff-files">
        {files.map((file) => (
          <FileCard
            key={file.path}
            file={file}
            open={isOpen(file)}
            onToggle={() => toggle(file.path)}
          />
        ))}
      </ul>
    </div>
  );
}
