import {
  Badge,
  Button,
  Choice,
  ConfirmDialog,
  FormField,
  InlineNotice,
  Input,
  Select,
  SelectItem,
  SettingBody,
  SettingGroup,
  SettingRow,
  Switch,
} from '@jackalope/ui';
import { useCallback, useEffect, useRef, useState } from 'react';
import {
  type CloudMachine,
  type ComputeProvider,
  type ComputerOwner,
  type ComputerSettings,
  type ComputerStatus,
  cloudMachines,
  computerProviderLabel,
  computerStateLabel,
  computerUsage,
  configureOwnerComputer,
  DEFAULT_COMPUTER_SETTINGS,
  type DockerStatus,
  deleteComputer,
  dockerStatus,
  formatHourly,
  ownerComputer,
  startComputer,
  stopComputer,
} from '../../lib/computers';
import { isTauriEnvironment, openExternalUrl } from '../../lib/native/env';
import { ProviderConnect, ProviderConnection, useComputeProviders } from './ComputeProviders';
import { ComputerViewer } from './ComputerViewer';
import { IdleStopSelect } from './IdleStopSelect';
import '../settings/settings.css';
import './computers.css';
import { describeError } from '@jackalope/contracts/errors';
import { PairMachineForm } from './PairMachineForm';
import { RepositoryChoice } from './RepositoryChoice';

/** No computer, a local sandbox, a paired machine, or a compute provider's id. */
type Kind = 'none' | 'local-docker' | 'remote-machine' | (string & {});

/** The size a new computer on `provider` gets unless the person picks another. */
const defaultSize = (provider: ComputeProvider) =>
  provider.defaultSize ?? provider.sizes[0]?.id ?? null;

/** What a provider's computers cost and whether it is ready, for its row in the chooser. */
function providerSummary(provider: ComputeProvider) {
  if (!provider.connected) return `Not connected · ${provider.pricing}`;
  if (!provider.createsComputers) return `Connected · not available yet · ${provider.pricing}`;
  return provider.account ? `${provider.account} · ${provider.pricing}` : provider.pricing;
}

/** A connected provider's sizes with their price per running hour. */
function SizeChoices({
  provider,
  value,
  disabled,
  onChange,
}: {
  provider: ComputeProvider;
  value: string | null;
  disabled?: boolean;
  onChange: (size: string) => void;
}) {
  if (!provider.sizes.length) return null;
  return (
    <fieldset className="compute-provider-sizes">
      <legend className="swarm-hosts-legend">Size</legend>
      <div className="ui-choice-list">
        {provider.sizes.map((size) => (
          <Choice
            key={size.id}
            selected={value === size.id}
            disabled={disabled}
            title={size.label}
            description={`${formatHourly(size.usdPerHour)} while running`}
            onClick={() => onChange(size.id)}
          />
        ))}
      </div>
    </fieldset>
  );
}

/** Status refresh while a computer runs, so its idle countdown stays current. */
const RUNNING_REFRESH_MS = 30_000;

const resourcesDiffer = (left: ComputerSettings, right: ComputerSettings) =>
  left.cpus !== right.cpus || left.memoryMb !== right.memoryMb || left.network !== right.network;

/** CPU, memory and network for a local sandbox. Changes apply at the next start. */
function Resources({
  settings,
  disabled,
  onChange,
}: {
  settings: ComputerSettings;
  disabled?: boolean;
  onChange: (settings: ComputerSettings) => void;
}) {
  return (
    <>
      <div className="computer-resources">
        <FormField label="CPUs">
          <Input
            type="number"
            min={0.5}
            max={16}
            step={0.5}
            value={settings.cpus}
            disabled={disabled}
            onChange={(event) => onChange({ ...settings, cpus: Number(event.target.value) })}
          />
        </FormField>
        <FormField label="Memory (GB)">
          <Input
            type="number"
            min={1}
            max={64}
            step={1}
            value={settings.memoryMb / 1024}
            disabled={disabled}
            onChange={(event) =>
              onChange({ ...settings, memoryMb: Math.round(Number(event.target.value) * 1024) })
            }
          />
        </FormField>
      </div>
      <label className="bot-editor-choice">
        <Switch
          checked={settings.network}
          disabled={disabled}
          onCheckedChange={(network) => onChange({ ...settings, network })}
          aria-describedby="computer-network-help"
        />
        <span>
          <strong>Internet access</strong>
          <small id="computer-network-help">
            Off leaves the computer with no network at all, so you can only follow it in the agent’s
            screenshots and its browser tools stay on this device.
          </small>
        </span>
      </label>
    </>
  );
}

/**
 * A bot's own computer: none, a local Linux sandbox in Docker, or a cloud
 * machine the person pairs here or in Settings → Computers.
 */
export function BotComputerSettings({ bot }: { bot: { id: string; name: string } }) {
  return (
    <OwnerComputerSettings
      owner={{ kind: 'bot', ...bot }}
      title="Computer"
      description={`A separate machine only ${bot.name} uses, with its own desktop and browser. Its desktop and browser tools act there instead of on your computer, without asking for desktop access. Each website still asks before first use.`}
    />
  );
}

/** The computer a project's Claude Code and Codex task agents run on. */
export function ProjectComputerSettings({ project }: { project: { id: string; name: string } }) {
  return (
    <OwnerComputerSettings
      owner={{ kind: 'project', ...project }}
      title="Agents run on"
      beta
      emptyLabel="This device"
      description="Claude Code and Codex agents, including planners, run there instead of on this device, with the sign-ins in Settings → Computers. Their desktop and browser tools act on that computer. Checks, review and merging stay here."
    />
  );
}

function OwnerComputerSettings({
  owner,
  title,
  description,
  emptyLabel = 'None',
  beta = false,
}: {
  owner: ComputerOwner;
  title: string;
  description: string;
  emptyLabel?: string;
  /** Marks the group as a beta feature. */
  beta?: boolean;
}) {
  const { kind: ownerKind, id: ownerId } = owner;
  const [status, setStatus] = useState<ComputerStatus | null>(null);
  const [docker, setDocker] = useState<DockerStatus | null>(null);
  const [machines, setMachines] = useState<CloudMachine[]>([]);
  const [loaded, setLoaded] = useState(false);
  const [kind, setKind] = useState<Kind>('none');
  const { providers, error: providersError, replace: replaceProvider } = useComputeProviders();
  const [size, setSize] = useState<string | null>(null);
  const [repository, setRepository] = useState<string | null>(null);
  const [machineId, setMachineId] = useState('');
  const [pairing, setPairing] = useState(false);
  const [settings, setSettings] = useState<ComputerSettings>(DEFAULT_COMPUTER_SETTINGS);
  const [busy, setBusy] = useState('');
  const [error, setError] = useState('');
  // Unsaved resource edits survive status refreshes.
  const edited = useRef(false);
  const editSettings = (next: ComputerSettings) => {
    edited.current = true;
    setSettings(next);
  };

  const refresh = useCallback(async () => {
    if (!isTauriEnvironment()) return;
    try {
      const next = await ownerComputer({ kind: ownerKind, id: ownerId });
      setStatus(next);
      if (next && !edited.current) setSettings(next.settings);
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setLoaded(true);
    }
  }, [ownerKind, ownerId]);

  useEffect(() => {
    void refresh();
    if (!isTauriEnvironment()) return;
    void dockerStatus()
      .then(setDocker)
      .catch(() => setDocker(null));
    void cloudMachines()
      .then((value) => setMachines(value.machines))
      .catch(() => setMachines([]));
  }, [refresh]);

  // Follow a starting computer until it settles, and a running one's idle time.
  useEffect(() => {
    if (status?.state !== 'starting' && status?.state !== 'running') return;
    const timer = window.setInterval(
      () => void refresh(),
      status.state === 'starting' ? 2000 : RUNNING_REFRESH_MS,
    );
    return () => window.clearInterval(timer);
  }, [status?.state, refresh]);

  const run = async (key: string, action: () => Promise<unknown>) => {
    setBusy(key);
    setError('');
    try {
      await action();
      await refresh();
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setBusy('');
    }
  };

  const chosenProvider = providers?.find((provider) => provider.id === kind) ?? null;
  const choose = (next: Kind) => {
    setKind(next);
    const provider = providers?.find((item) => item.id === next);
    setSize(provider ? defaultSize(provider) : null);
    setRepository(null);
  };
  const needsRepository = !!chosenProvider?.repository && !repository;

  const create = () =>
    run('create', async () => {
      const created = await configureOwnerComputer(
        owner,
        kind === 'none' ? 'local-docker' : kind,
        kind === 'remote-machine' ? machineId : null,
        chosenProvider ? { ...settings, size, repository } : settings,
      );
      edited.current = false;
      await startComputer(created.id);
    });

  const heading = beta ? (
    <span className="inline-flex items-center gap-2">
      {title} <Badge variant="accent">Beta</Badge>
    </span>
  ) : (
    title
  );

  if (!loaded && isTauriEnvironment()) {
    return (
      <SettingGroup title={heading} description={description}>
        <SettingBody>
          <p className="task-muted">Loading…</p>
        </SettingBody>
      </SettingGroup>
    );
  }

  const dockerMissing = docker && !docker.available;

  return (
    <SettingGroup title={heading} description={description}>
      {error && (
        <SettingBody>
          <InlineNotice tone="error">{error}</InlineNotice>
        </SettingBody>
      )}
      {status ? (
        <>
          <SettingRow
            title={
              <span className="inline-flex items-center gap-2">
                {status.name}
                <Badge variant={status.state === 'running' ? 'accent' : 'default'}>
                  {computerStateLabel(status)}
                </Badge>
              </span>
            }
            description={
              status.phase ??
              status.error ??
              [
                computerUsage(status),
                computerProviderLabel(status),
                status.settings.repository,
                ...(status.provider === 'local-docker'
                  ? [`${status.settings.cpus} CPUs`, `${status.settings.memoryMb / 1024} GB`]
                  : []),
              ]
                .filter(Boolean)
                .join(' · ')
            }
          >
            {status.state === 'running' && status.canStop ? (
              <Button
                variant="outline"
                loading={busy === 'stop'}
                loadingLabel="Stopping…"
                disabled={!!busy}
                onClick={() => void run('stop', () => stopComputer(status.id))}
              >
                Stop
              </Button>
            ) : status.state !== 'running' ? (
              <Button
                variant="outline"
                loading={busy === 'start' || status.state === 'starting'}
                loadingLabel="Starting…"
                disabled={!!busy || status.state === 'starting'}
                onClick={() => void run('start', () => startComputer(status.id))}
              >
                Start
              </Button>
            ) : null}
          </SettingRow>
          {(status.state === 'running' || status.state === 'stopped') && (
            <SettingBody>
              <ComputerViewer computer={status} />
            </SettingBody>
          )}
          {status.idleStop && (
            <SettingRow
              title="Stop when idle"
              description="Stops the computer after this long with no agent work and no open viewer. Its files are kept, and it starts again when an agent or viewer needs it."
            >
              <IdleStopSelect computer={status} disabled={!!busy} onChanged={setStatus} />
            </SettingRow>
          )}
          {status.provider === 'local-docker' && (
            <SettingBody>
              <Resources settings={settings} disabled={!!busy} onChange={editSettings} />
              {resourcesDiffer(settings, status.settings) && (
                <Button
                  variant="outline"
                  className="mt-3"
                  loading={busy === 'save'}
                  loadingLabel="Saving…"
                  disabled={!!busy}
                  onClick={() =>
                    void run('save', async () => {
                      await configureOwnerComputer(owner, 'local-docker', null, {
                        ...settings,
                        idleStopMinutes: status.settings.idleStopMinutes,
                      });
                      edited.current = false;
                    })
                  }
                >
                  Save resources
                </Button>
              )}
              <p className="form-field-description">
                Changes apply the next time the computer starts. Its files are kept.
              </p>
            </SettingBody>
          )}
          <SettingRow
            title="Delete computer"
            description={
              status.provider === 'remote-machine'
                ? `Disconnects ${owner.kind === 'bot' ? 'the bot' : 'this project'} from this machine. The machine and its files stay where they run.`
                : status.provider === 'local-docker'
                  ? 'Removes the computer and everything stored in it, including its browser sign-ins.'
                  : `Deletes the computer from your ${computerProviderLabel(status)} account with everything stored in it.`
            }
          >
            <ConfirmDialog
              trigger={
                <Button variant="outline" disabled={!!busy || status.state === 'starting'}>
                  Delete computer…
                </Button>
              }
              title={`Delete ${status.name}?`}
              description={
                status.provider === 'remote-machine'
                  ? `${owner.kind === 'bot' ? 'The bot stops' : 'Agents stop'} using this machine. Nothing on the machine is deleted.`
                  : 'Its desktop, files and browser sign-ins are removed. This cannot be undone.'
              }
              label="Delete computer"
              busyLabel="Deleting…"
              onConfirm={async () => {
                setError('');
                try {
                  await deleteComputer(status.id);
                  setStatus(null);
                  choose('none');
                } catch (cause) {
                  setError(describeError(cause));
                }
              }}
            />
          </SettingRow>
        </>
      ) : (
        <SettingBody>
          <fieldset className="compute-provider-chooser" aria-label={title}>
            <div className="ui-choice-list">
              <Choice
                selected={kind === 'none'}
                title={emptyLabel}
                description={
                  ownerKind === 'project'
                    ? 'Agents run on this device, as they do without a computer'
                    : 'No computer of its own'
                }
                onClick={() => choose('none')}
              />
              <Choice
                selected={kind === 'local-docker'}
                title="Local sandbox"
                description="A Linux desktop in Docker on this device · free"
                onClick={() => choose('local-docker')}
              />
              <Choice
                selected={kind === 'remote-machine'}
                title="Your cloud machine"
                description={
                  machines.length
                    ? `${machines.length} paired · you run and pay for it`
                    : 'A machine you run and pair · you pay for it'
                }
                onClick={() => choose('remote-machine')}
              />
              {providers?.map((provider) => (
                <Choice
                  key={provider.id}
                  selected={kind === provider.id}
                  title={provider.label}
                  description={providerSummary(provider)}
                  onClick={() => choose(provider.id)}
                />
              ))}
            </div>
          </fieldset>
          {providersError && (
            <InlineNotice tone="error" className="mt-3">
              {providersError}
            </InlineNotice>
          )}
          {chosenProvider && (
            <div className="compute-provider-panel">
              <p className="form-field-description">
                <Badge variant="accent">Beta</Badge> {chosenProvider.pitch} It bills to your{' '}
                {chosenProvider.label} account. Regions: {chosenProvider.regions}.
              </p>
              {!chosenProvider.connected ? (
                <>
                  <ProviderConnection provider={chosenProvider} />
                  <ProviderConnect provider={chosenProvider} onConnected={replaceProvider} />
                </>
              ) : !chosenProvider.createsComputers ? (
                <InlineNotice tone="info">
                  This version of Jackalope cannot create {chosenProvider.label} computers yet. Your
                  connection is saved for when it can.
                </InlineNotice>
              ) : (
                <>
                  <ProviderConnection provider={chosenProvider} />
                  {chosenProvider.repository && (
                    <RepositoryChoice
                      provider={chosenProvider}
                      owner={owner}
                      settings={{ ...settings, size }}
                      value={repository}
                      disabled={!!busy}
                      onChange={setRepository}
                    />
                  )}
                  <SizeChoices
                    provider={chosenProvider}
                    value={size}
                    disabled={!!busy}
                    onChange={setSize}
                  />
                  <p className="form-field-description">
                    The first start sets the computer up there, which takes several minutes.
                  </p>
                  <Button
                    loading={busy === 'create'}
                    loadingLabel="Creating…"
                    disabled={!!busy || needsRepository}
                    onClick={() => void create()}
                  >
                    Create and start
                  </Button>
                </>
              )}
            </div>
          )}
          {kind === 'local-docker' && (
            <div className="mt-3 space-y-3">
              {dockerMissing ? (
                <>
                  <InlineNotice tone="warning">{docker.message}</InlineNotice>
                  {docker.installUrl && (
                    <Button
                      variant="outline"
                      onClick={() => void openExternalUrl(docker.installUrl ?? '')}
                    >
                      Get Docker
                    </Button>
                  )}
                </>
              ) : (
                <p className="form-field-description">
                  Runs a Linux desktop with Chromium in Docker on this device. The first start
                  builds its image, which takes a few minutes.
                </p>
              )}
              <Resources settings={settings} disabled={!!busy} onChange={editSettings} />
              <Button
                loading={busy === 'create'}
                loadingLabel="Creating…"
                disabled={!!busy || !!dockerMissing}
                onClick={() => void create()}
              >
                Create and start
              </Button>
            </div>
          )}
          {kind === 'remote-machine' && (
            <div className="mt-3 space-y-3">
              {machines.length ? (
                <>
                  <FormField label="Machine">
                    <Select
                      value={machineId}
                      placeholder="Choose a paired machine"
                      onValueChange={setMachineId}
                    >
                      {machines.map((machine) => (
                        <SelectItem key={machine.id} value={machine.id}>
                          {machine.name}
                        </SelectItem>
                      ))}
                    </Select>
                  </FormField>
                  <Button
                    loading={busy === 'create'}
                    loadingLabel="Connecting…"
                    disabled={!!busy || !machineId}
                    onClick={() => void create()}
                  >
                    Use this machine
                  </Button>
                </>
              ) : pairing ? (
                <PairMachineForm
                  defaultName={`${owner.name} computer`}
                  onCancel={() => setPairing(false)}
                  onPaired={(machine) => {
                    setPairing(false);
                    setMachines((current) => [...current, machine]);
                    setMachineId(machine.id);
                  }}
                />
              ) : (
                <Button variant="outline" disabled={!!busy} onClick={() => setPairing(true)}>
                  Pair a machine
                </Button>
              )}
            </div>
          )}
        </SettingBody>
      )}
    </SettingGroup>
  );
}
