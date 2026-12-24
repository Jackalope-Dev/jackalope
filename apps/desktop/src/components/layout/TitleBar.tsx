import { DiscordIcon, DropdownMenu as Menu, Tooltip } from '@jackalope/ui';
import {
  ArrowLeft,
  ArrowRight,
  Keyboard,
  LifeBuoy,
  Megaphone,
  Minus,
  RotateCw,
  Settings2,
  Square,
  X,
} from 'lucide-react';
import { type ReactNode, useEffect, useState } from 'react';
import { useResolvedKeybindings } from '../../hooks/useKeybindings';
import { DISCORD_URL } from '../../lib/community';
import { withShortcut } from '../../lib/keybindings';
import { isTauriEnvironment, openExternalUrl } from '../../lib/native/env';
import { openHelp } from '../../lib/navigation';
import { isMacPlatform } from '../../lib/platform-shortcuts';
import { useSettingsStore } from '../../stores/settingsStore';
import { availableUpdateId, useUpdateStore } from '../../stores/updateStore';
import { useUpdateBlockers } from '../settings/UpdateBlockers';
import { ArcColorPicker } from '../theme/ArcColorPicker';

const isMac = isMacPlatform();

/**
 * Custom window chrome. The bar itself is a `data-tauri-drag-region` so
 * dragging it moves the window; the button group stops mousedown
 * propagation so clicking a button doesn't also start a window drag. The
 * title always sits in the true center (grid, not flex, so it stays
 * centered even though the two side columns hold different content).
 *
 * On macOS this overlays a real titled window (`titleBarStyle: Overlay` +
 * `decorations: true` in tauri.macos.conf.json, with `hiddenTitle` so the
 * native title text doesn't double up with ours) so the OS draws the real
 * traffic lights, window corner rounding and shadow — the left column is
 * just empty space reserved for them. Other platforms use `decorations:
 * false` (tauri.conf.json) and get fully custom controls on the right.
 * Outside Tauri it renders only when it carries `center` content, without
 * window controls (the browser keeps its own chrome).
 */
export function TitleBar({
  themePicker = false,
  center,
  settings,
  history,
  workspaceHelp,
}: {
  themePicker?: boolean;
  /** Workspace controls centred in the bar, such as search. */
  center?: ReactNode;
  /** Opens Settings from the bar; screens without a settings page leave it out. */
  settings?: { open: () => void; current: boolean };
  /** Back and Forward through visited pages; a step that is not there is left undefined. */
  history?: { back?: () => void; forward?: () => void };
  /** Adds the workspace's feedback and shortcut entries to the Help menu. */
  workspaceHelp?: { feedback: () => void; shortcuts: () => void };
}) {
  const [isMaximized, setIsMaximized] = useState(false);
  const showThemePicker = useSettingsStore((state) => state.showThemePickerInToolbar);
  const shortcuts = useResolvedKeybindings();
  const beta = useUpdateStore((state) => state.release?.channel === 'beta');
  const updateReady = useUpdateStore(
    (state) =>
      state.downloadedVersion !== null &&
      state.downloadedVersion === availableUpdateId(state.release),
  );
  const updating = useUpdateStore((state) => state.installing);
  const blocked = useUpdateBlockers().length > 0;
  // Development builds and the beta channel are labeled; stable keeps the plain title.
  const edition = import.meta.env.DEV ? ' - dev' : beta ? ' - Beta' : '';

  useEffect(() => {
    if (!isTauriEnvironment()) return;
    let unlisten: (() => void) | undefined;
    (async () => {
      const { getCurrentWindow } = await import('@tauri-apps/api/window');
      const win = getCurrentWindow();
      setIsMaximized(await win.isMaximized());
      unlisten = await win.onResized(async () => {
        setIsMaximized(await win.isMaximized());
      });
    })();
    return () => unlisten?.();
  }, []);

  const native = isTauriEnvironment();
  if (!native && !center) return null;

  type Win = ReturnType<typeof import('@tauri-apps/api/window')['getCurrentWindow']>;

  const withWindow = async (fn: (win: Win) => Promise<void>) => {
    const { getCurrentWindow } = await import('@tauri-apps/api/window');
    await fn(getCurrentWindow());
  };

  return (
    <div
      data-tauri-drag-region
      className={`app-titlebar${isMac ? ' app-titlebar-mac' : ''}${center ? ' app-titlebar-workspace' : ''}`}
    >
      {/* On macOS the left edge sits under the native traffic lights (drawn by
          the OS via titleBarStyle: Overlay). With workspace controls in the
          centre, the app name moves to the left column. */}
      <div className="app-titlebar-left" data-tauri-drag-region>
        {center && (
          <div className="app-titlebar-label" data-tauri-drag-region>
            <img src="/mascot.svg" alt="" aria-hidden="true" className="size-3.5" />
            <span>Jackalope{edition}</span>
          </div>
        )}
        {history && (
          // biome-ignore lint/a11y/useSemanticElements: a fieldset would add form semantics to window chrome.
          <div
            className="app-titlebar-history"
            role="group"
            aria-label="Page history"
            onMouseDown={(event) => event.stopPropagation()}
            onDoubleClick={(event) => event.stopPropagation()}
          >
            <Tooltip content={withShortcut('Back', shortcuts.back)}>
              <button
                type="button"
                className="app-titlebar-history-step"
                aria-label="Back"
                disabled={!history.back}
                onClick={history.back}
              >
                <ArrowLeft size={14} aria-hidden="true" />
              </button>
            </Tooltip>
            <Tooltip content={withShortcut('Forward', shortcuts.forward)}>
              <button
                type="button"
                className="app-titlebar-history-step"
                aria-label="Forward"
                disabled={!history.forward}
                onClick={history.forward}
              >
                <ArrowRight size={14} aria-hidden="true" />
              </button>
            </Tooltip>
          </div>
        )}
      </div>
      {center ? (
        <div className="app-titlebar-center">{center}</div>
      ) : (
        <div className="app-titlebar-label" data-tauri-drag-region>
          <img src="/mascot.svg" alt="" aria-hidden="true" className="size-3.5" />
          <span>Jackalope{edition}</span>
        </div>
      )}
      <div className="app-titlebar-controls">
        {updateReady && (
          <Tooltip
            content={
              blocked
                ? 'Downloaded. Finish or stop active tasks to restart.'
                : 'The update is downloaded. Jackalope reopens in a few seconds.'
            }
          >
            <button
              type="button"
              className="app-titlebar-update"
              disabled={updating}
              aria-busy={updating}
              onMouseDown={(event) => event.stopPropagation()}
              onDoubleClick={(event) => event.stopPropagation()}
              onClick={() => {
                const update = useUpdateStore.getState();
                // Installing refuses while tasks hold their workspaces; show which ones instead.
                if (blocked) update.showDetails(true);
                else void update.install();
              }}
            >
              <RotateCw size={12} aria-hidden="true" />
              {updating ? 'Restarting…' : 'Restart to update'}
            </button>
          </Tooltip>
        )}
        {themePicker && showThemePicker && <ArcColorPicker variant="titlebar" />}
        {settings && (
          <Tooltip content={withShortcut('Settings', shortcuts.settings)}>
            <button
              type="button"
              className="app-titlebar-button"
              aria-label="Settings"
              aria-current={settings.current ? 'page' : undefined}
              onMouseDown={(event) => event.stopPropagation()}
              onDoubleClick={(event) => event.stopPropagation()}
              onClick={settings.open}
            >
              <Settings2 size={16} />
            </button>
          </Tooltip>
        )}
        <Menu.Root>
          <Tooltip content="Help and community">
            <Menu.Trigger asChild>
              <button
                type="button"
                className={`app-titlebar-button app-titlebar-help ${isMac ? 'app-titlebar-help-last' : ''}`}
                aria-label="Help and community"
                onMouseDown={(event) => event.stopPropagation()}
                onDoubleClick={(event) => event.stopPropagation()}
              >
                <LifeBuoy size={16} />
              </button>
            </Menu.Trigger>
          </Tooltip>
          <Menu.Portal>
            <Menu.Content className="workspace-menu min-w-52" align="end" sideOffset={8}>
              <Menu.Item className="workspace-menu-item" onSelect={() => void openHelp()}>
                <LifeBuoy size={16} aria-hidden="true" />
                Help Center
              </Menu.Item>
              <Menu.Item
                className="workspace-menu-item"
                onSelect={() => void openExternalUrl(DISCORD_URL)}
              >
                <DiscordIcon size={16} aria-hidden="true" />
                Join the Discord
              </Menu.Item>
              {workspaceHelp && (
                <>
                  <Menu.Item className="workspace-menu-item" onSelect={workspaceHelp.feedback}>
                    <Megaphone size={16} aria-hidden="true" />
                    Send feedback
                  </Menu.Item>
                  <Menu.Separator className="menu-separator" />
                  <Menu.Item className="workspace-menu-item" onSelect={workspaceHelp.shortcuts}>
                    <Keyboard size={16} aria-hidden="true" />
                    Keyboard shortcuts
                  </Menu.Item>
                </>
              )}
            </Menu.Content>
          </Menu.Portal>
        </Menu.Root>
        {native && !isMac && (
          <>
            <button
              type="button"
              className="app-titlebar-button"
              aria-label="Minimize window"
              onMouseDown={(event) => event.stopPropagation()}
              onClick={() => withWindow((win) => win.minimize())}
            >
              <Minus size={14} />
            </button>
            <button
              type="button"
              className="app-titlebar-button"
              aria-label={isMaximized ? 'Restore window' : 'Maximize window'}
              onMouseDown={(event) => event.stopPropagation()}
              onClick={() => withWindow((win) => win.toggleMaximize())}
            >
              <Square size={11} />
            </button>
            <button
              type="button"
              className="app-titlebar-button app-titlebar-button-close"
              aria-label="Close window"
              onMouseDown={(event) => event.stopPropagation()}
              onClick={() => withWindow((win) => win.close())}
            >
              <X size={14} />
            </button>
          </>
        )}
      </div>
    </div>
  );
}
