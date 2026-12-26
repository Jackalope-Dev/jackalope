import { Button } from '@jackalope/ui';
import { ChevronRight, Monitor, SunMoon } from 'lucide-react';
import { useEffect, useState } from 'react';
import { version } from '../package.json';
import type { Host } from './native';
import { Sheet } from './Sheet';
import { connectionState, lastSeen } from './status';
import type { ComputerState } from './useComputers';

function useDark() {
  const [dark, setDark] = useState(() => matchMedia('(prefers-color-scheme: dark)').matches);
  useEffect(() => {
    const query = matchMedia('(prefers-color-scheme: dark)');
    const update = () => setDark(query.matches);
    query.addEventListener('change', update);
    return () => query.removeEventListener('change', update);
  }, []);
  return dark;
}

/** What this phone is set up with: its appearance, its computers and the app's version. */
export function Settings({
  open,
  onClose,
  hosts,
  computers,
  onComputers,
}: {
  open: boolean;
  onClose: () => void;
  hosts: Host[];
  computers: Record<string, ComputerState>;
  onComputers: () => void;
}) {
  const dark = useDark();
  return (
    <Sheet
      open={open}
      onClose={onClose}
      title="Settings"
      description="This phone shows and steers work; the work itself stays on your computers."
      actions={<Button onClick={onClose}>Done</Button>}
    >
      <div className="mobile-settings">
        <section aria-label="Appearance">
          <h3>Appearance</h3>
          <p className="mobile-settings-row">
            <SunMoon size={18} aria-hidden="true" />
            <span>
              <strong>{dark ? 'Dark' : 'Light'}</strong>
              <small>Follows this phone’s appearance setting.</small>
            </span>
          </p>
        </section>
        <section aria-label="Computers">
          <h3>Computers</h3>
          <ul>
            {hosts.map((host) => {
              const state = computers[host.id];
              return (
                <li key={host.id} className="mobile-settings-row">
                  <Monitor size={18} aria-hidden="true" />
                  <span>
                    <strong>{host.label}</strong>
                    <small>
                      {!state
                        ? 'Checking…'
                        : state.error
                          ? `${connectionState(state.error)} · ${lastSeen(state.lastSeen)}`
                          : 'Connected'}
                    </small>
                  </span>
                </li>
              );
            })}
          </ul>
          <button type="button" className="mobile-settings-link" onClick={onComputers}>
            Pair, open or remove computers
            <ChevronRight size={18} aria-hidden="true" />
          </button>
        </section>
        <section aria-label="About">
          <h3>About</h3>
          <p className="mobile-settings-row">
            <span>
              <strong>Jackalope companion</strong>
              <small>Version {version}</small>
            </span>
          </p>
        </section>
      </div>
    </Sheet>
  );
}
