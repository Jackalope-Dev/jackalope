import { Button, EmptyState, InlineNotice } from '@jackalope/ui';
import { Inbox as InboxIcon, SquarePen } from 'lucide-react';
import { Mascot } from './Mascot';
import { headline } from './mood';
import type { Host } from './native';
import { Page, Section } from './Page';
import { PullToRefresh } from './Pull';
import { SkeletonRows } from './Skeleton';
import { groupWork, isOlder } from './status';
import { Usage } from './Usage';
import type { ComputerState } from './useComputers';
import type { Item, useWork } from './useWork';
import { UnreachableNotices, WorkList } from './WorkList';

/** Finished work shown under Recent; Projects lists the rest. */
const RECENT = 5;

/**
 * What needs the person across every paired computer, as the desktop Inbox: what blocks an
 * agent first, then work in progress and results to review, then the last few finished
 * items. Accounts near a limit show at the end. New work starts from the bar.
 */
export function Inbox({
  hosts,
  computers,
  work,
  welcome,
  onOpen,
  onCompose,
  onProjects,
  onRetry,
  onRefresh,
}: {
  hosts: Host[];
  computers: Record<string, ComputerState>;
  work: ReturnType<typeof useWork>;
  /** A computer this phone has just paired with, greeted once at the top. */
  welcome?: Host;
  onOpen: (row: Item) => void;
  onCompose: () => void;
  onProjects: () => void;
  onRetry: (host: Host) => Promise<unknown>;
  onRefresh: () => Promise<unknown>;
}) {
  const several = hosts.length > 1;
  const groups = Object.fromEntries(groupWork(work.items));
  const needsYou = groups['Needs you'] ?? [];
  // Waiting work from over a week ago sits under "Older" so fresh asks lead.
  const older = needsYou.filter((row) => isOlder(row));
  const fresh = needsYou.filter((row) => !older.includes(row));
  const working = groups.Working ?? [];
  const review = groups['Ready to review'] ?? [];
  const recent = (groups.Recent ?? []).slice(0, RECENT);
  const caughtUp = !needsYou.length && !working.length && !review.length;
  const list = (items: Item[], label: string) => (
    <WorkList
      items={items}
      several={several}
      offline={work.offline}
      label={label}
      onOpen={onOpen}
    />
  );
  return (
    <Page
      title="Inbox"
      tabbed
      className="mobile-inbox"
      subtitle={headline(work.activity)}
      accessory={<Mascot activity={work.activity} />}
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
      {welcome && (
        <InlineNotice tone="success" className="mobile-welcome" role="status">
          Paired with {welcome.label}. Its shared projects show here.
        </InlineNotice>
      )}
      <UnreachableNotices hosts={work.unreachable} computers={computers} onRetry={onRetry} />
      {work.loading && <SkeletonRows label="Loading work…" />}
      {fresh.length > 0 && (
        <Section title="Needs you" count={needsYou.length} tone="asks">
          {list(fresh, 'Needs you')}
        </Section>
      )}
      {older.length > 0 && (
        <Section title={fresh.length ? 'Older' : 'Needs you'} count={older.length} tone="asks">
          {list(older, 'Older')}
        </Section>
      )}
      {review.length > 0 && (
        <Section title="Ready to review" count={review.length}>
          {list(review, 'Ready to review')}
        </Section>
      )}
      {working.length > 0 && (
        <Section title="Working" count={working.length}>
          {list(working, 'Working')}
        </Section>
      )}
      {!work.loading && caughtUp && (
        <EmptyState
          icon={InboxIcon}
          title={work.items.length ? 'You’re all caught up' : 'No work yet'}
          description={
            work.noProjects
              ? `Choose projects in Devices → Let devices use this one on ${several ? 'one of your computers' : 'your computer'} to start work from here.`
              : 'Nothing is waiting on you. New work runs on your computer and shows up here.'
          }
          action={
            work.target ? (
              <Button onClick={onCompose}>
                <SquarePen size={18} aria-hidden="true" />
                New work
              </Button>
            ) : undefined
          }
        />
      )}
      {recent.length > 0 && (
        <Section
          title="Recent"
          action={
            <button type="button" className="mobile-section-link" onClick={onProjects}>
              See all
            </button>
          }
        >
          {list(recent, 'Recent')}
        </Section>
      )}
      {!work.loading && (
        <Usage nearOnly hosts={hosts.filter((host) => !work.offline(host))} computers={computers} />
      )}
    </Page>
  );
}
