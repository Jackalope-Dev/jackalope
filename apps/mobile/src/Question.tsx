import { describeError } from '@jackalope/contracts/errors';
import type { PendingUserPrompt } from '@jackalope/contracts/runs';
import { Badge, Button, Checkbox, InlineNotice, Textarea } from '@jackalope/ui';
import {
  Check,
  ExternalLink,
  Hand,
  MessageCircleQuestion,
  ShieldQuestion,
  Undo2,
} from 'lucide-react';
import { type CSSProperties, type ReactNode, useEffect, useRef, useState } from 'react';
import {
  HUMAN_DECLINED,
  HUMAN_DONE,
  humanAnswer,
  instructionSteps,
  multiAnswer,
  opensOnPhone,
  questionShape,
  shownAnswer,
  UNDO_MS,
} from './answers';
import { haptic } from './haptics';

const humanKinds = {
  secret: 'Add a secret',
  sign_in: 'Sign in',
  payment: 'Payment',
  account: 'Create an account',
  signing: 'Signing setup',
  other: 'A step only you can take',
} as const;

/** One answer as a full-width button a thumb can hit; the recommended one says so. */
function Option({
  label,
  recommended,
  primary,
  disabled,
  onChoose,
}: {
  label: string;
  recommended?: boolean;
  primary?: boolean;
  disabled: boolean;
  onChoose: () => void;
}) {
  return (
    <Button
      type="button"
      variant={primary ? 'primary' : 'outline'}
      size="lg"
      className="mobile-option"
      disabled={disabled}
      onClick={onChoose}
    >
      <span className="mobile-option-label">{label}</span>
      {recommended && <Badge variant="accent">Recommended</Badge>}
    </Button>
  );
}

/**
 * A question from an agent, answerable in one or two taps: a choice sends on tap, a
 * permission request is Allow or Deny, several choices send together, and a step only the
 * person can take is marked done or declined. Questions an agent answered show read-only.
 * A one-tap answer waits a few seconds on this phone with Undo beside it, because the
 * computer cannot take an answer back; leaving the screen sends it at once.
 */
export function Question({
  prompt,
  active,
  onAnswer,
}: {
  prompt: PendingUserPrompt;
  /** Whether the attempt that asked is still running and can receive an answer. */
  active: boolean;
  onAnswer: (answer: string) => Promise<void>;
}) {
  const shape = questionShape(prompt);
  const [sending, setSending] = useState<string | null>(null);
  const [sent, setSent] = useState<string | null>(null);
  const [error, setError] = useState('');
  const [text, setText] = useState(shape.kind === 'text' ? (prompt.defaultValue ?? '') : '');
  const [writing, setWriting] = useState(false);
  const [chosen, setChosen] = useState<ReadonlySet<string>>(new Set());
  const inFlight = useRef(false);
  // A one-tap answer on its way: held for the undo window, then sending.
  const [held, setHeld] = useState<{ value: string; key: string } | null>(null);
  const [picked, setPicked] = useState('');
  const answered = prompt.status === 'answered' || sent !== null;
  const locked = !active || answered || sending !== null || held !== null;
  const respond = async (value: string, key = value) => {
    if (!active || answered || inFlight.current || !value.trim()) return;
    inFlight.current = true;
    setSending(key);
    setError('');
    try {
      await onAnswer(value);
      setSent(value);
      haptic('success');
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      inFlight.current = false;
      setSending(null);
    }
  };
  const send = useRef(respond);
  send.current = respond;
  const choose = (value: string, shown = value, key = value) => {
    if (locked) return;
    haptic();
    setPicked(shown);
    setHeld({ value, key });
  };
  useEffect(() => {
    if (!held) return;
    const go = () => {
      setHeld(null);
      void send.current(held.value, held.key);
    };
    const timer = setTimeout(go, UNDO_MS);
    // A backgrounded WebView may never run the timer, so the answer goes before it hides.
    const hide = () => {
      if (document.visibilityState !== 'hidden') return;
      clearTimeout(timer);
      go();
    };
    document.addEventListener('visibilitychange', hide);
    return () => {
      clearTimeout(timer);
      document.removeEventListener('visibilitychange', hide);
    };
  }, [held]);
  const leaving = useRef({ held, onAnswer });
  leaving.current = { held, onAnswer };
  useEffect(
    () => () => {
      const { held: unsent, onAnswer: answer } = leaving.current;
      if (unsent) void answer(unsent.value).catch(() => {});
    },
    [],
  );
  const action = prompt.humanAction;
  const Mark =
    shape.kind === 'human'
      ? Hand
      : shape.kind === 'permission'
        ? ShieldQuestion
        : MessageCircleQuestion;
  const label =
    shape.kind === 'human' && action
      ? humanKinds[action.kind]
      : shape.kind === 'permission'
        ? 'Permission'
        : prompt.header || 'Question';
  const written = (placeholder: string, send: string) => (
    <form
      className="mobile-question-write"
      onSubmit={(event) => {
        event.preventDefault();
        void respond(text.trim(), 'text');
      }}
    >
      <Textarea
        aria-label={placeholder}
        placeholder={placeholder}
        value={text}
        onChange={(event) => setText(event.target.value)}
        disabled={locked}
        maxLength={4000}
        rows={2}
      />
      <Button
        type="submit"
        className="mobile-option"
        disabled={locked || !text.trim()}
        loading={sending === 'text'}
        loadingLabel="Sending…"
      >
        {send}
      </Button>
    </form>
  );
  let body: ReactNode = null;
  if (answered) {
    const by = prompt.answeredBy;
    const value = shownAnswer(by?.answer ?? prompt.answer ?? sent).split('\n')[0];
    body = (
      <p className="mobile-question-answer">
        <Check size={16} aria-hidden="true" />
        <span>
          <small>{by ? `${by.agent} answered for you` : 'You answered'}</small>
          {value}
        </span>
      </p>
    );
  } else if (!active) {
    body = <p className="mobile-note">This attempt ended before the question was answered.</p>;
  } else if (held || (sending !== null && sending !== 'text' && sending !== 'multi')) {
    body = (
      <div className="mobile-question-held" role="status">
        <span className="mobile-question-held-text">
          <small>{held ? 'Sending in a moment' : 'Sending…'}</small>
          {picked}
        </span>
        {held && (
          <Button
            type="button"
            variant="outline"
            onClick={() => {
              haptic();
              setHeld(null);
            }}
          >
            <Undo2 size={16} aria-hidden="true" />
            Undo
          </Button>
        )}
        {held && (
          <span
            className="mobile-question-held-bar"
            style={{ '--undo': `${UNDO_MS}ms` } as CSSProperties}
            aria-hidden="true"
          />
        )}
      </div>
    );
  } else if (shape.kind === 'human' && action) {
    const steps = instructionSteps(action.instructions);
    body = (
      <>
        {steps.length > 1 ? (
          <ol className="mobile-question-steps">
            {steps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ol>
        ) : (
          <p className="mobile-question-why">{steps[0]}</p>
        )}
        {action.secretName && (
          <p className="mobile-question-why">
            Add <code>{action.secretName}</code> on the computer; never send a secret from here.
          </p>
        )}
        {opensOnPhone(action.url) ? (
          <a
            className="ui-button mobile-option"
            data-variant="outline"
            data-size="md"
            href={action.url}
            target="_blank"
            rel="noreferrer"
          >
            <span className="mobile-option-label">Open the link</span>
            <ExternalLink size={16} aria-hidden="true" />
          </a>
        ) : (
          action.url && <p className="mobile-note">This step opens on the computer.</p>
        )}
        {writing && (
          <Textarea
            aria-label="Note for the agent"
            placeholder="Note for the agent (optional)"
            value={text}
            onChange={(event) => setText(event.target.value)}
            disabled={locked}
            maxLength={1000}
            rows={2}
          />
        )}
        <div className="mobile-question-pair">
          <Option
            label="Decline"
            disabled={locked}
            onChoose={() => choose(humanAnswer(HUMAN_DECLINED, text), 'Decline', HUMAN_DECLINED)}
          />
          <Option
            label="Done"
            primary
            disabled={locked}
            onChoose={() => choose(humanAnswer(HUMAN_DONE, text), 'Done', HUMAN_DONE)}
          />
        </div>
        {!writing && (
          <Button
            type="button"
            variant="ghost"
            className="mobile-option"
            onClick={() => setWriting(true)}
          >
            Add a note
          </Button>
        )}
      </>
    );
  } else if (shape.kind === 'permission' || shape.kind === 'confirm') {
    const [deny, allow, more] =
      shape.kind === 'permission'
        ? [shape.deny, shape.allow, shape.more]
        : [shape.no, shape.yes, []];
    body = (
      <>
        <div className="mobile-question-pair">
          <Option
            label={shape.kind === 'permission' ? 'Deny' : deny}
            disabled={locked}
            onChoose={() => choose(deny)}
          />
          <Option
            label={shape.kind === 'permission' ? (more.length ? allow : 'Allow') : allow}
            primary
            disabled={locked}
            onChoose={() => choose(allow)}
          />
        </div>
        {more.map((option) => (
          <Option key={option} label={option} disabled={locked} onChoose={() => choose(option)} />
        ))}
      </>
    );
  } else if (shape.kind === 'multi') {
    body = (
      <>
        <ul className="mobile-question-checks">
          {shape.options.map((option) => (
            <li key={option}>
              <label>
                <Checkbox
                  checked={chosen.has(option)}
                  disabled={locked}
                  onChange={(event) => {
                    const next = new Set(chosen);
                    if (event.target.checked) next.add(option);
                    else next.delete(option);
                    setChosen(next);
                  }}
                />
                <span>{option}</span>
                {option === prompt.recommended && <Badge variant="accent">Recommended</Badge>}
              </label>
            </li>
          ))}
        </ul>
        <Button
          type="button"
          className="mobile-option"
          disabled={locked || !chosen.size}
          loading={sending === 'multi'}
          loadingLabel="Sending…"
          onClick={() => void respond(multiAnswer(shape.options, chosen), 'multi')}
        >
          {chosen.size ? `Send ${chosen.size} selected` : 'Choose at least one'}
        </Button>
      </>
    );
  } else if (shape.kind === 'choice') {
    // The recommended answer leads, as the one most people take.
    const ordered = [...shape.options].sort(
      (a, b) => Number(b === prompt.recommended) - Number(a === prompt.recommended),
    );
    body = (
      <>
        {ordered.map((option) => (
          <Option
            key={option}
            label={option}
            recommended={option === prompt.recommended}
            primary={option === prompt.recommended}
            disabled={locked}
            onChoose={() => choose(option)}
          />
        ))}
        {shape.other &&
          (writing ? (
            written('Your answer', 'Send answer')
          ) : (
            <Button
              type="button"
              variant="ghost"
              className="mobile-option"
              disabled={locked}
              onClick={() => setWriting(true)}
            >
              Something else
            </Button>
          ))}
      </>
    );
  } else {
    body = written('Your answer', 'Send answer');
  }
  return (
    <section
      className="mobile-question mobile-glass"
      data-answered={answered || undefined}
      aria-label={label}
    >
      <header className="mobile-question-head">
        <Mark size={18} aria-hidden="true" />
        <span>{label}</span>
        {prompt.status === 'deciding' && !answered && <Badge>An agent is deciding first</Badge>}
      </header>
      <p className="mobile-question-text">{prompt.question}</p>
      {!answered && (prompt.rationale || prompt.whyAsk) && (
        <p className="mobile-question-why">{prompt.rationale || prompt.whyAsk}</p>
      )}
      {body}
      {error && <InlineNotice tone="error">{error}</InlineNotice>}
    </section>
  );
}
