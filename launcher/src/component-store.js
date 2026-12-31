// Mod loader store helpers: owns component status refresh, check, update, auto-update toggle, and "Later" dismissal.
import { listen } from '@tauri-apps/api/event';
import { api } from './api.js';
import { t } from './i18n.js';
import { loaderUpdatedText, saveDismissed } from './mod-loader-model.js';
import { store } from './store.js';
import { errText, toast } from './ui/index.js';

export const componentStore = {
  async start() {
    const on = (event, fn) => listen(event, (ev) => fn(ev.payload)).catch((e) => console.error(event, e));
    await Promise.all([
      on('component-status', (list) => store.patch({ components: Array.isArray(list) ? list : [] }, 'components')),
      on('component-updated', (p) => {
        const line = loaderUpdatedText(p);
        if (!line) return;
        toast(line, 'ok');
        store.notifyActivity({ kind: 'mod-loader-update', gameId: p.game_id, tone: 'ok', title: line, url: p.url || '' });
      }),
    ]);
    await Promise.all([
      componentStore.refresh(),
      api.getConfig().then((c) => {
        if (c) store.patch({ modLoadersAutoUpdate: c.mod_loaders_auto_update !== false }, 'config');
      }, () => {}),
    ]);
  },

  async refresh() {
    try {
      const list = await api.componentsStatus();
      store.patch({ components: Array.isArray(list) ? list : [] }, 'components');
    } catch (e) {
      console.warn('components_status', e);
    }
  },

  async check(id, { quiet = false } = {}) {
    try {
      await api.componentCheck({ id });
    } catch (e) {
      if (!quiet) toast(errText(e), 'error');
    }
    await componentStore.refresh();
  },

  async update(id) {
    try {
      await api.componentUpdate({ id });
    } catch (e) {
      toast(errText(e), 'error');
    }
    await componentStore.refresh();
  },

  async setAutoUpdate(on) {
    const prev = store.state.modLoadersAutoUpdate;
    store.patch({ modLoadersAutoUpdate: !!on }, 'config');
    try {
      const fresh = await api.getConfig();
      await api.saveConfig({ config: { ...fresh, mod_loaders_auto_update: !!on } });
      if (on) {
        for (const c of store.state.components || []) {
          if (c.applicable && (c.state === 'available' || (c.state === 'check_failed' && c.available_version))) {
            componentStore.check(c.id, { quiet: true });
          }
        }
      }
      toast(t('Saved'), 'ok');
    } catch (e) {
      store.patch({ modLoadersAutoUpdate: prev }, 'config');
      toast(errText(e), 'error');
    }
  },

  dismiss(id, version) {
    store.patch({ componentDismissed: saveDismissed(id, version) }, 'notices');
  },
};
