import { describeError } from '@jackalope/contracts/errors';
import {
  Button,
  DefinitionList,
  DialogCloseButton,
  DialogContent,
  DialogFooter,
  DialogHeader,
  InlineNotice,
  LoadingState,
  SegmentedControl,
  Select,
  SelectItem,
  useDialogFocus,
} from '@jackalope/ui';
import * as Dialog from '@radix-ui/react-dialog';
import { useEffect, useState } from 'react';
import { useShallow } from 'zustand/react/shallow';
import {
  type AgentSupport,
  inspectPlugin,
  type PluginCounts,
  type PluginDetail,
  type PluginScope,
  reaches,
} from '../../lib/plugins';
import { usePluginStore } from '../../stores/pluginStore';
import { useProjectStore } from '../../stores/projectStore';
import { ActionError } from '../ui/ActionError';

export interface PluginTarget {
  marketplace: string;
  plugin: string;
}

function size(bytes: number) {
  return bytes < 1_000_000
    ? `${Math.max(1, Math.round(bytes / 1000))} KB`
    : `${(bytes / 1_000_000).toFixed(1)} MB`;
}

function Part({
  title,
  part,
  items,
  support,
}: {
  title: string;
  part: keyof PluginCounts;
  items: { name: string }[];
  support: AgentSupport[];
}) {
  if (!items.length) return null;
  return (
    <div>
      <dt>
        {title} ({items.length})
      </dt>
      <dd>
        {items.map((item) => item.name).join(', ')}
        <span className="plugin-detail-reach">For {reaches(support, part)}</span>
      </dd>
    </div>
  );
}

/**
 * What a plugin adds and runs, read before anything is installed. Installing
 * approves exactly the content shown: the native side refuses other content.
 */
export function PluginDetailDialog({
  target,
  onClose,
}: {
  target: PluginTarget | null;
  onClose: () => void;
}) {
  const focus = useDialogFocus();
  const { sample, support, install } = usePluginStore(
    useShallow((state) => ({
      sample: state.sample,
      support: state.overview.support,
      install: state.install,
    })),
  );
  const projects = useProjectStore((state) => state.projects);
  const activeProjectId = useProjectStore((state) => state.activeProjectId);
  const [detail, setDetail] = useState<PluginDetail | null>(null);
  const [error, setError] = useState('');
  const [busy, setBusy] = useState(false);
  const [scope, setScope] = useState<'user' | 'project'>('user');
  const [projectId, setProjectId] = useState('');

  useEffect(() => {
    setDetail(null);
    setError('');
    if (!target) return;
    let current = true;
    const read = sample
      ? import('../../lib/plugins-fixture').then((fixture) =>
          fixture.sampleDetail(target.marketplace, target.plugin),
        )
      : inspectPlugin(target.marketplace, target.plugin);
    read
      .then((value) => {
        if (!current) return;
        setDetail(value);
        const installed = value.installed[0]?.scope;
        setScope(installed?.kind ?? 'user');
        if (installed?.kind === 'project') setProjectId(installed.projectId);
      })
      .catch((cause) => {
        if (current) setError(describeError(cause));
      });
    return () => {
      current = false;
    };
  }, [target, sample]);

  const project = projects.find((item) => item.id === projectId)
    ? projectId
    : (activeProjectId ?? projects[0]?.id ?? '');
  const chosen: PluginScope =
    scope === 'project' && project ? { kind: 'project', projectId: project } : { kind: 'user' };
  const copy = detail?.installed.find(
    (item) =>
      item.scope.kind === chosen.kind &&
      (item.scope.kind === 'user' ||
        (chosen.kind === 'project' && item.scope.projectId === chosen.projectId)),
  );
  const change = copy && !copy.same ? copy.change : null;
  const asksAgain = !!change && change.added.length + change.removed.length > 0;
  const inventory = detail?.inventory;
  const submit = async () => {
    if (!detail || !target) return;
    setBusy(true);
    setError('');
    try {
      await install(target.marketplace, target.plugin, chosen, detail.inventory.hash);
      onClose();
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog.Root open={target !== null} onOpenChange={(open) => !open && !busy && onClose()}>
      <DialogContent contained className="plugin-detail" {...focus}>
        <DialogCloseButton label="Close plugin" disabled={busy} />
        <DialogHeader
          title={inventory?.displayName ?? target?.plugin ?? 'Plugin'}
          description={inventory ? inventory.description || 'No description.' : 'Reading files…'}
        />
        <div className="plugin-detail-body">
          {!detail && !error && <LoadingState label="Reading what this plugin adds…" compact />}
          {detail && inventory && (
            <>
              <DefinitionList
                items={[
                  { label: 'From', value: detail.origin },
                  {
                    label: 'Marketplace',
                    value: `${detail.marketplace} · ${detail.marketplaceSource}`,
                  },
                  ...(detail.commit
                    ? [{ label: 'Commit', value: <code>{detail.commit.slice(0, 12)}</code> }]
                    : []),
                  ...(inventory.version ? [{ label: 'Version', value: inventory.version }] : []),
                  ...(inventory.author ? [{ label: 'Author', value: inventory.author }] : []),
                  ...(inventory.license ? [{ label: 'License', value: inventory.license }] : []),
                  {
                    label: 'Size',
                    value: `${inventory.files} file${inventory.files === 1 ? '' : 's'}, ${size(inventory.bytes)}`,
                  },
                ]}
              />
              {!detail.pinned && (
                <InlineNotice tone="info">
                  This marketplace entry follows a branch, so its files can change. You are
                  reviewing the commit shown here, and an update asks again.
                </InlineNotice>
              )}
              <section className="plugin-detail-section" aria-labelledby="plugin-adds">
                <h3 id="plugin-adds">Adds</h3>
                <dl className="plugin-detail-parts">
                  <Part title="Skills" part="skills" items={inventory.skills} support={support} />
                  <Part
                    title="Commands"
                    part="commands"
                    items={inventory.commands}
                    support={support}
                  />
                  <Part title="Agents" part="agents" items={inventory.agents} support={support} />
                  <Part
                    title="Hooks"
                    part="hooks"
                    items={inventory.hooks.map((hook) => ({ name: hook.event }))}
                    support={support}
                  />
                  <Part
                    title="MCP servers"
                    part="mcpServers"
                    items={inventory.mcpServers}
                    support={support}
                  />
                </dl>
                {inventory.other.length > 0 && <p>Also: {inventory.other.join(', ')}.</p>}
                {scope === 'project' && inventory.skills.length > 0 && (
                  <p>Skills from a one-project install reach Claude Code only.</p>
                )}
              </section>
              <section className="plugin-detail-section" aria-labelledby="plugin-runs">
                <h3 id="plugin-runs">Runs on your computer</h3>
                {detail.runs.length === 0 ? (
                  <p>
                    Nothing. This plugin has no hooks, servers or scripts; agents read its skills
                    and commands as instructions.
                  </p>
                ) : (
                  <>
                    <p>
                      Each of these runs inside an agent with your access, without asking each time.
                      Install only what you would run yourself.
                    </p>
                    <ul className="plugin-runs">
                      {detail.runs.map((line) => (
                        <li key={line}>{line}</li>
                      ))}
                    </ul>
                  </>
                )}
              </section>
              {asksAgain && change && (
                <section className="plugin-detail-section" aria-labelledby="plugin-change">
                  <h3 id="plugin-change">Changed since you approved it</h3>
                  <ul className="plugin-runs">
                    {change.removed.map((line) => (
                      <li key={`-${line}`} data-change="removed">
                        {line}
                      </li>
                    ))}
                    {change.added.map((line) => (
                      <li key={`+${line}`} data-change="added">
                        {line}
                      </li>
                    ))}
                  </ul>
                </section>
              )}
              {inventory.problems.length > 0 && (
                <InlineNotice tone="warning">Left out: {inventory.problems.join(' ')}</InlineNotice>
              )}
              <section className="plugin-detail-section" aria-labelledby="plugin-scope">
                <h3 id="plugin-scope">Install for</h3>
                <div className="plugin-detail-scope">
                  <SegmentedControl<'user' | 'project'>
                    label="Install for"
                    value={scope}
                    onChange={setScope}
                    items={[
                      { id: 'user', label: 'All projects' },
                      { id: 'project', label: 'One project', disabled: !projects.length },
                    ]}
                  />
                  {scope === 'project' && projects.length > 0 && (
                    <Select value={project} onValueChange={setProjectId} aria-label="Project">
                      {projects.map((item) => (
                        <SelectItem key={item.id} value={item.id}>
                          {item.name}
                        </SelectItem>
                      ))}
                    </Select>
                  )}
                </div>
                {scope === 'project' && (
                  <p>
                    The copy goes in the project’s <code>.jackalope</code> folder, which Git ignores
                    on this computer.
                  </p>
                )}
              </section>
            </>
          )}
          <ActionError error={error} />
        </div>
        <DialogFooter>
          <Button type="button" variant="ghost" disabled={busy} onClick={onClose}>
            Cancel
          </Button>
          <Button
            type="button"
            disabled={!detail || !!copy?.same || sample}
            loading={busy}
            loadingLabel={copy ? 'Updating…' : 'Installing…'}
            onClick={() => void submit()}
          >
            {copy?.same
              ? 'Installed'
              : copy
                ? asksAgain
                  ? 'Allow and update'
                  : 'Update'
                : detail?.runs.length
                  ? 'Allow and install'
                  : 'Install'}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog.Root>
  );
}
