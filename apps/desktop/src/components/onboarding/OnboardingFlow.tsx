import { applyThemeTokens } from '@jackalope/brand/theme';
import {
  Button,
  Disclosure,
  DisclosureBody,
  DisclosureSummary,
  InlineNotice,
  RefreshIcon,
  Textarea,
} from '@jackalope/ui';
import { ArrowLeft, ArrowRight, Check, LoaderCircle } from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { useShallow } from 'zustand/react/shallow';
import { agentAdapter, builtinAgents, getAgentMetadata, runsTasks } from '../../lib/agent-catalog';
import {
  AGENT_SETUP_STATUS,
  agentSetupState,
  agentUsable,
  compareSetupStates,
} from '../../lib/agent-setup';
import { missingProjectDefaults } from '../../lib/context/project-defaults';
import { isTauriEnvironment } from '../../lib/native/env';
import { STARTER_PROMPTS } from '../../lib/starter-prompts';
import { WindowGlass } from '../../lib/window-glass';
import { accountProfiles, useAgentAccountsStore } from '../../stores/agentAccountsStore';
import { useAgentConfigStore } from '../../stores/agentConfigStore';
import { useExecutionStore } from '../../stores/executionStore';
import { useMascotStore } from '../../stores/mascotStore';
import { type OnboardingStep, useOnboardingStore } from '../../stores/onboardingStore';
import { useProjectDiscoveryStore } from '../../stores/projectDiscoveryStore';
import { type Project, type ProjectPreferences, useProjectStore } from '../../stores/projectStore';
import { useThemeStore } from '../../stores/themeStore';
import { LocalAiSetup } from '../agents/LocalAiSetup';
import { ProviderConnections } from '../agents/ProviderConnections';
import { ProviderMark } from '../agents/ProviderMark';
import { ResizeHandles } from '../layout/ResizeHandles';
import { TitleBar } from '../layout/TitleBar';
import { JackalopeMascot } from '../mascot/JackalopeMascot';
import { CommandLine, SetupStatus } from '../setup/StatusRow';
import { AgentInstallCatalog } from './AgentInstallCatalog';
import { OnboardingAgentAccount } from './OnboardingAgentAccount';
import { OnboardingDetectedKeys } from './OnboardingDetectedKeys';
import { OnboardingProjectStep } from './OnboardingProjectStep';
import { OnboardingRepositoryStep, useRepositoryStep } from './OnboardingRepositoryStep';
import './onboarding.css';
import { describeError } from '@jackalope/contracts/errors';
import { projectReadiness } from '../../lib/readiness';
import { ActionError } from '../ui/ActionError';

const steps: { id: OnboardingStep; label: string; hint: string }[] = [
  { id: 'project', label: 'Project', hint: 'The repository your agents work in' },
  { id: 'agent', label: 'Agents', hint: 'Who does the work' },
  { id: 'task', label: 'First task', hint: 'Optional, something to start with' },
];
const setupTips: Record<OnboardingStep, string[]> = {
  project: ['Choose the Git repository your agent will work in, or create a new project.'],
  agent: [
    'Agents marked Ready are signed in. Every installed agent stays available; this one starts new work unless you pick another.',
    'Each project can change its agent and accounts later in Project settings.',
    'Routing, commits and colors start with defaults. Change them any time in Project settings.',
  ],
  task: [
    'Describe the result you want. Choose a check so you can tell when the work is done.',
    'Your first task opens as a draft. Review it in the workspace before starting.',
  ],
};
export function OnboardingFlow({
  onFinish,
  onSkip,
}: {
  onFinish: (agent: string, draftKey: string) => void;
  onSkip: () => void;
}) {
  const onboarding = useOnboardingStore();
  const { projects } = useProjectStore(useShallow((s) => ({ projects: s.projects })));
  const project =
    onboarding.pendingProject ?? projects.find((item) => item.id === onboarding.projectId);
  const appTheme = useThemeStore((state) => state.appTheme);
  const execution = useExecutionStore(
    useShallow((s) => ({
      drafts: s.drafts,
      runners: s.runners,
      discovering: s.discovering,
      discover: s.discover,
      error: s.error,
    })),
  );
  const config = useAgentConfigStore(
    useShallow((s) => ({
      defaultMetaAgent: s.defaultMetaAgent,
      customAgents: s.customAgents,
      runnerOptions: s.runnerOptions,
      isAgentEnabled: s.isAgentEnabled,
      disabledAccounts: s.disabledAccounts,
    })),
  );
  const accounts = useAgentAccountsStore((state) => state.agents);
  const [agent, setAgent] = useState(
    onboarding.pendingProject?.preferences?.preferredRunner ||
      (project && execution.drafts[project.id]?.agent) ||
      project?.preferences?.preferredRunner ||
      config.defaultMetaAgent,
  );
  const [allowedAgents, setAllowedAgents] = useState<string[] | null>(
    project?.preferences?.allowedAgents ?? null,
  );
  const [working, setBusy] = useState(false);
  const [nodding, setNodding] = useState(false);
  const pendingAdvance = useRef<(() => void) | null>(null);
  const attempting = useRef(false);
  const busy = working || nodding;
  const [error, setError] = useState('');
  const heading = useRef<HTMLHeadingElement>(null);
  const card = useRef<HTMLElement>(null);
  const errorMessage = useRef<HTMLDivElement>(null);
  const tipIndex = useRef(0);
  const desktop = isTauriEnvironment();
  const step = !project ? 'project' : onboarding.step;
  // The next setup looks for repositories again, since this one may have added some.
  useEffect(() => () => useProjectDiscoveryStore.getState().reset(), []);
  const repositories = useRepositoryStep(
    desktop && step === 'project' && !onboarding.pendingProject,
  );
  const index = steps.findIndex((item) => item.id === step);
  const draft =
    onboarding.firstTask ?? (project ? (execution.drafts[project.id]?.prompt ?? '') : '');
  const preview = project?.preferences?.theme ?? appTheme;
  const previewProjectId = project?.id;
  const projectPath = project?.path;
  useEffect(() => {
    if (!desktop || !previewProjectId || !projectPath) return;
    let canceled = false;
    void projectReadiness(projectPath)
      .then((defaults) => {
        if (canceled) return;
        const current = useOnboardingStore.getState();
        if (current.status !== 'active' || current.projectId !== previewProjectId) return;
        const pending =
          current.pendingProject ??
          useProjectStore.getState().projects.find((item) => item.id === previewProjectId);
        if (!pending || pending.path !== projectPath) return;
        const missing = missingProjectDefaults(pending.preferences, defaults);
        if (Object.keys(missing).length)
          current.stageProject({
            ...pending,
            preferences: { ...pending.preferences, ...missing },
          });
      })
      .catch(() => {});
    return () => {
      canceled = true;
    };
  }, [desktop, previewProjectId, projectPath]);
  useEffect(() => {
    if (!previewProjectId) return;
    useThemeStore.setState({ previewing: true });
    applyThemeTokens(preview);
    return () => {
      useThemeStore.setState({ previewing: false });
      applyThemeTokens(useThemeStore.getState().currentTheme);
    };
  }, [previewProjectId, preview]);
  const runner = execution.runners.find((item) => item.id === agent);
  const runnerAdapter = agentAdapter(agent, config.customAgents);
  const available = (id: string) => {
    const options = config.runnerOptions[id];
    return (
      runsTasks(id, config.customAgents) &&
      config.isAgentEnabled(id) &&
      !(options?.restrictModels && !options.models.some((model) => model.trim()))
    );
  };
  const projectEnabled = (id: string) => allowedAgents === null || allowedAgents.includes(id);
  // Agents that can start work now lead the list; the first of them is the suggested default.
  const detectedAgents = execution.runners
    .filter((item) => item.available && available(item.id))
    .map((item) => ({ ...item, setup: agentSetupState(item) }))
    .sort((left, right) => compareSetupStates(left.setup, right.setup));
  const recommendedAgent =
    detectedAgents.find((item) => item.id === agent && projectEnabled(item.id)) ??
    detectedAgents.find((item) => agentUsable(item.setup) && projectEnabled(item.id)) ??
    detectedAgents.find((item) => projectEnabled(item.id));
  const recommendedId = recommendedAgent?.id;
  useEffect(() => {
    if (
      recommendedId &&
      !execution.discovering &&
      !detectedAgents.some((item) => item.id === agent)
    )
      setAgent(recommendedId);
  }, [recommendedId, execution.discovering, agent, detectedAgents]);
  const installableAgents = builtinAgents.filter(
    (item) =>
      available(item.id) &&
      !execution.runners.some((runner) => runner.id === item.id && runner.available),
  );
  const invalidAccounts = detectedAgents.some((item) => {
    if (item.id !== agent || !projectEnabled(item.id)) return false;
    const adapter = agentAdapter(item.id, config.customAgents);
    const entry = accounts[adapter];
    if (!entry?.view) return false;
    const enabled = accountProfiles(entry.view, entry.statuses).filter(
      (account) =>
        !config.disabledAccounts[adapter]?.includes(account.id) &&
        !project?.preferences?.disabledAccounts?.[adapter]?.includes(account.id),
    );
    const selected = project?.preferences?.agentAccounts?.[adapter];
    return !enabled.length || (!!selected && !enabled.some((account) => account.id === selected));
  });
  useEffect(() => {
    heading.current?.closest('.onboarding-content')?.scrollTo({ top: 0 });
    if (heading.current?.dataset.step === step) heading.current.focus({ preventScroll: true });
    setError('');
    tipIndex.current = 0;
    useMascotStore.getState().clearMessage();
    return () => useMascotStore.getState().clearMessage();
  }, [step]);
  useEffect(() => {
    if (error) errorMessage.current?.focus();
  }, [error]);
  // The card's glass tint and scrollbar column stop where the footer starts, so they follow
  // its real height when its buttons wrap or a step swaps it.
  useEffect(() => {
    const section = card.current;
    if (!section || typeof ResizeObserver === 'undefined') return;
    let observed: Element | null = null;
    const sizes = new ResizeObserver(() => {
      const height = observed?.getBoundingClientRect().height;
      if (height)
        section.style.setProperty('--onboarding-footer-height', `${Math.round(height)}px`);
      else section.style.removeProperty('--onboarding-footer-height');
    });
    const track = () => {
      const footer = section.querySelector('.onboarding-actions');
      if (footer === observed) return;
      if (observed) sizes.unobserve(observed);
      observed = footer;
      if (footer) sizes.observe(footer);
      else section.style.removeProperty('--onboarding-footer-height');
    };
    const changes = new MutationObserver(track);
    changes.observe(section, { childList: true, subtree: true });
    track();
    return () => {
      changes.disconnect();
      sizes.disconnect();
    };
  }, []);
  // Rendered above each step's sticky actions; after them it would slide under the footer.
  const errorNotice = error ? (
    <InlineNotice tone="error" className="mt-4" ref={errorMessage} tabIndex={-1}>
      {error}
    </InlineNotice>
  ) : null;
  const advance = (action: () => void) => {
    if (pendingAdvance.current) return;
    pendingAdvance.current = action;
    setNodding(true);
  };
  const completeNod = useCallback(() => {
    const action = pendingAdvance.current;
    pendingAdvance.current = null;
    setNodding(false);
    action?.();
  }, []);
  useEffect(
    () => () => {
      pendingAdvance.current = null;
    },
    [],
  );
  const attempt = async (action: () => Promise<void>) => {
    if (attempting.current || pendingAdvance.current) return;
    attempting.current = true;
    setBusy(true);
    setError('');
    try {
      await action();
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      attempting.current = false;
      setBusy(false);
    }
  };
  const refresh = () =>
    attempt(async () => {
      await execution.discover();
    });
  // Agents are usually installed or signed in from a terminal, so returning to the window re-scans.
  const discover = execution.discover;
  useEffect(() => {
    if (!desktop || step !== 'agent') return;
    let last = 0;
    const rescan = () => {
      if (Date.now() - last < 5_000) return;
      last = Date.now();
      void discover().then(() => {
        const accounts = useAgentAccountsStore.getState();
        for (const id of Object.keys(accounts.agents)) void accounts.load(id, true);
      });
    };
    window.addEventListener('focus', rescan);
    return () => window.removeEventListener('focus', rescan);
  }, [desktop, step, discover]);
  const projectOpened = async (opened: Project, created: boolean) => {
    onboarding.stageProject(
      opened,
      created
        ? 'Help me plan what to build in this new project. Ask about my goals, then suggest a small first milestone.'
        : opened.id === onboarding.projectId
          ? draft
          : (execution.drafts[opened.id]?.prompt ?? ''),
    );
    setAgent(opened.preferences?.preferredRunner ?? config.defaultMetaAgent);
    setAllowedAgents(opened.preferences?.allowedAgents ?? null);
    // Agents were looked for at launch; the step fills in if a fresh scan is still running.
    void execution.discover(false);
    advance(() => onboarding.go('agent'));
  };
  /**
   * Projects this setup added beside the staged one take its agent and account. They are new,
   * so setup owns that choice until it finishes; going back and choosing again replaces it.
   */
  const applyToCompanions = () => {
    const adapter = agentAdapter(agent, config.customAgents);
    const account = project?.preferences?.agentAccounts?.[adapter];
    const store = useProjectStore.getState();
    for (const id of onboarding.companionIds) {
      const companion = store.projects.find((item) => item.id === id);
      if (!companion || !useAgentConfigStore.getState().isAgentEnabled(agent, id)) continue;
      const { [adapter]: _, ...agentAccounts } = companion.preferences?.agentAccounts ?? {};
      if (account) agentAccounts[adapter] = account;
      store.updateProjectPreferences(id, {
        preferredRunner: agent,
        agentAccounts,
      } satisfies Partial<ProjectPreferences>);
    }
  };
  const completeSetup = (action: () => void) => advance(action);
  const finish = () => {
    if (!project || !runner?.available || !available(agent) || !projectEnabled(agent)) {
      onboarding.go('agent');
      return;
    }
    if (!draft.trim()) return;
    onboarding.stageProject(project, draft);
    completeSetup(() => onFinish(agent, project.id));
  };
  return (
    <div className="onboarding-shell">
      <WindowGlass />
      <ResizeHandles />
      <TitleBar />
      <main className="onboarding-layout">
        <aside className="onboarding-intro" aria-label="Setup progress">
          <JackalopeMascot
            size="md"
            className="w-fit"
            speechSide="right"
            overrideMood={working && !nodding ? 'thinking' : 'idle'}
            nodding={nodding}
            onNodComplete={completeNod}
            label="Show setup tip"
            onActivate={() => {
              const tips = setupTips[step];
              useMascotStore.getState().say(tips[tipIndex.current % tips.length]);
              tipIndex.current += 1;
            }}
          />
          <h1>Set up your project</h1>
          <ol className="onboarding-steps">
            {steps.map((item, itemIndex) => (
              <li key={item.id} aria-current={step === item.id ? 'step' : undefined}>
                <span className="onboarding-step-number">
                  {itemIndex < index ? <Check size={16} /> : itemIndex + 1}
                </span>
                <span className="onboarding-step-copy">
                  <strong>{item.label}</strong>
                  <small>{item.hint}</small>
                </span>
              </li>
            ))}
          </ol>
          {/* First-run setup has no exit; adding another project can return to the workspace. */}
          {projects.length > 0 && (
            <Button
              variant="ghost"
              className="onboarding-exit"
              disabled={busy}
              onClick={() => onboarding.cancel()}
            >
              <ArrowLeft size={16} />
              Back to workspace
            </Button>
          )}
        </aside>
        <section className="onboarding-content" aria-labelledby="onboarding-heading" ref={card}>
          <div className="onboarding-heading-row">
            <h2 id="onboarding-heading" ref={heading} data-step={step} tabIndex={-1}>
              {step === 'project' ? (
                'Choose a project'
              ) : step === 'agent' ? (
                onboarding.companionIds.length ? (
                  'Choose a default agent'
                ) : (
                  <>
                    Choose an agent for{' '}
                    {project?.name ? (
                      <span className="onboarding-project-name" title={project.name}>
                        {project.name}
                      </span>
                    ) : (
                      'this project'
                    )}
                  </>
                )
              ) : (
                'Describe your first task'
              )}
            </h2>
            {step === 'agent' && (
              <Button
                variant="ghost"
                size="sm"
                disabled={busy || execution.discovering || !desktop}
                onClick={() => void refresh()}
                loading={execution.discovering}
                loadingLabel="Scanning agents…"
              >
                <RefreshIcon size={16} />
                Re-scan agents
              </Button>
            )}
          </div>
          {step === 'project' && repositories && (
            <OnboardingRepositoryStep
              busy={busy}
              attempt={attempt}
              errorNotice={errorNotice}
              onOpened={(opened) => projectOpened(opened, false)}
            />
          )}
          {step === 'project' && !repositories && (
            <OnboardingProjectStep
              initialPath={project?.path ?? ''}
              pendingProject={onboarding.pendingProject}
              desktop={desktop}
              busy={busy}
              attempt={attempt}
              clearError={() => setError('')}
              errorNotice={errorNotice}
              onOpened={projectOpened}
              onBack={
                desktop && !onboarding.pendingProject
                  ? () => useProjectDiscoveryStore.getState().restore()
                  : undefined
              }
            />
          )}
          {step === 'agent' && (
            <>
              <p className="onboarding-description">
                {onboarding.companionIds.length
                  ? `New work in the ${onboarding.companionIds.length + 1} projects you added starts with this agent.`
                  : 'New work in this project starts with this agent.'}{' '}
                You can pick another for any piece of work.
              </p>
              {(() => {
                const renderAgentCard = (item: (typeof detectedAgents)[number]) => {
                  const adapter = agentAdapter(item.id, config.customAgents);
                  const meta = getAgentMetadata(item.id);
                  return (
                    <div
                      className="onboarding-agent-card"
                      key={item.id}
                      data-selected={agent === item.id && projectEnabled(item.id)}
                    >
                      <div className="onboarding-agent-choice">
                        <button
                          type="button"
                          aria-pressed={agent === item.id}
                          disabled={!projectEnabled(item.id) || busy}
                          onClick={() => setAgent(item.id)}
                          className="onboarding-runner"
                        >
                          <span className="onboarding-radio">
                            {agent === item.id && <Check size={14} />}
                          </span>
                          <ProviderMark provider={adapter} size={20} />
                          <div className="onboarding-runner-info">
                            <div className="onboarding-runner-header">
                              <strong>{item.name}</strong>
                              {meta?.vendor && (
                                <span className="onboarding-vendor">{meta.vendor}</span>
                              )}
                            </div>
                            {item.setup !== 'ready' && item.detail && (
                              <small>{item.detail.replace(/^Ready\. /, '')}</small>
                            )}
                          </div>
                          <SetupStatus tone={AGENT_SETUP_STATUS[item.setup].tone}>
                            {AGENT_SETUP_STATUS[item.setup].label}
                          </SetupStatus>
                        </button>
                      </div>
                      {agent === item.id && projectEnabled(item.id) && (
                        <OnboardingAgentAccount
                          agentId={adapter}
                          agentName={item.name}
                          value={project?.preferences?.agentAccounts?.[adapter]}
                          blocked={project?.preferences?.disabledAccounts?.[adapter]}
                          disabled={busy}
                          onChange={(id) => {
                            if (!project) return;
                            const agentAccounts = { ...project.preferences?.agentAccounts };
                            if (id) agentAccounts[adapter] = id;
                            else delete agentAccounts[adapter];
                            onboarding.stageProject({
                              ...project,
                              preferences: { ...project.preferences, agentAccounts },
                            });
                          }}
                          onUnblock={() => {
                            if (!project?.preferences?.disabledAccounts?.[adapter]) return;
                            const { [adapter]: _, ...disabledAccounts } =
                              project.preferences.disabledAccounts;
                            onboarding.stageProject({
                              ...project,
                              preferences: { ...project.preferences, disabledAccounts },
                            });
                          }}
                          onSignedIn={() => void execution.discover()}
                        />
                      )}
                    </div>
                  );
                };

                const localAi = (
                  <div className="onboarding-local-agent">
                    <LocalAiSetup
                      compact
                      projectSetup
                      onConnected={(profileId) => {
                        setAgent('opencode');
                        const nextAllowed =
                          allowedAgents === null
                            ? null
                            : [...new Set([...allowedAgents, 'opencode'])];
                        setAllowedAgents(nextAllowed);
                        if (project) {
                          onboarding.stageProject({
                            ...project,
                            preferences: {
                              ...project.preferences,
                              preferredRunner: 'opencode',
                              allowedAgents: nextAllowed ?? undefined,
                              agentAccounts: {
                                ...project.preferences?.agentAccounts,
                                opencode: profileId,
                              },
                            },
                          });
                        }
                      }}
                    />
                  </div>
                );

                return (
                  <>
                    <fieldset className="onboarding-runner-list" aria-label="Default agent">
                      {detectedAgents.map(renderAgentCard)}
                      {!detectedAgents.length && (
                        <p className="onboarding-repository-status" role="status">
                          {execution.discovering && (
                            <LoaderCircle
                              className="workspace-loading-spinner"
                              size={16}
                              aria-hidden="true"
                            />
                          )}
                          {execution.discovering
                            ? 'Looking for installed agents…'
                            : 'No agents found on this computer. Install one to continue.'}
                        </p>
                      )}
                    </fieldset>
                    {desktop && (
                      <OnboardingDetectedKeys
                        disabled={busy}
                        agents={detectedAgents
                          .filter((item) => projectEnabled(item.id))
                          .map((item) => ({
                            adapter: agentAdapter(item.id, config.customAgents),
                            name: item.name,
                          }))}
                        onUse={(adapter, profileId) => {
                          if (!project) return;
                          onboarding.stageProject({
                            ...project,
                            preferences: {
                              ...project.preferences,
                              agentAccounts: {
                                ...project.preferences?.agentAccounts,
                                [adapter]: profileId,
                              },
                            },
                          });
                          void execution.discover();
                        }}
                      />
                    )}
                    {/* With an agent ready, more agents are an optional detour, so they stay
                        folded; with none, installing one is the step. */}
                    {(!execution.discovering || detectedAgents.length > 0) && (
                      <Disclosure
                        key={detectedAgents.length ? 'more' : 'first'}
                        className="onboarding-more-agents"
                        open={!detectedAgents.length || undefined}
                      >
                        <DisclosureSummary>
                          {detectedAgents.length ? 'Use a different agent' : 'Install an agent'}
                        </DisclosureSummary>
                        <DisclosureBody>
                          <AgentInstallCatalog
                            agents={installableAgents}
                            onInstalled={
                              desktop
                                ? async (id) => {
                                    await execution.discover();
                                    if (available(id)) setAgent(id);
                                  }
                                : undefined
                            }
                          />
                          {!detectedAgents.length && <ProviderConnections setup />}
                          {localAi}
                        </DisclosureBody>
                      </Disclosure>
                    )}
                  </>
                );
              })()}
              <ActionError error={execution.error} />

              {runner && !runner.signedIn && runner.available && !accounts[runnerAdapter]?.view && (
                <div className="onboarding-signin-tip">
                  <p className="onboarding-note">
                    Sign in through {runner.name} before starting a task.
                  </p>
                  {getAgentMetadata(runner.id)?.loginCommand && (
                    <CommandLine command={getAgentMetadata(runner.id)?.loginCommand ?? ''} />
                  )}
                </div>
              )}
              {errorNotice}

              <div className="onboarding-actions">
                <Button variant="ghost" disabled={busy} onClick={() => onboarding.go('project')}>
                  <ArrowLeft size={16} />
                  Back
                </Button>
                <Button
                  disabled={
                    busy ||
                    invalidAccounts ||
                    !runner?.available ||
                    !available(agent) ||
                    !projectEnabled(agent)
                  }
                  onClick={() =>
                    void attempt(async () => {
                      if (!project) return;
                      onboarding.stageProject(
                        {
                          ...project,
                          preferences: {
                            ...project.preferences,
                            preferredRunner: agent,
                            allowedAgents: allowedAgents ?? undefined,
                          },
                        },
                        draft,
                      );
                      applyToCompanions();
                      advance(() => onboarding.go('task'));
                    })
                  }
                >
                  Continue
                  <ArrowRight size={16} />
                </Button>
              </div>
            </>
          )}
          {step === 'task' && (
            <>
              <div className="flex items-center gap-3 my-4">
                {runner && <ProviderMark provider={runnerAdapter} size={20} />}
                <div>
                  <strong className="block text-sm text-[var(--color-text-primary)]">
                    {runner?.name ?? 'Your agent'}
                  </strong>
                  <span className="text-xs text-[var(--color-text-secondary)]">
                    {project?.name}
                  </span>
                </div>
              </div>
              <label htmlFor="onboarding-prompt" className="task-label">
                Your first task (optional)
              </label>
              <Textarea
                id="onboarding-prompt"
                className="task-input onboarding-prompt"
                placeholder="What would you like to build, fix or understand?"
                value={draft}
                disabled={busy}
                onChange={(event) => {
                  onboarding.setFirstTask(event.target.value);
                }}
              />
              {!draft.trim() && (
                <fieldset className="starter-chips" aria-label="Task ideas">
                  {STARTER_PROMPTS.map((starter) => (
                    <button
                      key={starter.label}
                      type="button"
                      className="starter-chip"
                      disabled={busy}
                      onClick={() => {
                        onboarding.setFirstTask(starter.prompt);
                        document.getElementById('onboarding-prompt')?.focus();
                      }}
                    >
                      {starter.label}
                    </button>
                  ))}
                </fieldset>
              )}
              {errorNotice}
              <div className="onboarding-actions">
                <Button variant="ghost" disabled={busy} onClick={() => onboarding.go('agent')}>
                  <ArrowLeft size={16} />
                  Back
                </Button>
                <Button
                  variant="outline"
                  disabled={busy}
                  onClick={() => {
                    if (project) onboarding.stageProject(project, draft);
                    completeSetup(onSkip);
                  }}
                >
                  Skip for now
                </Button>
                <Button disabled={busy || !draft.trim()} onClick={finish}>
                  {draft.trim() ? 'Start' : 'Review first task'}
                  <ArrowRight size={16} />
                </Button>
              </div>
            </>
          )}
        </section>
      </main>
    </div>
  );
}
