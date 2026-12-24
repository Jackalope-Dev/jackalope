import { useEffect, useMemo } from 'react';
import { useShallow } from 'zustand/react/shallow';
import { type KeybindingHandler, useKeybindingHandlers } from '../../hooks/useKeybindings';
import { navigateWorkspace } from '../../lib/app-events';
import type { KeybindingId } from '../../lib/keybindings';
import { openWork, useWorkspaceWork, workProjectId } from '../../lib/work-selection';
import { signalKey } from '../../lib/work-signals';
import { useExecutionStore } from '../../stores/executionStore';
import { useOpenWorkStore } from '../../stores/openWorkStore';
import { GENERAL_PROJECT_ID, useProjectStore } from '../../stores/projectStore';
import { useSidebarStore } from '../../stores/sidebarStore';
import { useOpenSignalKey } from '../tasks/WorkSignals';
import { sidebarProjectOrder } from './WorkSidebar';

/**
 * Switches between recently opened work from the keyboard: Mod+1–9 jumps to one and
 * Ctrl+Tab cycles (both rebindable). The order is the sidebar's, top to bottom: General,
 * then each project as listed, the most recent work first within it.
 */
export function useOpenWorkSwitching() {
  const keys = useOpenWorkStore((state) => state.keys);
  const work = useWorkspaceWork();
  const loading = useExecutionStore((state) => state.loading);
  const openKey = useOpenSignalKey();
  const projects = useProjectStore((state) => state.projects);
  const { projectFolders, projectPlacement } = useSidebarStore(
    useShallow((state) => ({
      projectFolders: state.projectFolders,
      projectPlacement: state.projectPlacement,
    })),
  );
  const byKey = useMemo(() => new Map(work.map((item) => [signalKey(item), item])), [work]);
  const open = useMemo(() => {
    const order = new Map(
      [
        ...projects.filter((project) => project.id === GENERAL_PROJECT_ID),
        ...sidebarProjectOrder(
          projects.filter((project) => project.id !== GENERAL_PROJECT_ID),
          projectFolders,
          projectPlacement,
        ),
      ].map((project, index) => [project.id, index]),
    );
    const place = (key: string) => {
      const item = byKey.get(key);
      const project = item ? workProjectId(item) : null;
      return (project ? order.get(project) : undefined) ?? order.size;
    };
    return keys
      .filter((key) => byKey.has(key))
      .sort(
        (a, b) =>
          place(a) - place(b) || (byKey.get(b)?.date ?? '').localeCompare(byKey.get(a)?.date ?? ''),
      );
  }, [keys, byKey, projects, projectFolders, projectPlacement]);
  useEffect(() => {
    // Forget work that was deleted, once history has loaded.
    if (!loading) useOpenWorkStore.getState().retain(new Set(byKey.keys()));
  }, [byKey, loading]);
  const go = (target: (current: number) => number) => () => {
    if (open.length < 2) return false;
    const item = byKey.get(open[target(open.indexOf(openKey ?? ''))]);
    if (!item) return false;
    openWork(item);
    navigateWorkspace('kanban');
  };
  useKeybindingHandlers({
    ...Object.fromEntries(
      Array.from({ length: 9 }, (_, index) => [
        `tab${index + 1}`,
        go(() => Math.min(index, open.length - 1)),
      ]),
    ),
    nextTab: go((current) => (current + 1) % open.length),
    previousTab: go((current) => (current - 1 + open.length) % open.length),
  } as Partial<Record<KeybindingId, KeybindingHandler>>);
}
