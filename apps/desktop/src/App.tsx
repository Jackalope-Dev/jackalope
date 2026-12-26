import { describeError } from '@jackalope/contracts/errors';
import { MotionConfig } from 'motion/react';
import { lazy, Suspense, useCallback, useEffect, useState } from 'react';
import { AccessBoundary } from './components/account/AccessBoundary';
import { Shell } from './components/layout/Shell';
import { observeDesktopControlTheme } from './lib/desktop-control-theme';
import { selectWork } from './lib/work-selection';

const OnboardingFlow = lazy(() =>
  import('./components/onboarding/OnboardingFlow').then((m) => ({ default: m.OnboardingFlow })),
);
const WorkspaceTransition = lazy(() =>
  import('./components/onboarding/WorkspaceTransition').then((m) => ({
    default: m.WorkspaceTransition,
  })),
);

import { useIdleEffect } from './lib/idle';
import { invokeNative } from './lib/native/transport';
import { commitProjectSetup } from './lib/project-setup';
import { observeCommunity } from './stores/communityStore';
import { observeExecution, useExecutionStore } from './stores/executionStore';
import { observeFeedbackActivity } from './stores/feedbackStore';
import { observeLessonSync } from './stores/lessonSyncStore';
import { observeNotifications } from './stores/notificationStore';
import { useOnboardingStore } from './stores/onboardingStore';
import { useProjectStore } from './stores/projectStore';
import { observeSettingsSync } from './stores/settingsSyncStore';
import { observeSkillSync } from './stores/skillSyncStore';
import { bootstrapWindow } from './window-bootstrap';
import './components/tasks/task-workspace.css';
import '@jackalope/ui/styles.css';

export default function App() {
  useEffect(observeDesktopControlTheme, []);
  useIdleEffect(observeFeedbackActivity);
  useEffect(observeNotifications, []);
  // Sync starts after the first paint, one observer per idle period.
  useIdleEffect(observeSettingsSync);
  useIdleEffect(observeLessonSync);
  useIdleEffect(observeSkillSync);
  const [resetError, setResetError] = useState('');
  const [ready, setReady] = useState(!('__JACKALOPE_RESET__' in window));
  useEffect(() => bootstrapWindow({ community: false }), []);
  useEffect(() => (ready ? observeCommunity() : undefined), [ready]);
  const [initialTaskAgent, setInitialTaskAgent] = useState<string>();
  const [initialDraftKey, setInitialDraftKey] = useState<string>();
  const [entry, setEntry] = useState<{
    agent?: string;
    draftKey?: string;
  } | null>(null);
  const [focusWorkspace, setFocusWorkspace] = useState(false);
  const completeEntry = useCallback(() => {
    if (!entry) return;
    const setup = useOnboardingStore.getState();
    const pending = setup.pendingProject;
    const project = pending ? commitProjectSetup(pending) : undefined;
    if (project && setup.firstTask !== null) {
      useExecutionStore.getState().draft(project.id, {
        prompt: setup.firstTask ?? '',
        agent: entry.agent ?? project.preferences?.preferredRunner ?? '',
        projectId: project.id,
      });
    }
    if (entry.draftKey) selectWork();
    setInitialTaskAgent(entry.agent);
    setInitialDraftKey(entry.draftKey ? (project?.id ?? entry.draftKey) : undefined);
    setFocusWorkspace(true);
    useOnboardingStore.getState().finish();
    setEntry(null);
  }, [entry]);
  const onboarding = useOnboardingStore();
  useEffect(() => {
    if (onboarding.status === 'active') {
      setInitialTaskAgent(undefined);
      setInitialDraftKey(undefined);
    }
  }, [onboarding.status]);
  useEffect(() => {
    if (ready)
      useOnboardingStore.getState().initialize(useProjectStore.getState().projects.length > 0);
  }, [ready]);
  useEffect(() => {
    if (ready) {
      return observeExecution();
    }
    invokeNative('app_finish_reset')
      .then(() => setReady(true))
      .catch((error) => setResetError(describeError(error)));
  }, [ready]);
  if (!ready)
    return (
      <main className="p-8">
        <p role="status">{resetError || 'Finishing reset…'}</p>
        {resetError && (
          <button type="button" onClick={() => location.reload()}>
            Retry reset
          </button>
        )}
      </main>
    );

  return (
    <MotionConfig reducedMotion="user">
      <AccessBoundary>
        <Suspense fallback={null}>
          {entry ? (
            <WorkspaceTransition
              project={onboarding.pendingProject ?? undefined}
              onComplete={completeEntry}
              onBack={() => setEntry(null)}
            />
          ) : onboarding.status === 'new' || onboarding.status === 'active' ? (
            <OnboardingFlow
              onFinish={(agent, draftKey) => setEntry({ agent, draftKey })}
              onSkip={() => setEntry({})}
            />
          ) : (
            <Shell
              initialTaskAgent={initialTaskAgent}
              initialDraftKey={initialDraftKey}
              focusOnMount={focusWorkspace}
            />
          )}
        </Suspense>
      </AccessBoundary>
    </MotionConfig>
  );
}
