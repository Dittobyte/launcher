// Pure Activity model: derives live running tasks across all games from store.state (no second source of truth),
// observes store transitions to record everything that ended since launcher start, and computes top-bar badge state.
// No DOM and no Tauri imports, so Node can run it directly (scripts/test-activity-model.mjs).
import { language, num, t } from './i18n.js';
import { fromBackend } from './backend-text.js';
import { canCancelUpdate, gamePhase, memoryText, needsFinish, setupOverallPct, setupStepText } from './action.js';
import { busy as zonithBusy, playable as zonithPlayable, updateAction as zonithUpdateAction } from './zonith-model.js';
import { crestTask, playable as crestPlayable, preparing as crestPreparing } from './crest-model.js';
import { ceusTask, playable as ceusPlayable, preparing as ceusPreparing } from './ceus-model.js';

const MAX_ITEMS = 50;

const pctOf = (p) => (p?.total ? Math.min(100, Math.floor((100 * p.done) / p.total)) : null);

function gameNameOf(games, id, fallback) {
  return games.find((g) => g.id === id)?.name || fallback;
}

/**
 * Derives ALL currently running tasks across all games directly from `store.state`.
 * Returns an array of task descriptors with progress and Pause/Cancel capability.
 */
export function deriveRunningTasks(s, games = []) {
  if (!s) return [];
  const tasks = [];
  const recompiaName = gameNameOf(games, 'recompia', 'Recompia');
  const zonithName = gameNameOf(games, 'zonith', 'Zonith');

  if (s.update) {
    const phase = s.update.phase;
    const pct = ['restart', 'wait'].includes(phase) ? null : pctOf(s.update);
    const detail = phase === 'wait'
      ? t('Update ready: close the game to install it')
      : phase === 'prepare' && s.update.total
        ? t('{done} of {total}', { done: num(s.update.done), total: num(s.update.total) })
        : '';
    tasks.push({
      id: 'recompia:update',
      kind: 'update',
      gameId: 'recompia',
      gameName: recompiaName,
      label: s.task?.kind === 'update' ? s.task.label : t('Updating'),
      detail,
      pct,
      short: pct == null ? '' : `${pct}%`,
      cancel: canCancelUpdate(s) ? { id: 'cancel-update', label: t('Cancel'), icon: 'x' } : null,
      open: { gameId: 'recompia', tab: 'overview' },
    });
  }

  if (s.setup?.progress?.state === 'running') {
    const p = s.setup.progress;
    const pct = setupOverallPct(p);
    tasks.push({
      id: 'recompia:setup',
      kind: 'setup',
      gameId: 'recompia',
      gameName: recompiaName,
      label: t('Setting up'),
      detail: fromBackend(p.message) || setupStepText(p),
      pct,
      short: pct == null ? setupStepText(p) : `${pct}%`,
      cancel: { id: 'pause-setup', label: t('Pause'), icon: 'pause' },
      open: { gameId: 'recompia', tab: 'overview' },
    });
  }

  if (s.unpack) {
    const pct = pctOf(s.unpack);
    tasks.push({
      id: 'recompia:unpack',
      kind: 'unpack',
      gameId: 'recompia',
      gameName: recompiaName,
      label: t('Unpacking game files'),
      detail: s.unpack.file || '',
      pct,
      short: pct == null ? '' : `${pct}%`,
      cancel: { id: 'cancel-unpack', label: t('Cancel'), icon: 'x' },
      open: { gameId: 'recompia', tab: 'overview' },
    });
  }

  if (s.dlss) {
    const pct = pctOf(s.dlss);
    tasks.push({
      id: 'recompia:dlss',
      kind: 'dlss',
      gameId: 'recompia',
      gameName: recompiaName,
      label: t('Downloading DLSS'),
      detail: fromBackend(s.dlss.message) || '',
      pct,
      short: pct == null ? '' : `${pct}%`,
      cancel: null,
      open: { gameId: 'recompia', tab: 'settings', params: { row: 'dlss_file' } },
    });
  }

  if (s.repack) {
    const pct = pctOf(s.repack);
    const expanding = s.repack.kind === 'expand';
    tasks.push({
      id: 'recompia:repack',
      kind: 'repack',
      gameId: 'recompia',
      gameName: recompiaName,
      label: expanding ? t('Unpacking shaders') : t('Packing shaders'),
      detail: s.repack.total ? t('{done} of {total}', { done: num(s.repack.done), total: num(s.repack.total) }) : '',
      pct,
      short: pct == null ? '' : `${pct}%`,
      cancel: { id: 'cancel-repack', label: t('Cancel'), icon: 'x' },
      open: { gameId: 'recompia', tab: 'settings', params: { row: 'shader_storage' } },
    });
  }

  if (zonithBusy(s.zonith)) {
    const job = s.zonith.job;
    const pct = job.pct == null ? null : Math.max(0, Math.min(100, Math.round(job.pct)));
    tasks.push({
      id: 'zonith:download',
      kind: 'download',
      gameId: 'zonith',
      gameName: zonithName,
      label: job.state === 'unpack' ? t('Unpacking Zonith') : t('Downloading Zonith'),
      detail: '',
      pct,
      short: pct == null ? '' : `${pct}%`,
      cancel: { id: 'cancel-zonith', label: t('Cancel'), icon: 'x' },
      open: { gameId: 'zonith', tab: 'overview' },
    });
  }

  for (const [gameId, name, task, preparing] of [
    ['crest', 'Crest', crestTask, crestPreparing],
    ['ceus', 'Ceus Legends', ceusTask, ceusPreparing],
  ]) {
    const state = s[gameId];
    const active = task(state);
    if (!active) continue;
    const isPrep = preparing(state);
    tasks.push({
      id: gameId + (isPrep ? ':prepare' : ':download'),
      kind: isPrep ? 'setup' : 'download',
      gameId,
      gameName: gameNameOf(games, gameId, name),
      label: active.label,
      detail: isPrep ? fromBackend(state.prepare.message) || '' : '',
      pct: active.pct,
      short: active.pct == null ? '' : String(active.pct) + '%',
      cancel: { id: 'cancel-' + gameId, label: t('Cancel'), icon: 'x' },
      open: { gameId, tab: 'overview' },
    });
  }

  const world = s.coop?.status;
  if (world?.running) {
    const stopping = !!(world.stopping || s.coop.stopPending);
    tasks.push({
      id: 'recompia:world',
      kind: 'server',
      gameId: 'recompia',
      gameName: recompiaName,
      label: stopping ? t('Stopping...') : world.ready ? t('Your world is open') : t('Server starting'),
      detail: world.saveFails ? t('The world is not being saved.') : worldNameFor(s.coop, world.worldDir),
      pct: null,
      short: '',
      steady: world.ready && !stopping,   // open until it is stopped: no progress to show
      cancel: stopping ? null : { id: 'stop-world', label: t('Stop server'), icon: 'x' },
      open: { gameId: 'recompia', tab: 'overview', mode: 'coop' },
    });
  }

  for (const c of s.components ?? []) {
    if (!c?.applicable || c.state !== 'updating') continue;
    const pct = c.pct == null ? null : Math.max(0, Math.min(100, Math.round(c.pct)));
    tasks.push({
      id: `component:${c.id}`,
      kind: 'mod-loader',
      gameId: c.game_id,
      gameName: gameNameOf(games, c.game_id, c.game_id),
      label: t('Updating {name}', { name: c.name }),
      detail: '',
      pct,
      short: pct == null ? '' : `${pct}%`,
      cancel: null,
      open: { gameId: c.game_id, tab: 'mods' },
    });
  }

  return tasks;
}

/** Formats an activity timestamp as a short local clock time (e.g. "14:32" or "2:32 PM"). */
export function formatActivityTime(ts, langCode = language) {
  if (!ts) return '';
  try {
    return new Date(ts).toLocaleTimeString(langCode, { hour: 'numeric', minute: '2-digit' });
  } catch {
    return '';
  }
}

function crashLogFile(game) {
  const files = game?.files ?? [];
  const freshCrash = files.find((f) => f.fresh && f.name !== 'pkp.log');
  if (freshCrash) return freshCrash.name;
  const anyFile = files.find((f) => f.name === 'pkp.log') || files[0];
  return anyFile?.name || '';
}

function worldNameFor(coop, worldDir) {
  if (!worldDir) return '';
  const match = (coop?.worlds ?? []).find((w) => w.path === worldDir);
  if (match?.name) return match.name;
  const parts = String(worldDir).replace(/\\/g, '/').split('/').filter(Boolean);
  return parts[parts.length - 1] || worldDir;
}

/**
 * Observes store state changes and builds the session's Activity log from existing store events.
 * Reading or marking items seen never mutates store.state (so Overview keeps its crash/error blocks).
 */
export function createActivityTracker({ now = () => Date.now(), games = () => [] } = {}) {
  let seq = 0;
  let seenSeq = 0;
  let items = [];

  const prev = {
    initialized: false,
    setupState: null,
    updateActive: false,
    updateError: null,
    appUpdatedSeen: false,
    unpackActive: false,
    dlssActive: false,
    repackActive: false,
    repackKind: null,
    zonithJobState: null,
    ceusJobState: null,
    ceusPrepareState: null,
    ceusPlayError: null,
    crestJobState: null,
    crestPrepareState: null,
    crashSig: '',
    playError: null,
    zonithPlayError: null,
    crestPlayError: null,
    coopRunning: false,
    coopWorldDir: '',
    eventSeq: 0,
  };

  function gName(id, fallback) {
    return gameNameOf(games(), id, fallback);
  }

  function push(entry) {
    const idNum = ++seq;
    items.unshift({
      id: `act-${idNum}`,
      seq: idNum,
      at: entry.at ?? now(),
      kind: entry.kind || 'info',
      gameId: entry.gameId || '',
      gameName: entry.gameName || '',
      tone: entry.tone || 'info', // 'ok' | 'info' | 'warn' | 'error'
      title: entry.title || '',
      detail: entry.detail || '',
      action: entry.action || null,
    });
    if (items.length > MAX_ITEMS) items = items.slice(0, MAX_ITEMS);
  }

  function handleActivityEvent(ev, s) {
    if (!ev || !ev.seq || ev.seq <= prev.eventSeq) return;
    prev.eventSeq = ev.seq;

    switch (ev.kind) {
      case 'backup': {
        const isWorld = !!ev.worldDir;
        push({
          kind: 'backup',
          gameId: ev.gameId || 'recompia',
          gameName: gName(ev.gameId || 'recompia', 'Recompia'),
          tone: ev.tone || 'ok',
          title: ev.title || (isWorld ? t('World backup created') : t('Backup made')),
          detail: ev.detail || '',
          at: ev.at,
          action: isWorld
            ? { id: 'open-world', label: t('Open'), icon: 'globe', payload: { path: ev.worldDir, name: ev.worldName || '' } }
            : { id: 'open-saves', label: t('Open Saves'), icon: 'folder-open' },
        });
        break;
      }
      case 'mod-update': {
        push({
          kind: 'mod-update',
          gameId: 'recompia',
          gameName: gName('recompia', 'Recompia'),
          tone: ev.tone || 'ok',
          title: ev.title || t('Mods updated'),
          detail: ev.detail || '',
          at: ev.at,
          action: { id: 'open-mods', label: t('Open'), icon: 'puzzle' },
        });
        break;
      }
      case 'mod-loader-update': {
        const gameId = ev.gameId || 'recompia';
        push({
          kind: 'mod-loader',
          gameId,
          gameName: gName(gameId, gameId),
          tone: ev.tone || 'ok',
          title: ev.title || t('Mod loader updated'),
          detail: ev.detail || '',
          at: ev.at,
          action: ev.url
            ? { id: 'open-link', label: t('What changed'), icon: 'external-link', payload: { url: ev.url } }
            : { id: 'open-game', label: t('Open'), icon: 'puzzle', payload: { gameId, tab: 'mods' } },
        });
        break;
      }
      case 'repack': {
        push({
          kind: 'repack',
          gameId: 'recompia',
          gameName: gName('recompia', 'Recompia'),
          tone: ev.tone || 'ok',
          title: ev.title || t('Shader files packed'),
          detail: ev.detail || '',
          at: ev.at,
          action: ev.tone === 'error'
            ? { id: ev.expand ? 'retry-expand' : 'retry-compact', label: t('Try again'), icon: 'refresh-cw' }
            : s.app?.readiness?.kind === 'ready'
              ? { id: 'play-recompia', label: t('Play'), icon: 'play' }
              : { id: 'open-recompia-files', label: t('Open'), icon: 'hard-drive' },
        });
        break;
      }
      case 'ceus-exit':
        push({
          kind: 'crash', gameId: 'ceus', gameName: gName('ceus', 'Ceus Legends'), tone: 'error',
          title: t('The game stopped unexpectedly'), detail: ev.detail || '', at: ev.at,
          action: { id: 'play-ceus', label: t('Try again'), icon: 'play' },
        });
        break;
      case 'crest-exit': {
        push({
          kind: 'crash',
          gameId: 'crest',
          gameName: gName('crest', 'Crest'),
          tone: 'error',
          title: ev.title || t('Crest stopped unexpectedly'),
          detail: ev.detail || '',
          at: ev.at,
          action: ev.needsSetup
            ? { id: 'retry-crest-prepare', label: t('Set up again'), icon: 'wrench' }
            : { id: 'retry-crest-play', label: t('Try again'), icon: 'play' },
        });
        break;
      }
      case 'update-check': {
        push({
          kind: 'update',
          gameId: ev.gameId || '',
          gameName: ev.gameName || '',
          tone: ev.tone || 'info',
          title: ev.title || t('Checked for updates'),
          detail: ev.detail || '',
          at: ev.at,
          action: ev.action || null,
        });
        break;
      }
      case 'custom': {
        push(ev);
        break;
      }
    }
  }

  function observe(s) {
    if (!s) return;
    const before = items.length;
    const first = !prev.initialized;

    // 1. After-update launcher restart
    if (s.app?.updated && !prev.appUpdatedSeen) {
      prev.appUpdatedSeen = true;
      const needs = needsFinish(s.app?.readiness?.kind);
      push({
        kind: 'update',
        gameId: 'recompia',
        gameName: gName('recompia', 'Recompia'),
        tone: 'ok',
        title: s.app.updated_launcher
          ? t('Launcher updated to {version}', { version: s.app.launcher_version })
          : t('Updated to {version}', { version: s.app.version }),
        action: s.app.updated_launcher ? null : needs
          ? { id: 'retry-setup', label: t('Finish update'), icon: 'wrench' }
          : s.app?.readiness?.kind === 'ready'
            ? { id: 'play-recompia', label: t('Play'), icon: 'play' }
            : null,
      });
    }

    // 2. Recompia setup transitions
    const setupState = s.setup?.progress?.state ?? null;
    if (prev.setupState === 'running' && setupState && setupState !== 'running') {
      const msg = fromBackend(s.setup?.progress?.message) || '';
      if (setupState === 'done') {
        push({
          kind: 'setup',
          gameId: 'recompia',
          gameName: gName('recompia', 'Recompia'),
          tone: 'ok',
          title: t('Setup finished'),
          action: s.app?.readiness?.kind === 'ready'
            ? { id: 'play-recompia', label: t('Play'), icon: 'play' }
            : { id: 'open-game', label: t('Open'), icon: 'chevron-right', payload: { gameId: 'recompia' } },
        });
      } else if (setupState === 'error') {
        push({
          kind: 'setup',
          gameId: 'recompia',
          gameName: gName('recompia', 'Recompia'),
          tone: 'error',
          title: t('Setup stopped with an error'),
          detail: msg.split('\n')[0] || '',
          action: { id: 'show-setup-log', label: t('Show log'), icon: 'file-text' },
        });
      } else if (setupState === 'cancelled') {
        push({
          kind: 'setup',
          gameId: 'recompia',
          gameName: gName('recompia', 'Recompia'),
          tone: 'warn',
          title: t('Setup paused'),
          action: { id: 'retry-setup', label: t('Try again'), icon: 'refresh-cw' },
        });
      }
    }
    prev.setupState = setupState;

    // 3. Recompia self-update transitions
    const updateActive = !!s.update;
    if (prev.updateActive && !updateActive) {
      if (s.updateError) {
        push({
          kind: 'update',
          gameId: 'recompia',
          gameName: gName('recompia', 'Recompia'),
          tone: 'error',
          title: t('The update did not finish'),
          detail: s.updateError,
          action: { id: 'retry-update', label: t('Try again'), icon: 'refresh-cw' },
        });
      } else {
        push({
          kind: 'update',
          gameId: 'recompia',
          gameName: gName('recompia', 'Recompia'),
          tone: 'info',
          title: t('Update cancelled'),
          action: s.news?.update ? { id: 'retry-update', label: t('Try again'), icon: 'refresh-cw' } : null,
        });
      }
    } else if (s.updateError && s.updateError !== prev.updateError && !updateActive && !first) {
      push({
        kind: 'update',
        gameId: 'recompia',
        gameName: gName('recompia', 'Recompia'),
        tone: 'error',
        title: t('The update did not finish'),
        detail: s.updateError,
        action: { id: 'retry-update', label: t('Try again'), icon: 'refresh-cw' },
      });
    }
    prev.updateActive = updateActive;
    prev.updateError = s.updateError ?? null;

    // 4. Recompia unpack & DLSS transitions
    const unpackActive = !!s.unpack;
    if (prev.unpackActive && !unpackActive) {
      push({
        kind: 'download',
        gameId: 'recompia',
        gameName: gName('recompia', 'Recompia'),
        tone: 'ok',
        title: t('Game files unpacked'),
        action: { id: 'open-game', label: t('Open'), icon: 'chevron-right', payload: { gameId: 'recompia' } },
      });
    }
    prev.unpackActive = unpackActive;

    const dlssActive = !!s.dlss;
    if (prev.dlssActive && !dlssActive) {
      push({
        kind: 'download',
        gameId: 'recompia',
        gameName: gName('recompia', 'Recompia'),
        tone: 'ok',
        title: t('DLSS finished'),
        action: { id: 'open-dlss', label: t('Open'), icon: 'sliders-horizontal' },
      });
    }
    prev.dlssActive = dlssActive;

    // 5. Zonith download/unpack transitions
    const zState = s.zonith?.job?.state ?? null;
    if (['download', 'unpack'].includes(prev.zonithJobState) && zState && !['download', 'unpack'].includes(zState)) {
      if (zState === 'done') {
        const canPlay = zonithPlayable(s.zonith) && !zonithUpdateAction(s.zonith);
        push({
          kind: 'download',
          gameId: 'zonith',
          gameName: gName('zonith', 'Zonith'),
          tone: 'ok',
          title: canPlay ? t('Zonith is ready to play') : t('Zonith downloaded'),
          action: canPlay
            ? { id: 'play-zonith', label: t('Play'), icon: 'play' }
            : { id: 'open-game', label: t('Open'), icon: 'chevron-right', payload: { gameId: 'zonith' } },
        });
      } else if (zState === 'error') {
        push({
          kind: 'download',
          gameId: 'zonith',
          gameName: gName('zonith', 'Zonith'),
          tone: 'error',
          title: t('The Zonith download did not finish'),
          detail: s.zonith?.job?.message || '',
          action: { id: 'retry-zonith', label: t('Try again'), icon: 'refresh-cw' },
        });
      } else if (zState === 'cancelled') {
        push({
          kind: 'download',
          gameId: 'zonith',
          gameName: gName('zonith', 'Zonith'),
          tone: 'info',
          title: t('Download cancelled'),
          action: { id: 'retry-zonith', label: t('Try again'), icon: 'refresh-cw' },
        });
      }
    }
    prev.zonithJobState = zState;

    // 6-7. Both games download a release and then prepare the player's game files.
    for (const [gameId, name, playable] of [['crest', 'Crest', crestPlayable], ['ceus', 'Ceus Legends', ceusPlayable]]) {
      const game = s[gameId];
      const gameName = gName(gameId, name);
      const completed = () => playable(game)
        ? { id: 'play-' + gameId, label: t('Play'), icon: 'play' }
        : { id: 'open-game', label: t('Open'), icon: 'chevron-right', payload: { gameId } };
      const retry = (what) => ({ id: 'retry-' + gameId + '-' + what, label: t('Try again'), icon: 'refresh-cw' });
      const jobState = game?.job?.state ?? null;
      const downloading = ['download', 'unpack'].includes(prev[gameId + 'JobState']);
      if (downloading && ['done', 'error', 'cancelled'].includes(jobState)) {
        const done = jobState === 'done';
        const error = jobState === 'error';
        const success = gameId === 'crest' ? t('Crest downloaded') : t('Downloaded');
        const failure = gameId === 'crest' ? t('The Crest download did not finish') : t('The {name} download did not finish.', { name });
        push({
          kind: 'download', gameId, gameName,
          tone: done ? 'ok' : error ? 'error' : 'info',
          title: done ? success : error ? failure : t('Download cancelled'),
          detail: error ? fromBackend(game.job.message) || '' : '',
          action: done ? completed() : retry('download'),
        });
      }
      prev[gameId + 'JobState'] = jobState;

      const setupState = game?.prepare?.state ?? null;
      if (prev[gameId + 'PrepareState'] === 'running' && ['done', 'error', 'cancelled'].includes(setupState)) {
        const done = setupState === 'done';
        const error = setupState === 'error';
        push({
          kind: 'setup', gameId, gameName,
          tone: done ? 'ok' : error ? 'error' : 'warn',
          title: done ? t('Setup finished') : error ? t('Setup stopped with an error') : t('Setup paused'),
          detail: error ? fromBackend(game.prepare.message) || '' : '',
          action: done ? completed() : retry('prepare'),
        });
      }
      prev[gameId + 'PrepareState'] = setupState;
    }

    // 8. Recompia crashes (recorded once per crash; reading in Activity never removes it from Overview)
    if (s.game?.state === 'exited' && s.game.crashed) {
      const sig = `${s.game.code ?? ''}:${s.game.message ?? ''}`;
      if (sig !== prev.crashSig) {
        prev.crashSig = sig;
        const logFile = crashLogFile(s.game);
        push({
          kind: 'crash',
          gameId: 'recompia',
          gameName: gName('recompia', 'Recompia'),
          tone: 'error',
          title: s.game.cause === 'memory' ? t('Not enough memory to start the game') : t('The game stopped unexpectedly'),
          detail: s.game.cause === 'memory' ? memoryText() : fromBackend(s.game.message) || '',
          action: logFile
            ? { id: 'show-game-log', label: t('Show log'), icon: 'file-text', payload: { file: logFile } }
            : { id: 'open-game', label: t('Open'), icon: 'chevron-right', payload: { gameId: 'recompia' } },
        });
      }
    } else if (gamePhase(s.game) === 'running') {
      prev.crashSig = '';
    }

    // 9. Play errors
    if (s.playError && s.playError !== prev.playError) {
      push({
        kind: 'play-error',
        gameId: 'recompia',
        gameName: gName('recompia', 'Recompia'),
        tone: 'error',
        title: t('Could not start the game'),
        detail: s.playError,
        action: { id: 'play-recompia', label: t('Try again'), icon: 'play', payload: { solo: true } },
      });
    }
    prev.playError = s.playError ?? null;

    if (s.zonithPlayError && s.zonithPlayError !== prev.zonithPlayError) {
      push({
        kind: 'play-error',
        gameId: 'zonith',
        gameName: gName('zonith', 'Zonith'),
        tone: 'error',
        title: t('Could not start the game'),
        detail: s.zonithPlayError,
        action: { id: 'play-zonith', label: t('Try again'), icon: 'play' },
      });
    }
    prev.zonithPlayError = s.zonithPlayError ?? null;

    for (const [gameId, name] of [['crest', 'Crest'], ['ceus', 'Ceus Legends']]) {
      const key = gameId + 'PlayError';
      if (s[key] && s[key] !== prev[key]) {
        push({
          kind: 'play-error', gameId, gameName: gName(gameId, name),
          tone: 'error', title: t('Could not start the game'), detail: s[key],
          action: { id: 'play-' + gameId, label: t('Try again'), icon: 'play' },
        });
      }
      prev[key] = s[key] ?? null;
    }

    // 10. Co-op world server stopped
    const coopRunning = !!s.coop?.status?.running;
    const coopWorldDir = s.coop?.status?.worldDir || prev.coopWorldDir;
    if (prev.coopRunning && !coopRunning) {
      const code = s.coop?.status?.exitCode;
      const failed = code != null && code !== 0;
      const wName = worldNameFor(s.coop, coopWorldDir);
      push({
        kind: 'server',
        gameId: 'recompia',
        gameName: gName('recompia', 'Recompia'),
        tone: failed ? 'error' : 'info',
        title: failed
          ? t('World server stopped (code {code})', { code })
          : t('World server stopped'),
        detail: wName,
        action: {
          id: 'open-world',
          label: failed ? t('Show log') : t('Open'),
          icon: failed ? 'file-text' : 'globe',
          payload: { path: coopWorldDir, name: wName },
        },
      });
    }
    prev.coopRunning = coopRunning;
    if (coopRunning && s.coop?.status?.worldDir) prev.coopWorldDir = s.coop.status.worldDir;

    // 11. Explicit store activity events (backups made, mod updates, repack exact outcome, crest exits)
    if (s.activityEvent) {
      handleActivityEvent(s.activityEvent, s);
    }

    // 12. Fallback repack transition (if a repack ended without an explicit activityEvent)
    const repackActive = !!s.repack;
    if (prev.repackActive && !repackActive && (!s.activityEvent || s.activityEvent.kind !== 'repack')) {
      const expanding = prev.repackKind === 'expand';
      push({
        kind: 'repack',
        gameId: 'recompia',
        gameName: gName('recompia', 'Recompia'),
        tone: 'ok',
        title: expanding ? t('Shader files unpacked') : t('Shader files packed'),
        action: s.app?.readiness?.kind === 'ready'
          ? { id: 'play-recompia', label: t('Play'), icon: 'play' }
          : { id: 'open-recompia-files', label: t('Open'), icon: 'hard-drive' },
      });
    }
    prev.repackActive = repackActive;
    prev.repackKind = s.repack?.kind ?? null;

    prev.initialized = true;
    return items.length > before;
  }

  function markSeen() {
    seenSeq = seq;
  }

  function unseenItems() {
    return items.filter((it) => it.seq > seenSeq);
  }

  function badge(s) {
    const running = deriveRunningTasks(s, games());
    const unseen = unseenItems();
    const hasError = unseen.some((it) => it.tone === 'error');
    const runningCount = running.length;
    const unseenCount = unseen.length;
    const tone = runningCount > 0 ? 'running' : hasError ? 'error' : unseenCount > 0 ? 'unseen' : 'none';
    return {
      active: runningCount > 0 || unseenCount > 0,
      runningCount,
      unseenCount,
      hasError,
      tone,
    };
  }

  return {
    observe,
    markSeen,
    badge,
    get items() { return items; },
    get running() { return []; },
    runningOf: (s) => deriveRunningTasks(s, games()),
  };
}
