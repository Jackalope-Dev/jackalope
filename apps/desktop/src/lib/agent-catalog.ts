import catalog from './agents.json' with { type: 'json' };

/**
 * The agent catalog the native side reads too (`src-tauri/src/commands/agents.rs`). Lookups
 * that also cover custom agents take them as an argument; `stores/agentConfigStore.ts` names
 * agents with the saved custom agents.
 */
export type BuiltinAgentId = keyof typeof catalog;
type CatalogEntry = (typeof catalog)[BuiltinAgentId];
type CustomAgents = readonly { id: string; adapter?: string }[];

export interface AgentMetadata {
  id: BuiltinAgentId;
  name: string;
  vendor: string;
  description: string;
  installCommand: string;
  installUrl: string;
  defaultBinary: string;
  loginCommand: string;
}

const entries = Object.entries(catalog) as [BuiltinAgentId, CatalogEntry][];
const idsWhere = (test: (agent: CatalogEntry) => boolean) =>
  entries.filter(([, agent]) => test(agent)).map(([id]) => id);

/** Every catalog agent in display order. */
export const builtinAgents: readonly AgentMetadata[] = entries.map(([id, agent]) => ({
  id,
  name: agent.name,
  vendor: agent.vendor,
  description: agent.description,
  installCommand: agent.npmPackage ? `npm install -g ${agent.npmPackage}` : '',
  installUrl: agent.installUrl,
  defaultBinary: agent.binary ?? '',
  loginCommand: agent.binary ? [agent.binary, ...agent.loginArgs].join(' ') : '',
}));

export function getAgentMetadata(id: string): AgentMetadata | undefined {
  return builtinAgents.find((agent) => agent.id === id);
}

/** The catalog entry for a catalog agent or adapter id. */
export function catalogEntry(adapter: string): CatalogEntry | undefined {
  return catalog[adapter as BuiltinAgentId];
}

/** The model family an agent runs by default, or null for multi-provider agents. */
export function agentFamily(id: string): string | null {
  return catalogEntry(id)?.family ?? null;
}

/** The adapter an agent runs on: a custom agent's adapter, or the agent itself. */
export function agentAdapter(agent: string, customAgents: CustomAgents) {
  return customAgents.find((a) => a.id === agent)?.adapter ?? agent;
}

/** Agents that can route work, answer helper requests and keep separate profiles. */
export const ORCHESTRATING_AGENTS: readonly string[] = idsWhere((agent) => agent.orchestrates);

/** Agents that can sign in to an HTTP connection interactively. */
export const MCP_SIGN_IN_AGENTS: readonly string[] = idsWhere((agent) => agent.mcpSignIn);

/** Agents that keep their own MCP configuration file. */
export const MCP_CONFIG_AGENTS: readonly BuiltinAgentId[] = idsWhere(
  (agent) => agent.mcpConfig !== null,
);

/** Whether an agent on `agent`'s adapter can route work and answer helper requests. */
export function canOrchestrate(agent: string, customAgents: CustomAgents) {
  return catalogEntry(agentAdapter(agent, customAgents))?.orchestrates ?? false;
}

/** Whether Jackalope runs tasks on `agent`'s adapter (its own executable, out of development). */
export function runsTasks(agent: string, customAgents: CustomAgents) {
  const spec = catalogEntry(agentAdapter(agent, customAgents));
  return !!spec?.binary && !spec.tasksInDevelopment;
}

/** Catalog display names as prose: "A, B or C". */
export function agentNames(ids: readonly string[], last = 'or') {
  const names = ids.map((id) => getAgentMetadata(id)?.name ?? id);
  return names.length > 1
    ? `${names.slice(0, -1).join(', ')} ${last} ${names.at(-1)}`
    : names.join('');
}

/** Why `adapter` cannot use a connection over `transport`, or null when it can. */
export function connectionSupport(adapter: string, transport: string, discovery: boolean) {
  const support = catalogEntry(adapter);
  if (!support) return 'Choose a supported agent adapter.';
  if (discovery && support.discovery && transport !== 'sse') return null;
  if (!discovery && (support.direct as string[]).includes(transport)) return null;
  return transport === 'sse'
    ? 'Choose an agent that supports legacy SSE, or use a Streamable HTTP connection with on-demand tools.'
    : 'Enable on-demand tools for this connection to use it with this agent.';
}

/**
 * Catalog agents that cannot use this connection. A null `agents` list is every
 * built-in agent, which is what All agents saves. Legacy SSE is always judged
 * as a direct connection: on-demand tools do not carry it.
 */
export function unsupportedConnectionAgents(
  agents: readonly string[] | null,
  transport: string,
  discovery: boolean,
) {
  const onDemand = transport !== 'sse' && discovery;
  return (agents ?? builtinAgents.map((agent) => agent.id)).filter((agent) =>
    connectionSupport(agent, transport, onDemand),
  );
}

/** Whether a side question can fork `agent`'s saved session read-only (`tasks/side_chat.rs`). */
export function answersSideQuestions(agent: string, customAgents: CustomAgents) {
  return catalogEntry(agentAdapter(agent, customAgents))?.sideQuestions ?? false;
}

type AgentFeature = keyof CatalogEntry['features'];

/** Each catalog feature in plain words, in the order `docs/AGENT-SUPPORT.md` lists them. */
const FEATURE_LABELS: Record<AgentFeature, string> = {
  launch: 'Start work with live activity',
  resume: 'Continue the saved conversation',
  warmSessions: 'Fast follow-ups from a warm process',
  modelChoice: 'Model choice',
  effort: 'Reasoning effort',
  images: 'Pasted images',
  questions: 'Questions to you',
  permissionPrompts: 'Permission prompts',
  bridgeTools: 'Jackalope tools (coordination, browser, desktop, devices)',
  connections: 'Your tool connections',
  skills: 'Skills',
  plugins: 'Plugins',
  instructions: 'Project instructions and context',
  usage: 'Usage',
  contextWindow: 'Context window',
  rewind: 'Edit from an earlier turn',
  planMode: 'Plan without edits',
  sideQuestions: 'Side questions',
  historyImport: 'Conversations started outside Jackalope',
  signInCheck: 'Sign-in checked before work starts',
  install: 'Install from the app',
};

export interface AgentCapability {
  id: string;
  label: string;
  /** What is missing, for a level that is not full. */
  note: string;
}

/** What an agent gets in Jackalope, from the catalog's `features` and `featureNotes`. */
export function agentCapabilities(adapter: string) {
  const spec = catalogEntry(adapter);
  if (!spec) return null;
  const notes: Partial<Record<AgentFeature, string>> = spec.featureNotes;
  const groups: Record<'full' | 'partial' | 'none', AgentCapability[]> = {
    full: [],
    partial: [],
    none: [],
  };
  for (const id of Object.keys(FEATURE_LABELS) as AgentFeature[]) {
    const level = spec.features[id] as keyof typeof groups;
    groups[level]?.push({ id, label: FEATURE_LABELS[id], note: notes[id] ?? '' });
  }
  return groups;
}

/** The exact command that updates an agent's CLI, or null when the catalog has none. */
export function agentUpdateCommand(adapter: string): string | null {
  return catalogEntry(adapter)?.updateCommand ?? null;
}

/** What is missing from plugin delivery for an agent, or '' when it loads whole plugins. */
export function pluginSupportNote(adapter: string): string {
  const notes: Partial<Record<AgentFeature, string>> = catalogEntry(adapter)?.featureNotes ?? {};
  return notes.plugins ?? '';
}
