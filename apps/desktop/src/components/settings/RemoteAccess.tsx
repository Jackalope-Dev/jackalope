import {
  Badge,
  Button,
  ChoiceGrid,
  ConfirmDialog,
  Disclosure,
  DisclosureBody,
  DisclosureSummary,
  FormField,
  InlineNotice,
  Input,
  LinkButton,
  DropdownMenu as Menu,
  SettingActions,
  SettingBody,
  SettingGroup,
  SettingRow,
  Switch,
} from '@jackalope/ui';
import { QrCode } from 'lucide-react';
import { useCallback, useEffect, useRef, useState } from 'react';
import { invokeNative } from '../../lib/native/transport';
import { checksAutomatically } from '../../lib/project-automation';
import { projectNameHints } from '../../lib/project-name-hints';
import { syncProjectIcons } from '../../lib/remote-project-icons';
import type { RunRequest } from '../../lib/run-types';
import { agentAccountFor, type Project, useProjectStore } from '../../stores/projectStore';
import { ProjectMark } from '../projects/ProjectMark';
import { type PairingCode, PairingView } from '../remote/PairingCode';
import { OptionsMenu } from '../ui/OptionsMenu';
import { TailscaleSetup } from './TailscaleSetup';
import '../remote/remote.css';
import '../remote/devices.css';
import { describeError } from '@jackalope/contracts/errors';
import { trackAction } from '../../lib/usage-events';

interface Status {
  enabled: boolean;
  listening: boolean;
  port: number;
  publicOrigin: string;
  projectIds: string[];
  devices: { id: string; name: string; pairedAt: string; invitedBy?: string | null }[];
  /** Paired computers may ask for a one-time phone pairing code (off by default). */
  allowPhoneInvites?: boolean;
  /** Pairing through the relay; null or absent when this build has no relay. */
  relay?: RelayStatus | null;
  error: string | null;
  /** Chosen projects the last save left out because they are not on a Git branch. */
  notShared?: string[];
}
interface RelayStatus {
  enabled: boolean;
  state: 'off' | 'connecting' | 'connected' | 'reconnecting';
  /** Why it is reconnecting or could not start. */
  detail: string | null;
  /** The last device that paired through the relay and the code its session showed. */
  verified: { device: string; code: string } | null;
}
/** Whether a phone can pair and connect through the relay. */
const relayOn = (status: Status | null) => Boolean(status?.listening && status.relay?.enabled);

/** The relay attachment in a few words, from what the host reports. */
function RelayState({ relay, listening }: { relay: RelayStatus; listening: boolean }) {
  const [variant, label] = !relay.enabled
    ? (['default', 'Off'] as const)
    : relay.state === 'connected'
      ? (['success', 'Connected to the relay'] as const)
      : relay.state === 'off'
        ? ([
            relay.detail ? 'danger' : 'default',
            listening ? 'Not connected' : 'Starts with remote access',
          ] as const)
        : (['warning', relay.state === 'connecting' ? 'Connecting…' : 'Reconnecting…'] as const);
  return (
    <p className="remote-relay-state" role="status">
      <Badge variant={variant}>{label}</Badge>
      {relay.enabled && relay.detail && <span className="task-muted">{relay.detail}</span>}
    </p>
  );
}
/** The host part of an HTTPS address, or the address as saved when it doesn't parse. */
function originHost(origin: string) {
  try {
    return new URL(origin).host;
  } catch {
    return origin;
  }
}

/** How the link to this computer is made, named only from what remote access reports. */
function linkLabel(status: Status | null) {
  if (!status?.listening) return undefined;
  // Without an HTTPS address, other computers reach the local port through an SSH tunnel.
  if (status.relay?.enabled && status.relay.state === 'connected')
    return status.publicOrigin ? 'Relay or HTTPS' : 'Encrypted relay';
  if (!status.publicOrigin) return 'SSH tunnel';
  return originHost(status.publicOrigin).split(':')[0].endsWith('.ts.net')
    ? 'Tailscale HTTPS'
    : 'HTTPS';
}

/** The shared projects in a few words: all of them, up to two names, or two and a count. */
function sharedProjects(chosen: Project[], total: number, hints: Map<string, string>) {
  if (!chosen.length) return 'No projects chosen';
  if (chosen.length === total && total > 2) return `All ${total} projects`;
  const named = chosen.map((project) =>
    hints.has(project.id) ? `${project.name} (${hints.get(project.id)})` : project.name,
  );
  if (named.length <= 2) return named.join(' and ');
  return `${named.slice(0, 2).join(', ')} and ${named.length - 2} more`;
}

export function RemoteAccess() {
  const projects = useProjectStore((state) => state.projects);
  const [status, setStatus] = useState<Status | null>(null);
  const [selected, setSelected] = useState<string[]>([]);
  const [port, setPort] = useState(9472);
  const [address, setAddress] = useState('');
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState('');
  const [notice, setNotice] = useState('');
  const [notShared, setNotShared] = useState<string[]>([]);
  const [pair, setPair] = useState<PairingCode | null>(null);
  const [expires, setExpires] = useState(0);
  const [revoking, setRevoking] = useState<Status['devices'][number] | null>(null);
  const pairingDevices = useRef(new Set<string>());
  // Device ids already seen, so a newly paired one is counted once; the first load only records.
  const known = useRef<Set<string> | null>(null);
  const apply = useCallback((next: Status) => {
    const ids = next.devices.map((device) => device.id);
    if (known.current)
      for (const id of ids) if (!known.current.has(id)) trackAction('device_paired');
    known.current = new Set(ids);
    setStatus(next);
    // Before remote access is first turned on, every project starts selected.
    setSelected(
      next.enabled || next.projectIds.length
        ? next.projectIds
        : useProjectStore.getState().projects.map((project) => project.id),
    );
    setPort(next.port);
    setAddress(next.publicOrigin);
  }, []);
  const load = useCallback(
    async (signal?: AbortSignal) => {
      try {
        const next = await invokeNative<Status>('remote_status');
        if (!signal?.aborted) {
          apply(next);
          setError('');
        }
      } catch (cause) {
        if (!signal?.aborted) setError(describeError(cause));
      }
    },
    [apply],
  );
  useEffect(() => {
    const controller = new AbortController();
    void load(controller.signal);
    return () => controller.abort();
  }, [load]);
  useEffect(() => {
    if (!status?.listening || busy) return;
    let alive = true;
    let timer: ReturnType<typeof setTimeout>;
    const poll = async () => {
      if (document.visibilityState === 'visible') {
        try {
          const next = await invokeNative<Status>('remote_status');
          if (alive) setStatus(next);
        } catch (cause) {
          if (alive) setError(describeError(cause));
        }
      }
      if (alive) timer = setTimeout(poll, 4000);
    };
    timer = setTimeout(poll, 4000);
    return () => {
      alive = false;
      clearTimeout(timer);
    };
  }, [busy, status?.listening]);
  useEffect(() => {
    if (!pair) return;
    const connected = status?.devices.find((device) => !pairingDevices.current.has(device.id));
    if (connected) {
      setPair(null);
      const verified = status?.relay?.verified;
      setNotice(
        verified?.device === connected.name
          ? `${connected.name} paired. It should show the code ${verified.code.slice(0, 3)} ${verified.code.slice(3)}; if it shows another, revoke it.`
          : `${connected.name} paired.`,
      );
      return;
    }
    const timer = setTimeout(() => setPair(null), Math.max(0, expires - Date.now()));
    return () => clearTimeout(timer);
  }, [expires, pair, status?.devices, status?.relay?.verified]);
  const perform = async (operation: () => Promise<void>) => {
    if (busy) return;
    setBusy(true);
    setError('');
    setNotice('');
    try {
      await operation();
    } catch (cause) {
      setError(describeError(cause));
    } finally {
      setBusy(false);
    }
  };
  const configure = async (allow: boolean) => {
    const templates: RunRequest[] = projects
      .filter((p) => selected.includes(p.id))
      .map((project) => {
        const agent = project.preferences?.preferredRunner || 'auto';
        return {
          id: crypto.randomUUID(),
          projectId: project.id,
          projectName: project.name,
          projectPath: project.path,
          agent,
          agentProfileId: agentAccountFor(project, agent),
          isolated: true,
          prompt: project.preferences?.customInstructions || '',
          targetBranch: project.preferences?.baseBranch || project.gitBranch,
          verifyCommand: project.preferences?.verifyCommand,
          prepareCommand: project.preferences?.prepareCommand,
          setupFiles: project.preferences?.setupFiles,
          autoVerify: checksAutomatically(project.preferences),
        };
      });
    const next = await invokeNative<Status>('remote_configure', {
      enabled: allow,
      port,
      publicOrigin: address,
      projects: templates,
    });
    apply(next);
    setNotShared(next.notShared ?? []);
    setPair(null);
    // The host keeps icons only for shared projects, so newly shared ones need theirs.
    syncProjectIcons(true);
    return next;
  };
  const createPairing = async (devices: Status['devices']) => {
    const result = await invokeNative<PairingCode>('remote_pairing');
    pairingDevices.current = new Set(devices.map((device) => device.id));
    setPair(result);
    setExpires(Date.now() + result.expiresIn * 1000);
  };
  const hints = projectNameHints(projects);
  const chosen = projects.filter((project) => selected.includes(project.id));
  const shared = sharedProjects(chosen, projects.length, hints);
  // A changed selection only reaches paired devices once saved.
  const projectsChanged =
    Boolean(status?.enabled) &&
    (selected.length !== status?.projectIds.length ||
      selected.some((id) => !status?.projectIds.includes(id)));
  const devices = status?.devices ?? [];
  const phoneRoute = Boolean(status?.publicOrigin) || relayOn(status);
  const sharing = useRef<HTMLDivElement>(null);
  /** Turns sharing on if it is off, then shows a code: one press from nothing to a QR code. */
  const startPairing = () =>
    void perform(async () => {
      const next = status?.enabled ? status : await configure(true);
      if (next.listening) await createPairing(next.devices);
    });
  const turnOnHttps = async () => {
    apply(await invokeNative<Status>('remote_private_https'));
    setPair(null);
    setNotice('Private HTTPS is on. Choose Pair a phone to show a code.');
  };
  return (
    <div className="devices-share workspace-stack">
      <SettingGroup>
        <div className="devices-hero">
          <div className="devices-hero-copy">
            <h2>Pair your phone</h2>
            <p>
              Follow work, answer questions and start new work from the Jackalope app, in the
              projects you share.
            </p>
            <ol className="devices-hero-steps">
              <li>Open Jackalope on your phone.</li>
              <li>Choose Pair a phone here and scan the code.</li>
              <li>Your shared projects appear on the phone. Revoke it here any time.</li>
            </ol>
            <dl className="devices-hero-facts">
              <div>
                <dt>Sharing</dt>
                <dd>
                  {shared}{' '}
                  <LinkButton
                    onClick={() =>
                      sharing.current?.scrollIntoView({
                        block: 'start',
                        behavior: window.matchMedia('(prefers-reduced-motion: reduce)').matches
                          ? 'auto'
                          : 'smooth',
                      })
                    }
                  >
                    Change
                  </LinkButton>
                </dd>
              </div>
              <div>
                <dt>Connection</dt>
                <dd>
                  {!status
                    ? 'Checking…'
                    : !status.listening
                      ? status.enabled
                        ? 'Remote access is allowed but not listening'
                        : 'Remote access is off; pairing turns it on'
                      : (linkLabel(status) ?? 'On')}
                </dd>
              </div>
            </dl>
          </div>
          <div className="devices-hero-code">
            {pair ? (
              <>
                <PairingView
                  key={pair.code}
                  pair={pair}
                  expires={expires}
                  origin={status?.publicOrigin ?? ''}
                  waiting
                />
                <Button
                  variant="outline"
                  size="sm"
                  disabled={busy || !status}
                  onClick={() => status && void perform(() => createPairing(status.devices))}
                >
                  New code
                </Button>
              </>
            ) : (
              <>
                <span className="devices-hero-placeholder" aria-hidden="true">
                  <QrCode size={56} strokeWidth={1.25} />
                </span>
                <Button
                  disabled={busy || !status || !projects.length || !selected.length}
                  loading={busy}
                  loadingLabel="Preparing…"
                  onClick={startPairing}
                >
                  {!status?.listening || phoneRoute ? 'Pair a phone' : 'Create pairing code'}
                </Button>
                {!projects.length && (
                  <p className="task-muted">Add a project first; paired devices work in it.</p>
                )}
              </>
            )}
            {status?.listening && !phoneRoute && (
              <p className="task-muted">
                Phones cannot reach this computer yet: set up how phones connect below. This code
                pairs another computer over SSH.
              </p>
            )}
          </div>
        </div>
        {status?.error && <InlineNotice tone="error">{status.error}</InlineNotice>}
      </SettingGroup>
      {error && (
        <InlineNotice
          tone="error"
          action={
            !status && (
              <Button variant="ghost" size="sm" onClick={() => void load()}>
                Retry
              </Button>
            )
          }
        >
          {error}
        </InlineNotice>
      )}
      {notice && (
        <InlineNotice tone="success" role="status">
          {notice}
        </InlineNotice>
      )}
      {notShared.length > 0 && (
        <InlineNotice tone="warning" role="status">
          Not shared: {notShared.join(', ')}. A shared project must be a Git repository on a branch.
        </InlineNotice>
      )}

      <SettingGroup
        title="Paired devices"
        description={devices.length ? undefined : 'Nothing is paired with this computer yet.'}
      >
        {devices.map((device) => (
          <SettingRow
            key={device.id}
            title={device.name}
            description={`Paired ${new Date(device.pairedAt).toLocaleDateString()}${
              device.invitedBy ? ` · invited by ${device.invitedBy}` : ''
            }`}
          >
            <OptionsMenu label={`${device.name} options`} disabled={busy}>
              <Menu.Item className="workspace-menu-item" onSelect={() => setRevoking(device)}>
                Revoke access…
              </Menu.Item>
            </OptionsMenu>
          </SettingRow>
        ))}
        {status?.listening && (
          <SettingRow
            title="Let paired computers invite phones"
            description="A computer paired here can show a one-time code so your phone pairs with this computer directly. Phones a computer invited are removed when you revoke it."
          >
            <Switch
              label="Let paired computers invite phones"
              checked={Boolean(status.allowPhoneInvites)}
              disabled={busy}
              onCheckedChange={(allowed) =>
                void perform(async () =>
                  setStatus(await invokeNative<Status>('remote_phone_invites', { allowed })),
                )
              }
            />
          </SettingRow>
        )}
      </SettingGroup>

      <div ref={sharing} className="devices-sharing">
        <SettingGroup
          title="What paired devices can use"
          description="Paired devices only see and work in the projects chosen here."
        >
          <SettingBody>
            {projects.length ? (
              <ChoiceGrid
                label="Projects"
                values={selected}
                onValuesChange={setSelected}
                disabled={busy || !status}
                options={projects.map((project) => ({
                  value: project.id,
                  title: project.name,
                  description: hints.get(project.id),
                  searchText: `${project.name} ${hints.get(project.id) ?? ''}`,
                  icon: <ProjectMark project={project} />,
                }))}
              />
            ) : (
              <p className="task-muted">Add a project before turning on remote access.</p>
            )}
          </SettingBody>
          {projectsChanged && (
            <SettingActions>
              <Button
                disabled={busy || !selected.length}
                loading={busy}
                loadingLabel="Saving…"
                onClick={() =>
                  void perform(async () => {
                    await configure(true);
                    setNotice('Shared projects saved.');
                  })
                }
              >
                Save shared projects
              </Button>
            </SettingActions>
          )}
          <SettingRow
            title="Remote access"
            description={
              status?.listening
                ? `On. Paired devices reach this computer on port ${status.port}${status.publicOrigin ? ` and at ${status.publicOrigin}` : ''}.`
                : 'Off. Paired devices cannot reach this computer.'
            }
          >
            <Switch
              label="Remote access"
              checked={Boolean(status?.enabled)}
              disabled={busy || !status || (!status.enabled && !selected.length)}
              onCheckedChange={(on) =>
                void perform(async () => {
                  await configure(on);
                  setNotice(on ? 'Remote access is on.' : 'Remote access is off.');
                })
              }
            />
          </SettingRow>
        </SettingGroup>
      </div>

      <SettingGroup
        title="How phones connect"
        description={
          relayOn(status)
            ? 'Phones pair by scanning one code, from any network.'
            : status?.publicOrigin
              ? `Phones reach this computer at ${status.publicOrigin}.`
              : 'Phones need a route to this computer. Other computers pair over SSH and need none.'
        }
      >
        {status?.relay && (
          <SettingRow
            title="Pair without network setup"
            description="Phones reach this computer through Jackalope's relay, with no Tailscale, HTTPS address or port to set up. Everything is encrypted between the phone and this computer; the relay cannot read it."
          >
            <Switch
              label="Pair without network setup"
              checked={status.relay.enabled}
              disabled={busy}
              onCheckedChange={(on) =>
                void perform(async () => {
                  setStatus(await invokeNative<Status>('remote_relay', { enabled: on }));
                  setPair(null);
                })
              }
            />
          </SettingRow>
        )}
        {status?.relay && (
          <SettingBody>
            <RelayState relay={status.relay} listening={status.listening} />
          </SettingBody>
        )}
        {status?.listening && !status.publicOrigin && (
          <SettingBody>
            {status.relay?.enabled ? (
              <Disclosure>
                <DisclosureSummary>Use a direct address instead</DisclosureSummary>
                <DisclosureBody>
                  <p className="task-muted">
                    A private HTTPS address lets a phone on your own network or tailnet connect
                    without the relay.
                  </p>
                  <TailscaleSetup turnOn={turnOnHttps} />
                </DisclosureBody>
              </Disclosure>
            ) : (
              <TailscaleSetup turnOn={turnOnHttps} />
            )}
          </SettingBody>
        )}
        <SettingBody>
          <Disclosure>
            <DisclosureSummary>Port and address</DisclosureSummary>
            <DisclosureBody>
              <form
                className="remote-setup"
                onSubmit={(event) => {
                  event.preventDefault();
                  void perform(async () => {
                    await configure(Boolean(status?.enabled));
                    setNotice('Port and address saved.');
                  });
                }}
              >
                <FormField label="Local port" className="remote-field-port">
                  <Input
                    type="number"
                    disabled={busy || !status}
                    min={1024}
                    max={65535}
                    required
                    value={port}
                    onChange={(event) => setPort(Number(event.target.value))}
                  />
                </FormField>
                <FormField
                  className="remote-field-address"
                  label="HTTPS address"
                  description="Your own HTTPS address, such as a reverse proxy. Leave blank to use the relay or Tailscale. SSH connections use the local port."
                >
                  <Input
                    type="url"
                    disabled={busy || !status}
                    placeholder="https://your-host"
                    value={address}
                    onChange={(event) => setAddress(event.target.value)}
                  />
                </FormField>
                <Button
                  type="submit"
                  variant="outline"
                  disabled={!status || busy}
                  loading={busy}
                  loadingLabel="Saving…"
                >
                  Save
                </Button>
              </form>
            </DisclosureBody>
          </Disclosure>
        </SettingBody>
      </SettingGroup>
      <ConfirmDialog
        open={!!revoking}
        onOpenChange={(open) => !open && setRevoking(null)}
        title={`Revoke ${revoking?.name ?? 'this device'}?`}
        description="It can no longer reach this computer and needs a new pairing code to come back. Any phones it invited lose access too."
        label="Revoke access"
        busyLabel="Revoking…"
        onConfirm={async () => {
          if (!revoking) return;
          await invokeNative('remote_revoke', { id: revoking.id });
          setRevoking(null);
          setStatus(await invokeNative<Status>('remote_status'));
        }}
      />
    </div>
  );
}
