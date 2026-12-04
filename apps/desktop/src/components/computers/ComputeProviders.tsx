import { describeError } from '@jackalope/contracts/errors';
import {
  Button,
  ConfirmDialog,
  CopyButton,
  DropdownMenu,
  IconButton,
  InlineNotice,
  LinkButton,
  SecretField,
  SettingBody,
  SettingGroup,
} from '@jackalope/ui';
import { CircleCheck, MoreHorizontal } from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import {
  beginComputeProviderSignIn,
  type ComputeProvider,
  cancelComputeProviderSignIn,
  checkComputeProvider,
  completeComputeProviderSignIn,
  computeProviders,
  computeProviderUsage,
  connectComputeProviderToken,
  disconnectComputeProvider,
  formatSpend,
  type ProviderUsage,
  refusedToken,
} from '../../lib/computers';
import { isTauriEnvironment, openExternalUrl } from '../../lib/native/env';
import './computers.css';

/** Every compute provider with its connection, and this month's spend where known. */
export function useComputeProviders() {
  const [providers, setProviders] = useState<ComputeProvider[] | null>(null);
  const [usage, setUsage] = useState<Record<string, ProviderUsage>>({});
  const [error, setError] = useState('');

  const loadUsage = useCallback((list: ComputeProvider[]) => {
    for (const provider of list.filter((item) => item.connected)) {
      void computeProviderUsage(provider.id).then(
        (value) =>
          setUsage((current) => {
            if (!value) return current;
            return { ...current, [provider.id]: value };
          }),
        // Spend is extra detail; the connection itself reports problems.
        () => undefined,
      );
    }
  }, []);

  const refresh = useCallback(async () => {
    if (!isTauriEnvironment()) return;
    try {
      const next = await computeProviders();
      setProviders(next);
      setError('');
      loadUsage(next);
    } catch (cause) {
      setError(describeError(cause));
    }
  }, [loadUsage]);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  const replace = useCallback(
    (next: ComputeProvider) => {
      setProviders(
        (current) => current?.map((item) => (item.id === next.id ? next : item)) ?? null,
      );
      if (!next.connected) {
        setUsage(({ [next.id]: _, ...rest }) => rest);
      } else {
        loadUsage([next]);
      }
    },
    [loadUsage],
  );

  return { providers, usage, error, refresh, replace };
}

/** A pasted API key or token, checked by the provider before it is saved. */
function TokenConnect({
  provider,
  onConnected,
}: {
  provider: ComputeProvider;
  onConnected: (next: ComputeProvider) => void;
}) {
  const [token, setToken] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const field = provider.token;
  if (!field) return null;
  const refused = refusedToken(provider, token);
  return (
    <form
      className="compute-provider-connect"
      onSubmit={(event) => {
        event.preventDefault();
        if (refused) return;
        setBusy(true);
        setError('');
        void connectComputeProviderToken(provider.id, token)
          .then((next) => {
            setToken('');
            onConnected(next);
          })
          .catch((cause) => setError(describeError(cause)))
          .finally(() => setBusy(false));
      }}
    >
      <SecretField
        label={field.label}
        description={field.help}
        placeholder={field.placeholder}
        value={token}
        disabled={busy}
        onValueChange={(value) => {
          setToken(value);
          if (error) setError('');
        }}
        check={(value) => {
          const message = refusedToken(provider, value);
          return message ? { tone: 'error', message } : undefined;
        }}
      />
      {error && <InlineNotice tone="error">{error}</InlineNotice>}
      <div className="compute-provider-actions">
        <Button
          type="submit"
          loading={busy}
          loadingLabel="Checking…"
          disabled={!token.trim() || !!refused}
        >
          Connect
        </Button>
        <LinkButton external onClick={() => void openExternalUrl(field.url)}>
          {field.urlLabel}
        </LinkButton>
      </div>
    </form>
  );
}

/** Sign in in the browser; Jackalope waits for the browser to come back. */
function OauthConnect({
  provider,
  onConnected,
}: {
  provider: ComputeProvider;
  onConnected: (next: ComputeProvider) => void;
}) {
  const [waiting, setWaiting] = useState(false);
  const [error, setError] = useState('');
  const canceled = useRef(false);

  const start = async () => {
    canceled.current = false;
    setError('');
    setWaiting(true);
    try {
      const url = await beginComputeProviderSignIn(provider.id);
      await openExternalUrl(url);
      onConnected(await completeComputeProviderSignIn(provider.id));
    } catch (cause) {
      if (!canceled.current) setError(describeError(cause));
    } finally {
      setWaiting(false);
    }
  };

  // A sign-in left waiting when the card goes away would hold its listener.
  useEffect(
    () => () => {
      if (isTauriEnvironment()) void cancelComputeProviderSignIn(provider.id).catch(() => {});
    },
    [provider.id],
  );

  return (
    <div className="compute-provider-connect">
      {waiting ? (
        <div className="compute-provider-actions" aria-live="polite">
          <span className="compute-provider-waiting">
            Waiting for {provider.label}… Finish signing in in your browser.
          </span>
          <Button
            variant="outline"
            onClick={() => {
              canceled.current = true;
              void cancelComputeProviderSignIn(provider.id);
            }}
          >
            Cancel
          </Button>
        </div>
      ) : (
        <div className="compute-provider-actions">
          <Button onClick={() => void start()}>Sign in with {provider.label}</Button>
        </div>
      )}
      {error && <InlineNotice tone="error">{error}</InlineNotice>}
    </div>
  );
}

/** The person's GitHub CLI sign-in, with the exact command when it lacks a permission. */
function GithubCliConnect({
  provider,
  onConnected,
}: {
  provider: ComputeProvider;
  onConnected: (next: ComputeProvider) => void;
}) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const check = () => {
    setBusy(true);
    setError('');
    void checkComputeProvider(provider.id)
      .then(onConnected)
      .catch((cause) => setError(describeError(cause)))
      .finally(() => setBusy(false));
  };
  return (
    <div className="compute-provider-connect">
      {provider.command && (
        <div className="compute-provider-command">
          <code>{provider.command}</code>
          <CopyButton text={provider.command} label="Copy command" size="sm" />
        </div>
      )}
      {error && <InlineNotice tone="error">{error}</InlineNotice>}
      <div className="compute-provider-actions">
        <Button
          variant={provider.command ? 'outline' : 'primary'}
          loading={busy}
          loadingLabel="Checking…"
          onClick={check}
        >
          {provider.command ? 'Check again' : 'Use your GitHub sign-in'}
        </Button>
      </div>
    </div>
  );
}

/** The one way to connect a provider, for its card or the computer chooser. */
export function ProviderConnect({
  provider,
  onConnected,
}: {
  provider: ComputeProvider;
  onConnected: (next: ComputeProvider) => void;
}) {
  if (provider.connect === 'oauth')
    return <OauthConnect provider={provider} onConnected={onConnected} />;
  if (provider.connect === 'github-cli')
    return <GithubCliConnect provider={provider} onConnected={onConnected} />;
  return <TokenConnect provider={provider} onConnected={onConnected} />;
}

/** "Connected as octocat", or what is wrong with the connection. */
export function ProviderConnection({ provider }: { provider: ComputeProvider }) {
  if (provider.connected) {
    return (
      <p className="compute-provider-state" data-connected="">
        <CircleCheck size={14} aria-hidden="true" />
        <span>{provider.account ? `Connected as ${provider.account}` : 'Connected'}</span>
      </p>
    );
  }
  if (provider.detail) {
    // The command itself is shown below the notice with a copy button.
    const detail = provider.command
      ? provider.detail.replace(provider.command, 'this command')
      : provider.detail;
    return <InlineNotice tone="warning">{detail}</InlineNotice>;
  }
  return <p className="compute-provider-state">Not connected</p>;
}

function ProviderCard({
  provider,
  usage,
  onChange,
}: {
  provider: ComputeProvider;
  usage?: ProviderUsage;
  onChange: (next: ComputeProvider) => void;
}) {
  const [confirming, setConfirming] = useState(false);
  // Codespaces keep nothing on this device, so there is nothing to disconnect.
  const disconnectable = provider.connected && provider.connect !== 'github-cli';
  const facts = [
    { label: 'Price', value: provider.pricing },
    { label: 'Regions', value: provider.regions },
    ...(usage ? [{ label: 'This month', value: formatSpend(usage.totalUsd) }] : []),
    {
      label: 'Used by',
      value:
        provider.computers === 0
          ? 'No computers'
          : `${provider.computers} ${provider.computers === 1 ? 'computer' : 'computers'}`,
    },
  ];
  return (
    <article className="compute-provider-card" aria-labelledby={`compute-provider-${provider.id}`}>
      <header className="compute-provider-header">
        <h3 id={`compute-provider-${provider.id}`}>{provider.label}</h3>
        {disconnectable && (
          <DropdownMenu.Root>
            <DropdownMenu.Trigger asChild>
              <IconButton label={`${provider.label} options`}>
                <MoreHorizontal size={16} aria-hidden="true" />
              </IconButton>
            </DropdownMenu.Trigger>
            <DropdownMenu.Portal>
              <DropdownMenu.Content className="workspace-menu" align="end">
                <DropdownMenu.Item
                  className="workspace-menu-item"
                  onSelect={() => setConfirming(true)}
                >
                  Disconnect…
                </DropdownMenu.Item>
              </DropdownMenu.Content>
            </DropdownMenu.Portal>
          </DropdownMenu.Root>
        )}
      </header>
      <p className="compute-provider-pitch">{provider.pitch}</p>
      <dl className="compute-provider-facts">
        {facts.map((fact) => (
          <div key={fact.label}>
            <dt>{fact.label}</dt>
            <dd>{fact.value}</dd>
          </div>
        ))}
      </dl>
      <ProviderConnection provider={provider} />
      {provider.connected && !provider.createsComputers && (
        <p className="compute-provider-note">
          This version of Jackalope cannot create {provider.label} computers yet.
        </p>
      )}
      {(!provider.connected || (provider.connect === 'github-cli' && provider.command)) && (
        <ProviderConnect provider={provider} onConnected={onChange} />
      )}
      {disconnectable && (
        <ConfirmDialog
          open={confirming}
          onOpenChange={setConfirming}
          title={`Disconnect ${provider.label}?`}
          description={
            provider.connect === 'oauth'
              ? `Jackalope signs out of ${provider.label} and forgets the sign-in. Nothing on your ${provider.label} account is deleted.`
              : `Jackalope forgets the saved ${provider.token?.label ?? 'key'}. Nothing on your ${provider.label} account is deleted.`
          }
          label="Disconnect"
          busyLabel="Disconnecting…"
          onConfirm={async () => onChange(await disconnectComputeProvider(provider.id))}
        />
      )}
    </article>
  );
}

/** Settings → Computers: every provider, what it costs, what is connected and in use. */
export function ComputeProvidersSettings({
  providers,
  usage,
  error,
  onChange,
}: {
  providers: ComputeProvider[] | null;
  usage: Record<string, ProviderUsage>;
  error: string;
  onChange: (next: ComputeProvider) => void;
}) {
  return (
    <SettingGroup
      title="Compute providers"
      description="Run computers on your own cloud accounts. Each bills you directly; connect as many as you like."
    >
      <SettingBody>
        {error && <InlineNotice tone="error">{error}</InlineNotice>}
        {providers === null ? (
          !error && <p className="task-muted">Loading…</p>
        ) : (
          <div className="compute-provider-section">
            <div className="compute-provider-grid">
              {providers.map((provider) => (
                <ProviderCard
                  key={provider.id}
                  provider={provider}
                  usage={usage[provider.id]}
                  onChange={onChange}
                />
              ))}
            </div>
          </div>
        )}
      </SettingBody>
    </SettingGroup>
  );
}
