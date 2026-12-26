import { describeError } from '@jackalope/contracts/errors';
import { Button, InlineNotice, SearchField } from '@jackalope/ui';
import { ArrowRight, FolderOpen, LoaderCircle } from 'lucide-react';
import { type ReactNode, useEffect, useState } from 'react';
import { useShallow } from 'zustand/react/shallow';
import { invokeNative } from '../../lib/native/transport';
import { addDetectedProject, openProject, validateProject } from '../../lib/project-setup';
import { useOnboardingStore } from '../../stores/onboardingStore';
import { useProjectDiscoveryStore } from '../../stores/projectDiscoveryStore';
import type { Project } from '../../stores/projectStore';
import { RepositoryChoices } from '../projects/RepositoryChoices';

/** The list is worth searching once it no longer fits a glance. */
const SEARCH_FROM = 6;

/** Whether project setup shows the repository list instead of the manual project form. */
export function useRepositoryStep(enabled: boolean) {
  const dismissed = useProjectDiscoveryStore((state) => state.dismissed);
  return enabled && !dismissed;
}

/**
 * Project setup's first screen: repositories found on this computer, filled in as the scan
 * finishes, beside a folder picker that works from the first frame. The chosen ones are added
 * as projects with their commands detected; the first continues through setup.
 */
export function OnboardingRepositoryStep({
  busy,
  attempt,
  errorNotice,
  onOpened,
}: {
  busy: boolean;
  attempt: (action: () => Promise<void>) => Promise<void>;
  errorNotice: ReactNode;
  /** Continues setup with the first chosen repository, staged but not yet saved. */
  onOpened: (project: Project) => Promise<void>;
}) {
  const discovery = useProjectDiscoveryStore(
    useShallow((state) => ({
      status: state.status,
      candidates: state.candidates,
      selected: state.selected,
      error: state.error,
      scan: state.scan,
      toggle: state.toggle,
      include: state.include,
      dismiss: state.dismiss,
    })),
  );
  const [failures, setFailures] = useState<string[]>([]);
  const [pickError, setPickError] = useState('');
  const [picking, setPicking] = useState(false);
  const [query, setQuery] = useState('');
  // biome-ignore lint/correctness/useExhaustiveDependencies: scan once when setup reaches this step
  useEffect(() => {
    if (discovery.status === 'idle') void discovery.scan();
  }, []);
  const scanning = discovery.status === 'idle' || discovery.status === 'scanning';
  const chosen = discovery.candidates
    .map((candidate) => candidate.path)
    .filter((path) => discovery.selected.includes(path));
  const needle = query.trim().toLowerCase();
  const shown = needle
    ? discovery.candidates.filter((candidate) =>
        `${candidate.name}\n${candidate.path}`.toLowerCase().includes(needle),
      )
    : discovery.candidates;
  const chooseFolder = async () => {
    setPickError('');
    setPicking(true);
    try {
      const picked = await invokeNative<string | null>('task_pick_project');
      if (!picked) return;
      const info = await validateProject(picked);
      discovery.include({
        path: info.path,
        name: info.name,
        hasCommits: info.repository,
        sessions: 0,
        sources: [],
        recommended: false,
      });
      setQuery('');
    } catch (cause) {
      setPickError(describeError(cause));
    } finally {
      setPicking(false);
    }
  };
  const add = () =>
    attempt(async () => {
      const [first, ...rest] = chosen;
      if (!first) return;
      const staged = await openProject(first, { provisional: true });
      const failed: string[] = [];
      for (const path of rest) {
        try {
          const added = await addDetectedProject(path);
          useOnboardingStore.getState().addCompanion(added.id);
          discovery.toggle(path, false);
        } catch (cause) {
          failed.push(`${path}: ${describeError(cause)}`);
        }
      }
      setFailures(failed);
      // The ones added stay added; the rest wait here to be retried or unchecked.
      if (failed.length) return;
      discovery.dismiss();
      await onOpened(staged);
    });

  return (
    <>
      {discovery.candidates.length >= SEARCH_FROM && (
        <SearchField
          aria-label="Search repositories"
          placeholder="Search repositories"
          value={query}
          onValueChange={setQuery}
          containerClassName="onboarding-repository-search"
        />
      )}
      {shown.length > 0 && (
        <RepositoryChoices
          label="Repositories to add as projects"
          candidates={shown}
          selected={discovery.selected}
          disabled={busy}
          onToggle={discovery.toggle}
        />
      )}
      {scanning ? (
        <p className="onboarding-repository-status" role="status">
          <LoaderCircle className="workspace-loading-spinner" size={16} aria-hidden="true" />
          Looking for repositories on this computer…
        </p>
      ) : discovery.candidates.length === 0 ? (
        <p className="onboarding-repository-status" role="status">
          No repositories found on this computer yet. Choose a folder to add one.
        </p>
      ) : shown.length === 0 ? (
        <p className="onboarding-repository-status" role="status">
          No repository matches “{query.trim()}”.
        </p>
      ) : null}
      <Button
        variant="outline"
        className="onboarding-choose-folder"
        disabled={busy}
        loading={picking}
        loadingLabel="Opening…"
        onClick={() => void chooseFolder()}
      >
        <FolderOpen size={16} />
        Choose a folder…
      </Button>
      {!scanning && discovery.candidates.length > 0 && (
        <p className="onboarding-note">
          Found in your Claude Code and Codex history, code folders and recent editor windows. You
          can add more any time.
        </p>
      )}
      {discovery.error && <InlineNotice tone="error">{discovery.error}</InlineNotice>}
      {pickError && <InlineNotice tone="error">{pickError}</InlineNotice>}
      {!!failures.length && (
        <InlineNotice tone="warning">
          Some repositories could not be added: {failures.join('; ')}
        </InlineNotice>
      )}
      {errorNotice}
      <div className="onboarding-actions">
        <Button
          variant="ghost"
          className="onboarding-actions-start"
          disabled={busy}
          onClick={discovery.dismiss}
        >
          Create a project or paste a path
        </Button>
        <Button
          disabled={busy || !chosen.length}
          loading={busy}
          loadingLabel="Adding…"
          onClick={() => void add()}
        >
          {chosen.length > 1 ? `Add ${chosen.length} projects` : 'Add project'}
          <ArrowRight size={16} />
        </Button>
      </div>
    </>
  );
}
