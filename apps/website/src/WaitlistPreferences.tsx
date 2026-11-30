import type {
  PreferenceAgent,
  PreferencePriority,
  WaitlistPreferences as Preferences,
} from '@jackalope/contracts/access';
import type { Platform } from '@jackalope/contracts/platform';
import { Button, Checkbox, Panel } from '@jackalope/ui';
import { ArrowRight, Check, Copy } from 'lucide-react';
import { type FormEvent, useId, useRef, useState } from 'react';
import { accessMessage, accessRequest } from './access-api';

const platformLabels: Record<Platform, string> = {
  macos: 'macOS',
  windows: 'Windows',
  linux: 'Linux',
};
const agentLabels: Record<PreferenceAgent, string> = {
  codex: 'Codex',
  claude: 'Claude Code',
  opencode: 'OpenCode',
  grok: 'Grok',
  antigravity: 'Antigravity',
  cursor: 'Cursor',
  gemini: 'Gemini CLI',
  other: 'Other',
  exploring: 'Still exploring',
};
const priorityLabels: Record<PreferencePriority, string> = {
  parallel: 'Parallel tasks',
  review: 'Reviewing changes',
  context: 'Project memory',
  accounts: 'Accounts & usage',
  recurring: 'Recurring work',
  remote: 'Remote access',
};
const groups = [
  { name: 'platforms', title: 'Where do you build?', options: Object.entries(platformLabels) },
  {
    name: 'agents',
    title: 'Which agents do you use or want to try?',
    options: Object.entries(agentLabels),
  },
  {
    name: 'priorities',
    title: 'What would help you most?',
    options: Object.entries(priorityLabels),
  },
] satisfies { name: keyof Preferences; title: string; options: [string, string][] }[];

/**
 * The same three questions, for a member who is already signed in.
 *
 * The signup version rides a one-time capability token that expires, so anyone
 * who skipped it there could never answer. This one posts against the waitlist
 * session, prefills what they said before, and lets them change their mind.
 */
export function WaitlistQuestions({
  answers,
  onSaved,
}: {
  answers: Preferences | null;
  onSaved: (next: Preferences) => void;
}) {
  const id = useId();
  const [state, setState] = useState<'idle' | 'saving'>('idle');
  const [message, setMessage] = useState('');
  const [open, setOpen] = useState(!answers);
  const pending = useRef(false);

  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (pending.current) return;
    pending.current = true;
    setState('saving');
    setMessage('');
    const data = new FormData(event.currentTarget);
    const preferences = Object.fromEntries(
      groups.map(({ name }) => [name, data.getAll(name) as string[]]),
    ) as unknown as Preferences;
    try {
      await accessRequest('waitlist/preferences', { preferences });
      onSaved(preferences);
      setOpen(false);
      setMessage('Saved. Thanks - this is what we plan against.');
    } catch (error) {
      setMessage(accessMessage(error));
    } finally {
      setState('idle');
      pending.current = false;
    }
  }

  const chosen = (name: string) => (answers?.[name as keyof Preferences] ?? []) as string[];

  return (
    <Panel
      variant="plain"
      className="access-card waitlist-questions"
      aria-labelledby={`${id}-title`}
    >
      <h2 id={`${id}-title`}>Help us decide what to build next.</h2>
      {!open ? (
        <div className="preference-actions">
          <Button
            variant="secondary"
            type="button"
            className="button button-secondary"
            onClick={() => setOpen(true)}
          >
            Update my answers
          </Button>
        </div>
      ) : (
        <form onSubmit={submit}>
          {groups.map((group) => (
            <fieldset key={group.name} disabled={state === 'saving'}>
              <legend>{group.title}</legend>
              <div className="preference-options">
                {group.options.map(([value, label]) => (
                  <label key={value}>
                    <Checkbox
                      name={group.name}
                      value={value}
                      defaultChecked={chosen(group.name).includes(value)}
                    />
                    <span>{label}</span>
                  </label>
                ))}
              </div>
            </fieldset>
          ))}
          <div className="preference-actions">
            <Button
              variant="primary"
              type="submit"
              className="button button-primary"
              disabled={state === 'saving'}
              loading={state === 'saving'}
              loadingLabel="Saving…"
            >
              Save my answers <Check size={16} />
            </Button>
            {answers && (
              <Button
                variant="ghost"
                type="button"
                className="text-link"
                disabled={state === 'saving'}
                onClick={() => setOpen(false)}
              >
                Cancel
              </Button>
            )}
          </div>
        </form>
      )}
      <p role="status">{message}</p>
    </Panel>
  );
}

export function WaitlistPreferences({ token }: { token: string }) {
  const id = useId();
  const [state, setState] = useState<'idle' | 'saving' | 'done' | 'skipped'>('idle');
  const [message, setMessage] = useState('');
  const pending = useRef(false);
  async function submit(event: FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (pending.current) return;
    pending.current = true;
    setState('saving');
    setMessage('');
    const data = new FormData(event.currentTarget);
    const preferences = Object.fromEntries(groups.map(({ name }) => [name, data.getAll(name)]));
    try {
      await accessRequest('preferences', { token, preferences });
      setState('done');
    } catch (error) {
      setState('idle');
      setMessage(accessMessage(error));
    } finally {
      pending.current = false;
    }
  }
  const shareUrl = 'https://jackalope.dev/';
  return (
    <section className="waitlist-preferences" aria-labelledby={`${id}-title`}>
      {state === 'done' || state === 'skipped' ? (
        <>
          <h3 id={`${id}-title`}>
            {state === 'done' ? 'Thanks. Help shape what comes next.' : 'You’re all set.'}
          </h3>
          <p>
            {state === 'done'
              ? 'Your preferences will help us prioritize platforms, agents, and workflows.'
              : 'Check your email and confirm it to finish creating your account.'}
          </p>
          <a href="/tour/" className="button button-primary">
            Explore the app <ArrowRight size={16} />
          </a>
          <Button
            variant="secondary"
            type="button"
            className="button button-secondary"
            onClick={async () => {
              try {
                await navigator.clipboard.writeText(shareUrl);
                setMessage('Link copied.');
              } catch {
                setMessage('Could not copy. You can share jackalope.dev directly.');
              }
            }}
          >
            <Copy size={16} /> Copy public website link
          </Button>
          <p className="signup-consent">
            Once you confirm your email, download Jackalope and sign in to the app with the same
            address.
          </p>
        </>
      ) : (
        <form onSubmit={submit}>
          <h3 id={`${id}-title`}>Make Jackalope fit your work.</h3>
          <p>Optional · Pick all that apply. Your signup is already saved.</p>
          {groups.map((group) => (
            <fieldset key={group.name} disabled={state === 'saving'}>
              <legend>{group.title}</legend>
              <div className="preference-options">
                {group.options.map(([value, label]) => (
                  <label key={value}>
                    <Checkbox name={group.name} value={value} />
                    <span>{label}</span>
                  </label>
                ))}
              </div>
            </fieldset>
          ))}
          <p className="signup-consent">
            Tell us what you use today. See <a href="/agents/">current agent support</a> and our{' '}
            <a href="/roadmap/">roadmap</a>. Answers are saved with new signups; existing
            preferences stay unchanged. <a href="/privacy/#access">Privacy</a>.
          </p>
          <div className="preference-actions">
            <Button
              variant="primary"
              type="submit"
              className="button button-primary"
              disabled={state === 'saving'}
              loading={state === 'saving'}
              loadingLabel="Saving…"
            >
              Save preferences <Check size={16} />
            </Button>
            <Button
              variant="ghost"
              type="button"
              className="text-link"
              disabled={state === 'saving'}
              onClick={() => {
                setMessage('');
                setState('skipped');
              }}
            >
              Skip for now
            </Button>
          </div>
        </form>
      )}
      <p role="status">{message}</p>
    </section>
  );
}

const campaignKeys = ['source', 'medium', 'campaign'] as const;
const campaignValue = /^[a-zA-Z0-9_.-]{1,80}$/;

/**
 * The campaign labels and page for a signup. The app also calls this on every page
 * load: UTM labels arrive on the first URL of a visit, and the form is often
 * submitted a page or two later, so they are kept for the tab's session.
 */
export function signupCampaign() {
  const params = new URLSearchParams(window.location.search);
  const labels: Partial<Record<(typeof campaignKeys)[number], string>> = {};
  for (const key of campaignKeys) {
    const value = params.get(`utm_${key}`);
    if (value && campaignValue.test(value)) labels[key] = value;
  }
  try {
    if (Object.keys(labels).length)
      sessionStorage.setItem('jackalope-signup-source', JSON.stringify(labels));
    else {
      const saved = JSON.parse(sessionStorage.getItem('jackalope-signup-source') || 'null');
      if (saved && typeof saved === 'object')
        for (const key of campaignKeys)
          if (typeof saved[key] === 'string' && campaignValue.test(saved[key]))
            labels[key] = saved[key];
    }
  } catch {}
  const path = window.location.pathname;
  return { ...labels, landing: /^\/[a-zA-Z0-9/_-]{0,179}$/.test(path) ? path : '/' };
}
