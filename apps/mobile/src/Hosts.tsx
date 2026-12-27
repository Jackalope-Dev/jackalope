import { Button, ConfirmDialog } from '@jackalope/ui';
import { Monitor, Plus, RefreshCw, Trash2 } from 'lucide-react';
import { useState } from 'react';
import { Bar } from './Bar';
import { BottomBar } from './BottomBar';
import type { Host } from './native';
import { Row, RowList } from './Row';
import { StatusPill } from './StatusMark';
import { connectionState, lastSeen, sentence, workRows, workSummary } from './status';
import type { ComputerState } from './useComputers';

/** How this phone reaches a computer, in the words its owner set it up with. */
function route(host: Host) {
  if (host.relay) return host.origin ? 'HTTPS or relay' : 'Encrypted relay';
  if (host.origin.startsWith('http://')) return 'Local network';
  return /\.ts\.net(?::\d+)?$/.test(host.origin) ? 'Tailscale' : 'HTTPS';
}

/** One paired computer: whether this phone reaches it, what waits there, and Remove. */
function Computer({
  host,
  state,
  index,
  onOpen,
  onRetry,
  onRemove,
}: {
  host: Host;
  state?: ComputerState;
  index: number;
  onOpen: () => void;
  onRetry: () => Promise<unknown>;
  onRemove: () => void;
}) {
  const [retrying, setRetrying] = useState(false);
  const status =
    !state || state.remembered ? 'checking' : state.error ? connectionState(state.error) : 'online';
  const summary = state?.error
    ? sentence(lastSeen(state.lastSeen))
    : state?.snapshot
      ? workSummary(workRows(state.snapshot)) || 'Nothing needs you'
      : route(host);
  return (
    <Row
      index={index}
      onPress={onOpen}
      label={`${host.label}: ${status}. ${summary}. Show its work`}
      leading={
        <span className="mobile-mark" data-kind={status === 'online' ? 'computer' : 'offline'}>
          <Monitor size={18} aria-hidden="true" />
        </span>
      }
      title={host.label}
      detail={
        <>
          <StatusPill
            kind={status === 'online' ? 'review' : status === 'checking' ? 'queued' : 'offline'}
            label={status === 'online' ? 'Connected' : sentence(status)}
          />
          <small>{summary}</small>
        </>
      }
    >
      <span className="mobile-row-side">
        {state?.error && (
          <button
            type="button"
            className="mobile-icon-button"
            data-busy={retrying || undefined}
            aria-label={`Try ${host.label} again`}
            disabled={retrying}
            onClick={() => {
              setRetrying(true);
              void onRetry().finally(() => setRetrying(false));
            }}
          >
            <RefreshCw size={18} aria-hidden="true" />
          </button>
        )}
        <ConfirmDialog
          title={`Remove ${host.label} from this phone?`}
          description="This phone stops seeing its work. The computer keeps this phone under Devices until you remove it there too; pair again any time."
          label="Remove"
          busyLabel="Removing…"
          onConfirm={onRemove}
          trigger={
            <button
              type="button"
              className="mobile-icon-button"
              aria-label={`Remove ${host.label} from this phone`}
            >
              <Trash2 size={18} aria-hidden="true" />
            </button>
          }
        />
      </span>
    </Row>
  );
}

/** The computers this phone is paired with; each opens its own work. */
export function Hosts({
  hosts,
  computers,
  onBack,
  onOpen,
  onPair,
  onRetry,
  onRemove,
}: {
  hosts: Host[];
  computers: Record<string, ComputerState>;
  onBack: () => void;
  onOpen: (host: Host) => void;
  onPair: () => void;
  onRetry: (host: Host) => Promise<unknown>;
  onRemove: (host: Host) => void;
}) {
  return (
    <main className="mobile-screen mobile-hosts">
      <Bar title="Computers" onBack={onBack} />
      <RowList label="Paired computers">
        {hosts.map((host, index) => (
          <Computer
            key={host.id}
            host={host}
            state={computers[host.id]}
            index={index}
            onOpen={() => onOpen(host)}
            onRetry={() => onRetry(host)}
            onRemove={() => onRemove(host)}
          />
        ))}
      </RowList>
      <BottomBar>
        <Button size="lg" className="mobile-primary" onClick={onPair}>
          <Plus size={20} aria-hidden="true" />
          Pair a computer
        </Button>
      </BottomBar>
    </main>
  );
}
