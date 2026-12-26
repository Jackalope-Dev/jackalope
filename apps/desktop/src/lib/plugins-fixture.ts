import {
  catalogPluginSupport,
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
    'A review pass that checks a change against its request, its tests and its risk before it is called done.',
    {
      version: '1.1.0',
      skills: [
        {
          name: 'review-checklist',
          description:
            'Use before calling a change finished or ready for review, to check the actual diff against the request, its tests and what it could break.',
        },
      ],
      files: 2,
      bytes: 2463,
    },
  ),
  'pr-ready@jackalope': inventory(
    'pr-ready',
    'Gets a branch ready to merge: checks run, the diff read, a clear commit message and a pull request description a reviewer can act on.',
    {
      skills: [
        {
          name: 'pr-ready',
          description:
            "Use when a branch is about to be pushed, opened as a pull request or merged, to run the project's checks, read the whole diff, and write the…",
        },
      ],
      commands: [
        {
          name: 'pr-ready',
          description:
            'Check this branch and draft its commit message and pull request description.',
        },
      ],
      files: 3,
      bytes: 3973,
    },
  ),
  'bug-hunt@jackalope': inventory(
    'bug-hunt',
    'A debugging discipline: reproduce the bug, isolate its cause, fix that cause and leave a test that fails without the fix.',
    {
      skills: [
        {
          name: 'bug-hunt',
          description:
            'Use when something is broken, failing, flaky or behaving unexpectedly (a bug report, a stack trace, a failing test, "it worked yesterday"), to…',
        },
      ],
      files: 2,
      bytes: 3363,
    },
  ),
  'test-writer@jackalope': inventory(
    'test-writer',
    "Writes focused tests in the project's own framework and style, and proves each one can fail.",
    {
      skills: [
        {
          name: 'test-writer',
          description:
            'Use when asked to write, add or improve tests, when a change adds or alters behavior that no test covers, or when a bug fix needs a regression…',
        },
      ],
      files: 2,
      bytes: 3612,
    },
  ),
  'browser-verify@jackalope': inventory(
    'browser-verify',
    'Checks a web change in the browser: open the page, exercise the change and capture what it looks like.',
    {
      version: '1.1.0',
      skills: [
        {
          name: 'verify-in-browser',
          description:
            'Use after changing anything a person sees in a web page (markup, styles, a component, a route, a form), and before calling that change done, to…',
        },
      ],
      files: 2,
      bytes: 3920,
    },
  ),
  'desktop-verify@jackalope': inventory(
    'desktop-verify',
    'Checks a change to a native app in its real window with desktop control: ask for the window, act on it, confirm the result and capture it.',
    {
      skills: [
        {
          name: 'verify-on-desktop',
          description:
            'Use after changing a native desktop app (a window, a dialog, a menu, an installer, a tray item), or when a result can only be seen in an app…',
        },
      ],
      files: 2,
      bytes: 4184,
    },
  ),
  'security-review@jackalope': inventory(
    'security-review',
    'Reviews a diff for injection, leaked secrets, missing authorization, unsafe deserialization and other ways untrusted input reaches something that matters.',
    {
      skills: [
        {
          name: 'security-review',
          description:
            'Use when asked for a security review, or before merging a change that handles untrusted input, authentication, authorization, secrets, file paths…',
        },
      ],
      commands: [
        {
          name: 'security-review',
          description:
            "Review this branch's changes for security problems and report findings with evidence.",
        },
      ],
      files: 3,
      bytes: 5226,
    },
  ),
  'dependency-update@jackalope': inventory(
    'dependency-update',
    "Upgrades dependencies safely: one at a time, with the changelog read, the lockfile kept in step and the project's checks run.",
    {
      skills: [
        {
          name: 'dependency-update',
          description:
            'Use when asked to update, upgrade or bump a dependency, apply a security advisory, or bring packages up to date, to upgrade one step at a time…',
        },
      ],
      files: 2,
      bytes: 4140,
    },
  ),
  'docs-sync@jackalope': inventory(
    'docs-sync',
    'Keeps documentation true after a code change: finds every place that describes what changed and updates it in the same change.',
    {
      skills: [
        {
          name: 'docs-sync',
          description:
            'Use when a code change alters behavior, a command, a flag, a setting, an API, a file path or a name that documentation mentions, or when asked to…',
        },
      ],
      files: 2,
      bytes: 3460,
    },
  ),
  'release-notes@jackalope': inventory(
    'release-notes',
    'Writes release notes from merged work, grouped for the people who read them.',
    {
      skills: [
        {
          name: 'release-notes',
          description:
            'Use when preparing a release, to write notes from the merged work for the people who use the product.',
        },
      ],
      commands: [
        {
          name: 'release-notes',
          description: 'Draft release notes for the work merged since the last tag.',
        },
      ],
      files: 3,
      bytes: 1641,
    },
  ),
  'onboarding-map@jackalope': inventory(
    'onboarding-map',
    'Maps an unfamiliar repository: what it is, how to run and check it, where things live and where to start reading.',
    {
      skills: [
        {
          name: 'onboarding-map',
          description:
            'Use when starting in an unfamiliar repository, or when asked how a codebase is organized, where something lives or where to start, to produce a…',
        },
      ],
      commands: [
        {
          name: 'map',
          description: 'Map this repository, or one area of it, for someone new to the code.',
        },
      ],
      files: 3,
      bytes: 4130,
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
      description: 'Plugins the Jackalope team maintains and reviews.',
      commit: '4c1d9e07a2b65f3c8d10e9a4b7c2f6d81e350a9c',
      fetchedAt: new Date(Date.now() - 3 * 3_600_000).toISOString(),
      error: null,
      plugins: 11,
      skipped: 0,
      own: true,
      local: false,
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
      local: false,
    },
  ],
  plugins: [
    listing(
      'review-checklist@jackalope',
      'Quality',
      ['review', 'checklist', 'quality'],
      ['review-checklist@jackalope'],
    ),
    listing('pr-ready@jackalope', 'Quality', ['pull-request', 'review', 'git']),
    listing('bug-hunt@jackalope', 'Debugging', ['debugging', 'bugs', 'tests']),
    listing('test-writer@jackalope', 'Testing', ['tests', 'testing', 'quality']),
    listing('browser-verify@jackalope', 'Verification', [
      'browser',
      'screenshots',
      'accessibility',
    ]),
    listing('desktop-verify@jackalope', 'Verification', ['desktop', 'native', 'screenshots']),
    listing('security-review@jackalope', 'Security', ['security', 'review', 'audit']),
    listing('dependency-update@jackalope', 'Maintenance', [
      'dependencies',
      'upgrades',
      'maintenance',
    ]),
    listing('docs-sync@jackalope', 'Writing', ['documentation', 'docs', 'maintenance']),
    listing('release-notes@jackalope', 'Writing', ['release', 'changelog', 'notes']),
    listing('onboarding-map@jackalope', 'Exploration', [
      'onboarding',
      'architecture',
      'exploration',
    ]),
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
      version: '1.1.0',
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
  // The same catalog record the native side reads.
  support: catalogPluginSupport(),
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
