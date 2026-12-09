import { useCapacityStore } from '../stores/capacityStore';
import { useContextMemoryStore } from '../stores/contextMemoryStore';
import { useExecutionStore } from '../stores/executionStore';
import { useMcpStore } from '../stores/mcpStore';
import { type Project, useProjectStore } from '../stores/projectStore';
import { catalogEntry } from './agent-catalog';
import { agentModels } from './agent-models';
import { prepareCodebase } from './codebase';
import { isTauriEnvironment } from './native/env';
import { projectGitState, validateProject } from './project-setup';

export interface PreparationJob {
  id: string;
  label: string;
  result: Promise<void>;
  optional?: boolean;
  /** What someone loses if this check fails, shown beside its error. */
  impact?: string;
}

const pending = new Map<string, Promise<void>>();

function job(id: string, label: string, run: () => Promise<unknown>): PreparationJob {
  let result = pending.get(id);
  if (!result) {
    result = Promise.resolve()
      .then(run)
      .then(() => {})
      .finally(() => pending.delete(id));
    pending.set(id, result);
  }
  return { id, label, result };
}

export function prepareWorkspace(
  project: Project | undefined,
  provisional = false,
): PreparationJob[] {
  const jobs: PreparationJob[] = [
    {
      ...job('history', 'Loading task history', async () => {
        await useExecutionStore.getState().refresh();
        const error = useExecutionStore.getState().historyError;
        if (error) throw new Error(error);
      }),
      impact: 'Earlier tasks and conversations won’t show until history loads.',
    },
  ];
  if (!isTauriEnvironment()) return jobs;
  jobs.push({
    ...job('agents', 'Checking installed agents', async () => {
      await useExecutionStore.getState().discover();
      const error = useExecutionStore.getState().discoveryError;
      if (error) throw new Error(error);
    }),
    impact: 'Jackalope couldn’t tell which agents are installed, so starting work may fail.',
  });
  jobs.push(
    {
      ...job('capacity', 'Reading account quotas', () => useCapacityStore.getState().fetch(false)),
      optional: true,
    },
    {
      ...job('connections', 'Loading configured tools', () =>
        useMcpStore.getState().loadServers(project?.id),
      ),
      optional: true,
    },
    {
      ...job('models', 'Reading agent model catalogs', async () => {
        await useExecutionStore.getState().discover(false);
        const runners = useExecutionStore
          .getState()
          .runners.filter((runner) => runner.available && catalogEntry(runner.id)?.prewarmModels);
        const results = await Promise.allSettled(
          runners.map((runner) => agentModels(runner.id, { refresh: false })),
        );
        if (results.some((result) => result.status === 'rejected'))
          throw new Error(
            'Some model catalogs are unavailable. They can be refreshed in agent configuration.',
          );
      }),
      optional: true,
    },
  );
  if (project) {
    const key = `${project.id}:${project.path}`;
    jobs.push(
      {
        ...job(`project:${key}`, 'Checking the project folder', async () => {
          const info = await validateProject(project.path);
          const current = useProjectStore
            .getState()
            .projects.find((item) => item.id === project.id);
          if (current?.path === project.path)
            useProjectStore.getState().updateProject(project.id, projectGitState(info));
        }),
        impact: 'Check that the folder still exists and you can open it, or choose another.',
      },
      {
        ...job(`context:${key}:${provisional}`, 'Reading repository instructions and context', () =>
          useContextMemoryStore
            .getState()
            .refreshMemory(project, { silent: true, applyDefaults: !provisional }),
        ),
        impact: 'Jackalope won’t have this project’s tech stack, conventions or task lists.',
      },
      job(`map:${key}`, 'Building the local codebase map', () => prepareCodebase(project.path)),
    );
  }
  return jobs;
}
