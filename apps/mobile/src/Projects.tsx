import { EmptyState, SearchField } from '@jackalope/ui';
import { Folder, FolderClosed, SquarePen } from 'lucide-react';
import { useState } from 'react';
import type { Host } from './native';
import { Page, Section } from './Page';
import { PullToRefresh } from './Pull';
import { Row, RowList } from './Row';
import { SkeletonRows } from './Skeleton';
import { connectionState, since, workSummary } from './status';
import type { ComputerState } from './useComputers';
import { type Item, projectName, type SharedProject, type useWork } from './useWork';
import { UnreachableNotices, WorkList } from './WorkList';

/** A project's mark: its own icon when the computer sent one, else a folder. */
export function ProjectIcon({ icon }: { icon?: string }) {
  return icon ? (
    <img className="mobile-project-icon" src={icon} alt="" draggable={false} />
  ) : (
    <span className="mobile-mark" data-kind="project" aria-hidden="true">
      <Folder size={17} />
    </span>
  );
}

/** "2 need you · 1 working", else when it was last active, else that it has no work. */
function projectSummary(rows: Item[]) {
  const summary = workSummary(rows);
  if (summary) return summary;
  const newest = rows
    .map((row) => row.startedAt ?? '')
    .sort()
    .at(-1);
  return newest
    ? `Active ${since(newest) === 'now' ? 'just now' : `${since(newest)} ago`}`
    : 'No work yet';
}

/**
 * Every shared project, as the desktop sidebar lists them: under its computer when there
 * are several, newest activity first, each with what needs you there. Search finds work by
 * title across every project.
 */
export function Projects({
  hosts,
  computers,
  work,
  onProject,
  onOpen,
  onCompose,
  onRetry,
  onRefresh,
}: {
  hosts: Host[];
  computers: Record<string, ComputerState>;
  work: ReturnType<typeof useWork>;
  onProject: (project: SharedProject) => void;
  onOpen: (row: Item) => void;
  onCompose: () => void;
  onRetry: (host: Host) => Promise<unknown>;
  onRefresh: () => Promise<unknown>;
}) {
  const [query, setQuery] = useState('');
  const several = hosts.length > 1;
  const rowsOf = (shared: SharedProject) =>
    work.items.filter(
      (row) => row.host.id === shared.host.id && row.projectId === shared.project.id,
    );
  const newest = (shared: SharedProject) =>
    rowsOf(shared)
      .map((row) => row.startedAt ?? '')
      .sort()
      .at(-1) ?? '';
  const needle = query.trim().toLowerCase();
  const matches = needle
    ? work.items.filter((row) =>
        [row.title, row.projectName].some((text) => text.toLowerCase().includes(needle)),
      )
    : [];
  const foundProjects = needle
    ? work.projects.filter((shared) => projectName(shared.project).toLowerCase().includes(needle))
    : work.projects;
  const projectRows = (projects: SharedProject[]) => (
    <RowList label="Projects">
      {[...projects]
        .map((shared, index) => ({ shared, index, at: newest(shared) }))
        .sort((a, b) => b.at.localeCompare(a.at) || a.index - b.index)
        .map(({ shared }, index) => {
          const rows = rowsOf(shared);
          const offline = work.offline(shared.host);
          const waiting = rows.filter((row) => row.status.needsYou).length;
          return (
            <Row
              key={`${shared.host.id}:${shared.project.id}`}
              index={index}
              onPress={() => onProject(shared)}
              leading={<ProjectIcon icon={shared.icon} />}
              title={projectName(shared.project)}
              detail={
                <span className="mobile-row-where">
                  {offline ? 'Offline' : projectSummary(rows)}
                </span>
              }
              trailing={
                waiting > 0 && !offline ? (
                  <span
                    className="mobile-count-badge"
                    role="img"
                    aria-label={`${waiting} need you`}
                  >
                    {waiting}
                  </span>
                ) : undefined
              }
            />
          );
        })}
    </RowList>
  );
  return (
    <Page
      title="Projects"
      tabbed
      className="mobile-projects"
      actions={
        <button
          type="button"
          className="mobile-icon-button"
          aria-label="New work"
          disabled={!work.target}
          onClick={onCompose}
        >
          <SquarePen size={22} aria-hidden="true" />
        </button>
      }
    >
      <PullToRefresh onRefresh={onRefresh} />
      <SearchField
        containerClassName="mobile-search"
        value={query}
        onValueChange={setQuery}
        placeholder="Search work and projects"
        aria-label="Search work and projects"
        autoComplete="off"
        enterKeyHint="search"
      />
      <UnreachableNotices hosts={work.unreachable} computers={computers} onRetry={onRetry} />
      {work.loading && <SkeletonRows label="Loading projects…" />}
      {needle ? (
        <>
          {foundProjects.length > 0 && (
            <Section title="Projects">{projectRows(foundProjects)}</Section>
          )}
          {matches.length > 0 && (
            <Section title="Work" count={matches.length}>
              <WorkList
                items={matches}
                several={several}
                offline={work.offline}
                label="Matching work"
                onOpen={onOpen}
              />
            </Section>
          )}
          {!foundProjects.length && !matches.length && (
            <EmptyState title="No results" description={`Nothing matches “${query.trim()}”.`} />
          )}
        </>
      ) : several ? (
        hosts.map((host) => {
          const mine = work.projects.filter((shared) => shared.host.id === host.id);
          if (!mine.length) return null;
          const state = computers[host.id];
          return (
            <Section
              key={host.id}
              title={host.label}
              action={
                state?.error ? (
                  <span className="mobile-section-note">{connectionState(state.error)}</span>
                ) : undefined
              }
            >
              {projectRows(mine)}
            </Section>
          );
        })
      ) : (
        work.projects.length > 0 && <Section>{projectRows(work.projects)}</Section>
      )}
      {!needle && !work.loading && !work.projects.length && (
        <EmptyState
          icon={FolderClosed}
          title="No shared projects"
          description={`Choose projects in Devices → Let devices use this one on ${several ? 'one of your computers' : 'your computer'}, and they show here.`}
        />
      )}
    </Page>
  );
}
