import { describeError } from '@jackalope/contracts/errors';
import {
  Badge,
  Button,
  ConfirmDialog,
  EmptyState,
  InlineNotice,
  LoadingState,
  SearchField,
  SegmentedControl,
  SegmentedNav,
  SettingGroup,
  SettingRow,
} from '@jackalope/ui';
import { Package, Plus, RefreshCw, Search, Store } from 'lucide-react';
import type { ReactNode } from 'react';
import { useEffect, useMemo, useState } from 'react';
import { pluginSupportNote } from '../../lib/agent-catalog';
import {
  type AgentSupport,
  matchesPlugin,
  type PluginInstall,
  type PluginMarketplace,
} from '../../lib/plugins';
import { usePluginStore } from '../../stores/pluginStore';
import { WorkspaceHeading } from '../ui/WorkspaceHeading';
import { WorkspacePage } from '../ui/WorkspacePage';
import { WorkspaceToolbar } from '../ui/WorkspaceToolbar';
import { AddMarketplaceDialog } from './AddMarketplaceDialog';
import { InstallCard, ListingCard } from './PluginCards';
import { PluginDetailDialog, type PluginTarget } from './PluginDetailDialog';
import './plugins.css';

function fetched(marketplace: PluginMarketplace) {
  if (!marketplace.fetchedAt) return 'Not read yet';
  const hours = Math.round((Date.now() - Date.parse(marketplace.fetchedAt)) / 3_600_000);
  if (!Number.isFinite(hours)) return '';
  if (hours < 1) return 'Read just now';
  if (hours < 24) return `Read ${hours} h ago`;
  return `Read ${new Date(marketplace.fetchedAt).toLocaleDateString(undefined, { dateStyle: 'medium' })}`;
}

/** What each agent gets from a plugin, in the words of the agent catalog's capability record. */
function SupportList({ support }: { support: AgentSupport[] }) {
  return (
    <SettingGroup
      title="What each agent gets"
      description="Install a plugin once; each agent receives the parts it can load."
    >
      {support.map((agent) => (
        <SettingRow
          key={agent.agent}
          title={agent.name}
          description={
            pluginSupportNote(agent.agent) ||
            'The whole plugin: skills, commands, agents, hooks and MCP servers.'
          }
        />
      ))}
    </SettingGroup>
  );
}

/**
 * Plugins installed here, the plugins added marketplaces list, and the
 * marketplaces themselves. Plugins and marketplaces use Claude Code's formats.
 */
export function PluginsPage({ subnav }: { subnav?: ReactNode }) {
  const {
    view,
    setView,
    overview,
    loaded,
    busy,
    error,
    sample,
    refresh,
    add,
    removeMarketplace,
    uninstall,
    setEnabled,
    clearError,
  } = usePluginStore();
  const [query, setQuery] = useState('');
  const [source, setSource] = useState('all');
  const [target, setTarget] = useState<PluginTarget | null>(null);
  const [adding, setAdding] = useState(false);
  const [removing, setRemoving] = useState<PluginMarketplace | null>(null);
  const [uninstalling, setUninstalling] = useState<PluginInstall | null>(null);

  useEffect(() => {
    void usePluginStore.getState().load();
  }, []);

  const outdated = useMemo(
    () => new Set(overview.installs.filter((item) => item.updateAvailable).map((item) => item.id)),
    [overview.installs],
  );
  const filter = overview.marketplaces.some((item) => item.name === source) ? source : 'all';
  const shown = useMemo(
    () =>
      overview.plugins.filter(
        (plugin) =>
          (filter === 'all' || plugin.marketplace === filter) && matchesPlugin(plugin, query),
      ),
    [overview.plugins, filter, query],
  );
  const importable = overview.claudeMarketplaces.filter((item) => !item.added);
  const unread = overview.marketplaces.every((item) => !item.fetchedAt);
  const open = (marketplace: string, plugin: string) => setTarget({ marketplace, plugin });

  return (
    <WorkspacePage className="plugins-page">
      <WorkspaceHeading
        title="Plugins"
        description="Skills, commands, agents, hooks and MCP servers packaged together. Install one once and each agent gets the parts it supports."
        action={
          <div className="workspace-actions">
            <Button
              variant="outline"
              disabled={sample || busy !== null}
              loading={busy === 'refresh'}
              loadingLabel="Refreshing…"
              onClick={() => void refresh()}
            >
              <RefreshCw size={16} aria-hidden="true" />
              Refresh
            </Button>
            <Button disabled={sample} onClick={() => setAdding(true)}>
              <Plus size={16} aria-hidden="true" />
              Add marketplace
            </Button>
          </div>
        }
      />
      {subnav}
      {sample && (
        <InlineNotice tone="info" className="plugins-notice">
          This preview shows sample plugins. Open the desktop app to browse and install real ones.
        </InlineNotice>
      )}
      {error && (
        <InlineNotice
          tone="error"
          className="plugins-notice"
          action={
            <Button variant="ghost" size="sm" onClick={clearError}>
              Dismiss
            </Button>
          }
        >
          {error}
        </InlineNotice>
      )}
      <SegmentedNav
        className="plugins-tabs"
        label="Plugin views"
        value={view}
        onChange={setView}
        items={[
          { id: 'installed', label: 'Installed', count: overview.installs.length },
          { id: 'browse', label: 'Browse', count: overview.plugins.length },
          { id: 'marketplaces', label: 'Marketplaces', count: overview.marketplaces.length },
        ]}
      />

      {!loaded ? (
        <LoadingState label="Reading plugins…" />
      ) : view === 'installed' ? (
        <div className="workspace-sections">
          {overview.installs.length === 0 ? (
            <EmptyState
              icon={Package}
              title="No plugins installed"
              description="A plugin adds skills, commands and tools to your agents. You review what it adds and runs before it is installed."
              action={<Button onClick={() => setView('browse')}>Browse plugins</Button>}
            />
          ) : (
            <ul className="workspace-card-grid plugin-grid">
              {overview.installs.map((install) => (
                <li key={install.id}>
                  <InstallCard
                    install={install}
                    support={overview.support}
                    busy={busy === install.id}
                    disabled={sample}
                    onEnabled={(enabled) => void setEnabled(install.id, enabled)}
                    onOpen={() => open(install.marketplace, install.plugin)}
                    onUninstall={() => setUninstalling(install)}
                  />
                </li>
              ))}
            </ul>
          )}
          {overview.support.length > 0 && <SupportList support={overview.support} />}
        </div>
      ) : view === 'browse' ? (
        <section>
          <WorkspaceToolbar className="plugins-browse-bar">
            <SearchField
              aria-label="Search plugins"
              placeholder="Search by name, author or what it does…"
              value={query}
              onValueChange={setQuery}
              containerClassName="plugins-browse-search"
            />
            {overview.marketplaces.length > 1 && (
              <div className="plugins-browse-source">
                <span aria-hidden="true">Marketplace</span>
                <SegmentedControl
                  label="Marketplace"
                  value={filter}
                  onChange={setSource}
                  items={[
                    { id: 'all', label: 'All', count: overview.plugins.length },
                    ...overview.marketplaces.map((item) => ({
                      id: item.name,
                      label: item.name,
                      count: item.plugins,
                    })),
                  ]}
                />
              </div>
            )}
          </WorkspaceToolbar>
          {overview.plugins.length === 0 ? (
            <EmptyState
              icon={Store}
              title={unread ? 'Marketplaces have not been read yet' : 'No plugins listed'}
              description={
                unread
                  ? 'Refresh to read the plugin lists from your marketplaces.'
                  : 'Add a marketplace to see the plugins it lists.'
              }
              action={
                unread ? (
                  <Button
                    disabled={sample}
                    loading={busy === 'refresh'}
                    loadingLabel="Refreshing…"
                    onClick={() => void refresh()}
                  >
                    Refresh marketplaces
                  </Button>
                ) : (
                  <Button disabled={sample} onClick={() => setAdding(true)}>
                    Add marketplace
                  </Button>
                )
              }
            />
          ) : shown.length === 0 ? (
            <EmptyState
              icon={Search}
              title="No plugins match"
              description="Try another word or choose another marketplace."
              action={
                <Button
                  variant="outline"
                  onClick={() => {
                    setQuery('');
                    setSource('all');
                  }}
                >
                  Clear search
                </Button>
              }
            />
          ) : (
            <ul className="workspace-card-grid plugin-grid">
              {shown.map((plugin) => (
                <li key={plugin.id}>
                  <ListingCard
                    plugin={plugin}
                    update={plugin.installed.some((id) => outdated.has(id))}
                    onOpen={() => open(plugin.marketplace, plugin.name)}
                  />
                </li>
              ))}
            </ul>
          )}
        </section>
      ) : (
        <div className="workspace-stack">
          <SettingGroup
            title="Your marketplaces"
            description="Jackalope reads each list when you refresh. Reading a list never runs anything from it."
          >
            {overview.marketplaces.length === 0 && (
              <SettingRow
                title="No marketplaces"
                description="Add one to browse the plugins it lists."
              >
                <Button disabled={sample} onClick={() => setAdding(true)}>
                  Add marketplace
                </Button>
              </SettingRow>
            )}
            {overview.marketplaces.map((item) => (
              <SettingRow
                key={item.name}
                title={
                  <span className="plugin-market-title">
                    {item.name}
                    {item.own && <Badge variant="accent">Jackalope</Badge>}
                    {item.local && <Badge variant="outline">Local folder</Badge>}
                    {item.error && <Badge variant="danger">Could not refresh</Badge>}
                  </span>
                }
                description={
                  <>
                    {item.description ?? (item.owner ? `By ${item.owner}` : item.source)}
                    <span className="plugin-market-meta">
                      {item.source} · {item.plugins} plugin{item.plugins === 1 ? '' : 's'}
                      {item.skipped ? ` · ${item.skipped} left out as malformed` : ''} ·{' '}
                      {fetched(item)}
                      {item.commit ? ` at ${item.commit.slice(0, 7)}` : ''}
                    </span>
                    {item.error && <span className="plugin-market-meta">{item.error}</span>}
                  </>
                }
              >
                <Button
                  variant="outline"
                  size="sm"
                  disabled={sample || busy !== null}
                  loading={busy === item.name}
                  loadingLabel="Refreshing…"
                  onClick={() => void refresh(item.name)}
                >
                  Refresh
                </Button>
                <Button
                  variant="ghost"
                  size="sm"
                  disabled={sample || busy !== null}
                  onClick={() => setRemoving(item)}
                >
                  Remove…
                </Button>
              </SettingRow>
            ))}
          </SettingGroup>
          {importable.length > 0 && (
            <SettingGroup
              title="From Claude Code"
              description="Marketplaces you added in Claude Code. Adding one here leaves Claude Code as it is."
            >
              {importable.map((item) => (
                <SettingRow key={item.name} title={item.name} description={item.source}>
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={sample || busy !== null}
                    onClick={() =>
                      void add(item.add).catch((cause) =>
                        usePluginStore.setState({ error: describeError(cause) }),
                      )
                    }
                  >
                    Add
                  </Button>
                </SettingRow>
              ))}
            </SettingGroup>
          )}
        </div>
      )}

      <PluginDetailDialog target={target} onClose={() => setTarget(null)} />
      <AddMarketplaceDialog open={adding} onClose={() => setAdding(false)} />
      <ConfirmDialog
        open={!!removing}
        onOpenChange={(next) => {
          if (!next) setRemoving(null);
        }}
        title="Remove marketplace?"
        description={
          removing
            ? `${removing.name} leaves the list. Plugins you installed from it keep working, without updates.`
            : ''
        }
        label="Remove marketplace"
        busyLabel="Removing…"
        onConfirm={() => (removing ? removeMarketplace(removing.name) : undefined)}
      />
      <ConfirmDialog
        open={!!uninstalling}
        onOpenChange={(next) => {
          if (!next) setUninstalling(null);
        }}
        title="Uninstall plugin?"
        description={
          uninstalling
            ? `${uninstalling.plugin} is removed from this computer, along with the skills and connections it added for other agents.`
            : ''
        }
        label="Uninstall"
        busyLabel="Uninstalling…"
        onConfirm={() => (uninstalling ? uninstall(uninstalling.id) : undefined)}
      />
    </WorkspacePage>
  );
}
