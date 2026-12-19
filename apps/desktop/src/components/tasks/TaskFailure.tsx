import {
  Button,
  Disclosure,
  DisclosureSummary,
  FormField,
  InlineNotice,
  Input,
} from '@jackalope/ui';
import { RotateCw } from 'lucide-react';
import { useState } from 'react';
import { openAgentConfiguration } from '../../lib/app-events';
import type { FailureKind, PreparationRecord } from '../../lib/run-types';
import { agentName } from '../../stores/agentConfigStore';

/** What to do next for failures whose kind has one clear remedy. */
const NEXT_STEP: Partial<Record<FailureKind, string>> = {
  model_unavailable: 'Choose another model for this agent, then retry.',
  context_too_long:
    'Start a new task with a narrower request; continuing resends the full context.',
  provider_refused: 'Rephrase the request or choose another agent, then retry.',
};

/** Matches the backend's handoff focus limit. */
const FOCUS_MAX = 500;

/** The setup command's own output, which is usually where the real cause is. */
function SetupOutput({ preparation }: { preparation: PreparationRecord }) {
  const seconds = Math.round(preparation.durationMs / 1000);
  return (
    <Disclosure>
      <DisclosureSummary>
        Setup output ({preparation.command}
        {preparation.attempts > 1 && `, ${preparation.attempts} attempts`}, {seconds}s)
      </DisclosureSummary>
      <pre className="task-output">{preparation.outputTail || 'No output was recorded.'}</pre>
    </Disclosure>
  );
}

export function TaskFailure({
  message,
  kind,
  agent,
  preparation,
  onInspect,
  onRetry,
  retrying,
  continuesProgress,
}: {
  message: string;
  kind?: FailureKind | null;
  /** The attempt's agent, so a signed-out failure can open its sign-in. */
  agent?: string;
  /** Shown when the attempt died in project setup rather than in the agent. */
  preparation?: PreparationRecord | null;
  onInspect: () => void;
  /** Absent when this attempt cannot be retried, for example once it is superseded. */
  onRetry?: (focus?: string) => void;
  retrying?: boolean;
  /** A retry picks up the changes a provider quota stop left in the attempt's worktree. */
  continuesProgress?: boolean;
}) {
  const [focus, setFocus] = useState('');
  const firstLine = failureSummary(message);
  const summary = firstLine.length > 200 ? `${firstLine.slice(0, 200)}…` : firstLine;
  const failedSetup = !!preparation && !preparation.success;
  // Jackalope's own messages, such as Gemini's sign-in error, can already say what to do.
  const nextStep =
    kind && !/\b(sign in|choose another|start a new|rephras\w*)\b/i.test(message)
      ? NEXT_STEP[kind]
      : undefined;
  const signIn = kind === 'authentication' && agent ? agent : null;
  return (
    <InlineNotice
      tone="error"
      className="task-failure"
      action={
        <>
          {signIn && (
            <Button onClick={() => openAgentConfiguration(signIn)}>
              Sign in to {agentName(signIn)}
            </Button>
          )}
          {onRetry && (
            <Button
              variant="outline"
              disabled={retrying}
              onClick={() => onRetry(continuesProgress ? focus : undefined)}
            >
              <RotateCw size={16} />
              {retrying ? 'Retrying…' : 'Retry'}
            </Button>
          )}
          <Button variant="ghost" onClick={onInspect}>
            Inspect activity
          </Button>
        </>
      }
    >
      <p>{summary || 'The task ended with an error.'}</p>
      {signIn && (
        <p className="task-muted">
          {agentName(signIn)} isn’t signed in on this computer. Sign in, then retry.
        </p>
      )}
      {nextStep && <p className="task-muted">{nextStep}</p>}
      {onRetry && !continuesProgress && (
        <p className="task-muted">
          A retry starts a fresh attempt at the same task and continues in this workspace when the
          agent left it clean.
        </p>
      )}
      {onRetry && continuesProgress && (
        <FormField
          label="Focus for the next agent (optional)"
          description="A retry continues from the changes this attempt left in its workspace."
        >
          <Input
            value={focus}
            maxLength={FOCUS_MAX}
            placeholder="For example: finish the parser before the docs"
            disabled={retrying}
            onChange={(event) => setFocus(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter' && !retrying) onRetry(focus);
            }}
          />
        </FormField>
      )}
      {failedSetup && <SetupOutput preparation={preparation} />}
      {message.trim() !== summary && (
        <Disclosure>
          <DisclosureSummary>Error details</DisclosureSummary>
          <pre className="task-output">{message}</pre>
        </Disclosure>
      )}
    </InlineNotice>
  );
}

/**
 * The line shown for a failure. Providers often wrap the useful text in a JSON
 * body after a short prefix, so a trailing object's "message" is preferred.
 */
function failureSummary(message: string) {
  const text = message.trim();
  const firstLine = text.split('\n')[0];
  const start = text.indexOf('{');
  if (start < 0 || start > firstLine.length) return firstLine;
  try {
    const body = JSON.parse(text.slice(start));
    const detail = body?.message ?? body?.error?.message ?? body?.error;
    if (typeof detail === 'string' && detail.trim()) {
      const prefix = text.slice(0, start).trim().replace(/:$/, '');
      return prefix ? `${prefix}: ${detail.trim()}` : detail.trim();
    }
  } catch {}
  return firstLine;
}
