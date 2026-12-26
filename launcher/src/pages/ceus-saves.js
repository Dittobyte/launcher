// Ceus saves use the game's own backup folders and the rotating snapshots it makes during play.
import '../style/saves.css';
import { api } from '../api.js';
import { busy } from '../ceus-model.js';
import { ceusStore } from '../ceus-store.js';
import { t } from '../i18n.js';
import { formatBytes, formatWhen } from '../saves-model.js';
import { store } from '../store.js';
import { button, confirm, errText, esc, patchHtml, problem, row, toast } from '../ui/index.js';

const detail = (save) => save ? [formatWhen(save.modified * 1000), formatBytes(save.bytes)].join(' · ') : t('None yet');

export function render(host, ctx) {
  let alive = true;
  let pending = '';
  let error = '';
  let data = null;
  let running = !!store.state.ceus?.running;
  host.innerHTML = '<div class="one" data-ceus-saves></div>';
  const panel = host.querySelector('[data-ceus-saves]');

  function draw() {
    const c = store.state.ceus ?? {};
    const reason = c.running ? t('The game must be closed.') : pending || busy(c) || store.state.ceusStarting ? t('One moment') : '';
    const action = (label, id, icon, backup) => button(label, {
      variant: 'sm', icon, busy: pending === id && id !== 'restore', disabled: !!reason, reason,
      attrs: { 'data-save': id, 'data-backup': backup },
    });
    const actions = data?.active
      ? action(t('Back up now'), 'backup', 'save') + action(t('Export'), 'export', 'download')
      : '';
    const team = data?.active ? (c.party || []).map((mon) => row(
      [mon.shiny ? '★' : '', mon.egg ? t('Egg') : mon.name || '#' + mon.species].filter(Boolean).join(' '),
      mon.egg ? '' : esc(t('Level {level}', { level: mon.level })),
    )).join('') : '';
    const backups = (data?.backups ?? []).map((save) => row(
      formatWhen(save.modified * 1000),
      action(t('Restore'), 'restore', 'rotate-ccw', save.name),
      { detail: [save.name.endsWith('.bak') ? t('Automatic') : save.name, formatBytes(save.bytes)].join(' · ') },
    )).join('');
    patchHtml(panel, `<section>
      <h2 class="page-title">${esc(t('Saves'))}</h2>
      ${error ? problem({ tone: 'danger', icon: 'circle-x', title: t('Saves'), body: error }) + action(t('Try again'), 'list', 'refresh-cw') : ''}
      ${reason ? `<p class="saves-note" role="status">${esc(reason)}</p>` : ''}
      <div class="rows saves-wrap-rows">${row(t('Save folder'), action(t('Open folder'), 'open', 'folder-open'), {
        detail: data ? detail(data.active) : t('Checking'),
      })}</div>
      <div class="acts">${actions}</div>
    </section>
    ${team ? `<section><h2>${esc(t('Your team'))}</h2><div class="rows">${team}</div></section>` : ''}
    <section><h2>${esc(t('Import a save'))}</h2>
      <p class="saves-note">${esc(t('Choose a folder or ZIP containing main. Your current save is backed up first.'))}</p>
      <div class="acts">${action(t('Choose a folder'), 'folder', 'folder-open')}${action(t('Choose a ZIP'), 'zip', 'upload')}</div>
    </section>
    <section><h2>${esc(t('Backups'))}</h2>
      <div class="rows saves-wrap-rows">${backups || row(t('None yet'), '')}</div>
    </section>`);
  }

  async function run(id, backup) {
    if (pending) return;
    if (id === 'restore' && !await confirm({
      title: t('Restore this backup?'), body: t('Your current save will be kept as a backup.'),
      ok: t('Restore'), focusCancel: true,
    })) return;
    if (!alive) return;
    pending = id;
    error = '';
    draw();
    try {
      data = await api.ceusSaves(id, backup);
      if (data?.message) {
        toast(({ backup: t('Backup created'), export: t('Save exported'), restore: t('Save restored') })[id] || t('Save imported'), 'ok');
        if (['restore', 'folder', 'zip'].includes(id)) await ceusStore.refresh({ check: true });
      }
    } catch (e) {
      error = errText(e);
      if (!alive) toast(error, 'error');
    } finally {
      pending = '';
      if (alive) {
        draw();
        if (id !== 'list') {
          const next = [...panel.querySelectorAll('[data-save]')].find((b) => b.dataset.save === id && b.dataset.backup === backup);
          next?.focus({ preventScroll: true });
        }
      }
    }
  }

  panel.onclick = (e) => {
    const btn = e.target.closest('[data-save]');
    if (btn && !btn.disabled) run(btn.dataset.save, btn.dataset.backup);
  };
  ctx?.on?.((state, why) => {
    if (!alive || why !== 'ceus') return;
    const stopped = running && !state.ceus?.running;
    running = !!state.ceus?.running;
    if (stopped) {
      run('list');
      ceusStore.refresh({ check: true });
    } else draw();
  });
  run('list');
  return () => { alive = false; panel.onclick = null; };
}
