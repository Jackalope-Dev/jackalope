import type { RemoteChanges } from '@jackalope/contracts/remote';
import type { Review as ReviewData } from '@jackalope/contracts/runs';
import { Button } from '@jackalope/ui';
import { ChevronRight } from 'lucide-react';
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
    <li className="mobile-diff-file">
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

/**
 * A finished attempt's changes: the totals first, then every file as a row of one list
 * that opens to its lines. Files start closed so the whole change fits one screen. The
 * computer's own line counts lead when they cover the same files: a preview leaves out the
 * lines of files it has no patch for.
 */
export function Review({ review, changes }: { review: ReviewData; changes?: RemoteChanges }) {
  const files = useMemo(() => reviewFiles(review.files, review.diff), [review]);
  const parsed = diffTotals(files);
  const totals =
    changes?.files === parsed.files
      ? { ...parsed, additions: changes.added, deletions: changes.removed }
      : parsed;
  const [open, setOpen] = useState<ReadonlySet<string>>(new Set());
  const toggle = (path: string) =>
    setOpen((current) => {
      const next = new Set(current);
      if (!next.delete(path)) next.add(path);
      return next;
    });
  const all = files.length > 0 && files.every((file) => open.has(file.path));
  if (!files.length)
    return (
      <div className="mobile-review">
        <p className="mobile-diff-summary">
          <strong>No files changed</strong>
        </p>
        {review.note && <p className="mobile-note">{review.note}</p>}
      </div>
    );
  return (
    <div className="mobile-review">
      <div className="mobile-diff-summary">
        <strong>
          {totals.files} file{totals.files === 1 ? '' : 's'} changed
        </strong>
        <Counts additions={totals.additions} deletions={totals.deletions} />
        <Button
          variant="ghost"
          size="sm"
          aria-pressed={all}
          onClick={() => setOpen(new Set(all ? [] : files.map((file) => file.path)))}
        >
          {all ? 'Collapse all' : 'Expand all'}
        </Button>
      </div>
      {review.note && <p className="mobile-note">{review.note}</p>}
      <ul className="mobile-diff-files mobile-card mobile-glass">
        {files.map((file) => (
          <FileCard
            key={file.path}
            file={file}
            open={open.has(file.path)}
            onToggle={() => toggle(file.path)}
          />
        ))}
      </ul>
    </div>
  );
}
