import { Button, EmptyState } from '@jackalope/ui';
import { FolderOpen, SquarePen } from 'lucide-react';
import type { Host } from './native';
import { Page, Section } from './Page';
import { ProjectIcon } from './Projects';
import { PullToRefresh } from './Pull';
import { groupWork } from './status';
import type { ComputerState } from './useComputers';
import { type Item, projectName, type SharedProject, type useWork } from './useWork';
import { Unreachable, WorkList } from './WorkList';

/**
 * One project's work, grouped by what it needs from the person, with new work in this
 * project a tap away. Finished work follows as Earlier.
 */
export function ProjectPage({
  shared,
  computers,
  work,
  several,
  backLabel,
  onBack,
  onOpen,
  onCompose,
  onRetry,
  onRefresh,
}: {
  shared: SharedProject;
  computers: Record<string, ComputerState>;
  work: ReturnType<typeof useWork>;
  several: boolean;
  backLabel: string;
  onBack: () => void;
  onOpen: (row: Item) => void;
  onCompose: () => void;
  onRetry: (host: Host) => Promise<unknown>;
  onRefresh: () => Promise<unknown>;
}) {
  const { host, project } = shared;
  const offline = work.offline(host);
  const rows = work.items.filter((row) => row.host.id === host.id && row.projectId === project.id);
  const name = projectName(project);
  return (
    <Page
      title={name}
      tabbed
      className="mobile-project"
      subtitle={several ? host.label : undefined}
      onBack={onBack}
      backLabel={backLabel}
      accessory={<ProjectIcon icon={shared.icon} />}
      actions={
        <button
          type="button"
          className="mobile-icon-button"
          aria-label={`New work in ${name}`}
          disabled={offline}
          onClick={onCompose}
        >
          <SquarePen size={22} aria-hidden="true" />
        </button>
      }
    >
      <PullToRefresh onRefresh={onRefresh} />
      {offline && (
        <Unreachable host={host} state={computers[host.id]} onRetry={() => onRetry(host)} />
      )}
      {groupWork(rows).map(([group, items]) =>
        items.length ? (
          <Section
            key={group}
            title={group === 'Recent' ? 'Earlier' : group}
            count={group === 'Recent' ? undefined : items.length}
            tone={group === 'Needs you' ? 'asks' : undefined}
          >
            <WorkList
              items={items}
              several={false}
              placed
              offline={work.offline}
              label={group}
              onOpen={onOpen}
            />
          </Section>
        ) : null,
      )}
      {!rows.length && (
        <EmptyState
          icon={FolderOpen}
          title="No work in this project yet"
          description={`New work runs on ${host.label} and shows up here.`}
          action={
            offline ? undefined : (
              <Button onClick={onCompose}>
                <SquarePen size={18} aria-hidden="true" />
                New work
              </Button>
            )
          }
        />
      )}
    </Page>
  );
}
