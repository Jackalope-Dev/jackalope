import type { Host } from './native';
import { Section } from './Page';
import { resetLabel, usageRows } from './timing';
import type { ComputerState } from './useComputers';

/** Each computer shows its fullest allowances; the rest are on the computer itself. */
const ROWS = 3;
/** Inbox brings up an allowance only once it is this full, as the desktop Inbox does. */
const NEAR = 80;

/**
 * How much of each agent's account allowance is used on each computer, fullest first, with
 * when it resets. Shown only for computers that report it; `nearOnly` keeps only accounts
 * close to their limit.
 */
export function Usage({
  hosts,
  computers,
  nearOnly,
}: {
  hosts: Host[];
  computers: Record<string, ComputerState>;
  nearOnly?: boolean;
}) {
  const groups = hosts
    .map((host) => ({
      host,
      rows: usageRows(computers[host.id]?.usage ?? [])
        .filter((row) => !nearOnly || row.used >= NEAR)
        .slice(0, ROWS),
    }))
    .filter((group) => group.rows.length > 0);
  if (!groups.length) return null;
  return (
    <Section title={nearOnly ? 'Near a limit' : 'Limits'}>
      <div className="mobile-list mobile-usage">
        {groups.map(({ host, rows }) => (
          <div key={host.id} className="mobile-usage-group">
            {hosts.length > 1 && <h4>{host.label}</h4>}
            <ul>
              {rows.map((row) => (
                <li key={`${row.name}:${row.window}`}>
                  <span className="mobile-usage-head">
                    <strong>{row.name}</strong>
                    <small>{row.window}</small>
                    <span className="mobile-usage-used">{row.used}% used</span>
                  </span>
                  <span
                    className="mobile-usage-meter"
                    aria-hidden="true"
                    data-level={row.used >= 95 ? 'full' : row.used >= NEAR ? 'high' : undefined}
                  >
                    <span style={{ width: `${row.used}%` }} />
                  </span>
                  {row.resetsAt && <small>{resetLabel(row.resetsAt)}</small>}
                </li>
              ))}
            </ul>
          </div>
        ))}
      </div>
    </Section>
  );
}
