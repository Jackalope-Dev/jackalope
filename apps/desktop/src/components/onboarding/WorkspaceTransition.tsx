import { EchoMark } from '@jackalope/brand/echo';
import { applyThemeTokens } from '@jackalope/brand/theme';
import { Button, LinkButton } from '@jackalope/ui';
import { CircleAlert } from 'lucide-react';
import { useEffect, useRef, useState } from 'react';
import { prepareWorkspace } from '../../lib/workspace-preparation';
import { type Project, useActiveProject } from '../../stores/projectStore';
import { useThemeStore } from '../../stores/themeStore';
import { ResizeHandles } from '../layout/ResizeHandles';
import { TitleBar } from '../layout/TitleBar';
import './onboarding.css';
import { describeError } from '@jackalope/contracts/errors';

export function WorkspaceTransition({
  onComplete,
  onBack,
  project: pendingProject,
}: {
  onComplete: () => void;
  onBack: () => void;
  project?: Project;
}) {
  const activeProject = useActiveProject();
  const project = pendingProject ?? activeProject;
  const appTheme = useThemeStore((state) => state.appTheme);
  const preview = pendingProject ? (pendingProject.preferences?.theme ?? appTheme) : undefined;
  useEffect(() => {
    if (!preview) return;
    useThemeStore.setState({ previewing: true });
    applyThemeTokens(preview);
    return () => {
      useThemeStore.setState({ previewing: false });
      applyThemeTokens(useThemeStore.getState().currentTheme);
    };
  }, [preview]);
  const [checks, setChecks] = useState<
    {
      id: string;
      label: string;
      state: 'running' | 'complete' | 'failed';
      error?: string;
      optional?: boolean;
      impact?: string;
    }[]
  >([]);
  const [slow, setSlow] = useState(false);
  const [attempt, setAttempt] = useState(0);
  const heading = useRef<HTMLHeadingElement>(null);
  const finished = useRef(false);
  const preparing =
    !checks.length || checks.some((check) => check.state === 'running' && !check.optional);
  const errors = checks.filter((check) => check.state === 'failed' && !check.optional);
  const error = errors.length > 0;
  // Without the folder there is nothing to open, so retrying leads.
  const folderFailed = errors.some((check) => check.id.startsWith('project:'));

  useEffect(() => {
    heading.current?.focus();
  }, []);

  // biome-ignore lint/correctness/useExhaustiveDependencies: Retry and project identity restart checks; metadata updates do not.
  useEffect(() => {
    let disposed = false;
    setSlow(false);
    const jobs = prepareWorkspace(project, !!pendingProject);
    setChecks(
      jobs.map(({ id, label, optional, impact }) => ({
        id,
        label,
        optional,
        impact,
        state: 'running',
      })),
    );
    const update = (id: string, state: 'complete' | 'failed', cause?: unknown) => {
      if (!disposed)
        setChecks((current) =>
          current.map((check) =>
            check.id === id
              ? { ...check, state, error: cause === undefined ? undefined : describeError(cause) }
              : check,
          ),
        );
    };
    for (const job of jobs) {
      void job.result.then(
        () => update(job.id, 'complete'),
        (cause) => update(job.id, 'failed', cause),
      );
    }
    const timeout = setTimeout(() => setSlow(true), 8000);
    return () => {
      disposed = true;
      clearTimeout(timeout);
    };
  }, [attempt, project?.id, project?.path]);

  const complete = () => {
    if (finished.current) return;
    finished.current = true;
    onComplete();
  };
  useEffect(() => {
    if (!preparing && !error && !finished.current) {
      finished.current = true;
      onComplete();
    }
  }, [preparing, error, onComplete]);

  return (
    <div className="workspace-transition">
      <ResizeHandles />
      <TitleBar />
      <main className="workspace-transition-content" aria-labelledby="workspace-transition-title">
        <div className="workspace-transition-mark">
          <EchoMark animated={!error && preparing} />
        </div>
        <h1 id="workspace-transition-title" tabIndex={-1} ref={heading}>
          {error
            ? errors.length === 1
              ? 'A workspace check failed'
              : `${errors.length} workspace checks failed`
            : !preparing
              ? 'You’re all set'
              : 'Getting everything ready for you'}
        </h1>
        <p role="status">
          {error
            ? folderFailed
              ? 'Retry, or go back to setup and choose the folder again.'
              : 'You can still open the workspace, or retry first.'
            : preparing
              ? `${checks.find((check) => check.state === 'running')?.label ?? 'Opening your workspace'}…`
              : 'Your next idea has a place to start.'}
        </p>
        <ul className="workspace-transition-checks" aria-label="Workspace preparation">
          {checks.map((check) => {
            const failed = check.state === 'failed' && !check.optional;
            return (
              <li key={check.id} className={failed ? 'workspace-transition-failed' : undefined}>
                <span>{check.label}</span>
                <span className="workspace-transition-status">
                  {failed && <CircleAlert size={14} aria-hidden="true" />}
                  {check.state === 'complete'
                    ? 'Done'
                    : check.state === 'failed'
                      ? check.optional
                        ? 'Skipped'
                        : 'Failed'
                      : 'In progress'}
                </span>
                {failed && (
                  <div className="workspace-transition-failure" role="alert">
                    {check.impact && <div>{check.impact}</div>}
                    <div className="workspace-transition-error">{check.error}</div>
                  </div>
                )}
              </li>
            );
          })}
        </ul>
        {slow && preparing && (
          <p>
            Checks are taking longer than expected. You can open the workspace while they finish.
          </p>
        )}
        <div className="workspace-transition-actions">
          {error && (
            <Button
              data-emphasis={folderFailed ? 'primary' : 'secondary'}
              onClick={() => setAttempt((value) => value + 1)}
            >
              Retry
            </Button>
          )}
          {(error || slow) && (
            <Button data-emphasis={folderFailed ? 'secondary' : 'primary'} onClick={complete}>
              Open workspace
            </Button>
          )}
          <LinkButton onClick={onBack}>Back to setup</LinkButton>
        </div>
      </main>
    </div>
  );
}
