import { Button, EmptyState, InlineNotice } from '@jackalope/ui';
import { Inbox, Monitor, MonitorCog, Plus, Settings as SettingsIcon, X } from 'lucide-react';
import { useMemo, useState } from 'react';
import { AgentMark } from './Bar';
import { BottomBar } from './BottomBar';
import { MascotHeader } from './Mascot';
import type { Host } from './native';
import { PullToRefresh } from './Pull';
import { useProjectIcons } from './projectIcons';
import { Row, RowList } from './Row';
import { Settings } from './Settings';
import { SkeletonRows } from './Skeleton';
import { StatusMark, StatusPill } from './StatusMark';
import {
  changesLabel,
  connectionState,
  groupWork,
  isOlder,
  lastSeen,
  sentence,
  since,
  statusMark,
  type WorkGroup,
  type WorkRow,
  workAction,
  workRows,
} from './status';
import { Usage } from './Usage';
import type { ComputerState } from './useComputers';

type Item = WorkRow & { host: Host; projectIcon?: string };

/** Finished work shown before the rest folds behind "Show more". */
const RECENT_SHOWN = 6;

/**
 * One item of work as a row: its status leads as a mark, then the title over a line that
 * names the status, project and computer. Tapping anywhere opens it at the step its status
 * implies. Work on an unreachable computer stays readable but does not open.
 */
function WorkItem({
  row,
  several,
  offline,
  index,
  onOpen,
}: {
  row: Item;
  several: boolean;
  offline: boolean;
  index: number;
  onOpen: () => void;
}) {
  const mark = statusMark(row.status);
  const kind = offline ? 'offline' : mark.kind;
  const project = row.projectHint ? `${row.projectName} (${row.projectHint})` : row.projectName;
  const where = [project, several && row.host.label].filter(Boolean).join(' · ');
  // While an agent works, what it is doing right now says more than "Working".
  const label = offline ? 'Offline' : (kind === 'working' && row.step) || mark.short;
  const changes = row.changes && !offline ? changesLabel(row.changes) : '';
  return (
    <Row
      index={index}
      disabled={offline}
      onPress={onOpen}
      label={`${row.title}. ${offline ? 'Its computer is offline.' : `${row.status.label}${changes ? `, ${changes}` : ''}. ${workAction(row).action}.`} ${where}`}
      leading={<StatusMark kind={kind} />}
      title={row.title}
      detail={
        <>
          <StatusPill kind={kind} label={label} />
          {changes && <span className="mobile-row-changes">{changes}</span>}
          {row.projectIcon && (
            <img className="mobile-project-icon" src={row.projectIcon} alt="" draggable={false} />
          )}
          <small>{where}</small>
        </>
      }
      trailing={
        <>
          {row.agent && <AgentMark agent={row.agent} />}
          {row.startedAt && <time dateTime={row.startedAt}>{since(row.startedAt)}</time>}
        </>
      }
    />
  );
}

/**
 * Paired computers as a strip of chips under the header: each shows whether this phone
 * reaches it, and choosing one shows only its work. "All" returns to every computer.
 */
function Devices({
  hosts,
  computers,
  only,
  onSelect,
  onComputers,
}: {
  hosts: Host[];
  computers: Record<string, ComputerState>;
  only?: Host;
  onSelect: (host?: Host) => void;
  onComputers: () => void;
}) {
  return (
    <nav className="mobile-devices" aria-label="Computers">
      {hosts.length > 1 && (
        <button
          type="button"
          className="mobile-device"
          aria-pressed={!only}
          onClick={() => onSelect(undefined)}
        >
          All
        </button>
      )}
      {hosts.map((host) => {
        const state = computers[host.id];
        const status = !state ? 'checking' : state.error ? connectionState(state.error) : 'online';
        return (
          <button
            key={host.id}
            type="button"
            className="mobile-device"
            data-status={
              status === 'online' ? 'online' : status === 'checking' ? 'checking' : 'off'
            }
            aria-pressed={only?.id === host.id || (hosts.length === 1 && !only)}
            aria-label={`${host.label}: ${status}${state?.error ? `, ${lastSeen(state.lastSeen)}` : ''}`}
            onClick={() => onSelect(only?.id === host.id ? undefined : host)}
          >
            <span className="mobile-device-dot" aria-hidden="true" />
            <Monitor size={16} aria-hidden="true" />
            <span className="mobile-device-name">{host.label}</span>
          </button>
        );
      })}
      <button
        type="button"
        className="mobile-device mobile-device-manage"
        aria-label="Manage computers"
        onClick={onComputers}
      >
        <MonitorCog size={16} aria-hidden="true" />
      </button>
    </nav>
  );
}

/** A computer this phone can't reach: who, since when, and a way to try again. */
function Unreachable({
  host,
  state,
  onRetry,
  onDismiss,
}: {
  host: Host;
  state?: ComputerState;
  onRetry: () => Promise<unknown>;
  onDismiss: () => void;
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
          <Button
            variant="ghost"
            size="icon"
            aria-label={`Dismiss ${host.label} notice`}
            onClick={onDismiss}
          >
            <X size={18} aria-hidden="true" />
          </Button>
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

const sectionKind: Record<WorkGroup, string> = {
  'Needs you': 'asks',
  Working: 'working',
  'Ready to review': 'review',
  Recent: 'recent',
};

/**
 * Work across every paired computer in one list, grouped by what it needs from the person:
 * what blocks an agent first, then work in progress, results to review and the rest. With a
 * computer chosen, only its work shows.
 */
export function Work({
  hosts,
  computers,
  only,
  welcome,
  onOpen,
  onCompose,
  onComputers,
  onSelect,
  onRetry,
  onRefresh,
}: {
  hosts: Host[];
  computers: Record<string, ComputerState>;
  only?: Host;
  /** A computer this phone has just paired with, greeted once at the top. */
  welcome?: Host;
  onOpen: (host: Host, id: string) => void;
  onCompose: (host: Host) => void;
  onComputers: () => void;
  onSelect: (host?: Host) => void;
  onRetry: (host: Host) => Promise<unknown>;
  /** Asks every computer for its work now. */
  onRefresh: () => Promise<unknown>;
}) {
  const [settings, setSettings] = useState(false);
  const [allRecent, setAllRecent] = useState(false);
  const shown = only ? [only] : hosts;
  const several = hosts.length > 1 && !only;
  const snapshots = useMemo(
    () => Object.fromEntries(shown.map((host) => [host.id, computers[host.id]?.snapshot])),
    [shown, computers],
  );
  const projectIcon = useProjectIcons(snapshots);
  const rows: Item[] = shown.flatMap((host) =>
    workRows(computers[host.id]?.snapshot ?? null).map((row) => ({
      ...row,
      host,
      projectIcon: projectIcon(host.id, row.projectId),
    })),
  );
  const groups = groupWork(rows);
  const unreachable = shown.filter((host) => computers[host.id]?.error);
  // Hidden per computer and error; a different error brings the notice back. The computer's
  // chip and its read-only rows still show it's offline.
  const [hidden, setHidden] = useState<ReadonlySet<string>>(new Set());
  const noticeKey = (host: Host) => `${host.id}\n${computers[host.id]?.error ?? ''}`;
  const loading = shown.every((host) => !computers[host.id]);
  // New work goes to the first computer that can take it; New work's form can switch.
  const target = shown.find(
    (host) => !computers[host.id]?.error && computers[host.id]?.snapshot?.projects.length,
  );
  const noProjects =
    !target && shown.every((host) => computers[host.id]?.snapshot || computers[host.id]?.error);
  const offline = (row: Item) => Boolean(computers[row.host.id]?.error);
  const activity = {
    needsYou: rows.filter((row) => row.status.needsYou && !offline(row)).length,
    working: rows.filter((row) => row.status.working && !offline(row)).length,
    unreachable: unreachable.map((host) => host.label),
    computers: shown.length,
    loading,
  };
  const list = (items: Item[], label?: string) => (
    <RowList label={label}>
      {items.map((row, index) => (
        <WorkItem
          key={`${row.host.id}:${row.id}`}
          row={row}
          several={several}
          offline={offline(row)}
          index={index}
          onOpen={() => onOpen(row.host, row.id)}
        />
      ))}
    </RowList>
  );
  return (
    <main className="mobile-screen mobile-home">
      <div className="mobile-top mobile-glass">
        <MascotHeader title="Work" activity={activity}>
          <button
            type="button"
            className="mobile-icon-button"
            aria-label="Settings"
            onClick={() => setSettings(true)}
          >
            <SettingsIcon size={20} aria-hidden="true" />
          </button>
        </MascotHeader>
        <Devices
          hosts={hosts}
          computers={computers}
          only={only}
          onSelect={onSelect}
          onComputers={onComputers}
        />
      </div>
      <PullToRefresh onRefresh={onRefresh} />
      {welcome && (
        <InlineNotice tone="success" className="mobile-welcome" role="status">
          Paired with {welcome.label}. Its shared projects show here.
        </InlineNotice>
      )}
      {unreachable.map((host) =>
        hidden.has(noticeKey(host)) ? null : (
          <Unreachable
            key={host.id}
            host={host}
            state={computers[host.id]}
            onRetry={() => onRetry(host)}
            onDismiss={() => setHidden((current) => new Set(current).add(noticeKey(host)))}
          />
        ),
      )}
      {loading && <SkeletonRows label="Loading work…" />}
      {groups.map(([label, items]) => {
        if (!items.length) return null;
        // Waiting work from over a week ago sits under "Older" so fresh asks lead.
        const older = label === 'Needs you' ? items.filter((row) => isOlder(row)) : [];
        const fresh = items.filter((row) => !older.includes(row));
        const folded = label === 'Recent' && !allRecent && fresh.length > RECENT_SHOWN + 1;
        return (
          <section
            key={label}
            className="mobile-section"
            data-group={sectionKind[label]}
            aria-label={label}
          >
            <h2>
              {label} <span>{items.length}</span>
            </h2>
            {fresh.length > 0 && list(folded ? fresh.slice(0, RECENT_SHOWN) : fresh)}
            {folded && (
              <Button variant="ghost" className="mobile-more" onClick={() => setAllRecent(true)}>
                Show {fresh.length - RECENT_SHOWN} more
              </Button>
            )}
            {older.length > 0 && (
              <>
                <h3 className="mobile-subheading">Older</h3>
                {list(older, 'Older')}
              </>
            )}
          </section>
        );
      })}
      {!loading && !rows.length && !unreachable.length && (
        <EmptyState
          icon={Inbox}
          title="No work yet"
          description={
            noProjects
              ? `Choose projects in Devices → Let devices use this one on ${only?.label ?? (shown.length > 1 ? 'one of your computers' : 'your computer')} to start work from here.`
              : 'Start something below; it runs on your computer and shows up here.'
          }
        />
      )}
      {!loading && (
        <Usage hosts={shown.filter((host) => !computers[host.id]?.error)} computers={computers} />
      )}
      <Settings
        open={settings}
        onClose={() => setSettings(false)}
        hosts={hosts}
        computers={computers}
        onComputers={() => {
          setSettings(false);
          onComputers();
        }}
      />
      <BottomBar>
        <Button
          size="lg"
          className="mobile-primary"
          disabled={!target}
          onClick={() => target && onCompose(target)}
        >
          <Plus size={20} aria-hidden="true" />
          New work
        </Button>
      </BottomBar>
    </main>
  );
}
