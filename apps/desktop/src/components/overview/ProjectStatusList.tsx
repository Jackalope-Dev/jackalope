import {
  ArrowRight,
  ChevronDown,
  CircleCheck,
  CircleX,
  GitBranch,
  GitPullRequest,
  MonitorPlay,
} from 'lucide-react';
import { type ReactNode, useState } from 'react';
import { navigateWorkspace } from '../../lib/app-events';
import { pullRequestPhaseView } from '../../lib/pull-requests';
import type { WorkItem } from '../../lib/task-collection';
import { openWork, selectWork } from '../../lib/work-selection';
import { compactElapsed } from '../../lib/work-signals';
import type { ProjectSummary } from '../../lib/workspace-overview';
import { type Project, useProjectStore } from '../../stores/projectStore';
import { useWorkViewStore } from '../../stores/workViewStore';
import { ProjectMark } from '../projects/ProjectMark';
import './overview.css';

/** Projects listed before the rest fold behind "N more projects". */
const PROJECT_LIMIT = 4;

function ago(time: string | undefined, now: number) {
  if (!time) return '';
  const elapsed = compactElapsed(time, now);
  return elapsed === '<1m' ? 'just now' : elapsed ? `${elapsed} ago` : '';
}

function openProject(project: Project) {
  selectWork();
  useProjectStore.getState().selectProject(project.id);
  useWorkViewStore.getState().setScope('project');
  navigateWorkspace('kanban');
}

function showItem(item: WorkItem, section?: string) {
  openWork(item);
  if (section && item.run && !item.session && !item.managed)
    useWorkViewStore.getState().open(item.run.id, section);
  navigateWorkspace('kanban');
}

/** Open counts in the order they ask for attention; zero counts are left out. */
const COUNTS = [
  { key: 'needsYou', label: (n: number) => `${n} ${n === 1 ? 'needs' : 'need'} you` },
  { key: 'reviewReady', label: (n: number) => `${n} to review` },
  { key: 'running', label: (n: number) => `${n} running` },
  { key: 'drafts', label: (n: number) => `${n} ${n === 1 ? 'draft' : 'drafts'}` },
] as const;

function ProjectCard({ summary, now }: { summary: ProjectSummary; now: number }) {
  const { project, lastCheck } = summary;
  const facts: ReactNode[] = [];
  for (const { pullRequest, item } of summary.pullRequests) {
    const phase = pullRequestPhaseView(pullRequest.phase, pullRequest.provider);
    const detail =
      pullRequest.phase === 'failing' && pullRequest.failing.length
        ? pullRequest.failing.slice(0, 2).join(', ')
        : pullRequest.phase === 'checking' && pullRequest.pending
          ? `${pullRequest.pending} of ${pullRequest.checks} checks running`
          : '';
    facts.push(
      <li key={pullRequest.url} data-tone={phase.tone}>
        <button
          type="button"
          disabled={!item}
          onClick={() => item && showItem(item, 'delivery')}
          title={pullRequest.error ? `Last read failed: ${pullRequest.error}` : undefined}
        >
          <GitPullRequest size={14} aria-hidden="true" />
          <span className="overview-fact-text">
            {pullRequest.number ? `#${pullRequest.number} ` : ''}
            {phase.label}
            {detail ? ` · ${detail}` : ''}
          </span>
        </button>
      </li>,
    );
  }
  if (lastCheck)
    facts.push(
      <li key="check" data-tone={lastCheck.success ? 'success' : 'warning'}>
        <button
          type="button"
          disabled={!lastCheck.item}
          onClick={() => lastCheck.item && showItem(lastCheck.item, 'verify')}
        >
          {lastCheck.success ? (
            <CircleCheck size={14} aria-hidden="true" />
          ) : (
            <CircleX size={14} aria-hidden="true" />
          )}
          <span className="overview-fact-text">
            {lastCheck.success ? 'Checks passed' : 'Checks failed'}
            {lastCheck.command ? ` · ${lastCheck.command}` : ''} · {ago(lastCheck.at, now)}
          </span>
        </button>
      </li>,
    );
  for (const preview of summary.previews)
    facts.push(
      <li key={preview.runId}>
        <button
          type="button"
          onClick={() => {
            useWorkViewStore.getState().open(preview.runId, 'preview');
            navigateWorkspace('kanban');
          }}
        >
          <MonitorPlay size={14} aria-hidden="true" />
          <span className="overview-fact-text">
            Preview on port {preview.port}
            {preview.item ? ` · ${preview.item.title}` : ''}
          </span>
        </button>
      </li>,
    );
  const counts = COUNTS.filter(({ key }) => summary[key] > 0);
  return (
    <li className="overview-project" aria-labelledby={`project-status-${project.id}`}>
      <div className="overview-project-head">
        <button
          type="button"
          className="overview-project-open"
          onClick={() => openProject(project)}
          id={`project-status-${project.id}`}
        >
          <ProjectMark project={project} />
          <span className="overview-project-name">{project.name}</span>
          <ArrowRight size={14} aria-hidden="true" />
        </button>
        {summary.targetBranch && (
          <span className="overview-branch" title="Finished work merges into this branch">
            <GitBranch size={12} aria-hidden="true" />
            {summary.targetBranch}
          </span>
        )}
      </div>
      {counts.length > 0 ? (
        <ul className="overview-counts" aria-label="Open work">
          {counts.map(({ key, label }) => (
            <li key={key} data-key={key}>
              {label(summary[key])}
            </li>
          ))}
        </ul>
      ) : (
        <p className="overview-counts-none">
          {summary.lastActivity
            ? `Nothing open · last activity ${ago(summary.lastActivity, now)}`
            : 'No work yet'}
        </p>
      )}
      {facts.length > 0 && <ul className="overview-facts">{facts}</ul>}
    </li>
  );
}

/**
 * How each project stands: open work by status, its pull requests, last check and running
 * previews. The projects that need a look come first; the rest expand in place.
 */
export function ProjectStatusList({
  summaries,
  now,
}: {
  summaries: ProjectSummary[];
  now: number;
}) {
  const [all, setAll] = useState(false);
  const shown = all ? summaries : summaries.slice(0, PROJECT_LIMIT);
  const more = summaries.length - shown.length;
  return (
    <>
      <ul className="overview-projects">
        {shown.map((entry) => (
          <ProjectCard key={entry.project.id} summary={entry} now={now} />
        ))}
      </ul>
      {more > 0 && (
        <button type="button" className="overview-more" onClick={() => setAll(true)}>
          <span>
            {more} more {more === 1 ? 'project' : 'projects'}
          </span>
          <ChevronDown size={14} aria-hidden="true" />
        </button>
      )}
    </>
  );
}
