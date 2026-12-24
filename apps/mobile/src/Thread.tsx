import type { RemoteTurn } from '@jackalope/contracts/remote';
import { requestText } from '@jackalope/contracts/remote';
import { Button, InlineNotice } from '@jackalope/ui';
import { ArrowDown, Check } from 'lucide-react';
import { useEffect, useLayoutEffect, useRef, useState } from 'react';
import { Avatar } from './Bar';
import { Markdown } from './Markdown';
import { elapsed, nearBottom, turnTime } from './timing';

const page = () => document.scrollingElement ?? document.documentElement;

/**
 * Keeps a thread at its end while the person is reading the end, and leaves it alone once
 * they scroll up: new content then only raises `behind`. Earlier turns added above keep the
 * turn being read in place. `signal` changes whenever the thread's content does.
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
    window.addEventListener('scroll', onScroll, { passive: true });
    return () => window.removeEventListener('scroll', onScroll);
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

const STEPS = 4;

/**
 * What the agent is doing right now: how long it has run, its last few steps with the
 * current one marked, and the end of the reply it is writing.
 */
export function LiveActivity({
  agent,
  startedAt,
  activity,
  streaming,
  waiting,
}: {
  agent?: string;
  startedAt: string;
  activity: string[];
  streaming?: string;
  /** The agent is waiting on an answer, so the clock still runs but no step is current. */
  waiting: boolean;
}) {
  const now = useNow(true);
  // Steps repeat ("Running tests"), so each keeps its place in the whole list as its key.
  const first = Math.max(0, activity.length - STEPS);
  const steps = activity.slice(first).map((text, offset) => ({ text, at: first + offset }));
  return (
    <section className="mobile-live" aria-label="Live activity">
      <Avatar agent={agent} working={!waiting} />
      <div className="mobile-live-body">
        <p className="mobile-live-head">
          <strong>{waiting ? 'Waiting for your answer' : 'Working'}</strong>
          <span className="mobile-live-clock">{elapsed(startedAt, now)}</span>
        </p>
        {steps.length > 0 ? (
          <ol className="mobile-live-steps" aria-live="polite">
            {steps.map((step) => {
              const current = step.at === activity.length - 1 && !waiting;
              return (
                <li key={step.at} data-current={current || undefined}>
                  {current ? (
                    <span className="mobile-live-dot" aria-hidden="true" />
                  ) : (
                    <Check size={14} aria-hidden="true" />
                  )}
                  <span>{step.text}</span>
                </li>
              );
            })}
          </ol>
        ) : (
          !streaming && !waiting && <p className="mobile-working">Starting…</p>
        )}
        {streaming && (
          <div className="mobile-live-stream" aria-hidden="true">
            <p>{streaming}</p>
          </div>
        )}
      </div>
    </section>
  );
}

function Reply({ turn }: { turn: RemoteTurn }) {
  const empty = !turn.text.trim();
  return (
    <article className="mobile-bubble" data-from="agent">
      <Avatar agent={turn.agent} />
      <div className="mobile-bubble-body">
        {!empty && <Markdown>{turn.text}</Markdown>}
        {turn.error && <InlineNotice tone="error">{turn.error}</InlineNotice>}
        {empty && !turn.error && (
          <p className="mobile-working">
            {turn.status === 'stopped' ? 'Stopped before replying.' : 'Ended without a reply.'}
          </p>
        )}
        <time className="mobile-turn-time" dateTime={turn.at}>
          {turnTime(turn.at)}
        </time>
      </div>
    </article>
  );
}

/** A conversation's messages, replies and markers, oldest first. */
export function Turns({
  turns,
  hasOlder,
  loadingOlder,
  onLoadOlder,
}: {
  turns: RemoteTurn[];
  hasOlder: boolean;
  loadingOlder: boolean;
  onLoadOlder: () => void;
}) {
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
      {turns.map((turn) => {
        if (turn.kind === 'note')
          return (
            <p key={turn.id} className="mobile-turn-note">
              {turn.text} · {turnTime(turn.at)}
            </p>
          );
        if (turn.kind === 'reply') return <Reply key={turn.id} turn={turn} />;
        const text = requestText(turn.text);
        if (!text) return null;
        return (
          <article key={turn.id} className="mobile-bubble" data-from="you">
            {turn.from && <small className="mobile-turn-from">{turn.from}</small>}
            <Markdown>{text}</Markdown>
            <time className="mobile-turn-time" dateTime={turn.at}>
              {turn.queued ? 'Queued' : turnTime(turn.at)}
            </time>
          </article>
        );
      })}
    </>
  );
}
