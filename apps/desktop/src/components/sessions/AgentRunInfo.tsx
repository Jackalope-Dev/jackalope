import { durationLabel, elapsedLabel, isActive } from '@jackalope/contracts/runs';
import { runHostName } from '../../lib/computers';
import { effortLabel, isReasoningEffort } from '../../lib/reasoning-effort';
import type { TaskRun } from '../../lib/run-types';
import { agentName } from '../../stores/agentConfigStore';

type InfoRun = Pick<
  TaskRun,
  | 'agent'
  | 'model'
  | 'modelMismatch'
  | 'reasoningEffort'
  | 'account'
  | 'accountBinding'
  | 'host'
  | 'remote'
  | 'status'
  | 'startedAt'
  | 'endedAt'
  | 'usage'
>;

const name = (agent: string) => (agent === 'auto' ? 'Jackalope' : agentName(agent));

/** The facts about one attempt, as label and value pairs; unknown ones are left out. */
function runFacts(run: InfoRun): [label: string, value: string][] {
  const facts: [string, string][] = [
    ['Model', run.modelMismatch?.served ?? (run.model || 'Agent default')],
  ];
  const effort = run.reasoningEffort;
  if (effort) facts.push(['Effort', isReasoningEffort(effort) ? effortLabel(effort) : effort]);
  const account = run.accountBinding?.label || run.account;
  if (account) facts.push(['Account', account]);
  const host = runHostName(run);
  if (host) facts.push(['Runs on', host]);
  const started = Date.parse(run.startedAt);
  if (!Number.isNaN(started)) {
    if (isActive(run)) facts.push(['Working for', elapsedLabel(run.startedAt)]);
    else if (run.endedAt)
      facts.push(['Took', durationLabel((Date.parse(run.endedAt) - started) / 1000)]);
  }
  const cost = run.usage.reported ? run.usage.estimatedCostUsd : null;
  if (cost) facts.push(['Estimated cost', `$${cost.toFixed(2)}`]);
  return facts;
}

/** One line for screen readers, in place of the visual card. */
export function agentRunLabel(agent: string, run?: InfoRun | null, title?: string) {
  const facts = run ? runFacts(run).map(([label, value]) => `${label} ${value}`) : [];
  return [title ?? name(run?.agent || agent), ...facts].join(', ');
}

/**
 * Who is doing the work and how: the agent, its model and account, and how long the
 * attempt has run. Shown when pointing at an agent's character.
 */
export function AgentRunInfo({
  agent,
  run,
  title,
}: {
  /** The agent before any attempt exists. */
  agent: string;
  run?: InfoRun | null;
  /** A bot's name, shown above the agent's. */
  title?: string;
}) {
  const agentLabel = name(run?.agent || agent);
  const facts = run ? runFacts(run) : [];
  return (
    <span className="agent-run-info">
      <strong>{title ?? agentLabel}</strong>
      {title && title !== agentLabel && <span className="agent-run-info-note">{agentLabel}</span>}
      {run?.modelMismatch && (
        <span className="agent-run-info-note">
          {run.modelMismatch.fallback
            ? `Overload fallback for ${run.modelMismatch.requested}`
            : `Requested ${run.modelMismatch.requested}`}
        </span>
      )}
      {facts.map(([label, value]) => (
        <span key={label} className="agent-run-info-row">
          <span>{label}</span>
          <span>{value}</span>
        </span>
      ))}
    </span>
  );
}
