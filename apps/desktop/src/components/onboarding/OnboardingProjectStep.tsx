import { Button, InlineNotice, Input, SegmentedControl } from '@jackalope/ui';
import { ArrowLeft, ArrowRight, Cloud, FolderOpen, FolderPlus } from 'lucide-react';
import { type ReactNode, useEffect, useState } from 'react';
import {
  type ArtifactsStatus,
  artifactsStatus,
  createArtifactsProject,
  suggestRepoName,
  validRepoName,
} from '../../lib/cloudflare-artifacts';
import { invokeNative } from '../../lib/native/transport';
import { createProject, openProject } from '../../lib/project-setup';
import type { Project } from '../../stores/projectStore';
import { ArtifactsConnectForm } from '../settings/ArtifactsConnection';
import { ProjectPreview } from './ProjectPreview';

/** Open an existing repository, or create a new project folder locally or backed by Cloudflare Artifacts. */
export function OnboardingProjectStep({
  initialPath,
  pendingProject,
  desktop,
  busy,
  attempt,
  clearError,
  errorNotice,
  onOpened,
  onBack,
}: {
  initialPath: string;
  pendingProject: Project | null;
  desktop: boolean;
  busy: boolean;
  attempt: (action: () => Promise<void>) => Promise<void>;
  clearError: () => void;
  /** The flow's error, placed above the actions so the sticky footer never covers it. */
  errorNotice: ReactNode;
  /** Called with the provisional project; `created` is true for a new folder. */
  onOpened: (project: Project, created: boolean) => Promise<void>;
  /** Returns to the repositories found on this computer, when that list is available. */
  onBack?: () => void;
}) {
  const [path, setPath] = useState(initialPath);
  const [projectMode, setProjectMode] = useState<'existing' | 'new' | 'artifacts'>('existing');
  const creating = projectMode !== 'existing';
  const [projectName, setProjectName] = useState('');
  const [repoName, setRepoName] = useState('');
  const [repoEdited, setRepoEdited] = useState(false);
  const [artifacts, setArtifacts] = useState<ArtifactsStatus | null>(null);
  const [pushWarning, setPushWarning] = useState('');
  const [parentPath, setParentPath] = useState<string | null>(null);
  const [defaultDirectory, setDefaultDirectory] = useState('');
  const [directoryError, setDirectoryError] = useState('');
  useEffect(() => {
    if (!desktop || projectMode !== 'artifacts') return;
    void artifactsStatus()
      .then(setArtifacts)
      .catch(() => setArtifacts({ connected: false }));
  }, [desktop, projectMode]);
  useEffect(() => {
    if (!desktop || !creating) return;
    void invokeNative<string>('task_project_directory')
      .then((directory) => {
        setDefaultDirectory(directory);
        setDirectoryError('');
      })
      .catch(() => setDirectoryError('Choose a folder for your new project.'));
  }, [desktop, creating]);
  const effectiveRepoName = repoEdited ? repoName : suggestRepoName(projectName);
  const needsConnection = projectMode === 'artifacts' && !artifacts?.connected;
  return (
    <>
      <div className="onboarding-project-options">
        <SegmentedControl
          label="Project setup"
          value={creating ? 'create' : 'existing'}
          onChange={(choice) => {
            if (choice === 'existing') setProjectMode('existing');
            else if (!creating) setProjectMode('new');
            clearError();
          }}
          items={[
            {
              id: 'existing',
              label: (
                <>
                  <FolderOpen size={16} aria-hidden="true" />
                  Open existing
                </>
              ),
              disabled: busy,
            },
            {
              id: 'create',
              label: (
                <>
                  <FolderPlus size={16} aria-hidden="true" />
                  Create new project
                </>
              ),
              disabled: busy,
            },
          ]}
        />
      </div>
      {creating && (
        <div className="onboarding-project-storage">
          <span className="task-label" aria-hidden="true">
            Keep it on
          </span>
          <SegmentedControl
            label="Where to keep the new project"
            value={projectMode}
            onChange={(mode) => {
              setProjectMode(mode);
              clearError();
            }}
            items={[
              { id: 'new', label: 'This computer', disabled: busy },
              {
                id: 'artifacts',
                label: (
                  <>
                    Cloudflare Artifacts <span className="onboarding-beta">Beta</span>
                  </>
                ),
                disabled: busy,
              },
            ]}
          />
        </div>
      )}
      {!desktop && (
        <InlineNotice>
          Open the desktop app to create or choose a project and discover agents.
        </InlineNotice>
      )}
      {pushWarning && (
        <InlineNotice tone="warning">
          The project and its Artifacts repository were created, but the first push failed. Use Push
          to Artifacts in Project settings to retry. {pushWarning}
        </InlineNotice>
      )}
      {desktop && needsConnection && artifacts && (
        <section className="onboarding-artifacts" aria-labelledby="onboarding-artifacts-heading">
          <h3 id="onboarding-artifacts-heading">
            <Cloud size={16} aria-hidden="true" />
            Connect your Cloudflare account
          </h3>
          <ArtifactsConnectForm
            className="onboarding-artifacts-connect"
            disabled={busy}
            onConnected={setArtifacts}
          />
        </section>
      )}
      {needsConnection && errorNotice}
      <form
        hidden={needsConnection}
        onSubmit={(event) => {
          event.preventDefault();
          void attempt(async () => {
            let opened: Project;
            if (projectMode === 'artifacts') {
              const created = await createArtifactsProject(
                projectName,
                parentPath,
                effectiveRepoName,
                { provisional: true },
              );
              opened = created.project;
              setPushWarning(created.pushError ?? '');
            } else {
              opened =
                projectMode === 'new'
                  ? await createProject(projectName, parentPath, { provisional: true })
                  : await openProject(path, {
                      provisional: true,
                      pending: pendingProject,
                    });
            }
            setPath(opened.path);
            setProjectMode('existing');
            await onOpened(opened, creating);
          });
        }}
      >
        {creating ? (
          <>
            <label className="task-label" htmlFor="onboarding-project-name">
              Project name
            </label>
            <Input
              id="onboarding-project-name"
              className="task-input onboarding-project-name"
              placeholder="My new project"
              maxLength={80}
              required
              value={projectName}
              disabled={!desktop || busy}
              onChange={(event) => setProjectName(event.target.value)}
            />
            {projectMode === 'artifacts' && (
              <>
                <label className="task-label onboarding-repo-label" htmlFor="onboarding-repo-name">
                  Artifacts repository
                </label>
                <Input
                  id="onboarding-repo-name"
                  className="task-input onboarding-project-name"
                  spellCheck={false}
                  maxLength={100}
                  required
                  value={effectiveRepoName}
                  aria-invalid={!!effectiveRepoName && !validRepoName(effectiveRepoName)}
                  disabled={!desktop || busy}
                  onChange={(event) => {
                    setRepoEdited(true);
                    setRepoName(event.target.value);
                  }}
                />
              </>
            )}
            <div className="onboarding-project-location">
              <div>
                <span className="task-label">Create in</span>
                <p>{parentPath ?? (defaultDirectory || 'Documents / Jackalope Projects')}</p>
              </div>
              <Button
                type="button"
                variant="outline"
                disabled={!desktop || busy}
                onClick={() =>
                  void attempt(async () => {
                    const selected = await invokeNative<string | null>('task_pick_project');
                    if (selected) {
                      setParentPath(selected);
                      setDirectoryError('');
                    }
                  })
                }
              >
                Change folder
              </Button>
            </div>
            {directoryError && !parentPath && (
              <InlineNotice tone="error">{directoryError}</InlineNotice>
            )}
            <p className="onboarding-note">
              {projectMode === 'artifacts'
                ? `Creates the repository in the ${artifacts?.namespace ?? ''} namespace and a local folder that pushes to it. Requires Git.`
                : 'Creates a new folder for your first task, with Git when it is installed.'}
            </p>
          </>
        ) : (
          <>
            <label className="task-label" htmlFor="onboarding-path">
              Repository folder
            </label>
            <div className="onboarding-folder">
              <Input
                id="onboarding-path"
                className="task-input"
                placeholder="Paste a repository path"
                autoFocus
                value={path}
                required
                disabled={!desktop || busy}
                onChange={(event) => setPath(event.target.value)}
              />
              <Button
                type="button"
                variant="outline"
                disabled={!desktop || busy}
                onClick={() =>
                  void attempt(async () => {
                    const selected = await invokeNative<string | null>('task_pick_project');
                    if (selected) setPath(selected);
                  })
                }
              >
                <FolderOpen size={16} />
                Browse
              </Button>
            </div>
            <ProjectPreview path={path} />
          </>
        )}
        {!needsConnection && errorNotice}
        <div className="onboarding-actions">
          {onBack && (
            <Button
              type="button"
              variant="ghost"
              className="onboarding-actions-start"
              disabled={busy}
              onClick={onBack}
            >
              <ArrowLeft size={16} />
              Repositories on this computer
            </Button>
          )}
          <Button
            type="submit"
            disabled={
              !desktop ||
              busy ||
              (creating
                ? !projectName.trim() ||
                  (!parentPath && !defaultDirectory) ||
                  (projectMode === 'artifacts' && !validRepoName(effectiveRepoName))
                : !path.trim())
            }
            loading={busy}
            loadingLabel={creating ? 'Creating project…' : 'Checking repository…'}
          >
            {creating ? 'Create project and continue' : 'Continue with this project'}
            <ArrowRight size={16} />
          </Button>
        </div>
      </form>
    </>
  );
}
