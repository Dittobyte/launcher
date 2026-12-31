import '../style/mods.css';
import { api } from '../api.js';
import { busy } from '../ceus-model.js';
import { t } from '../i18n.js';
import { store } from '../store.js';
import { button, confirm, errText, esc, iconButton, patchHtml, problem, row, toggleSwitch } from '../ui/index.js';
import { mountModLoader } from './mod-loader-row.js';

export function render(host, ctx) {
  let alive = true;
  let mods = [];
  let pending = '';
  let error = '';
  let previous = '';
  host.innerHTML = '<div class="one mods-page"><div id="ceus-loader-host"></div><div id="ceus-mods-body"></div></div>';
  const loader = mountModLoader(host.querySelector('#ceus-loader-host'), ctx, { gameId: 'ceus' });
  const body = host.querySelector('#ceus-mods-body');

  function reason(s) {
    if (s.ceus?.running) return t('Close the game to change your mods.');
    return busy(s.ceus) || s.ceusStarting || pending ? t('One moment') : '';
  }

  function draw(s = store.state) {
    if (!alive) return;
    const wait = reason(s);
    previous = wait;
    const opt = (action, name = '') => ({
      disabled: !!wait, reason: wait, variant: 'sm',
      attrs: { 'data-action': action, 'data-name': name, 'data-focus-key': action + ':' + name },
    });
    const btn = (action, title, icon) => button(title, { ...opt(action), icon });
    const entries = mods.map(({ name, enabled, files, translation }, i) => {
      const controls = [];
      if (i > 0) controls.push(iconButton('arrow-up', t('Move {name} up', { name }), opt('up', name)));
      if (i + 1 < mods.length) controls.push(iconButton('arrow-down', t('Move {name} down', { name }), opt('down', name)));
      controls.push(iconButton('trash-2', t('Remove {name}', { name }), opt('delete', name)));
      controls.push(toggleSwitch('', enabled, { ...opt(enabled ? 'disable' : 'enable', name), label: name }));
      const detail = [translation && 'PT-BR', t('Files') + ' · ' + files].filter(Boolean).join(' · ');
      return row(name, controls.join(''), { id: 'ceus-mod-' + i, detail });
    }).join('');
    const pt = mods.find((m) => m.translation);
    const translation = pt && (!pt.enabled || mods[0] !== pt)
      ? button(t('Enable PT-BR and move to top'), opt('translation', pt.name)) : '';
    const bulk = mods.length ? '<div class="mods-head-tools">' +
      (mods.some((m) => !m.enabled) ? btn('enableAll', t('Enable all')) : '') +
      (mods.some((m) => m.enabled) ? btn('disableAll', t('Disable all')) : '') + translation + '</div>' : '';
    patchHtml(body, `
      <section class="mods-section">
        <div class="mods-sec-head">
          <h2 class="page-title">${esc(t('Mods'))}</h2>
          <div class="mods-head-tools">
            ${btn('folder', t('Install from folder'), 'folder')}
            ${btn('zip', t('Install ZIP') + ' / RAR / 7z / TAR / TGZ', 'file-archive')}
          </div>
        </div>
        <p class="dim mods-lead">${esc(t('Choose a mod with a romfs folder. If two mods replace the same file, the higher mod wins.'))}</p>
        ${error ? problem({ tone: 'danger', body: error }) : ''}
        ${wait ? problem({ tone: 'info', body: wait }) : ''}
        ${bulk}
        <div class="rows">${entries || (pending || error ? '' : esc(t('No mods yet')))}</div>
        <div class="mods-head-tools">
          ${btn('open', t('Open mods folder'), 'folder-open')}
          ${btn('list', t('Refresh'), 'refresh-cw')}
        </div>
      </section>`);
  }

  async function run(action, name = '', paths = [null]) {
    if (!alive || pending) return;
    const focus = body.contains(document.activeElement);
    pending = action;
    error = '';
    draw();
    try {
      for (const path of paths) {
        mods = await api.ceusMods(action, name, path);
      }
    } catch (e) {
      error = errText(e);
    } finally {
      pending = '';
      draw();
      if (alive && focus && document.activeElement === document.body) {
        const buttons = [...body.querySelectorAll('button:not(:disabled)')];
        const same = buttons.filter((b) => b.dataset.name === name);
        (same.find((b) => b.dataset.action === action) || same.find((b) => b.matches('[role=switch]')) || buttons[0])?.focus();
      }
    }
  }

  async function click(e) {
    const target = e.target.closest('button[data-action]');
    if (!target || target.disabled || reason(store.state)) return;
    const { action, name } = target.dataset;
    if (action === 'delete' && !await confirm({
      title: t('Remove {name}?', { name }),
      html: '<p>' + esc(t('This deletes the entire mod folder. To keep it, switch it off instead.')) + '</p>',
      ok: t('Remove'),
    })) return;
    await run(action, name);
  }

  body.addEventListener('click', click);
  const off = ctx?.on?.((s, why) => {
    if (reason(s) !== previous) draw(s);
    if (why !== 'drop') return;
    body.classList.toggle('setup-view', !!s.dragging);
    body.classList.toggle('setup-dropping', !!s.dragging && !reason(s));
    if (s.dropped?.length && !reason(s)) run('drop', '', s.dropped);
  });
  run('list');
  return () => {
    alive = false;
    loader.dispose();
    off?.();
    body.removeEventListener('click', click);
  };
}
