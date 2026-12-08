import { describeError } from '@jackalope/contracts/errors';
import { Choice, InlineNotice, SearchField } from '@jackalope/ui';
import { useEffect, useMemo, useRef, useState } from 'react';
import {
  type ComputeProvider,
  type ComputerOwner,
  type ComputerSettings,
  computeProviderRepositories,
  type ProviderRepository,
  prepareOwnerComputer,
  repositoryName,
} from '../../lib/computers';
import { isTauriEnvironment } from '../../lib/native/env';

/** Repositories listed at once; searching narrows the rest. */
const SHOWN = 6;

/**
 * The repository a new computer on `provider` is made from. A project's computer uses
 * the project's own repository, which the provider reads from it; a bot's is chosen here.
 */
export function RepositoryChoice({
  provider,
  owner,
  settings,
  value,
  disabled,
  onChange,
}: {
  provider: ComputeProvider;
  owner: ComputerOwner;
  settings: ComputerSettings;
  value: string | null;
  disabled?: boolean;
  /** The chosen repository, or null while none can be used. */
  onChange: (repository: string | null) => void;
}) {
  return owner.kind === 'project' ? (
    <ProjectRepository provider={provider} owner={owner} settings={settings} onChange={onChange} />
  ) : (
    <RepositoryPicker
      provider={provider}
      value={value}
      disabled={disabled}
      onChange={(repository) => onChange(repository)}
    />
  );
}

function ProjectRepository({
  provider,
  owner,
  settings,
  onChange,
}: {
  provider: ComputeProvider;
  owner: ComputerOwner;
  settings: ComputerSettings;
  onChange: (repository: string | null) => void;
}) {
  const [repository, setRepository] = useState<string | null>(null);
  const [error, setError] = useState('');
  const { kind, id } = owner;
  const size = settings.size ?? null;
  // The project's repository depends only on the owner, provider and size; the
  // latest settings and callback are read when they change.
  const latest = useRef({ settings, onChange });
  latest.current = { settings, onChange };

  useEffect(() => {
    if (!isTauriEnvironment()) return;
    let current = true;
    const report = latest.current.onChange;
    setError('');
    report(null);
    void prepareOwnerComputer({ kind, id }, provider.id, {
      ...latest.current.settings,
      size,
      repository: null,
    }).then(
      (prepared) => {
        if (!current) return;
        setRepository(prepared.repository ?? null);
        report(prepared.repository ?? null);
      },
      (cause) => {
        if (!current) return;
        setRepository(null);
        setError(describeError(cause));
      },
    );
    return () => {
      current = false;
    };
  }, [kind, id, provider.id, size]);

  if (error) return <InlineNotice tone="error">{error}</InlineNotice>;
  if (!repository)
    return <p className="form-field-description">Reading this project’s repository…</p>;
  return (
    <p className="form-field-description">
      Made from <code className="compute-provider-repository">{repository}</code>, this project’s
      repository.
    </p>
  );
}

function describe(repository: ProviderRepository) {
  const visibility = repository.private ? 'Private' : 'Public';
  return repository.description ? `${visibility} · ${repository.description}` : visibility;
}

function RepositoryPicker({
  provider,
  value,
  disabled,
  onChange,
}: {
  provider: ComputeProvider;
  value: string | null;
  disabled?: boolean;
  onChange: (repository: string) => void;
}) {
  const [repositories, setRepositories] = useState<ProviderRepository[] | null>(null);
  const [error, setError] = useState('');
  const [query, setQuery] = useState('');

  useEffect(() => {
    if (!isTauriEnvironment()) return;
    let current = true;
    void computeProviderRepositories(provider.id).then(
      (list) => current && setRepositories(list),
      (cause) => {
        if (!current) return;
        setRepositories([]);
        setError(describeError(cause));
      },
    );
    return () => {
      current = false;
    };
  }, [provider.id]);

  const matches = useMemo(() => {
    const needle = query.trim().toLowerCase();
    const list = repositories ?? [];
    const found = needle
      ? list.filter(
          (repository) =>
            repository.name.toLowerCase().includes(needle) ||
            repository.description?.toLowerCase().includes(needle),
        )
      : list;
    const shown = found.slice(0, SHOWN);
    // The chosen repository stays visible while the search changes.
    const chosen = list.find((repository) => repository.name === value);
    if (chosen && !shown.includes(chosen)) shown.unshift(chosen);
    return shown;
  }, [repositories, query, value]);

  const typed = repositoryName(query);
  const typedIsNew =
    typed && !(repositories ?? []).some((item) => item.name.toLowerCase() === typed.toLowerCase());

  return (
    <fieldset className="compute-provider-sizes">
      <legend className="swarm-hosts-legend">Repository</legend>
      <p className="form-field-description">
        The codespace bills to you, or to the repository’s organization when it pays for{' '}
        {provider.label}.
      </p>
      <SearchField
        aria-label="Search your repositories"
        placeholder="Search, or type owner/name"
        value={query}
        busy={repositories === null && !error}
        disabled={disabled}
        onValueChange={setQuery}
      />
      {error && <InlineNotice tone="error">{error}</InlineNotice>}
      <div className="ui-choice-list">
        {matches.map((repository) => (
          <Choice
            key={repository.name}
            selected={value === repository.name}
            disabled={disabled}
            title={repository.name}
            description={describe(repository)}
            onClick={() => onChange(repository.name)}
          />
        ))}
        {typed && typedIsNew && (
          <Choice
            selected={value === typed}
            disabled={disabled}
            title={typed}
            description="Use this repository"
            onClick={() => onChange(typed)}
          />
        )}
      </div>
      {repositories && !repositories.length && !error && !typed && (
        <p className="form-field-description">
          No repositories yet. Type one as owner/name to use it.
        </p>
      )}
      {repositories?.length && !matches.length && !typed ? (
        <p className="form-field-description">No repository matches. Type one as owner/name.</p>
      ) : null}
    </fieldset>
  );
}
