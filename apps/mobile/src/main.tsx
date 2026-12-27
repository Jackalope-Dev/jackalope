import { describeError } from '@jackalope/contracts/errors';
import { Button, InlineNotice } from '@jackalope/ui';
import { StrictMode, useEffect, useState } from 'react';
import { createRoot } from 'react-dom/client';
import { useAppearance } from './appearance';
import { ComputerPage } from './ComputerPage';
import { moveNewWorkDraft } from './drafts';
import { HostWork, type Opening } from './HostWork';
import { Inbox } from './Inbox';
import { watchKeyboard } from './keyboard';
import { type Direction, moveTo } from './motion';
import { forget, type Host, listHosts, setForeground } from './native';
import { Pairing } from './Pairing';
import { ProjectPage } from './ProjectPage';
import { Projects } from './Projects';
import { Settings } from './Settings';
import { Splash } from './Splash';
import { type Tab, TabBar } from './TabBar';
import { useComputers } from './useComputers';
import { type Item, projectName, useWork } from './useWork';
import '../../desktop/src/index.css';
import '@jackalope/ui/styles.css';
import '../../desktop/src/components/tasks/task-workspace.css';
import './mobile.css';

document.body.classList.add('mobile-body');

declare global {
  interface Window {
    /** Present only in the Android shell; returns the system bar sizes in CSS pixels as JSON. */
    JackalopeInsets?: { get(): string };
  }
}

/** Android's WebView reports zero safe-area insets, so its shell publishes them instead. */
function applyNativeInsets() {
  const raw = window.JackalopeInsets?.get();
  if (!raw) return;
  const insets = JSON.parse(raw) as Record<'top' | 'right' | 'bottom' | 'left', number>;
  for (const [side, value] of Object.entries(insets))
    document.documentElement.style.setProperty(`--safe-${side}`, `${value}px`);
}
applyNativeInsets();
window.addEventListener('jackalope-insets', applyNativeInsets);

/** How long the splash stays at least, so its mark finishes decoding instead of flashing. */
const SPLASH_MS = matchMedia('(prefers-reduced-motion: reduce)').matches ? 0 : 1400;

const NO_HOSTS: Host[] = [];

type Screen =
  | { kind: 'tab'; tab: Tab }
  | { kind: 'project'; hostId: string; projectId: string; back: Screen }
  | { kind: 'computer'; hostId: string; back: Screen }
  | { kind: 'pair'; back: Screen }
  | { kind: 'host'; host: Host; opening: Opening; back: Screen; backLabel: string };

const TAB_NAMES: Record<Tab, string> = {
  inbox: 'Inbox',
  projects: 'Projects',
  settings: 'Settings',
};

/** The section a screen belongs to, which the tab bar marks. */
function tabOf(screen: Screen): Tab {
  return screen.kind === 'tab' ? screen.tab : tabOf(screen.back);
}

/**
 * The installable companion. Work from every paired computer shows together; each
 * conversation opens on the computer that runs it. Requests go through the native layer
 * because the app is not served by the computers it talks to.
 */
function MobileCompanion() {
  const [hosts, setHosts] = useState<Host[] | null>(null);
  const [screen, setScreen] = useState<Screen>({ kind: 'tab', tab: 'inbox' });
  const [splash, setSplash] = useState<'shown' | 'leaving' | 'gone'>('shown');
  const [error, setError] = useState('');
  const [appearance, setAppearance] = useAppearance();
  // A computer just paired is greeted once in Inbox; the greeting clears itself.
  const [welcome, setWelcome] = useState<Host | undefined>();
  useEffect(() => {
    if (!welcome) return;
    const timer = setTimeout(() => setWelcome(undefined), 8000);
    return () => clearTimeout(timer);
  }, [welcome]);
  // A computer's own screen polls it, so the combined lists pause while one is open.
  const { computers, retry, refresh } = useComputers(
    hosts ?? NO_HOSTS,
    screen.kind !== 'host' && screen.kind !== 'pair',
    hosts !== null,
  );
  const work = useWork(hosts ?? NO_HOSTS, computers);
  // A project its computer stopped sharing leaves its page.
  const gone =
    screen.kind === 'project' &&
    !work.loading &&
    !work.projects.some(
      (item) => item.host.id === screen.hostId && item.project.id === screen.projectId,
    );
  useEffect(() => {
    if (gone && screen.kind === 'project') setScreen(screen.back);
  }, [gone, screen]);
  useEffect(() => {
    const started = Date.now();
    void listHosts()
      .then(setHosts)
      .catch((cause) => {
        setHosts([]);
        setError(describeError(cause));
      })
      .finally(() => {
        const wait = Math.max(0, SPLASH_MS - (Date.now() - started));
        setTimeout(() => setSplash('leaving'), wait);
        setTimeout(() => setSplash('gone'), wait + 320);
      });
  }, []);
  useEffect(watchKeyboard, []);
  useEffect(() => {
    const report = () => void setForeground(document.visibilityState === 'visible').catch(() => {});
    document.addEventListener('visibilitychange', report);
    return () => document.removeEventListener('visibilitychange', report);
  }, []);
  const go = (next: Screen, direction: Direction = 'fade') =>
    moveTo(() => {
      setScreen(next);
      window.scrollTo(0, 0);
    }, direction);
  /** Back from a form that rose from the bottom sends it down again. */
  const back = (from: Screen) => {
    if (from.kind === 'tab') return;
    const rose = from.kind === 'pair' || (from.kind === 'host' && 'composing' in from.opening);
    go(from.back, rose ? 'down' : 'back');
  };
  const remove = (host: Host) =>
    void forget(host.id)
      .then(() => {
        const rest = (hosts ?? []).filter((item) => item.id !== host.id);
        setHosts(rest);
        go({ kind: 'tab', tab: 'settings' }, 'back');
      })
      .catch((cause) => setError(describeError(cause)));
  /** What a computer last sent, unless it has not answered since this launch. */
  const listOf = (host: Host) =>
    computers[host.id]?.remembered ? undefined : computers[host.id]?.snapshot;
  const labelOf = (from: Screen): string => {
    if (from.kind === 'tab') return TAB_NAMES[from.tab];
    if (from.kind === 'project') {
      const shared = work.projects.find(
        (item) => item.host.id === from.hostId && item.project.id === from.projectId,
      );
      return shared ? projectName(shared.project) : 'Project';
    }
    if (from.kind === 'computer')
      return hosts?.find((host) => host.id === from.hostId)?.label ?? 'Computer';
    return 'Back';
  };
  const open = (row: Item) =>
    go(
      {
        kind: 'host',
        host: row.host,
        opening: { selected: row.id, snapshot: listOf(row.host) },
        back: screen,
        backLabel: labelOf(screen),
      },
      'forward',
    );
  const compose = (host: Host | undefined, projectId?: string) => {
    if (!host) return;
    go(
      {
        kind: 'host',
        host,
        opening: { composing: true, projectId, snapshot: listOf(host) },
        back: screen.kind === 'host' ? screen.back : screen,
        backLabel: 'Cancel',
      },
      screen.kind === 'host' ? 'fade' : 'up',
    );
  };
  /** New work moves to another computer, carrying the draft typed so far. */
  const switchComputer = (from: Host, to: Host) => {
    moveNewWorkDraft(localStorage, from.id, to.id);
    if (screen.kind !== 'host') return;
    moveTo(() =>
      setScreen({ ...screen, host: to, opening: { composing: true, snapshot: listOf(to) } }),
    );
  };
  const reload = () =>
    void listHosts()
      .then(setHosts)
      .catch(() => {});
  const chooseTab = (tab: Tab) => {
    if (screen.kind === 'tab' && screen.tab === tab)
      window.scrollTo({ top: 0, behavior: 'smooth' });
    else go({ kind: 'tab', tab });
  };
  let view = null;
  let tabbed = false;
  if (hosts) {
    const several = hosts.length > 1;
    if (screen.kind === 'pair' || !hosts.length) {
      view = (
        <Pairing
          onBack={hosts.length && screen.kind === 'pair' ? () => back(screen) : undefined}
          onForgotten={reload}
          onPaired={(host) => {
            // The native layer replaced any earlier entry for the same computer.
            void listHosts()
              .then(setHosts)
              .catch(() =>
                setHosts((current) => [
                  ...(current ?? []).filter((item) => item.id !== host.id),
                  host,
                ]),
              );
            setWelcome(host);
            go({ kind: 'tab', tab: 'inbox' });
          }}
        />
      );
    } else if (screen.kind === 'host') {
      view = (
        <HostWork
          key={`${screen.host.id}:${'selected' in screen.opening ? screen.opening.selected : 'new'}`}
          host={screen.host}
          hosts={hosts}
          opening={screen.opening}
          backLabel={screen.backLabel}
          onBack={() => back(screen)}
          onSwitch={(to) => switchComputer(screen.host, to)}
        />
      );
    } else if (screen.kind === 'project') {
      tabbed = true;
      const shared = work.projects.find(
        (item) => item.host.id === screen.hostId && item.project.id === screen.projectId,
      );
      view = shared && (
        <ProjectPage
          shared={shared}
          computers={computers}
          work={work}
          several={several}
          backLabel={labelOf(screen.back)}
          onBack={() => back(screen)}
          onOpen={open}
          onCompose={() => compose(shared.host, shared.project.id)}
          onRetry={retry}
          onRefresh={refresh}
        />
      );
    } else if (screen.kind === 'computer') {
      tabbed = true;
      const host = hosts.find((item) => item.id === screen.hostId);
      view = host ? (
        <ComputerPage
          host={host}
          state={computers[host.id]}
          backLabel={labelOf(screen.back)}
          onBack={() => back(screen)}
          onRetry={() => retry(host)}
          onRemove={() => remove(host)}
        />
      ) : null;
    } else {
      tabbed = true;
      if (screen.tab === 'settings')
        view = (
          <Settings
            hosts={hosts}
            computers={computers}
            appearance={appearance}
            onAppearance={setAppearance}
            onComputer={(host) =>
              go({ kind: 'computer', hostId: host.id, back: screen }, 'forward')
            }
            onPair={() => go({ kind: 'pair', back: screen }, 'up')}
          />
        );
      else if (screen.tab === 'projects')
        view = (
          <Projects
            hosts={hosts}
            computers={computers}
            work={work}
            onProject={(shared) =>
              go(
                {
                  kind: 'project',
                  hostId: shared.host.id,
                  projectId: shared.project.id,
                  back: screen,
                },
                'forward',
              )
            }
            onOpen={open}
            onCompose={() => compose(work.target)}
            onRetry={retry}
            onRefresh={refresh}
          />
        );
      else
        view = (
          <Inbox
            hosts={hosts}
            computers={computers}
            work={work}
            welcome={welcome}
            onOpen={open}
            onCompose={() => compose(work.target)}
            onProjects={() => go({ kind: 'tab', tab: 'projects' })}
            onRetry={retry}
            onRefresh={refresh}
          />
        );
    }
  }
  return (
    <>
      {error && (
        <InlineNotice
          tone="error"
          className="mobile-app-error"
          action={
            <Button variant="outline" size="sm" onClick={() => setError('')}>
              Dismiss
            </Button>
          }
        >
          {error}
        </InlineNotice>
      )}
      {view}
      {tabbed && <TabBar tab={tabOf(screen)} badge={work.activity.needsYou} onChange={chooseTab} />}
      {splash !== 'gone' && <Splash leaving={splash === 'leaving'} />}
    </>
  );
}

createRoot(document.getElementById('root') as HTMLElement).render(
  <StrictMode>
    <MobileCompanion />
  </StrictMode>,
);
