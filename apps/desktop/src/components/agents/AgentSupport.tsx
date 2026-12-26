import { Check, Minus, X } from 'lucide-react';
import { type AgentCapability, agentCapabilities, catalogEntry } from '../../lib/agent-catalog';
import './agent-support.css';

function Group({
  title,
  state,
  items,
}: {
  title: string;
  state: 'full' | 'partial' | 'none';
  items: AgentCapability[];
}) {
  if (!items.length) return null;
  const Icon = state === 'full' ? Check : state === 'partial' ? Minus : X;
  return (
    <div className="agent-support-group" data-state={state}>
      <h4>
        <Icon size={14} aria-hidden="true" />
        {title}
      </h4>
      <ul>
        {items.map((item) => (
          <li key={item.id}>
            <span className="agent-support-label">{item.label}</span>
            {state !== 'full' && item.note && (
              <span className="agent-support-note">{item.note}</span>
            )}
          </li>
        ))}
      </ul>
    </div>
  );
}

/**
 * What one agent gets in Jackalope, from the catalog's capability record: everything that
 * works in full, then what is partial or missing with the reason.
 */
export function AgentSupport({ adapter }: { adapter: string }) {
  const support = catalogEntry(adapter);
  const groups = agentCapabilities(adapter);
  if (!support || !groups)
    return <p className="task-muted">Choose a supported adapter to see its capabilities.</p>;
  if (support.tasksInDevelopment)
    return (
      <p className="task-muted">
        Separate account setup is available. Running work with this agent is still in development.
      </p>
    );
  return (
    <section aria-label={`What ${support.name} gets in Jackalope`} className="agent-support">
      <Group title="Full" state="full" items={groups.full} />
      <Group title="Partial" state="partial" items={groups.partial} />
      <Group title={`Not available for ${support.shortName}`} state="none" items={groups.none} />
      {(support.accountsNote || support.supportNote) && (
        <p className="task-muted">
          {[support.accountsNote, support.supportNote].filter(Boolean).join(' ')}
        </p>
      )}
    </section>
  );
}
