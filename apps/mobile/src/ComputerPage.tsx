import { ConfirmDialog } from '@jackalope/ui';
import { RefreshCw, Trash2 } from 'lucide-react';
import { useState } from 'react';
import type { Host } from './native';
import { Page, Section } from './Page';
import { Row, RowList, Tile } from './Row';
import { reach, route } from './Settings';
import { lastSeen, sentence, workRows, workSummary } from './status';
import type { ComputerState } from './useComputers';

/**
 * One paired computer: whether this phone reaches it and how, what waits there, and the
 * actions that try it again or remove it from this phone.
 */
export function ComputerPage({
  host,
  state,
  backLabel,
  onBack,
  onRetry,
  onRemove,
}: {
  host: Host;
  state?: ComputerState;
  backLabel: string;
  onBack: () => void;
  onRetry: () => Promise<unknown>;
  onRemove: () => void;
}) {
  const [retrying, setRetrying] = useState(false);
  const status = reach(state);
  const rows = workRows(state?.snapshot ?? null);
  return (
    <Page
      title={host.label}
      tabbed
      className="mobile-computer"
      onBack={onBack}
      backLabel={backLabel}
    >
      <Section>
        <RowList label="Connection">
          <Row title="Status" trailing={sentence(status)} />
          <Row title="Connection" trailing={route(host)} />
          {state?.error && (
            <Row
              title="Last seen"
              trailing={sentence(lastSeen(state.lastSeen)).replace(/^Last seen /, '')}
            />
          )}
          {state?.snapshot && (
            <Row title="Projects shared" trailing={String(state.snapshot.projects.length)} />
          )}
          {rows.length > 0 && (
            <Row title="Work" trailing={workSummary(rows) || 'Nothing needs you'} />
          )}
        </RowList>
        {state?.error && status !== 'offline' && (
          <p className="mobile-section-footer mobile-error-detail">{state.error}</p>
        )}
      </Section>
      <Section>
        <RowList label="Actions">
          {state?.error && (
            <Row
              tone="accent"
              disabled={retrying}
              onPress={() => {
                setRetrying(true);
                void onRetry().finally(() => setRetrying(false));
              }}
              leading={
                <Tile kind="add">
                  <RefreshCw size={17} />
                </Tile>
              }
              title={retrying ? 'Trying…' : 'Try again'}
            />
          )}
          <li className="mobile-enter">
            <ConfirmDialog
              title={`Remove ${host.label} from this phone?`}
              description="This phone stops seeing its work. The computer keeps this phone under Devices until you remove it there too; pair again any time."
              label="Remove"
              busyLabel="Removing…"
              onConfirm={onRemove}
              trigger={
                <button type="button" className="mobile-row" data-tone="danger">
                  <Tile kind="danger">
                    <Trash2 size={17} />
                  </Tile>
                  <span className="mobile-row-body">
                    <span className="mobile-row-line">
                      <strong className="mobile-row-title">Remove from this phone</strong>
                    </span>
                  </span>
                </button>
              }
            />
          </li>
        </RowList>
      </Section>
    </Page>
  );
}
