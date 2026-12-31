import { api } from '../api.js';
import { t } from '../i18n.js';
import { busy, downloading, playable, preparing } from '../ceus-model.js';
import { ceusStore } from '../ceus-store.js';
import { reportProblem } from '../recover.js';
import { notesOf, versionOf } from '../release-model.js';
import { store } from '../store.js';
import { errText, toast } from '../ui/index.js';
import { renderGameOverview } from './gh-game-overview.js';

let lastJobError = null;
let lastPrepareError = null;
store.subscribe((s) => {
  const c = s.ceus;
  if (!c) return;
  if (c.job?.state === 'error') {
    lastJobError = c.job.message || t('The {name} download did not finish.', { name: 'Ceus Legends' });
  } else if (downloading(c) || c.job?.state === 'done' || c.job?.state === 'cancelled') {
    lastJobError = null;
  }
  if (c.prepare?.state === 'error') {
    lastPrepareError = { ...c.prepare };
  } else if (preparing(c) || c.prepare?.state === 'done' || c.prepare?.state === 'cancelled' || playable(c)) {
    lastPrepareError = null;
  }
});

function formatMb(bytes) {
  if (!bytes) return '';
  const gb = bytes / 2 ** 30;
  return gb >= 1 ? `${gb.toFixed(1)} GB` : `${Math.max(1, Math.round(bytes / 2 ** 20))} MB`;
}

function taskInfo(c) {
  if (downloading(c)) {
    const pct = c.job.pct == null ? null : Math.max(0, Math.min(100, Math.round(c.job.pct)));
    const unpacking = c.job.state === 'unpack';
    const heading = unpacking ? t('Unpacking') : c.installed ? t('Updating') : t('Downloading');
    const message = unpacking
      ? t('Unpacking')
      : c.job.total
        ? `${formatMb(c.job.done ?? 0)} / ${formatMb(c.job.total)}`
        : t('Downloading');
    return {
      kind: c.job.state,
      heading,
      pct,
      message,
      pwdJobKey: c.installed ? 'ceus:download' : '',
      steps: c.installed
        ? { items: [t('Download'), t('Unpack')], current: unpacking ? 1 : 0 }
        : { items: [t('Install'), t('Choose game files'), t('Set up')], current: 0 },
    };
  }
  if (preparing(c)) {
    const pct = c.prepare.pct == null ? null : Math.max(0, Math.min(100, Math.round(c.prepare.pct)));
    return {
      kind: 'prepare',
      heading: t('Setting up'),
      pct,
      message: c.prepare.message || t('Setting up'),
      pwdJobKey: 'ceus:prepare',
      cancelAct: 'cancel',
      steps: { items: [t('Install'), t('Choose game files'), t('Set up')], current: 2 },
    };
  }
  return null;
}

function alertOf(c, starting, s) {
  if (!c) return null;
  if (!c.supported) return { tone: 'info', title: t('Not available'), detail: 'Windows · Linux' };
  const open = { label: t('Open folder'), variant: 'sm', icon: 'folder-open', act: 'open-dir' };
  const choose = { label: t('Choose game files'), variant: 'sm', icon: 'folder', act: 'choose-folder', disabled: starting };
  const retry = (act) => ({ label: t('Try again'), variant: 'sm', icon: 'refresh-cw', act, disabled: starting });
  if (s.ceusCrash || s.ceusPlayError) {
    return {
      tone: 'danger', dismissible: true,
      title: s.ceusCrash ? t('The game stopped unexpectedly') : t('Could not start the game'),
      detail: s.ceusPlayError || s.ceusCrash.message || t('The game closed on its own. Your saves stay as they were.'),
      actions: [retry('play'), open, { label: t('Report this problem'), act: 'report-problem', icon: 'external-link' }],
    };
  }
  if (lastJobError) return {
    tone: 'danger', title: t('The {name} download did not finish.', { name: 'Ceus Legends' }),
    detail: lastJobError, dismissible: true, actions: [retry('download')],
  };
  if (lastPrepareError) return {
    tone: 'danger', title: t('Setup stopped'), detail: lastPrepareError.message,
    path: c.dump, dismissible: true, actions: [retry('prepare'), choose, open],
  };
  if (c.error) return { tone: 'danger', title: t('Not ready'), detail: c.error, actions: [retry('check'), open] };
  if (c.release_error && c.release_error !== 'not_public') return {
    tone: 'danger', title: t('Could not reach GitHub'),
    detail: t('Check the internet connection, then try again.'), actions: [retry('retry')],
  };
  return null;
}

function setupCard(c, starting) {
  if (!c?.supported || c.running) return null;
  if (playable(c)) {
    if (!c.party?.length) return null;
    return {
      title: t('Your team'),
      lines: c.party.map((p) => [p.shiny ? '★' : '', p.name || '#' + p.species, p.egg ? t('Egg') : t('Level {level}', { level: p.level })].filter(Boolean).join(' ')),
    };
  }
  if (!c.installed && !c.latest) return { title: t('Not available yet') };
  const current = !c.installed ? 0 : c.dump || c.rebuild ? 2 : 1;
  const items = [t('Install'), t('Choose game files'), t('Set up')];
  return {
    title: current === 2 && c.update ? t('Update') : items[current],
    lines: current === 2
      ? [c.update ? t('Update first, then run Set up.') : t('Press Set up to build the game from your files.')]
      : [t('You need your own copy of the game. None is included.'), 'Pokémon Legends: Arceus (.nsp / .xci / .nsz / .xcz) + 1.1.1 (.nsp / .nsz) + prod.keys'],
    path: c.dump, steps: { items, current },
    actions: current ? [{ label: t('Choose game files'), variant: current === 1 ? 'primary' : 'sm',
      icon: 'folder', act: 'choose-folder', disabled: starting, focusKey: 'ceus-folder' },
      ...(c.pending ? [{ label: t('Cancel'), act: 'cancel-selection', disabled: starting }] : [])] : [],
  };
}

function factsOf(c, s, ctx) {
  if (!c) return [];
  const rows = [];
  const hasNotes = notesOf(c).length > 0;

  if (!c.installed) {
    if (ctx?.game?.kind) rows.push({ label: t('Kind'), value: ctx.game.kind });
    if (c.latest?.size) rows.push({ label: t('Download'), value: formatMb(c.latest.size) });
    if (c.latest?.tag) rows.push({ label: t('Version'), value: versionOf(c.latest.tag), subpage: hasNotes ? 'notes' : '' });
    if ((!c.supported || c.release_error || !c.latest) && ctx?.game) {
      rows.push({ label: t('Status'), value: ctx.game.status(s).text });
    }
    return rows;
  }

  const ver = versionOf(c.installed.tag);
  if (ver) rows.push({ label: t('Version'), value: ver, subpage: hasNotes ? 'notes' : '' });
  if (c.update && c.latest?.tag) rows.push({ label: t('Latest'), value: versionOf(c.latest.tag) });
  if ((!playable(c) || c.running || busy(c)) && ctx?.game) {
    rows.push({ label: t('Status'), value: ctx.game.status(s).text });
  }
  if (c.dump) {
    rows.push({ label: t('Game files'), value: c.dump, mono: true, title: c.dump });
  }
  return rows;
}

export function render(host, ctx) {
  return renderGameOverview(host, ctx, {
    gameId: 'ceus',
    gameName: 'Ceus Legends',
    status: (s) => s.ceus,
    starting: (s) => s.ceusStarting,
    busy,
    playable,
    canUpdateAndPlay: (c) => !!(playable(c) && c.update && c.latest && !busy(c) && !c.running),
    taskInfo,
    alert: alertOf,
    setupCard,
    facts: factsOf,
    notesSubpage: 'notes',
    onAction(act, _ctx, redraw) {
      switch (act) {
        case 'dismiss-error':
          lastJobError = null;
          lastPrepareError = null;
          if (store.state.ceusPlayError || store.state.ceusCrash) {
            store.patch({ ceusPlayError: null, ceusCrash: null }, 'ceus');
          }
          if (store.state.ceus?.job?.state === 'error' || store.state.ceus?.prepare?.state === 'error') {
            store.patch({
              ceus: {
                ...store.state.ceus,
                job: store.state.ceus.job?.state === 'error' ? null : store.state.ceus.job,
                prepare: store.state.ceus.prepare?.state === 'error' ? null : store.state.ceus.prepare,
              },
            }, 'ceus');
          }
          redraw();
          return;
        case 'report-problem':
          reportProblem('ceus');
          return;
        case 'play':
          ceusStore.play();
          return;
        case 'update-and-play':
          lastJobError = null;
          ceusStore.download({ playAfter: true });
          return;
        case 'download':
          lastJobError = null;
          ceusStore.download();
          return;
        case 'cancel':
          ceusStore.cancel();
          return;
        case 'prepare':
          lastPrepareError = null;
          ceusStore.prepare();
          return;
        case 'cancel-selection':
          lastPrepareError = null;
          ceusStore.cancelSelection();
          return;
        case 'choose-folder':
          lastPrepareError = null;
          ceusStore.chooseDump();
          return;
        case 'check':
          ceusStore.refresh({ check: true });
          return;
        case 'retry':
        case 'refresh-notes':
          ceusStore.refresh({ refresh: true });
          return;
        case 'open-dir':
          api.ceusOpenDir().catch((err) => toast(errText(err), 'error'));
          return;
      }
    },
    onMount() {
      if (store.state.ceus?.installed && !busy(store.state.ceus)) {
        ceusStore.refresh({ check: true });
      }
    },
  });
}
