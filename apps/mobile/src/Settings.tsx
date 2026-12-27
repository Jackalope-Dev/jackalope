import { SegmentedControl } from '@jackalope/ui';
import { Monitor, Plus } from 'lucide-react';
import { version } from '../package.json';
import type { Appearance } from './appearance';
import type { Host } from './native';
import { Page, Section } from './Page';
import { Row, RowList, Tile } from './Row';
import { connectionState, lastSeen, sentence, workRows, workSummary } from './status';
import { Usage } from './Usage';
import type { ComputerState } from './useComputers';

/** How this phone reaches a computer, in the words its owner set it up with. */
export function route(host: Host) {
  if (host.relay) return host.origin ? 'HTTPS or encrypted relay' : 'Encrypted relay';
  if (host.origin.startsWith('http://')) return 'Local network';
  return /\.ts\.net(?::\d+)?$/.test(host.origin) ? 'Tailscale' : 'HTTPS';
}

/** Whether this phone reaches a computer right now. */
export function reach(state?: ComputerState) {
  if (!state || state.remembered) return 'checking';
  return state.error ? connectionState(state.error) : 'connected';
}

const APPEARANCES = [
  { id: 'system', label: 'System' },
  { id: 'light', label: 'Light' },
  { id: 'dark', label: 'Dark' },
] as const;

/**
 * What this phone is set up with: its computers (each opens to its details), how close each
 * agent account is to its limit, the app's appearance and its version.
 */
export function Settings({
  hosts,
  computers,
  appearance,
  onAppearance,
  onComputer,
  onPair,
}: {
  hosts: Host[];
  computers: Record<string, ComputerState>;
  appearance: Appearance;
  onAppearance: (appearance: Appearance) => void;
  onComputer: (host: Host) => void;
  onPair: () => void;
}) {
  return (
    <Page title="Settings" tabbed className="mobile-settings">
      <Section
        title="Computers"
        footer="Work runs on your computers. This phone shows it and steers it."
      >
        <RowList label="Paired computers">
          {hosts.map((host, index) => {
            const state = computers[host.id];
            const status = reach(state);
            const summary = state?.error
              ? sentence(lastSeen(state.lastSeen))
              : state?.snapshot
                ? workSummary(workRows(state.snapshot)) || route(host)
                : route(host);
            return (
              <Row
                key={host.id}
                index={index}
                onPress={() => onComputer(host)}
                label={`${host.label}: ${status}. ${summary}`}
                leading={
                  <Tile kind={status === 'connected' ? 'computer' : 'offline'}>
                    <Monitor size={17} />
                  </Tile>
                }
                title={host.label}
                detail={
                  <>
                    <span
                      className="mobile-status-text"
                      data-kind={status === 'connected' ? 'online' : 'offline'}
                    >
                      {sentence(status)}
                    </span>
                    <span className="mobile-row-where">{summary}</span>
                  </>
                }
              />
            );
          })}
          <Row
            index={hosts.length}
            tone="accent"
            onPress={onPair}
            leading={
              <Tile kind="add">
                <Plus size={18} />
              </Tile>
            }
            title="Pair a computer"
          />
        </RowList>
      </Section>
      <Usage hosts={hosts.filter((host) => !computers[host.id]?.error)} computers={computers} />
      <Section title="Appearance">
        <div className="mobile-list mobile-appearance">
          <SegmentedControl
            label="Appearance"
            items={APPEARANCES}
            value={appearance}
            onChange={onAppearance}
          />
        </div>
      </Section>
      <Section title="About">
        <RowList label="About">
          <Row title="Jackalope companion" trailing={`Version ${version}`} />
        </RowList>
      </Section>
    </Page>
  );
}
