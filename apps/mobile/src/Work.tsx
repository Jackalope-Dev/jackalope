import { Button, EmptyState, InlineNotice } from '@jackalope/ui';
import {
  Folder,
  Inbox,
  Monitor,
  MonitorCog,
  Plus,
  Settings as SettingsIcon,
  X,
} from 'lucide-react';
import { type ReactNode, useMemo, useState } from 'react';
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
  type ProjectGroup,
  projectGroups,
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

/** Quiet work shown under a project before the rest folds behind "Show more". */
const PROJECT_SHOWN = 3;

/**
 * One item of work as a row: its status leads as a mark, then the title over a line that
 * names the status, project and computer. Tapping anywhere opens it at the step its status
 * implies. Work on an unreachable computer stays readable but does not open. Under its
 * project's heading (`placed`) a row leaves out the project and computer the heading names.
 */
function WorkItem({
  row,
  several,
  placed,
  offline,
  index,
  onOpen,
}: {
  row: Item;
  several: boolean;
  placed?: boolean;
  offline: boolean;
  index: number;
  onOpen: () => void;
}) {
  const mark = statusMark(row.status);
  const kind = offline ? 'offline' : mark.kind;
  const project = row.projectHint ? `${row.projectName} (${row.projectHint})` : row.projectName;
  const where = placed ? '' : [project, several && row.host.label].filter(Boolean).join(' · ');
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
          {row.projectIcon && !placed && (
            <img className="mobile-project-icon" src={row.projectIcon} alt="" draggable={false} />
          )}
          {where && <small>{where}</small>}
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
        const status =
          !state || state.remembered
            ? 'checking'
            : state.error
              ? connectionState(state.error)
              : 'online';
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

/**
 * One shared project: its name, a button that starts work in it, and its quiet work. A
 * project with nothing yet still shows, so its first work can start from here.
 */
function Project({
  group,
  name,
  icon,
  computer,
  offline,
  children,
  onCompose,
}: {
  group: ProjectGroup<Item>;
  name: string;
  icon?: string;
  /** The computer's name, when several are shown together. */
  computer?: string;
  offline: boolean;
  children: ReactNode;
  onCompose: () => void;
}) {
  return (
    <section className="mobile-section mobile-project" aria-label={name}>
      <header className="mobile-project-head">
        {icon ? (
          <img className="mobile-project-icon" src={icon} alt="" draggable={false} />
        ) : (
          <Folder size={16} aria-hidden="true" />
        )}
        <h3>{name}</h3>
        {computer && <small>{computer}</small>}
        <button
          type="button"
          className="mobile-icon-button"
          aria-label={`New work in ${name}`}
          disabled={offline}
          onClick={onCompose}
        >
          <Plus size={20} aria-hidden="true" />
        </button>
      </header>
      {group.rows.length > 0 && children}
    </section>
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
 * what blocks an agent first, then work in progress and results to review. Everything else
 * sits under its project, where new work in that project also starts. With a computer
 * chosen, only its work shows.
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
  /** Starts new work on a computer, in `projectId` when one was chosen. */
  onCompose: (host: Host, projectId?: string) => void;
  onComputers: () => void;
  onSelect: (host?: Host) => void;
  onRetry: (host: Host) => Promise<unknown>;
  /** Asks every computer for its work now. */
  onRefresh: () => Promise<unknown>;
}) {
  const [settings, setSettings] = useState(false);
  const [unfolded, setUnfolded] = useState<ReadonlySet<string>>(new Set());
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
  const quiet = groups.find(([label]) => label === 'Recent')?.[1] ?? [];
  const projects = projectGroups(
    quiet,
    shown.flatMap((host) =>
      (computers[host.id]?.snapshot?.projects ?? []).map((project) => ({
        hostId: host.id,
        project,
      })),
    ),
  );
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
  const list = (items: Item[], label?: string, placed = false) => (
    <RowList label={label}>
      {items.map((row, index) => (
        <WorkItem
          key={`${row.host.id}:${row.id}`}
          row={row}
          several={several}
          placed={placed}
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
        {/* One computer needs no chooser; Settings still leads to its details. */}
        {hosts.length > 1 && (
          <Devices
            hosts={hosts}
            computers={computers}
            only={only}
            onSelect={onSelect}
            onComputers={onComputers}
          />
        )}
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
        if (!items.length || label === 'Recent') return null;
        // Waiting work from over a week ago sits under "Older" so fresh asks lead.
        const older = label === 'Needs you' ? items.filter((row) => isOlder(row)) : [];
        const fresh = items.filter((row) => !older.includes(row));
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
            {fresh.length > 0 && list(fresh)}
            {older.length > 0 && (
              <>
                <h3 className="mobile-subheading">Older</h3>
                {list(older, 'Older')}
              </>
            )}
          </section>
        );
      })}
      {(projects.groups.length > 0 || projects.other.length > 0) && (
        <section className="mobile-section" data-group="projects" aria-label="Projects">
          <h2>Projects</h2>
          {projects.groups.map((group) => {
            const host = shown.find((item) => item.id === group.hostId);
            if (!host) return null;
            const key = `${group.hostId}:${group.project.id}`;
            const { project } = group;
            const folded = !unfolded.has(key) && group.rows.length > PROJECT_SHOWN + 1;
            return (
              <Project
                key={key}
                group={group}
                name={project.hint ? `${project.name} (${project.hint})` : project.name}
                icon={projectIcon(host.id, project.id)}
                computer={several ? host.label : undefined}
                offline={Boolean(computers[host.id]?.error)}
                onCompose={() => onCompose(host, project.id)}
              >
                {list(folded ? group.rows.slice(0, PROJECT_SHOWN) : group.rows, project.name, true)}
                {folded && (
                  <Button
                    variant="ghost"
                    className="mobile-more"
                    onClick={() => setUnfolded((current) => new Set(current).add(key))}
                  >
                    Show {group.rows.length - PROJECT_SHOWN} more
                  </Button>
                )}
              </Project>
            );
          })}
          {projects.other.length > 0 && list(projects.other, 'Other work')}
        </section>
      )}
      {!loading && !rows.length && !projects.groups.length && !unreachable.length && (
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
