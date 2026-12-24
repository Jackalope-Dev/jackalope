import { Badge, Button, DropdownMenu as Menu, Panel, Switch } from '@jackalope/ui';
import { MoreHorizontal } from 'lucide-react';
import {
  type AgentSupport,
  countsLine,
  countsOf,
  deliveryLine,
  type PluginInstall,
  type PluginListing,
  scopeLabel,
} from '../../lib/plugins';

/** One plugin a marketplace lists. */
export function ListingCard({
  plugin,
  update,
  onOpen,
}: {
  plugin: PluginListing;
  /** An installed copy is behind the marketplace. */
  update: boolean;
  onOpen: () => void;
}) {
  const installed = plugin.installed.length > 0;
  return (
    <Panel as="article" className="plugin-card" aria-label={plugin.name}>
      <div className="plugin-card-heading">
        <div className="min-w-0">
          <h3>
            <button type="button" onClick={onOpen}>
              {plugin.name}
            </button>
          </h3>
          <p className="plugin-card-source">
            {plugin.author ? `By ${plugin.author} · ` : ''}
            {plugin.marketplace}
          </p>
        </div>
        <div className="plugin-card-badges">
          {update ? (
            <Badge variant="warning">Update</Badge>
          ) : (
            installed && <Badge variant="success">Installed</Badge>
          )}
        </div>
      </div>
      <p className="plugin-card-description">{plugin.description || 'No description.'}</p>
      <p className="plugin-card-adds">
        {plugin.unavailable ??
          (plugin.counts ? countsLine(plugin.counts) : 'Open to read what it adds')}
      </p>
      <div className="plugin-card-footer">
        <span className="plugin-card-source">{plugin.category ?? ''}</span>
        <Button
          size="sm"
          variant={installed && !update ? 'outline' : 'primary'}
          disabled={!!plugin.unavailable}
          onClick={onOpen}
        >
          {update ? 'Review update' : installed ? 'Details' : 'Review and install'}
        </Button>
      </div>
    </Panel>
  );
}

/** One installed plugin. */
export function InstallCard({
  install,
  support,
  busy,
  disabled,
  onEnabled,
  onOpen,
  onUninstall,
}: {
  install: PluginInstall;
  /** What each agent can load, for the line saying who receives this plugin's parts. */
  support: AgentSupport[];
  busy: boolean;
  disabled: boolean;
  onEnabled: (enabled: boolean) => void;
  onOpen: () => void;
  onUninstall: () => void;
}) {
  const inventory = install.inventory;
  const delivery = inventory ? deliveryLine(countsOf(inventory), support) : '';
  return (
    <Panel as="article" className="plugin-card" aria-label={install.plugin}>
      <div className="plugin-card-heading">
        <div className="min-w-0">
          <h3>
            <button type="button" onClick={onOpen} disabled={!install.listed}>
              {inventory?.displayName ?? install.plugin}
            </button>
          </h3>
          <p className="plugin-card-source">
            {install.marketplace}
            {install.version ? ` · ${install.version}` : ''}
          </p>
        </div>
        <div className="plugin-card-badges">
          <Badge variant={install.scope.kind === 'user' ? 'accent' : 'default'}>
            {scopeLabel(install.scope, install.project)}
          </Badge>
          {install.updateAvailable && <Badge variant="warning">Update</Badge>}
        </div>
      </div>
      <p className="plugin-card-description">
        {install.missing
          ? 'Its files are missing from this computer. Install it again from its marketplace.'
          : inventory?.description || 'No description.'}
      </p>
      <p className="plugin-card-adds">
        {inventory ? countsLine(countsOf(inventory)) : ''}
        {!install.listed && ' · No longer listed in its marketplace'}
      </p>
      {delivery && <p className="plugin-card-delivery">{delivery}</p>}
      {install.notes.length > 0 && (
        <ul className="plugin-card-notes">
          {install.notes.map((note) => (
            <li key={note}>{note}</li>
          ))}
        </ul>
      )}
      <div className="plugin-card-footer">
        <Switch
          label={`Use ${install.plugin}`}
          checked={install.enabled}
          disabled={disabled || busy || install.missing}
          onCheckedChange={onEnabled}
        />
        <div className="plugin-card-actions">
          {install.updateAvailable && (
            <Button size="sm" disabled={disabled} onClick={onOpen}>
              Review update
            </Button>
          )}
          <Menu.Root>
            <Menu.Trigger asChild>
              <Button variant="ghost" size="sm" aria-label={`${install.plugin} options`}>
                <MoreHorizontal size={16} aria-hidden="true" />
              </Button>
            </Menu.Trigger>
            <Menu.Portal>
              <Menu.Content className="workspace-menu" align="end" sideOffset={6}>
                <Menu.Item
                  className="workspace-menu-item"
                  disabled={!install.listed}
                  onSelect={onOpen}
                >
                  What it adds
                </Menu.Item>
                <Menu.Separator className="menu-separator" />
                <Menu.Item
                  className="workspace-menu-item"
                  disabled={disabled}
                  onSelect={onUninstall}
                >
                  Uninstall…
                </Menu.Item>
              </Menu.Content>
            </Menu.Portal>
          </Menu.Root>
        </div>
      </div>
    </Panel>
  );
}
