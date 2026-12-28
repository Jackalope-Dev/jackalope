import type { RemoteProject } from '@jackalope/contracts/remote';
import { useMemo } from 'react';
import type { Activity } from './mood';
import type { Host } from './native';
import { useProjectIcons } from './projectIcons';
import { type WorkRow, workRows } from './status';
import type { ComputerState } from './useComputers';

/** One item of work with the computer that runs it. */
export type Item = WorkRow & { host: Host; projectIcon?: string };

/** One shared project with the computer that shares it. */
export interface SharedProject {
  host: Host;
  project: RemoteProject;
  icon?: string;
}

/**
 * Everything the paired computers have shared, in the shapes the screens list: every item
 * of work, every project, which computers are unreachable and the counts the mascot and the
 * Inbox badge follow. Work on an unreachable computer is kept, readable but not openable.
 */
export function useWork(hosts: Host[], computers: Record<string, ComputerState>) {
  const snapshots = useMemo(
    () => Object.fromEntries(hosts.map((host) => [host.id, computers[host.id]?.snapshot])),
    [hosts, computers],
  );
  const projectIcon = useProjectIcons(snapshots);
  const items: Item[] = hosts.flatMap((host) =>
    workRows(computers[host.id]?.snapshot ?? null).map((row) => ({
      ...row,
      host,
      projectIcon: projectIcon(host.id, row.projectId),
    })),
  );
  const projects: SharedProject[] = hosts.flatMap((host) =>
    (computers[host.id]?.snapshot?.projects ?? []).map((project) => ({
      host,
      project,
      icon: projectIcon(host.id, project.id),
    })),
  );
  const offline = (host: Host) => Boolean(computers[host.id]?.error);
  const unreachable = hosts.filter(offline);
  const loading = hosts.length > 0 && hosts.every((host) => !computers[host.id]);
  const activity: Activity = {
    needsYou: items.filter((row) => row.status.needsYou && !offline(row.host)).length,
    working: items.filter((row) => row.status.working && !offline(row.host)).length,
    unreachable: unreachable.map((host) => host.label),
    computers: hosts.length,
    loading,
  };
  // New work goes to the first computer that can take it; the form can switch.
  const target = hosts.find(
    (host) => !computers[host.id]?.error && computers[host.id]?.snapshot?.projects.length,
  );
  const noProjects =
    !target && hosts.every((host) => computers[host.id]?.snapshot || computers[host.id]?.error);
  return { items, projects, unreachable, loading, activity, target, noProjects, offline };
}

/** A project's name with the folders that tell it apart from another of the same name. */
export const projectName = (project: Pick<RemoteProject, 'name' | 'hint'>) =>
  project.hint ? `${project.name} (${project.hint})` : project.name;
