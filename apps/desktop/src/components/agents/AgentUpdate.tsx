import { describeError } from '@jackalope/contracts/errors';
import { Button, DialogFooter, InlineNotice } from '@jackalope/ui';
import { useEffect, useRef, useState } from 'react';
import { plainTerminalText, startAgentUpdate } from '../../lib/agent-install';
import { pollSignIn, stopSignIn } from '../../lib/agent-profiles';
import { CommandLine } from '../setup/StatusRow';

type Run =
  | { kind: 'idle' }
  | { kind: 'running' }
  | { kind: 'failed'; message: string }
  | { kind: 'done' };

/** Keeps the end of a long update log. */
const LOG_LIMIT = 20_000;

/**
 * The body of the Update dialog: shows the exact command, runs it after the person
 * clicks Update, streams its output and re-checks agents when it succeeds.
 */
export function AgentUpdate({
  agentId,
  agentName,
  command,
  canRun,
  onUpdated,
  onClose,
}: {
  /** The catalog agent whose command the host runs. */
  agentId: string;
  agentName: string;
  command: string;
  canRun: boolean;
  onUpdated: () => Promise<void>;
  onClose: () => void;
}) {
  const [run, setRun] = useState<Run>({ kind: 'idle' });
  const [log, setLog] = useState('');
  const alive = useRef(true);
  const session = useRef<string | null>(null);
  const logView = useRef<HTMLPreElement>(null);
  // biome-ignore lint/correctness/useExhaustiveDependencies: Follows new output.
  useEffect(() => {
    logView.current?.scrollTo({ top: logView.current.scrollHeight });
  }, [log]);
  useEffect(() => {
    alive.current = true;
    return () => {
      alive.current = false;
      if (session.current) void stopSignIn(session.current).catch(() => {});
    };
  }, []);

  const fail = (message: string) => {
    if (alive.current) setRun({ kind: 'failed', message });
  };

  const start = async () => {
    setLog('');
    setRun({ kind: 'running' });
    let id: string;
    try {
      id = await startAgentUpdate(agentId);
    } catch (cause) {
      fail(describeError(cause));
      return;
    }
    if (!alive.current) {
      void stopSignIn(id).catch(() => {});
      return;
    }
    session.current = id;
    let cursor = 0;
    let raw = '';
    while (alive.current && session.current === id) {
      try {
        const view = await pollSignIn(id, cursor);
        for (const chunk of view.chunks) {
          raw = (raw + chunk.data).slice(-LOG_LIMIT);
          cursor = chunk.sequence;
        }
        if (alive.current) setLog(plainTerminalText(raw));
        if (view.state === 'running') {
          await new Promise((resolve) => setTimeout(resolve, 300));
          continue;
        }
        session.current = null;
        void stopSignIn(id).catch(() => {});
        if (view.state === 'exited' && view.exitCode === 0) {
          await onUpdated().catch(() => {});
          if (alive.current) setRun({ kind: 'done' });
        } else if (view.state === 'cancelled') fail('Update canceled.');
        else fail(`${agentName} did not update. Review the output, then try again.`);
        return;
      } catch (cause) {
        session.current = null;
        fail(describeError(cause));
        return;
      }
    }
  };

  const cancel = async () => {
    const id = session.current;
    session.current = null;
    if (id) await stopSignIn(id).catch(() => {});
    fail('Update canceled.');
  };

  const running = run.kind === 'running';
  return (
    <div className="agent-update">
      <CommandLine command={command} label="Update command" />
      {!canRun && <InlineNotice>Updating an agent needs the desktop app.</InlineNotice>}
      {log && (
        <pre
          ref={logView}
          className="agent-update-log"
          role="log"
          aria-label={`${agentName} update`}
        >
          {log}
        </pre>
      )}
      {run.kind === 'failed' && <InlineNotice tone="error">{run.message}</InlineNotice>}
      {run.kind === 'done' && (
        <InlineNotice tone="success">{agentName} is up to date.</InlineNotice>
      )}
      <DialogFooter>
        {running ? (
          <Button variant="outline" onClick={() => void cancel()}>
            Cancel update
          </Button>
        ) : run.kind === 'done' ? (
          <Button onClick={onClose}>Done</Button>
        ) : (
          <>
            <Button variant="ghost" onClick={onClose}>
              Close
            </Button>
            <Button disabled={!canRun} onClick={() => void start()}>
              {run.kind === 'failed' ? 'Try again' : `Update ${agentName}`}
            </Button>
          </>
        )}
      </DialogFooter>
    </div>
  );
}
