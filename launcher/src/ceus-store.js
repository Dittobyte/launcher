// Dittobyte owns Ceus installs, setup and updates. Rust checks for releases on its
// shared schedule and emits ceus-update after refreshing the cache.
import { listen } from '@tauri-apps/api/event';
import { api } from './api.js';
import { fromBackend } from './backend-text.js';
import { playable } from './ceus-model.js';
import { t } from './i18n.js';
import { clearPlayWhenDone, isPlayWhenDone, onJobDone, setPlayWhenDone } from './play-when-done.js';
import { notePlayExit, notePlayFailure, notePlayStart } from './recover.js';
import { store } from './store.js';
import { errText, toast } from './ui.js';

const current = () => store.state.ceus ?? {};
const patch = (fields) => store.patch(fields, 'ceus');
let lastRequest = 0;
let lastEvent = 0;
let lastLookup = 0;

async function refresh({ refresh = false, check = false } = {}) {
  const request = ++lastRequest;
  const event = lastEvent;
  if (refresh) lastLookup = request;
  try {
    const status = await api.ceusStatus({ refresh, check });
    // A release lookup may take longer than a setup step or even a whole game session.
    if (request !== lastRequest) {
      // Never supersede a readiness check after an install with an old network request.
      if (refresh && request === lastLookup) {
        const { releases, latest, release_error } = status;
        const update = current().installed?.tag === status.installed?.tag ? status.update : current().update;
        patch({ ceus: { ...current(), releases, latest, release_error, update } });
      }
      return false;
    }
    if (event !== lastEvent) {
      const { job, prepare, running } = current();
      Object.assign(status, { job, prepare, running });
    }
    patch({ ceus: status });
    return true;
  } catch (e) {
    if (request === lastRequest) patch({ ceus: { ...current(), error: errText(e) } });
    return false;
  }
}

async function progress(field, p) {
  ++lastEvent;
  patch({ ceus: { ...current(), [field]: p } });
  if (['download', 'unpack', 'running'].includes(p.state)) return;
  const download = field === 'job';
  const jobKey = download ? 'ceus:download' : 'ceus:prepare';
  if (p.state === 'error') {
    const fallback = download ? t('The {name} download did not finish.', { name: 'Ceus Legends' }) : t('Setup stopped with an error');
    toast(fromBackend(p.message) || fallback, 'error');
  } else if (!download && p.state === 'done') {
    toast(t('Setup finished'), 'ok');
  }
  const checked = await refresh({ check: true });
  if (!isPlayWhenDone(jobKey)) return;
  const failed = !checked || p.state !== 'done';
  // Only carry an explicit Update and play request through a required rebuild.
  if (download && !failed && current().rebuild && !store.state.ceusStarting) {
    clearPlayWhenDone(jobKey);
    setPlayWhenDone('ceus:prepare', true);
    return ceusStore.prepare({ rebuild: true });
  }
  onJobDone({
    gameId: 'ceus', jobKey, failed,
    playableCheck: () => playable(current()) && !store.state.ceusStarting,
    launch: () => ceusStore.play(),
  });
}

function gameEvent(p) {
  ++lastEvent;
  const running = p.state === 'running';
  const crashed = !running && (p.code !== 0 || !!p.message);
  const ceusCrash = crashed ? { code: p.code ?? null, message: p.message || '' } : null;
  if (!running) notePlayExit('ceus', current().installed?.tag || '', { crashed });
  patch({ ceus: { ...current(), running }, ceusPlayError: null, ceusCrash });
  if (crashed) store.notifyActivity({ kind: 'ceus-exit', detail: fromBackend(p.message) });
  if (!running) return refresh({ check: true });
}

async function click(action, jobKey) {
  if (store.state.ceusStarting) return;
  patch({ ceusStarting: true });
  try {
    await action();
  } catch (e) {
    if (jobKey) clearPlayWhenDone(jobKey);
    toast(errText(e), 'error');
  } finally {
    patch({ ceusStarting: false });
  }
}

export const ceusStore = {
  async start() {
    const on = (event, fn) => listen(event, (ev) => fn(ev.payload)).catch((e) => console.error(event, e));
    await Promise.all([
      on('ceus-progress', (p) => progress('job', p)),
      on('ceus-prepare', (p) => progress('prepare', p)),
      on('ceus-game', gameEvent),
      on('ceus-update', () => refresh()),
    ]);
    await refresh({ check: true });
    await refresh({ refresh: true });
  },
  refresh,
  cancelSelection: () => click(async () => {
    await api.ceusSetDump({ path: '' });
    await refresh({ check: true });
  }),
  chooseDump: () => click(async () => {
    const path = await api.pickFolder({ title: t('Choose your game dump folder'), start: current().dump || undefined });
    if (!path) return;
    await api.ceusSetDump({ path });
    patch({ ceus: { ...current(), dump: path, prepare: null } });
    await refresh({ check: true });
  }),
  download: ({ playAfter = false } = {}) => click(() => {
    if (playAfter) setPlayWhenDone('ceus:download', true);
    return api.ceusDownload();
  }, 'ceus:download'),
  prepare: ({ rebuild = false } = {}) => click(() => api.ceusPrepare({ rebuild }), 'ceus:prepare'),
  cancel: () => {
    clearPlayWhenDone('ceus:download');
    clearPlayWhenDone('ceus:prepare');
    return api.ceusCancel().catch((e) => toast(errText(e), 'error'));
  },
  play: () => click(async () => {
    const version = current().installed?.tag || '';
    notePlayStart('ceus', version);
    patch({ ceusPlayError: null, ceusCrash: null });
    try {
      await api.ceusPlay();
    } catch (e) {
      notePlayFailure('ceus', version);
      patch({ ceusPlayError: errText(e) });
      refresh({ check: true });
      throw e;
    }
  }),
};
