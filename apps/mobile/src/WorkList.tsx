import { Button, InlineNotice } from '@jackalope/ui';
import { X } from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { AgentMark } from './Bar';
import type { Host } from './native';
import { Row, RowList } from './Row';
import { StatusMark } from './StatusMark';
import {
  changesLabel,
  connectionState,
  lastSeen,
  sentence,
  since,
  statusMark,
  workAction,
  workRows,
} from './status';
import type { ComputerState } from './useComputers';
import type { Item } from './useWork';

/**
 * One item of work as a row, read like a mail list: its status leads as a mark, the title
 * carries the time at its end, and the line under it names the status, then the project
 * and computer. Tapping anywhere opens it at the step its status implies. Work on an
 * unreachable computer stays readable but does not open. Under its project (`placed`) a
 * row leaves out the project the screen already names.
 */
function WorkItem({
  row,
  several,
  placed,
  offline,
  index,
  swipe,
  onOpen,
}: {
  row: Item;
  several: boolean;
  placed?: boolean;
  offline: boolean;
  index: number;
  swipe?: RowSwipe;
  onOpen: () => void;
}) {
  const mark = statusMark(row.status);
  const kind = offline ? 'offline' : mark.kind;
  const project = row.projectHint ? `${row.projectName} (${row.projectHint})` : row.projectName;
  const where = [!placed && project, several && row.host.label].filter(Boolean).join(' · ');
  // While an agent works, what it is doing right now says more than "Working".
  const label = offline ? 'Offline' : (kind === 'working' && row.step) || mark.short;
  const changes = row.changes && !offline ? changesLabel(row.changes) : '';
  return (
    <Row
      index={index}
      disabled={offline}
      onPress={onOpen}
      swipe={swipe && { label: swipe.label, icon: swipe.icon, onCommit: () => swipe.onCommit(row) }}
      label={`${row.title}. ${offline ? 'Its computer is offline.' : `${row.status.label}${changes ? `, ${changes}` : ''}. ${workAction(row).action}.`} ${where}`}
      leading={<StatusMark kind={kind} />}
      title={row.title}
      meta={row.startedAt && <time dateTime={row.startedAt}>{since(row.startedAt)}</time>}
      detail={
        <>
          <span className="mobile-status-text" data-kind={kind}>
            {label}
          </span>
          {changes && <span className="mobile-row-changes">{changes}</span>}
          {where && <span className="mobile-row-where">{where}</span>}
          {row.agent && <AgentMark agent={row.agent} />}
        </>
      }
    />
  );
}

export type RowSwipe = { label: string; icon: ReactNode; onCommit: (row: Item) => void };

/** Work as one inset list. */
export function WorkList({
  items,
  several,
  placed,
  offline,
  label,
  swipe,
  onOpen,
}: {
  items: Item[];
  several: boolean;
  placed?: boolean;
  offline: (host: Host) => boolean;
  label?: string;
  /** What dragging a row left does to its item. */
  swipe?: RowSwipe;
  onOpen: (row: Item) => void;
}) {
  return (
    <RowList label={label}>
      {items.map((row, index) => (
        <WorkItem
          key={`${row.host.id}:${row.id}`}
          row={row}
          several={several}
          placed={placed}
          offline={offline(row.host)}
          index={index}
          swipe={swipe}
          onOpen={() => onOpen(row)}
        />
      ))}
    </RowList>
  );
}

/** A computer this phone can't reach: who, since when, and a way to try again. */
export function Unreachable({
  host,
  state,
  onRetry,
  onDismiss,
}: {
  host: Host;
  state?: ComputerState;
  onRetry: () => Promise<unknown>;
  onDismiss?: () => void;
}) {
  const [retrying, setRetrying] = useState(false);
  const offline = connectionState(state?.error ?? '') === 'offline';
  const known = workRows(state?.snapshot ?? null).length > 0;
  return (
    <InlineNotice
      tone="warning"
      className="mobile-offline"
      action={
        <span className="mobile-offline-actions">
          <Button
            variant="outline"
            size="sm"
            loading={retrying}
            loadingLabel="Trying…"
            onClick={() => {
              setRetrying(true);
              void onRetry().finally(() => setRetrying(false));
            }}
          >
            Retry
          </Button>
          {onDismiss && (
            <Button
              variant="ghost"
              size="icon"
              aria-label={`Dismiss ${host.label} notice`}
              onClick={onDismiss}
            >
              <X size={18} aria-hidden="true" />
            </Button>
          )}
        </span>
      }
    >
      <strong className="mobile-offline-title">
        {offline ? `${host.label} is offline` : `Can’t connect to ${host.label}`}
      </strong>
      <span className="mobile-offline-note">
        {sentence(lastSeen(state?.lastSeen))}. Work keeps running there
        {known ? '; its rows open again once it’s back.' : '.'}
      </span>
      {!offline && (
        <details>
          <summary>Details</summary>
          <p>{state?.error}</p>
        </details>
      )}
    </InlineNotice>
  );
}

/**
 * Notices for every unreachable computer, each dismissible until its error changes; a
 * computer's read-only rows still show it's offline.
 */
export function UnreachableNotices({
  hosts,
  computers,
  onRetry,
}: {
  hosts: Host[];
  computers: Record<string, ComputerState>;
  onRetry: (host: Host) => Promise<unknown>;
}) {
  const [hidden, setHidden] = useState<ReadonlySet<string>>(new Set());
  const key = (host: Host) => `${host.id}\n${computers[host.id]?.error ?? ''}`;
  return hosts.map((host) =>
    hidden.has(key(host)) ? null : (
      <Unreachable
        key={host.id}
        host={host}
        state={computers[host.id]}
        onRetry={() => onRetry(host)}
        onDismiss={() => setHidden((current) => new Set(current).add(key(host)))}
      />
    ),
  );
}
