import { builtinAgents, catalogEntry } from './agent-catalog.ts';
import { invokeNative } from './native/transport.ts';

export type PluginScope = { kind: 'user' } | { kind: 'project'; projectId: string };

/** How one part of a plugin reaches an agent. */
type Delivery = 'native' | 'jackalope' | 'no';

export interface PluginCounts {
  skills: number;
  commands: number;
  agents: number;
  hooks: number;
  mcpServers: number;
}

export interface PluginMarketplace {
  name: string;
  source: string;
  owner: string | null;
  description: string | null;
  commit: string | null;
  fetchedAt: string | null;
  error: string | null;
  plugins: number;
  skipped: number;
  /** Jackalope's own directory. */
  own: boolean;
  /** A folder on this computer, read in place; `source` is its path. */
  local: boolean;
}

export interface PluginListing {
  /** `<plugin>@<marketplace>`. */
  id: string;
  name: string;
  marketplace: string;
  description: string;
  author: string | null;
  category: string | null;
  keywords: string[];
  version: string | null;
  origin: string;
  pinned: boolean;
  unavailable: string | null;
  /** Known once the plugin's files are on this computer. */
  counts: PluginCounts | null;
  installed: string[];
}

interface Named {
  name: string;
  description: string;
}

export interface PluginInventory {
  name: string;
  displayName: string | null;
  version: string | null;
  description: string;
  author: string | null;
  homepage: string | null;
  license: string | null;
  skills: Named[];
  commands: Named[];
  agents: Named[];
  hooks: { event: string; matcher: string | null; kind: string; command: string }[];
  mcpServers: {
    name: string;
    transport: string;
    command: string | null;
    args: string[];
    env: Record<string, string>;
    url: string | null;
  }[];
  alsoRuns: { kind: string; name: string; command: string }[];
  scripts: { path: string; digest: string }[];
  other: string[];
  files: number;
  bytes: number;
  hash: string;
  problems: string[];
  hasManifest: boolean;
}

export interface PluginInstall {
  id: string;
  plugin: string;
  marketplace: string;
  scope: PluginScope;
  project: string | null;
  enabled: boolean;
  version: string | null;
  origin: string;
  commit: string | null;
  installedAt: string;
  missing: boolean;
  listed: boolean;
  updateAvailable: boolean;
  inventory: PluginInventory | null;
  notes: string[];
}

export interface MarketplaceRequest {
  source: string;
  reference?: string | null;
  path?: string | null;
}

interface ClaudeMarketplace {
  name: string;
  source: string;
  add: MarketplaceRequest;
  added: boolean;
}

export interface AgentSupport {
  agent: string;
  name: string;
  skills: Delivery;
  commands: Delivery;
  agents: Delivery;
  hooks: Delivery;
  mcpServers: Delivery;
}

export interface PluginsOverview {
  marketplaces: PluginMarketplace[];
  plugins: PluginListing[];
  installs: PluginInstall[];
  claudeMarketplaces: ClaudeMarketplace[];
  support: AgentSupport[];
}

export interface PluginDetail {
  plugin: string;
  marketplace: string;
  marketplaceSource: string;
  origin: string;
  commit: string | null;
  pinned: boolean;
  inventory: PluginInventory;
  /** One line for each thing the plugin can run; what the person approves. */
  runs: string[];
  installed: {
    id: string;
    scope: PluginScope;
    same: boolean;
    change: { added: string[]; removed: string[] };
  }[];
}

export const EMPTY_PLUGINS: PluginsOverview = {
  marketplaces: [],
  plugins: [],
  installs: [],
  claudeMarketplaces: [],
  support: [],
};

export const pluginsOverview = () => invokeNative<PluginsOverview>('plugins_overview');

export const addMarketplace = (request: MarketplaceRequest) =>
  invokeNative<PluginsOverview>('plugins_marketplace_add', { request });

export const refreshMarketplaces = (name?: string) =>
  invokeNative<PluginsOverview>('plugins_marketplace_refresh', { name: name ?? null });

export const removeMarketplace = (name: string) =>
  invokeNative<PluginsOverview>('plugins_marketplace_remove', { name });

export const inspectPlugin = (marketplace: string, plugin: string) =>
  invokeNative<PluginDetail>('plugins_inspect', { marketplace, plugin });

export const installPlugin = (
  marketplace: string,
  plugin: string,
  scope: PluginScope,
  hash: string,
) => invokeNative<PluginsOverview>('plugins_install', { marketplace, plugin, scope, hash });

export const uninstallPlugin = (id: string) =>
  invokeNative<PluginsOverview>('plugins_uninstall', { id });

export const setPluginEnabled = (id: string, enabled: boolean) =>
  invokeNative<PluginsOverview>('plugins_set_enabled', { id, enabled });

const PARTS = [
  ['skills', 'skill'],
  ['commands', 'command'],
  ['agents', 'agent'],
  ['hooks', 'hook'],
  ['mcpServers', 'MCP server'],
] as const;

export function countsOf(inventory: PluginInventory): PluginCounts {
  return {
    skills: inventory.skills.length,
    commands: inventory.commands.length,
    agents: inventory.agents.length,
    hooks: inventory.hooks.length,
    mcpServers: inventory.mcpServers.length,
  };
}

/** "2 skills · 1 hook", leaving out what the plugin does not have. */
export function countsLine(counts: PluginCounts): string {
  const parts = PARTS.filter(([key]) => counts[key] > 0).map(
    ([key, noun]) => `${counts[key]} ${noun}${counts[key] === 1 ? '' : 's'}`,
  );
  return parts.length ? parts.join(' · ') : 'Nothing an agent loads';
}

export function matchesPlugin(plugin: PluginListing, query: string): boolean {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  const text = [
    plugin.name,
    plugin.description,
    plugin.author,
    plugin.category,
    plugin.marketplace,
    ...plugin.keywords,
  ]
    .join(' ')
    .toLowerCase();
  return words.every((word) => text.includes(word));
}

/** Which agents get a part of a plugin: "Claude Code" or "Claude Code, Codex". */
export function reaches(support: AgentSupport[], part: keyof PluginCounts): string {
  const names = support.filter((agent) => agent[part] !== 'no').map((agent) => agent.name);
  return names.length ? names.join(', ') : 'No agent';
}

/**
 * Which parts of a plugin reach each catalog agent, from the same catalog record the
 * native side reads (`plugins/projection.rs`): Claude Code loads a whole plugin, agents
 * with `sharedSkills` get skills, and agents that take direct connections get MCP servers.
 */
export function catalogPluginSupport(): AgentSupport[] {
  return builtinAgents.map(({ id, name }) => {
    const spec = catalogEntry(id);
    const native = id === 'claude';
    const rest: Delivery = native ? 'native' : 'no';
    return {
      agent: id,
      name,
      skills: native ? 'native' : spec?.sharedSkills ? 'jackalope' : 'no',
      commands: rest,
      agents: rest,
      hooks: rest,
      mcpServers: native ? 'native' : spec?.direct.length ? 'jackalope' : 'no',
    };
  });
}

/** Whether the text names a folder on this computer and not a repository or link. */
export function isLocalFolder(source: string): boolean {
  const text = source.trim();
  return text.startsWith('/') || text.startsWith('~/') || /^[A-Za-z]:[\\/]/.test(text);
}

const PART_NAMES: Record<keyof PluginCounts, string> = {
  skills: 'skills',
  commands: 'commands',
  agents: 'agents',
  hooks: 'hooks',
  mcpServers: 'MCP servers',
};

/**
 * Which agents receive which parts of one plugin, in a line grouped by what they get:
 * "Everything: Claude Code, Codex · Skills only: Grok · Not used by Antigravity".
 */
export function deliveryLine(counts: PluginCounts, support: AgentSupport[]): string {
  const present = PARTS.map(([key]) => key).filter((key) => counts[key] > 0);
  if (!present.length || !support.length) return '';
  const groups = new Map<string, string[]>();
  for (const agent of support) {
    const got = present.filter((key) => agent[key] !== 'no');
    const names = got.map((key) => PART_NAMES[key]);
    const last = names.pop();
    const label = !got.length
      ? 'Not used by'
      : got.length === present.length
        ? 'Everything:'
        : `${names.length ? `${names.join(', ')} and ${last}` : last} only:`;
    groups.set(label, [...(groups.get(label) ?? []), agent.name]);
  }
  const unused = groups.get('Not used by');
  groups.delete('Not used by');
  const lines = [...groups]
    .sort(([left], [right]) => Number(right === 'Everything:') - Number(left === 'Everything:'))
    .map(([label, agents]) => `${label[0].toUpperCase()}${label.slice(1)} ${agents.join(', ')}`);
  if (unused) lines.push(`Not used by ${unused.join(', ')}`);
  return lines.join(' · ');
}

export const scopeLabel = (scope: PluginScope, project?: string | null) =>
  scope.kind === 'user' ? 'All projects' : (project ?? 'One project');
