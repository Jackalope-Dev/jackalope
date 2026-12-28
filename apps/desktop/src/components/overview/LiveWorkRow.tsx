import { ArrowRight } from 'lucide-react';
import { navigateWorkspace } from '../../lib/app-events';
import type { LiveEntry } from '../../lib/live-work';
import { openWork } from '../../lib/work-selection';
import { compactElapsed } from '../../lib/work-signals';
import { useBotStore } from '../../stores/botStore';
import type { Project } from '../../stores/projectStore';
import { useWorkViewStore } from '../../stores/workViewStore';
import { AgentStack } from '../agents/AgentAvatar';
import { ProjectMark } from '../projects/ProjectMark';
import './overview.css';

const KIND_LABEL = { bot: 'Bot', review: 'Agent review' } as const;

/** Opens running work where it lives: bots on the Bots page, everything else in Work. */
export function openLiveEntry(entry: LiveEntry) {
  if (entry.session?.persona) {
    useBotStore.getState().openConversation(entry.session.id, entry.session.persona.botId);
    navigateWorkspace('bots');
    return;
  }
  if (!entry.item) return;
  openWork(entry.item);
  // An agent review reports in the reviewed task's review panel.
  if (entry.kind === 'review' && entry.item.run && !entry.item.session && !entry.item.managed)
    useWorkViewStore.getState().open(entry.item.run.id, 'changes');
  navigateWorkspace('kanban');
}

/** One running item: its project, the step it is on and how long it has run. */
export function LiveWorkRow({
  entry,
  project,
  now,
}: {
  entry: LiveEntry;
  project?: Project;
  now: number;
}) {
  const elapsed = compactElapsed(entry.since, now);
  return (
    <li>
      <button
        type="button"
        className="live-row"
        onClick={() => openLiveEntry(entry)}
        disabled={!entry.item && !entry.session}
      >
        <AgentStack agents={entry.agents} state={entry.waiting ? 'waiting' : 'working'} />
        <span className="live-row-text">
          <span className="live-row-title">{entry.title}</span>
          <span className="live-row-meta">
            {project && (
              <span className="live-row-project">
                <ProjectMark project={project} />
                <span>{project.name}</span>
              </span>
            )}
            <span className="live-row-phase">
              {entry.kind === 'review' || entry.kind === 'bot'
                ? `${KIND_LABEL[entry.kind]} · ${entry.phase}`
                : entry.schedule
                  ? `${entry.schedule} · ${entry.phase}`
                  : entry.phase}
            </span>
          </span>
        </span>
        <span className="live-row-end">
          {elapsed && <time dateTime={entry.since}>{elapsed}</time>}
          <ArrowRight size={14} aria-hidden="true" className="live-row-arrow" />
        </span>
      </button>
    </li>
  );
}
