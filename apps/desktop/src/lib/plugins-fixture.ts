import {
  countsOf,
  type PluginDetail,
  type PluginInventory,
  type PluginsOverview,
} from './plugins.ts';

// Sample data for the browser preview, which has no native side to read real
// marketplaces. The app never loads this module inside the desktop shell.

const inventory = (
  name: string,
  description: string,
  parts: Partial<PluginInventory>,
): PluginInventory => ({
  name,
  displayName: null,
  version: '1.0.0',
  description,
  author: 'Jackalope',
  homepage: null,
  license: 'MIT',
  skills: [],
  commands: [],
  agents: [],
  hooks: [],
  mcpServers: [],
  alsoRuns: [],
  scripts: [],
  other: [],
  files: 4,
  bytes: 6_200,
  hash: `${name}-sample`,
  problems: [],
  hasManifest: true,
  ...parts,
});

const INVENTORIES: Record<string, PluginInventory> = {
  'review-checklist@jackalope': inventory(
    'review-checklist',
    'A review pass that checks a change against its request, tests and risk before it is called done.',
    {
      skills: [
        { name: 'review-checklist', description: 'Use before calling a change ready for review.' },
        { name: 'risk-notes', description: 'Use to list what a change could break.' },
      ],
    },
  ),
  'browser-verify@jackalope': inventory(
    'browser-verify',
    'Checks a web change in the browser: open the page, exercise the change and capture what it looks like.',
    {
      skills: [
        { name: 'verify-in-browser', description: 'Use after changing anything a person sees.' },
      ],
    },
  ),
  'release-notes@jackalope': inventory(
    'release-notes',
    'Writes release notes from merged work, grouped for the people who read them.',
    {
      skills: [{ name: 'release-notes', description: 'Use when preparing a release.' }],
      commands: [{ name: 'release-notes', description: 'Draft notes since the last tag.' }],
    },
  ),
  'format-on-save@acme-tools': inventory(
    'format-on-save',
    'Formats files an agent edits and keeps a docs server at hand.',
    {
      author: 'Acme',
      version: '2.3.1',
      skills: [{ name: 'house-style', description: 'Use when writing code in Acme repositories.' }],
      agents: [{ name: 'style-reviewer', description: 'Reviews a diff for house style.' }],
      hooks: [
        {
          event: 'PostToolUse',
          matcher: 'Edit|Write',
          kind: 'command',
          // biome-ignore lint/suspicious/noTemplateCurlyInString: Claude Code's own placeholder, shown as written.
          command: 'node ${CLAUDE_PLUGIN_ROOT}/scripts/format.mjs',
        },
      ],
      mcpServers: [
        {
          name: 'acme-docs',
          transport: 'stdio',
          command: 'npx',
          args: ['-y', '@acme/docs-mcp@2.3.1'],
          env: {},
          url: null,
        },
      ],
      scripts: [{ path: 'scripts/format.mjs', digest: '9f2c41aa07b3' }],
      files: 9,
      bytes: 18_400,
    },
  ),
};

const RUNS: Record<string, string[]> = {
  'format-on-save@acme-tools': [
    // biome-ignore lint/suspicious/noTemplateCurlyInString: Claude Code's own placeholder, shown as written.
    'Hook on PostToolUse for Edit|Write (command): node ${CLAUDE_PLUGIN_ROOT}/scripts/format.mjs',
    'MCP server acme-docs (stdio): npx -y @acme/docs-mcp@2.3.1',
    'Script scripts/format.mjs [9f2c41aa07b3]',
  ],
};

const listing = (
  id: string,
  category: string,
  keywords: string[],
  installed: string[] = [],
): PluginsOverview['plugins'][number] => {
  const [name, marketplace] = id.split('@');
  const item = INVENTORIES[id];
  return {
    id,
    name,
    marketplace,
    description: item.description,
    author: item.author,
    category,
    keywords,
    version: item.version,
    origin: `${name} in the marketplace`,
    pinned: true,
    unavailable: null,
    counts: countsOf(item),
    installed,
  };
};

export const SAMPLE_PLUGINS: PluginsOverview = {
  marketplaces: [
    {
      name: 'jackalope',
      source: 'github.com/Jackalope-Dev/jackalope (plugins)',
      owner: 'Jackalope',
      description: 'Plugins the Jackalope team maintains.',
      commit: '4c1d9e07a2b65f3c8d10e9a4b7c2f6d81e350a9c',
      fetchedAt: new Date(Date.now() - 3 * 3_600_000).toISOString(),
      error: null,
      plugins: 3,
      skipped: 0,
      own: true,
    },
    {
      name: 'acme-tools',
      source: 'github.com/acme/agent-tools',
      owner: 'Acme',
      description: 'Shared tools for Acme repositories.',
      commit: 'b81f0c2d6e4a97315fc02d8be6a1947c03d5e2f6',
      fetchedAt: new Date(Date.now() - 26 * 3_600_000).toISOString(),
      error: null,
      plugins: 2,
      skipped: 0,
      own: false,
    },
  ],
  plugins: [
    listing(
      'review-checklist@jackalope',
      'Quality',
      ['review', 'checklist'],
      ['review-checklist@jackalope'],
    ),
    listing('browser-verify@jackalope', 'Quality', ['browser', 'screenshots']),
    listing('release-notes@jackalope', 'Writing', ['release', 'changelog']),
    listing(
      'format-on-save@acme-tools',
      'Formatting',
      ['format', 'lint'],
      ['format-on-save@acme-tools'],
    ),
    {
      id: 'ticket-sync@acme-tools',
      name: 'ticket-sync',
      marketplace: 'acme-tools',
      description: 'Keeps tickets in step with the branch an agent is working on.',
      author: 'Acme',
      category: 'Planning',
      keywords: ['tickets'],
      version: null,
      origin: 'github.com/acme/ticket-sync at main',
      pinned: false,
      unavailable: null,
      counts: null,
      installed: [],
    },
  ],
  installs: [
    {
      id: 'review-checklist@jackalope',
      plugin: 'review-checklist',
      marketplace: 'jackalope',
      scope: { kind: 'user' },
      project: null,
      enabled: true,
      version: '1.0.0',
      origin: 'github.com/Jackalope-Dev/jackalope (plugins) · review-checklist',
      commit: '4c1d9e07a2b65f3c8d10e9a4b7c2f6d81e350a9c',
      installedAt: new Date(Date.now() - 5 * 86_400_000).toISOString(),
      missing: false,
      listed: true,
      updateAvailable: false,
      inventory: INVENTORIES['review-checklist@jackalope'],
      notes: [],
    },
    {
      id: 'format-on-save@acme-tools',
      plugin: 'format-on-save',
      marketplace: 'acme-tools',
      scope: { kind: 'user' },
      project: null,
      enabled: true,
      version: '2.3.0',
      origin: 'github.com/acme/agent-tools · plugins/format-on-save',
      commit: '77a0d1c95be2436f8a1c0e5d92b3f4a6c8e7d015',
      installedAt: new Date(Date.now() - 19 * 86_400_000).toISOString(),
      missing: false,
      listed: true,
      updateAvailable: true,
      inventory: INVENTORIES['format-on-save@acme-tools'],
      notes: [],
    },
  ],
  claudeMarketplaces: [
    {
      name: 'claude-plugins-official',
      source: 'github.com/anthropics/claude-plugins-official',
      add: { source: 'anthropics/claude-plugins-official' },
      added: false,
    },
  ],
  support: [
    {
      agent: 'claude',
      name: 'Claude Code',
      skills: 'native',
      commands: 'native',
      agents: 'native',
      hooks: 'native',
      mcpServers: 'native',
    },
    {
      agent: 'codex',
      name: 'Codex',
      skills: 'jackalope',
      commands: 'no',
      agents: 'no',
      hooks: 'no',
      mcpServers: 'jackalope',
    },
    {
      agent: 'opencode',
      name: 'OpenCode',
      skills: 'jackalope',
      commands: 'no',
      agents: 'no',
      hooks: 'no',
      mcpServers: 'jackalope',
    },
  ],
};

export function sampleDetail(marketplace: string, plugin: string): PluginDetail {
  const id = `${plugin}@${marketplace}`;
  const item = INVENTORIES[id];
  if (!item) throw new Error('The preview has no files for this plugin.');
  const source = SAMPLE_PLUGINS.marketplaces.find((entry) => entry.name === marketplace);
  const install = SAMPLE_PLUGINS.installs.find((entry) => entry.id === id);
  return {
    plugin,
    marketplace,
    marketplaceSource: source?.source ?? marketplace,
    origin: `${source?.source ?? marketplace} · ${plugin}`,
    commit: source?.commit ?? null,
    pinned: true,
    inventory: item,
    runs: RUNS[id] ?? [],
    installed: install
      ? [
          {
            id,
            scope: install.scope,
            same: !install.updateAvailable,
            change: install.updateAvailable
              ? {
                  added: ['MCP server acme-docs (stdio): npx -y @acme/docs-mcp@2.3.1'],
                  removed: ['MCP server acme-docs (stdio): npx -y @acme/docs-mcp@2.3.0'],
                }
              : { added: [], removed: [] },
          },
        ]
      : [],
  };
}
