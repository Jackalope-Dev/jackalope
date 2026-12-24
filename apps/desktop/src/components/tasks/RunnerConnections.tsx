import { describeError } from '@jackalope/contracts/errors';
import { isActive } from '@jackalope/contracts/runs';
import {
  Button,
  Checkbox,
  ConfirmDialog,
  DialogCloseButton,
  DialogContent,
  DialogHeader,
  InlineNotice,
  DropdownMenu as Menu,
  RefreshIcon,
  SegmentedControl,
  useDialogFocus,
} from '@jackalope/ui';
import * as Dialog from '@radix-ui/react-dialog';
import { ArrowRight, Download, ExternalLink, ListChecks, Plus, Star } from 'lucide-react';
import { lazy, Suspense, useEffect, useRef, useState } from 'react';
import { useShallow } from 'zustand/react/shallow';
import { agentAdapter, agentUpdateCommand, builtinAgents } from '../../lib/agent-catalog';
import { type AgentInstallPlan, agentInstallPlan } from '../../lib/agent-install';
import {
  AGENT_SETUP_STATUS,
  type AgentSetupState,
  agentSetupState,
  agentUsable,
  compareSetupStates,
  type SetupTone,
} from '../../lib/agent-setup';
import { openAgentConfiguration } from '../../lib/app-events';
import { isTauriEnvironment, openInBrowser } from '../../lib/native/env';
import type { Runner, TaskRun } from '../../lib/run-types';
import { accountProfiles, useAgentAccountsStore } from '../../stores/agentAccountsStore';
import { agentPolicySaved, useAgentConfigStore } from '../../stores/agentConfigStore';
import { useAgentScopeStore } from '../../stores/agentScopeStore';
import { accountForAgent, useCapacityStore } from '../../stores/capacityStore';
import { useExecutionStore } from '../../stores/executionStore';
import { useActiveProject } from '../../stores/projectStore';
import { AddAgentForm } from '../agents/AddAgentForm';
import { AgentDefaults } from '../agents/AgentDefaults';
import { AgentInstallGuide } from '../agents/AgentInstallGuide';
import { AgentSupport } from '../agents/AgentSupport';
import { AgentUpdate } from '../agents/AgentUpdate';
import { LocalAiSetup } from '../agents/LocalAiSetup';
import { ProviderConnections } from '../agents/ProviderConnections';
import { ProviderMark } from '../agents/ProviderMark';
import { AgentInstall } from '../onboarding/AgentInstall';
import { StatusList, StatusRow } from '../setup/StatusRow';
import { OptionsMenu } from '../ui/OptionsMenu';
import { WorkspaceHeading } from '../ui/WorkspaceHeading';
import { WorkspacePage } from '../ui/WorkspacePage';
import { WorkspaceSectionHeading } from '../ui/WorkspaceSectionHeading';
import '../agents/agents-workspace.css';

const AgentSignIn = lazy(() =>
  import('../agents/AgentSignIn').then((module) => ({ default: module.AgentSignIn })),
);

/** A step Set up all can run without leaving the page. */
interface SetupStep {
  kind: 'install' | 'signIn';
  agent: string;
  name: string;
}

interface Row {
  runner: Runner;
  name: string;
  provider: string;
  vendor?: string;
  state: AgentSetupState;
  enabled: boolean;
}

function canInstall(plan?: AgentInstallPlan) {
  return !!plan && (plan.managed || (!!plan.command && plan.npm));
}

export function RunnerConnections({
  onNewTask,
  onRun,
}: {
  onNewTask: (agent: string) => void;
  onRun: (run: TaskRun) => void;
}) {
  const { runners, runs, discovering, discover, error } = useExecutionStore(
    useShallow((s) => ({
      runners: s.runners,
      runs: s.runs,
      discovering: s.discovering,
      discover: s.discover,
      error: s.error,
    })),
  );
  const config = useAgentConfigStore(
    useShallow((s) => ({
      defaultMetaAgent: s.defaultMetaAgent,
      customAgents: s.customAgents,
      isAgentEnabled: s.isAgentEnabled,
      runnerOptions: s.runnerOptions,
      disabledAccounts: s.disabledAccounts,
      toggleAgent: s.toggleAgent,
    })),
  );
  const project = useActiveProject();
  // Enablement, defaults and account choices apply to this project or every project.
  const { scope, setScope } = useAgentScopeStore(
    useShallow((s) => ({ scope: s.scope, setScope: s.setScope })),
  );
  const scoped = scope === 'project' ? project : undefined;
  const defaultAgent = scoped ? scoped.preferences?.preferredRunner : config.defaultMetaAgent;
  const capacity = useCapacityStore();
  const accounts = useAgentAccountsStore((state) => state.agents);
  const accountAgents = JSON.stringify([
    ...new Set(
      runners
        .filter((runner) => runner.available)
        .map((runner) => agentAdapter(runner.id, config.customAgents)),
    ),
  ]);
  const [adding, setAdding] = useState(false);
  const [checking, setChecking] = useState(false);
  const [checkError, setCheckError] = useState('');
  const [plans, setPlans] = useState<Record<string, AgentInstallPlan | undefined>>({});
  /** The row whose install is open, and whether it starts by itself. */
  const [installing, setInstalling] = useState<{ agent: string; auto: boolean }>();
  const [signIn, setSignIn] = useState<{
    agent: string;
    adapter: string;
    name: string;
    id: string;
    profile: string;
  }>();
  /** The row showing what its agent gets in Jackalope. */
  const [details, setDetails] = useState<string>();
  const [updating, setUpdating] = useState<{ agent: string; name: string; command: string }>();
  const [choosing, setChoosing] = useState(false);
  const [picked, setPicked] = useState<string[]>([]);
  const [queue, setQueue] = useState<SetupStep[]>([]);
  const [queueTotal, setQueueTotal] = useState(0);
  const opener = useRef<HTMLElement | null>(null);
  const dialogFocus = useDialogFocus();
  const desktop = isTauriEnvironment();
  useEffect(() => {
    if (!desktop) return;
    for (const agent of JSON.parse(accountAgents) as string[])
      void useAgentAccountsStore.getState().load(agent);
  }, [desktop, accountAgents]);
  useEffect(() => {
    if (!desktop) return;
    let active = true;
    void discover(false).catch((cause) => {
      if (active) setCheckError(describeError(cause));
    });
    return () => {
      active = false;
    };
  }, [desktop, discover]);
  const checkAgents = async () => {
    setChecking(true);
    setCheckError('');
    try {
      await discover();
      for (const agent of JSON.parse(accountAgents) as string[])
        void useAgentAccountsStore.getState().load(agent, true);
    } catch (error) {
      setCheckError(describeError(error));
    } finally {
      setChecking(false);
    }
  };
  const checkAll = async () => {
    await checkAgents();
    void capacity.fetch(false);
    for (const agent of JSON.parse(accountAgents) as string[]) {
      const entry = useAgentAccountsStore.getState().agents[agent];
      if (!entry?.view) continue;
      for (const profile of accountProfiles(entry.view, entry.statuses))
        void useAgentAccountsStore.getState().check(agent, profile.id);
    }
  };

  const rows: Row[] = [...builtinAgents, ...config.customAgents]
    .map((agent) => {
      const custom = config.customAgents.find((item) => item.id === agent.id);
      const builtin = builtinAgents.find((item) => item.id === agent.id);
      const runner: Runner = runners.find((item) => item.id === agent.id) ?? {
        id: agent.id,
        name: agent.name,
        desktopInstalled: false,
        available: false,
        signedIn: false,
        account: '',
        detail: '',
      };
      const enabled = config.isAgentEnabled(runner.id, scoped?.id);
      const options = config.runnerOptions[runner.id];
      return {
        runner,
        name: custom?.name ?? runner.name,
        provider: custom?.adapter ?? runner.id,
        vendor: builtin?.vendor ?? (custom ? 'Added by you' : undefined),
        enabled,
        state: agentSetupState(runner, {
          enabled,
          blockedModels: !!options?.restrictModels && !options.models.some((m) => m.trim()),
        }),
      };
    })
    .sort((left, right) => compareSetupStates(left.state, right.state));
  const installed = rows.filter((row) => row.runner.available);
  const missing = rows.filter((row) => !row.runner.available);
  const usable = installed.filter((row) => agentUsable(row.state));

  const missingIds = missing.map((row) => row.runner.id).join(',');
  useEffect(() => {
    if (!desktop) return;
    let active = true;
    for (const id of missingIds.split(',').filter(Boolean))
      void agentInstallPlan(id)
        .then((plan) => {
          if (active) setPlans((current) => ({ ...current, [id]: plan }));
        })
        .catch(() => {});
    return () => {
      active = false;
    };
  }, [desktop, missingIds]);

  /** The account a row's Sign in opens: the project's choice, else the first signed-out one. */
  const signInTarget = (row: Row) => {
    if (row.provider === 'antigravity') return undefined;
    const entry = accounts[row.provider];
    if (!entry?.view) return undefined;
    const profiles = accountProfiles(entry.view, entry.statuses).filter(
      (profile) => !config.disabledAccounts[row.provider]?.includes(profile.id),
    );
    const chosen = scoped?.preferences?.agentAccounts?.[row.provider];
    return (
      profiles.find((profile) => profile.id === chosen) ??
      profiles.find((profile) => entry.statuses[profile.id]?.state === 'signedOut') ??
      profiles[0]
    );
  };
  const startSignIn = (row: Row) => {
    const target = signInTarget(row);
    if (!target) {
      openAgentConfiguration(row.runner.id);
      return false;
    }
    setSignIn({
      agent: row.runner.id,
      adapter: row.provider,
      name: row.name,
      id: target.id,
      profile: target.name,
    });
    return true;
  };

  const steps: SetupStep[] = [
    ...installed
      .filter((row) => row.state === 'signIn' && signInTarget(row))
      .map((row) => ({ kind: 'signIn' as const, agent: row.runner.id, name: row.name })),
    ...missing
      .filter((row) => canInstall(plans[row.runner.id]))
      .map((row) => ({ kind: 'install' as const, agent: row.runner.id, name: row.name })),
  ];
  const stepKey = (step: SetupStep) => `${step.kind}:${step.agent}`;
  const runStep = (step: SetupStep | undefined) => {
    if (!step) return;
    const row = rows.find((item) => item.runner.id === step.agent);
    if (!row) return;
    if (step.kind === 'install') setInstalling({ agent: step.agent, auto: true });
    else if (!startSignIn(row)) setQueue([]);
  };
  /** Moves Set up all on after a step ends; a failed step stops it where the person can see why. */
  const advance = (finished: SetupStep, ok = true) => {
    setQueue((current) => {
      if (!current.length || stepKey(current[0]) !== stepKey(finished)) return current;
      const rest = ok ? current.slice(1) : [];
      queueMicrotask(() => runStep(rest[0]));
      return rest;
    });
  };
  const current = queue[0];

  const toggle = (row: Row, value: boolean) => {
    setCheckError('');
    config.toggleAgent(row.runner.id, value, scoped?.id);
    void agentPolicySaved().catch((cause) => setCheckError(describeError(cause)));
  };

  const renderRow = (row: Row) => {
    const { runner, state } = row;
    const builtin = builtinAgents.find((agent) => agent.id === runner.id);
    const agentRuns = runs.filter(
      (run) => run.agent === runner.id && (!project || run.projectId === project.id),
    );
    const activeRuns = agentRuns.filter(isActive);
    const waitingRun = activeRuns.find((run) =>
      run.prompts?.some((prompt) => prompt.status === 'pending'),
    );
    const isDefault = defaultAgent === runner.id && row.enabled;
    const knownAccount = accountForAgent(capacity.records, runner.id);
    const genericAccount = !runner.account || runner.account === 'Current CLI account';
    // Usage reads can know an account only by its id; the sign-in's own name reads better.
    const opaque = !!knownAccount && /account [0-9a-f]{8}-[0-9a-f-]{20,}$/i.test(knownAccount);
    const identity =
      opaque && !genericAccount
        ? runner.account
        : (knownAccount ?? (genericAccount ? null : runner.account));
    const lockedOff = !!scoped && !config.isAgentEnabled(runner.id);
    let status: { label: string; tone: SetupTone } = AGENT_SETUP_STATUS[state];
    if (waitingRun) status = { label: 'Needs your input', tone: 'attention' };
    else if (activeRuns.length) status = { label: 'Working', tone: 'ready' };
    const plan = plans[runner.id];
    const open = installing?.agent === runner.id;
    const adapter = agentAdapter(runner.id, config.customAgents);
    const updateCommand = runner.available ? agentUpdateCommand(adapter) : null;
    const showDetails = details === runner.id;
    const detail = waitingRun
      ? waitingRun.projectName
      : activeRuns.length
        ? `${activeRuns.length} active ${activeRuns.length === 1 ? 'conversation' : 'conversations'}`
        : state === 'ready'
          ? (identity ?? 'Signed in')
          : state === 'installed'
            ? 'Sign-in is checked when work starts.'
            : state === 'off'
              ? lockedOff
                ? 'Turned off for all projects.'
                : scoped
                  ? `Turned off for ${scoped.name}.`
                  : 'Turned off for all projects.'
              : state === 'noModels'
                ? 'The allowed model list is empty.'
                : state === 'notInstalled'
                  ? builtin?.description
                  : state === 'signIn'
                    ? 'Not signed in on this computer.'
                    : runner.detail;
    const action = waitingRun ? (
      <Button size="sm" onClick={() => onRun(waitingRun)}>
        Respond
        <ArrowRight size={14} />
      </Button>
    ) : activeRuns.length ? (
      <Button size="sm" variant="outline" onClick={() => onRun(activeRuns[0])}>
        View
        <ArrowRight size={14} />
      </Button>
    ) : state === 'signIn' ? (
      <Button
        size="sm"
        aria-label={`Sign in to ${row.name}`}
        onClick={(event) => {
          opener.current = event.currentTarget;
          startSignIn(row);
        }}
      >
        Sign in
      </Button>
    ) : state === 'unchecked' ? (
      <Button
        size="sm"
        variant="outline"
        disabled={checking || discovering}
        onClick={() => void checkAgents()}
      >
        Check again
      </Button>
    ) : state === 'off' ? (
      <Button
        size="sm"
        variant="outline"
        disabled={!desktop || lockedOff}
        aria-label={`Turn on ${row.name}`}
        onClick={() => toggle(row, true)}
      >
        Turn on
      </Button>
    ) : state === 'noModels' ? (
      <Button size="sm" variant="outline" onClick={() => openAgentConfiguration(runner.id)}>
        Choose models
      </Button>
    ) : state === 'cliNeeded' ? (
      <AgentInstallGuide desktopInstalled compact />
    ) : state === 'notInstalled' ? (
      plan?.command || plan?.managed ? (
        <Button
          size="sm"
          variant="outline"
          aria-expanded={open}
          aria-label={`Install ${row.name}`}
          onClick={() => setInstalling(open ? undefined : { agent: runner.id, auto: false })}
        >
          <Download size={14} />
          Install
        </Button>
      ) : builtin?.installUrl ? (
        <Button
          size="sm"
          variant="outline"
          aria-label={`${row.name} setup guide`}
          onClick={() => void openInBrowser(builtin.installUrl)}
        >
          Setup guide
          <ExternalLink size={14} />
        </Button>
      ) : (
        <Button size="sm" variant="outline" onClick={() => openAgentConfiguration(runner.id)}>
          Set path
        </Button>
      )
    ) : (
      <Button
        size="sm"
        variant="outline"
        aria-label={`New work with ${row.name}`}
        onClick={() => onNewTask(runner.id)}
      >
        New work
        <ArrowRight size={14} />
      </Button>
    );
    return (
      <StatusRow
        key={runner.id}
        data-id={runner.id}
        icon={<ProviderMark provider={row.provider} size={22} />}
        title={row.name}
        meta={
          <>
            {row.vendor}
            {isDefault && (
              <span className="agent-default">
                <Star size={12} aria-hidden="true" />
                Default
              </span>
            )}
          </>
        }
        detail={detail || undefined}
        status={status.label}
        tone={status.tone}
        action={action}
        menu={
          <OptionsMenu label={`${row.name} options`}>
            <Menu.Item onSelect={() => setDetails(showDetails ? undefined : runner.id)}>
              {showDetails ? 'Hide what it gets' : 'What it gets in Jackalope'}
            </Menu.Item>
            <Menu.Item onSelect={() => openAgentConfiguration(runner.id)}>
              Accounts, models and path
            </Menu.Item>
            {updateCommand && (
              <Menu.Item
                onSelect={() =>
                  setUpdating({ agent: adapter, name: row.name, command: updateCommand })
                }
              >
                Update…
              </Menu.Item>
            )}
            {runner.available && (
              <Menu.Item
                disabled={!desktop || lockedOff}
                onSelect={() => toggle(row, !row.enabled)}
              >
                {row.enabled ? 'Turn off' : 'Turn on'}
                {scoped ? ` for ${scoped.name}` : ' for all projects'}
              </Menu.Item>
            )}
            {builtin?.installUrl && (
              <Menu.Item onSelect={() => void openInBrowser(builtin.installUrl)}>
                Open setup guide
              </Menu.Item>
            )}
          </OptionsMenu>
        }
      >
        {showDetails && <AgentSupport adapter={adapter} />}
        {open && (
          <AgentInstall
            key={`${runner.id}:${installing.auto}`}
            agentId={runner.id}
            agentName={row.name}
            autoStart={installing.auto}
            onInstalled={async () => {
              await checkAgents();
              setInstalling(undefined);
              advance({ kind: 'install', agent: runner.id, name: row.name });
            }}
            onFailed={() => advance({ kind: 'install', agent: runner.id, name: row.name }, false)}
          />
        )}
      </StatusRow>
    );
  };

  const attention = installed.length - usable.length;
  const summary = !rows.length
    ? ''
    : usable.length
      ? `${usable.length} of ${installed.length} installed ${installed.length === 1 ? 'agent is' : 'agents are'} ready${attention ? `; ${attention} ${attention === 1 ? 'needs' : 'need'} a step below` : ''}.`
      : installed.length
        ? 'No agent can start work yet. Finish a step below.'
        : discovering || checking
          ? 'Looking for agents on this computer…'
          : 'No agent is installed yet. Install one below to start work.';

  return (
    <WorkspacePage className="agents-page">
      <div className="agents-page-content workspace-stack">
        <WorkspaceHeading
          title="Agents"
          description={summary}
          action={
            <div className="workspace-actions">
              {steps.length > 0 && !current && (
                <Button
                  disabled={!desktop}
                  onClick={() => {
                    // Sign-ins start chosen. Installs download software, so the person picks
                    // them, except the first when nothing can start work yet.
                    const signIns = steps.filter((step) => step.kind === 'signIn');
                    setPicked(
                      (signIns.length || usable.length ? signIns : steps.slice(0, 1)).map(stepKey),
                    );
                    setChoosing(true);
                  }}
                >
                  <ListChecks size={16} />
                  Set up all
                </Button>
              )}
              <Button
                variant="outline"
                disabled={!desktop || checking || discovering || capacity.loading}
                onClick={() => void checkAll()}
                title="Finds installed agents, then reads each account's identity and remaining capacity."
                loading={checking || discovering || capacity.loading}
                loadingLabel="Checking…"
              >
                <RefreshIcon size={16} />
                Check again
              </Button>
              <Button variant="outline" onClick={() => setAdding(true)}>
                <Plus size={16} />
                Add agent
              </Button>
            </div>
          }
        />
        {(checkError || error || capacity.error) && (
          <InlineNotice tone="error">{checkError || error || capacity.error}</InlineNotice>
        )}
        {!desktop && !(checkError || error || capacity.error) && (
          <InlineNotice>Finding and installing agents needs the desktop app.</InlineNotice>
        )}
        {current && (
          <InlineNotice
            action={
              <Button size="sm" variant="outline" onClick={() => setQueue([])}>
                Stop after this step
              </Button>
            }
          >
            Step {queueTotal - queue.length + 1} of {queueTotal}:{' '}
            {current.kind === 'install' ? 'installing' : 'signing in to'} {current.name}.
          </InlineNotice>
        )}
        {project && (
          <SegmentedControl
            label="Apply agent choices to"
            value={scope}
            onChange={(value) => setScope(value as 'project' | 'app')}
            items={[
              { id: 'project', label: project.name },
              { id: 'app', label: 'All projects' },
            ]}
          />
        )}
        {installed.length > 0 && (
          <section className="workspace-section workspace-stack">
            <WorkspaceSectionHeading title="On this computer" />
            <StatusList label="Installed agents">{installed.map(renderRow)}</StatusList>
          </section>
        )}
        {missing.length > 0 && (
          <section className="workspace-section workspace-stack">
            <WorkspaceSectionHeading
              title={installed.length ? 'More agents you can add' : 'Install an agent'}
              description="Install shows the exact command before it runs anything."
            />
            <StatusList label="Agents not installed">{missing.map(renderRow)}</StatusList>
          </section>
        )}
        <LocalAiSetup compact />
        <ProviderConnections />
        <AgentDefaults key={scoped?.id ?? 'app'} projectId={scoped?.id} />
      </div>
      <ConfirmDialog
        open={choosing}
        onOpenChange={setChoosing}
        variant="primary"
        title="Set up agents"
        description="Each step runs in turn. Installs show their command and output; sign-ins open the provider's own sign-in."
        label={picked.length === 1 ? 'Run 1 step' : `Run ${picked.length} steps`}
        busyLabel="Starting…"
        disabled={!picked.length}
        onConfirm={() => {
          const chosen = steps.filter((step) => picked.includes(stepKey(step)));
          setQueue(chosen);
          setQueueTotal(chosen.length);
          runStep(chosen[0]);
        }}
      >
        <fieldset className="agent-setup-steps">
          <legend className="sr-only">Steps to run</legend>
          {steps.map((step) => (
            <label key={stepKey(step)} className="agent-setup-step">
              <Checkbox
                checked={picked.includes(stepKey(step))}
                onChange={(event) =>
                  setPicked((before) =>
                    event.target.checked
                      ? [...before, stepKey(step)]
                      : before.filter((key) => key !== stepKey(step)),
                  )
                }
              />
              <ProviderMark provider={agentAdapter(step.agent, config.customAgents)} size={16} />
              <span>
                {step.kind === 'install' ? 'Install' : 'Sign in to'} {step.name}
              </span>
            </label>
          ))}
        </fieldset>
      </ConfirmDialog>
      {signIn && (
        <Suspense fallback={null}>
          <AgentSignIn
            agentId={signIn.adapter}
            agentName={signIn.name}
            profileId={signIn.id}
            profileName={signIn.profile}
            returnFocus={opener.current}
            onStatus={(next) =>
              useAgentAccountsStore.getState().setStatus(signIn.adapter, signIn.id, next)
            }
            onClose={async () => {
              const finished = signIn;
              setSignIn(undefined);
              const store = useAgentAccountsStore.getState();
              const status = store.agents[finished.adapter]?.statuses[finished.id];
              const ok = status?.state === 'signedIn' || status?.state === 'configured';
              if (!status) void store.check(finished.adapter, finished.id);
              void discover();
              advance({ kind: 'signIn', agent: finished.agent, name: finished.name }, ok);
            }}
          />
        </Suspense>
      )}
      <Dialog.Root open={!!updating} onOpenChange={(next) => !next && setUpdating(undefined)}>
        <DialogContent {...dialogFocus}>
          <DialogCloseButton label="Close update" />
          <DialogHeader
            title={`Update ${updating?.name ?? 'agent'}`}
            description="Jackalope runs this command on this computer and shows its output here."
          />
          {updating && (
            <AgentUpdate
              agentId={updating.agent}
              agentName={updating.name}
              command={updating.command}
              canRun={desktop}
              onUpdated={checkAgents}
              onClose={() => setUpdating(undefined)}
            />
          )}
        </DialogContent>
      </Dialog.Root>
      <Dialog.Root open={adding} onOpenChange={setAdding}>
        <DialogContent {...dialogFocus}>
          <DialogCloseButton label="Close add agent" />
          <DialogHeader
            title="Add an agent"
            description={<>Give your installed agent a name and tell Jackalope where to find it.</>}
          />
          <AddAgentForm
            onCancel={() => setAdding(false)}
            onAdded={() => {
              setAdding(false);
              if (desktop) void checkAgents();
            }}
          />
        </DialogContent>
      </Dialog.Root>
    </WorkspacePage>
  );
}
