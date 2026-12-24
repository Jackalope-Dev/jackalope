import type { Host } from './native';
import { resetLabel, usageRows } from './timing';
import type { ComputerState } from './useComputers';

/** Each computer shows its fullest allowances; the rest are on the computer itself. */
const ROWS = 3;

/**
 * How much of each agent's account allowance is used on each computer, fullest first, with
 * when it resets. Shown only for computers that report it.
 */
export function Usage({
  hosts,
  computers,
}: {
  hosts: Host[];
  computers: Record<string, ComputerState>;
}) {
  const groups = hosts
    .map((host) => ({ host, rows: usageRows(computers[host.id]?.usage ?? []).slice(0, ROWS) }))
    .filter((group) => group.rows.length > 0);
  if (!groups.length) return null;
  return (
    <section className="mobile-section" data-group="usage" aria-label="Limits">
      <h2>Limits</h2>
      <div className="mobile-usage mobile-card mobile-glass">
        {groups.map(({ host, rows }) => (
          <div key={host.id} className="mobile-usage-group">
            {hosts.length > 1 && <h3>{host.label}</h3>}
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
                    data-level={row.used >= 95 ? 'full' : row.used >= 80 ? 'high' : undefined}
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
    </section>
  );
}
