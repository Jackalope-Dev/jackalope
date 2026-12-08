import { invokeNative } from './native/transport.ts';

/** Where a bot computer runs. Unknown values come from newer builds. */
export type ComputerProvider =
  | 'local-docker'
  | 'remote-machine'
  | 'agent37'
  | 'boat'
  | 'github-codespaces'
  | 'fly-sprites'
  | 'jackalope-hosted';

export interface ComputerSettings {
  cpus: number;
  memoryMb: number;
  /** Outbound network. Off also removes the viewer and browser connection. */
  network: boolean;
  /** Host folder shared read-only at /workspace/project (task computers). */
  projectMount?: string | null;
  /** Minutes unused before a local sandbox stops; 0 never stops it. Absent from older builds. */
  idleStopMinutes?: number;
  /** The provider's size id; absent uses the provider's default. */
  size?: string | null;
  /** The `owner/name` repository the computer is made from, for providers that need one. */
  repository?: string | null;
}

export interface ComputerStatus {
  id: string;
  name: string;
  ownerKind: 'bot' | 'task' | 'project';
  ownerId: string;
  provider: ComputerProvider | string;
  /** The provider's name as people see it. Absent from older builds. */
  providerLabel?: string;
  /** A running computer can be stopped from here. */
  canStop?: boolean;
  /** Jackalope stops it after its idle time, which can be changed. */
  idleStop?: boolean;
  machineId?: string | null;
  createdAt: string;
  lastUsedAt?: string | null;
  settings: ComputerSettings;
  state: 'not-created' | 'stopped' | 'running' | 'starting' | 'unavailable';
  /** What a starting computer is doing, such as building its image. */
  phase?: string | null;
  error?: string | null;
  /** Whether Watch / take over can open now. */
  viewer: boolean;
  /** Stopped, and starting it would give Watch / take over. */
  startable: boolean;
  /** An active run or an open viewer holds it, so it is not stopped. */
  inUse?: boolean;
  /** Stopped by the idle stop; it starts again when next used. */
  stoppedIdle?: boolean;
  /** Idle time and when it stops, or why it stopped. */
  usage?: string | null;
}

export interface ComputerPreferences {
  /** Leave local sandboxes running when Jackalope quits. */
  keepRunningOnQuit: boolean;
  /**
   * Agents on a computer reach Anthropic or OpenAI through this device, which adds the saved
   * API key, instead of receiving the key.
   */
  keepApiKeysOnDevice: boolean;
}

/** Idle stop choices in minutes; 0 is Never. */
export const IDLE_STOP_CHOICES = [
  { minutes: 5, label: '5 minutes' },
  { minutes: 10, label: '10 minutes' },
  { minutes: 30, label: '30 minutes' },
  { minutes: 60, label: '1 hour' },
  { minutes: 0, label: 'Never' },
];

export interface DockerStatus {
  available: boolean;
  engine: 'docker-desktop' | 'colima' | 'docker' | null;
  clientVersion: string | null;
  serverVersion: string | null;
  arch: string | null;
  message: string | null;
  installUrl: string | null;
}

/** What a computer's agent reports about its system; records from before it did read as Linux. */
export interface HostPlatform {
  os?: 'linux' | 'macos';
  arch?: string | null;
  xcode?: { version?: string | null; build?: string | null; runtimes?: string[] } | null;
}

export interface CloudMachine extends HostPlatform {
  id: string;
  name: string;
  url: string;
  viewerUrl?: string | null;
  createdAt: string;
}

export interface MachineHealth {
  reachable: boolean;
  screen: [number, number] | null;
  message: string | null;
  platform: HostPlatform | null;
}

/** "macOS · arm64 · Xcode 27.2 · iOS 27.0", "macOS · no Xcode" or "Linux". */
export function describePlatform(platform: HostPlatform): string {
  if (platform.os !== 'macos') return platform.arch ? `Linux · ${platform.arch}` : 'Linux';
  const parts = ['macOS'];
  if (platform.arch) parts.push(platform.arch);
  if (!platform.xcode) return [...parts, 'no Xcode'].join(' · ');
  parts.push(platform.xcode.version ? `Xcode ${platform.xcode.version}` : 'Xcode');
  const runtimes = platform.xcode.runtimes ?? [];
  if (runtimes.length) parts.push(runtimes.slice(0, 2).join(', '));
  return parts.join(' · ');
}

export const DEFAULT_COMPUTER_SETTINGS: ComputerSettings = {
  cpus: 2,
  memoryMb: 4096,
  network: true,
  idleStopMinutes: 10,
};

export const dockerStatus = () => invokeNative<DockerStatus>('computer_docker_status');

export const listComputers = () => invokeNative<ComputerStatus[]>('computer_list');

/**
 * Who a computer serves: a bot, whose desktop and browser tools act there, or a
 * project, whose task agents run there.
 */
export interface ComputerOwner {
  kind: 'bot' | 'project';
  id: string;
  name: string;
}

export const ownerComputer = (owner: Pick<ComputerOwner, 'kind' | 'id'>) =>
  invokeNative<ComputerStatus | null>('computer_status', {
    ownerKind: owner.kind,
    ownerId: owner.id,
  });

export const configureOwnerComputer = (
  owner: ComputerOwner,
  provider: ComputerProvider | string,
  machineId: string | null,
  settings: ComputerSettings,
) =>
  invokeNative<ComputerStatus>('computer_configure', {
    ownerKind: owner.kind,
    ownerId: owner.id,
    ownerName: owner.name,
    provider,
    machineId,
    settings,
  });

/** One machine shape a provider offers, with its list price while running. */
interface ProviderSize {
  id: string;
  label: string;
  cpus: number;
  memoryGb: number;
  usdPerHour: number;
}

/** A compute provider the person brings their own account to, and its connection. */
export interface ComputeProvider {
  id: ComputerProvider | string;
  label: string;
  /** Sign in in the browser, paste a token, or use the GitHub CLI's sign-in. */
  connect: 'oauth' | 'token' | 'github-cli';
  connected: boolean;
  /** The account or organization connected. */
  account: string | null;
  /** What is missing or wrong, such as a missing permission. */
  detail: string | null;
  /** A terminal command that fixes `detail`. */
  command: string | null;
  /** How many computers use it. */
  computers: number;
  pitch: string;
  pricing: string;
  regions: string;
  sizes: ProviderSize[];
  defaultSize: string | null;
  token: {
    label: string;
    placeholder: string;
    help: string;
    url: string;
    urlLabel: string;
    /** Tokens for another service, refused as they are pasted. */
    refuse: { prefixes: string[]; message: string } | null;
  } | null;
  /** Whether this version can create computers there yet. */
  createsComputers: boolean;
  /** Each computer is made from a repository chosen for it. Absent from older builds. */
  repository?: boolean;
}

/** A repository a computer can be made from. */
export interface ProviderRepository {
  /** `owner/name`. */
  name: string;
  private: boolean;
  description: string | null;
  pushedAt: string | null;
}

/** The repositories a computer on this provider can be made from, most recently pushed first. */
export const computeProviderRepositories = (id: string) =>
  invokeNative<ProviderRepository[]>('computer_provider_repositories', { id });

/**
 * The settings a new computer would be saved with, such as the repository a project's
 * computer is made from, or the reason it would be refused.
 */
export const prepareOwnerComputer = (
  owner: Pick<ComputerOwner, 'kind' | 'id'>,
  provider: string,
  settings: ComputerSettings,
) =>
  invokeNative<ComputerSettings>('computer_prepare', {
    ownerKind: owner.kind,
    ownerId: owner.id,
    provider,
    settings,
  });

/** `owner/name` when the text could name a repository. */
export function repositoryName(text: string): string | null {
  const match = /^([A-Za-z0-9][A-Za-z0-9-]{0,38})\/([A-Za-z0-9._-]{1,100})$/.exec(text.trim());
  if (!match || match[2] === '.' || match[2] === '..') return null;
  return `${match[1]}/${match[2]}`;
}

/** This month's spend in US dollars, overall and by computer id. */
export interface ProviderUsage {
  totalUsd: number;
  /** `YYYY-MM-DD`, the first day the total covers. */
  periodStart: string;
  computers: Record<string, number>;
}

export const computeProviders = () => invokeNative<ComputeProvider[]>('computer_providers');

/** Asks the provider about the connection again, such as after `gh auth refresh`. */
export const checkComputeProvider = (id: string) =>
  invokeNative<ComputeProvider>('computer_provider_check', { id });

/** This month's spend, or null when the provider has no billing API. */
export const computeProviderUsage = (id: string) =>
  invokeNative<ProviderUsage | null>('computer_provider_usage', { id });

/** Why a pasted token cannot be this provider's, such as a Fly.io token for Sprites. */
export function refusedToken(provider: Pick<ComputeProvider, 'token'>, value: string) {
  const refuse = provider.token?.refuse;
  const token = value.trim();
  return refuse?.prefixes.some((prefix) => token.startsWith(prefix)) ? refuse.message : null;
}

/** Saves a token after the provider accepts it. */
export const connectComputeProviderToken = (id: string, token: string) =>
  invokeNative<ComputeProvider>('computer_provider_token', { id, token });

/** Prepares a browser sign-in and returns the page to open. */
export const beginComputeProviderSignIn = (id: string) =>
  invokeNative<string>('computer_provider_oauth_begin', { id });

/** Waits for the browser sign-in to return and saves it. */
export const completeComputeProviderSignIn = (id: string) =>
  invokeNative<ComputeProvider>('computer_provider_oauth_complete', { id });

export const cancelComputeProviderSignIn = (id: string) =>
  invokeNative<void>('computer_provider_oauth_cancel', { id });

/** Forgets the connection; refused while a computer uses the provider. */
export const disconnectComputeProvider = (id: string) =>
  invokeNative<ComputeProvider>('computer_provider_disconnect', { id });

const hourly = new Intl.NumberFormat('en-US', {
  style: 'currency',
  currency: 'USD',
  minimumFractionDigits: 2,
  maximumFractionDigits: 4,
});

/** "$0.0068/h" or "$0.18/h": enough digits to tell sizes apart. */
export const formatHourly = (usd: number) => `${hourly.format(usd)}/h`;

/** A month's spend, such as "$4.21". */
export const formatSpend = (usd: number) => `$${usd.toFixed(2)}`;

/** A sign-in agents use when they run on a computer. Values never reach the app. */
export interface AgentCredential {
  id: string;
  agent: 'claude' | 'codex' | string;
  label: string;
  saved: boolean;
}

export const agentCredentials = () => invokeNative<AgentCredential[]>('computer_agent_credentials');

/** Saves a sign-in, or removes it when `value` is null. */
export const setAgentCredential = (id: string, value: string | null) =>
  invokeNative<AgentCredential[]>('computer_set_agent_credential', { id, value });

/** Starts in the background; poll the status for its phase. */
export const startComputer = (id: string) => invokeNative<ComputerStatus>('computer_start', { id });

export const stopComputer = (id: string) => invokeNative<ComputerStatus>('computer_stop', { id });

export const deleteComputer = (id: string) => invokeNative<void>('computer_delete', { id });

/**
 * A viewer address for watching (`interactive` false) or taking over, starting
 * a stopped computer first. `lease` keeps the computer running while the viewer
 * is open; renew it with {@link holdComputerViewer}.
 */
export const computerViewer = (id: string, interactive: boolean, lease: string) =>
  invokeNative<string | null>('computer_viewer', { id, interactive, lease });

/** Renews (`open`) or releases an open viewer's hold on a computer. */
export const holdComputerViewer = (id: string, lease: string, open: boolean) =>
  invokeNative<void>('computer_viewer_lease', { id, lease, open });

export const setComputerIdleStop = (id: string, minutes: number) =>
  invokeNative<ComputerStatus>('computer_idle_timeout', { id, minutes });

export const computerPreferences = () => invokeNative<ComputerPreferences>('computer_preferences');

export const setComputerPreferences = (preferences: ComputerPreferences) =>
  invokeNative<ComputerPreferences>('computer_set_preferences', { preferences });

export const cloudMachines = () =>
  invokeNative<{ machines: CloudMachine[]; hostedAvailable: boolean; image: string }>(
    'computer_machines',
  );

export const addCloudMachine = (
  name: string,
  url: string,
  secret: string,
  viewerUrl: string | null,
) => invokeNative<CloudMachine>('computer_machine_add', { name, url, secret, viewerUrl });

export const testCloudMachine = (id: string) =>
  invokeNative<MachineHealth>('computer_machine_test', { id });

/** Writes this version's Mac setup script and returns its path. */
export const macSetupScript = () => invokeNative<string>('computer_mac_setup');

export const removeCloudMachine = (id: string) =>
  invokeNative<void>('computer_machine_remove', { id });

const PROVIDER_LABELS: Record<string, string> = {
  'local-docker': 'Local sandbox',
  'remote-machine': 'Cloud machine',
  agent37: 'Agent37',
  boat: 'Boat',
  'github-codespaces': 'GitHub Codespaces',
  'fly-sprites': 'Fly.io Sprites',
  'jackalope-hosted': 'Jackalope-hosted',
};

/** A provider's name for a saved id; a status's own `providerLabel` comes first when present. */
export const providerLabel = (provider: string) => PROVIDER_LABELS[provider] ?? 'Unknown machine';

/** The name of the provider a computer runs on. */
export const computerProviderLabel = (status: Pick<ComputerStatus, 'provider' | 'providerLabel'>) =>
  status.providerLabel ?? providerLabel(status.provider);

export function computerStateLabel(status: ComputerStatus): string {
  switch (status.state) {
    case 'running':
      return 'Running';
    case 'starting':
      return 'Starting';
    case 'stopped':
      return status.stoppedIdle ? 'Stopped (idle)' : 'Stopped';
    case 'not-created':
      return 'Not started yet';
    default:
      return 'Unavailable';
  }
}

/** Idle time and when it stops, such as "Idle 3 min · stops in 7 min", if known. */
export function computerUsage(status: ComputerStatus): string | null {
  const usage = status.usage?.trim();
  return usage ? usage.charAt(0).toUpperCase() + usage.slice(1) : null;
}

/** Where a project's swarm forks and planned attempts may run. */
export type SwarmHosts = 'device' | 'computers' | 'anywhere';

/** One execution host of a project's capacity pool. */
export interface PoolHost {
  id: string;
  name: string;
  device: boolean;
  /** The project's own computer. */
  pinned: boolean;
  running: number;
  limit: number;
  lastSeen: string | null;
  /** Why contact was lost, until the computer is reached again. */
  lost: string | null;
}

/** A computer the person can add to a project's pool. */
interface PoolChoice {
  id: string;
  name: string;
  provider: string;
  ownerKind: string;
  added: boolean;
}

export interface ProjectHosts {
  swarmHosts: SwarmHosts;
  /** Whether the person chose; otherwise the default applies. */
  chosen: boolean;
  hosts: PoolHost[];
  computers: PoolChoice[];
}

export const projectHosts = (projectId: string) =>
  invokeNative<ProjectHosts>('queue_hosts', { projectId });

export const setProjectHosts = (projectId: string, swarmHosts: SwarmHosts, computers: string[]) =>
  invokeNative<ProjectHosts>('queue_set_hosts', { projectId, swarmHosts, computers });

/** A host's load and health in a few words, such as "2 of 8 running" or "Lost contact". */
export function hostLoad(host: PoolHost): string {
  if (host.lost) return 'Lost contact';
  return `${host.running} of ${host.limit} running`;
}

/** The name an attempt's host goes by: this device, or the computer's name. */
export const runHostName = (run: {
  host?: { name: string } | null;
  remote?: { computerName: string } | null;
}) => run.host?.name ?? run.remote?.computerName ?? null;

/** The app's content policy embeds only viewers served on this device's loopback address. */
export const embeddableViewer = (url: string) => url.startsWith('http://127.0.0.1:');
