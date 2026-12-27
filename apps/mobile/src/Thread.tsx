import type { RemoteTurn } from '@jackalope/contracts/remote';
import { requestText } from '@jackalope/contracts/remote';
import { Button, InlineNotice } from '@jackalope/ui';
import { ArrowDown, Check, ChevronUp } from 'lucide-react';
import { type ReactNode, useEffect, useLayoutEffect, useRef, useState } from 'react';
import { Avatar } from './Bar';
import { Markdown } from './Markdown';
import { elapsed, nearBottom, turnRuns, turnTime } from './timing';

/** A turn as the thread shows it; `sending` marks a message the host has not confirmed yet. */
export type ShownTurn = RemoteTurn & { sending?: boolean };

const page = () => document.scrollingElement ?? document.documentElement;

/**
 * Keeps a thread at its end while the person is reading the end, and leaves it alone once
 * they scroll up: new content then only raises `behind`. Earlier turns added above keep the
 * turn being read in place. `signal` changes whenever the thread's content does. A keyboard
 * opening shrinks the view, so a followed thread is brought back to its end.
 */
export function useFollow(signal: string, firstId: string | undefined) {
  const following = useRef(true);
  const height = useRef(0);
  const first = useRef(firstId);
  const [behind, setBehind] = useState(false);
  useEffect(() => {
    const onScroll = () => {
      following.current = nearBottom(page());
      if (following.current) setBehind(false);
    };
    const onResize = () => {
      if (following.current) page().scrollTop = page().scrollHeight;
    };
    window.addEventListener('scroll', onScroll, { passive: true });
    window.visualViewport?.addEventListener('resize', onResize);
    return () => {
      window.removeEventListener('scroll', onScroll);
      window.visualViewport?.removeEventListener('resize', onResize);
    };
  }, []);
  // biome-ignore lint/correctness/useExhaustiveDependencies: `signal` stands for the content.
  useLayoutEffect(() => {
    const view = page();
    const prepended = first.current && firstId && first.current !== firstId;
    if (prepended && !following.current) view.scrollTop += view.scrollHeight - height.current;
    else if (following.current) view.scrollTop = view.scrollHeight;
    else if (view.scrollHeight > height.current) setBehind(true);
    first.current = firstId;
    height.current = view.scrollHeight;
  }, [signal, firstId]);
  const jump = () => {
    following.current = true;
    setBehind(false);
    page().scrollTop = page().scrollHeight;
  };
  return { behind, jump };
}

/** Appears above the dock when something arrived while the person was reading earlier turns. */
export function JumpToLatest({ onJump }: { onJump: () => void }) {
  return (
    <button type="button" className="mobile-jump mobile-glass" onClick={onJump}>
      <ArrowDown size={16} aria-hidden="true" />
      New activity
    </button>
  );
}

/** The time now, ticking each second while `running`, for an elapsed-time label. */
function useNow(running: boolean) {
  const [now, setNow] = useState(Date.now);
  useEffect(() => {
    if (!running) return;
    setNow(Date.now());
    const timer = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(timer);
  }, [running]);
  return now;
}

const STEPS = 5;

/**
 * What the agent is doing right now, as one line above the message field: its current
 * step, how long it has run and the controls that stop it (`children`). Tapping the line
 * shows its last few steps.
 */
export function ActivityStrip({
  agent,
  startedAt,
  activity,
  waiting,
  children,
}: {
  agent?: string;
  startedAt: string;
  activity: string[];
  /** The agent is waiting on an answer, so the clock still runs but no step is current. */
  waiting: boolean;
  children?: ReactNode;
}) {
  const now = useNow(true);
  const [open, setOpen] = useState(false);
  // Steps repeat ("Running tests"), so each keeps its place in the whole list as its key.
  const first = Math.max(0, activity.length - STEPS);
  const steps = activity.slice(first).map((text, offset) => ({ text, at: first + offset }));
  const current = waiting ? 'Waiting for your answer' : (activity.at(-1) ?? 'Starting…');
  return (
    <section className="mobile-strip" aria-label="Live activity">
      {open && steps.length > 0 && (
        <ol className="mobile-strip-steps">
          {steps.map((step) => {
            const live = step.at === activity.length - 1 && !waiting;
            return (
              <li key={step.at} data-current={live || undefined}>
                {live ? (
                  <span className="mobile-live-dot" aria-hidden="true" />
                ) : (
                  <Check size={14} aria-hidden="true" />
                )}
                <span>{step.text}</span>
              </li>
            );
          })}
        </ol>
      )}
      <button
        type="button"
        className="mobile-strip-main"
        aria-expanded={open}
        aria-label={`${current}, running for ${elapsed(startedAt, now)}. ${open ? 'Hide' : 'Show'} recent steps`}
        disabled={!steps.length}
        onClick={() => setOpen((value) => !value)}
      >
        <Avatar agent={agent} working={!waiting} />
        <span className="mobile-strip-text">{current}</span>
        <span className="mobile-strip-clock">{elapsed(startedAt, now)}</span>
        {steps.length > 0 && (
          <ChevronUp size={16} className="mobile-strip-chevron" aria-hidden="true" />
        )}
      </button>
      {children}
    </section>
  );
}

/** The end of the reply being written, in the thread where the finished reply will land. */
export function LiveReply({ agent, name, text }: { agent?: string; name: string; text: string }) {
  return (
    <article className="mobile-turn" data-from="agent" data-first data-live aria-hidden="true">
      <header className="mobile-turn-who">
        <Avatar agent={agent} working />
        <span>{name}</span>
      </header>
      <div className="mobile-live-stream">
        <p>{text}</p>
      </div>
    </article>
  );
}

/** A conversation's messages, replies and markers, oldest first. */
export function Turns({
  turns,
  agentName,
  hasOlder,
  loadingOlder,
  onLoadOlder,
}: {
  turns: ShownTurn[];
  /** An agent's display name from its id. */
  agentName: (agent?: string) => string;
  hasOlder: boolean;
  loadingOlder: boolean;
  onLoadOlder: () => void;
}) {
  const runs = turnRuns(turns);
  return (
    <>
      {hasOlder && (
        <Button
          variant="ghost"
          className="mobile-older"
          loading={loadingOlder}
          loadingLabel="Loading…"
          onClick={onLoadOlder}
        >
          Load earlier messages
        </Button>
      )}
      {turns.map((turn, index) => {
        const { first, last } = runs[index];
        if (turn.kind === 'note')
          return (
            <p key={turn.id} className="mobile-turn-note">
              {turn.text} · {turnTime(turn.at)}
            </p>
          );
        const time = last && (
          <time className="mobile-turn-time" dateTime={turn.at}>
            {turn.sending ? 'Sending…' : turn.queued ? 'Queued' : turnTime(turn.at)}
          </time>
        );
        if (turn.kind === 'reply') {
          const empty = !turn.text.trim();
          return (
            <article
              key={turn.id}
              className="mobile-turn"
              data-from="agent"
              data-first={first || undefined}
            >
              {first && (
                <header className="mobile-turn-who">
                  <Avatar agent={turn.agent} />
                  <span>{agentName(turn.agent)}</span>
                </header>
              )}
              {!empty && <Markdown>{turn.text}</Markdown>}
              {turn.error && <InlineNotice tone="error">{turn.error}</InlineNotice>}
              {empty && !turn.error && (
                <p className="mobile-working">
                  {turn.status === 'stopped'
                    ? 'Stopped before replying.'
                    : 'Ended without a reply.'}
                </p>
              )}
              {time}
            </article>
          );
        }
        const text = requestText(turn.text);
        if (!text) return null;
        return (
          <article
            key={turn.id}
            className="mobile-turn"
            data-from="you"
            data-first={first || undefined}
            data-queued={turn.queued || turn.sending || undefined}
          >
            {turn.from && first && <small className="mobile-turn-from">{turn.from}</small>}
            <div className="mobile-bubble">
              <Markdown>{text}</Markdown>
            </div>
            {time}
          </article>
        );
      })}
    </>
  );
}
