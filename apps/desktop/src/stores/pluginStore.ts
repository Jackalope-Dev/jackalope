import { describeError } from '@jackalope/contracts/errors';
import { create } from 'zustand';
import { isTauriEnvironment } from '../lib/native/env';
import {
  addMarketplace,
  EMPTY_PLUGINS,
  installPlugin,
  type MarketplaceRequest,
  type PluginScope,
  type PluginsOverview,
  pluginsOverview,
  refreshMarketplaces,
  removeMarketplace,
  setPluginEnabled,
  uninstallPlugin,
} from '../lib/plugins';

/** Marketplaces are fetched again when the last fetch is older than this. */
const STALE_AFTER = 24 * 3_600_000;

type PluginsView = 'installed' | 'browse' | 'marketplaces';

interface PluginState {
  view: PluginsView;
  setView: (view: PluginsView) => void;
  overview: PluginsOverview;
  loaded: boolean;
  /** What is running: `refresh`, `add`, or the id of the install or marketplace changing. */
  busy: string | null;
  error: string;
  /** The browser preview shows sample data; nothing can be changed there. */
  sample: boolean;
  /** Reads saved state, then fetches marketplaces never fetched or older than a day. */
  load: () => Promise<void>;
  refresh: (name?: string) => Promise<void>;
  add: (request: MarketplaceRequest) => Promise<void>;
  removeMarketplace: (name: string) => Promise<void>;
  install: (marketplace: string, plugin: string, scope: PluginScope, hash: string) => Promise<void>;
  uninstall: (id: string) => Promise<void>;
  setEnabled: (id: string, enabled: boolean) => Promise<void>;
  clearError: () => void;
}

export const usePluginStore = create<PluginState>()((set, get) => {
  /** Runs one change and shows its result; rethrows so a dialog can keep itself open. */
  const change = async (busy: string, work: () => Promise<PluginsOverview>) => {
    if (get().sample) throw new Error('Open the desktop app to change plugins.');
    set({ busy, error: '' });
    try {
      set({ overview: await work(), loaded: true });
    } finally {
      set({ busy: null });
    }
  };
  const reported = async (busy: string, work: () => Promise<PluginsOverview>) => {
    try {
      await change(busy, work);
    } catch (error) {
      set({ error: describeError(error) });
    }
  };
  return {
    view: 'installed',
    setView: (view) => set({ view }),
    overview: EMPTY_PLUGINS,
    loaded: false,
    busy: null,
    error: '',
    sample: false,
    load: async () => {
      if (!isTauriEnvironment()) {
        const { SAMPLE_PLUGINS } = await import('../lib/plugins-fixture');
        set({ overview: SAMPLE_PLUGINS, loaded: true, sample: true });
        return;
      }
      if (get().busy) return;
      try {
        const overview = await pluginsOverview();
        set({ overview, loaded: true });
        const stale = overview.marketplaces.some(
          (item) => !item.fetchedAt || Date.now() - Date.parse(item.fetchedAt) > STALE_AFTER,
        );
        if (stale) await reported('refresh', () => refreshMarketplaces());
      } catch (error) {
        set({ error: describeError(error), loaded: true });
      }
    },
    refresh: (name) => reported(name ?? 'refresh', () => refreshMarketplaces(name)),
    add: (request) => change('add', () => addMarketplace(request)),
    removeMarketplace: (name) => change(name, () => removeMarketplace(name)),
    install: (marketplace, plugin, scope, hash) =>
      change(`${plugin}@${marketplace}`, () => installPlugin(marketplace, plugin, scope, hash)),
    uninstall: (id) => change(id, () => uninstallPlugin(id)),
    setEnabled: (id, enabled) => reported(id, () => setPluginEnabled(id, enabled)),
    clearError: () => set({ error: '' }),
  };
});
