import '../style/mods.css';
import { api } from '../api.js';
import { busy } from '../ceus-model.js';
import { ceusStore } from '../ceus-store.js';
import {
  ceusModBadges,
  ceusModCodeNote,
  ceusModMeta,
  normalizeCeusMods,
  oldCeusUpdateOffer,
} from '../ceus-mods-model.js';
import { t } from '../i18n.js';
import { fromBackend } from '../backend-text.js';
import { store } from '../store.js';
import { button, confirm, errText, esc, icon, iconButton, metaJoin, patchHtml, problem, toggleSwitch } from '../ui/index.js';
import { mountModLoader } from './mod-loader-row.js';

function chipHtml(b) {
  const cls = b.kind ? `mod-tag ${b.kind}` : 'mod-tag';
  const ic = b.icon ? icon(b.icon) : '';
  return `<span class="${cls}">${ic}<span>${esc(b.text)}</span></span>`;
}

export function render(host, ctx) {
  let alive = true;
  let loaded = false;
  let loaderSupported = true;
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

  function renderModRow(m, i) {
    const wait = reason(store.state);
    const key = m.source || m.id;
    const label = m.name || m.source || m.id;
    const opt = (action) => ({
      disabled: !!wait,
      reason: wait,
      variant: 'sm',
      attrs: { 'data-action': action, 'data-name': key, 'data-focus-key': `${action}:${key}` },
    });
    const controls = [];
    if (i > 0) controls.push(iconButton('arrow-up', t('Move {name} up', { name: label }), opt('up')));
    if (i + 1 < mods.length) controls.push(iconButton('arrow-down', t('Move {name} down', { name: label }), opt('down')));
    controls.push(iconButton('trash-2', t('Remove {name}', { name: label }), opt('delete')));
    controls.push(toggleSwitch(`ceus-mod-on-${i}`, !!m.enabled, { ...opt(m.enabled ? 'disable' : 'enable'), label }));

    const chips = ceusModBadges(m).map(chipHtml).join('');
    const meta = metaJoin(ceusModMeta(m));
    const codeNote = ceusModCodeNote(m);
    const errHtml = m.error
      ? problem({ tone: 'danger', body: fromBackend(m.error), cls: 'mod-msg' })
      : '';
    const codeHtml = codeNote
      ? `<p class="ceus-mod-note${m.code_held ? ' warn' : ''}">${esc(codeNote)}</p>`
      : '';
    const descHtml = m.description
      ? `<p class="ceus-mod-desc">${esc(m.description)}</p>`
      : '';

    return `<div class="mod-item ceus-mod-item" data-ceus-mod="${esc(m.id)}">
      <div class="row mod-row">
        <div class="row-text">
          <span class="mod-title-line">
            <span class="row-label">${esc(label)}</span>
            ${chips}
          </span>
          ${meta ? `<small class="row-detail num">${meta}</small>` : ''}
          ${descHtml}
          ${codeHtml}
        </div>
        <div class="row-control mod-row-controls">${controls.join('')}</div>
      </div>
      ${errHtml}
    </div>`;
  }

  function draw(s = store.state) {
    if (!alive) return;
    const wait = reason(s);
    previous = wait;

    if (loaded && !loaderSupported) {
      const offer = oldCeusUpdateOffer(s.ceus);
      const dis = busy(s.ceus) || !!s.ceusStarting || !!s.ceus?.running;
      patchHtml(body, `
        <section class="mods-section">
          <div class="mods-sec-head">
            <h2 class="page-title">${esc(t('Mods'))}</h2>
          </div>
          ${problem({
            tone: 'info',
            title: t('Mods need a newer version of Ceus'),
            body: t('This version of Ceus does not include the Ceus Mod Loader yet. Update Ceus to manage mods here.'),
            actions: button(offer.label, {
              variant: 'primary sm',
              icon: offer.icon,
              disabled: dis,
              reason: dis ? t('One moment') : '',
              attrs: { 'data-action': offer.action },
            }),
          })}
        </section>`);
      return;
    }

    const opt = (action, name = '') => ({
      disabled: !!wait,
      reason: wait,
      variant: 'sm',
      attrs: { 'data-action': action, 'data-name': name, 'data-focus-key': `${action}:${name}` },
    });
    const btn = (action, title, ic) => button(title, { ...opt(action), icon: ic });
    const entries = mods.map(renderModRow).join('');
    const bulk = mods.length
      ? `<div class="mods-head-tools">${[
          mods.some((m) => !m.enabled) ? btn('enableAll', t('Enable all')) : '',
          mods.some((m) => m.enabled) ? btn('disableAll', t('Disable all')) : '',
        ].join('')}</div>`
      : '';
    const emptyHtml = !entries && !pending && !error
      ? `<div class="mods-empty">
          ${icon('puzzle')}
          <div>
            <strong>${esc(t('No mods yet'))}</strong>
            <p class="dim">${esc(t('Install a mod folder, .pkmod, .zip, or older RomFS folder, or drop it onto this page.'))}</p>
          </div>
        </div>`
      : '';

    patchHtml(body, `
      <section class="mods-section">
        <div class="mods-sec-head">
          <h2 class="page-title">${esc(t('Mods'))}</h2>
          <div class="mods-head-tools">
            ${btn('folder', t('Install from folder'), 'folder')}
            ${btn('zip', t('Install archive') + ' (.pkmod / ZIP / RAR / 7z / TAR)', 'file-archive')}
          </div>
        </div>
        <p class="dim mods-lead">${esc(t('Works with Ceus Mod Loader mods (folders, .pkmod, .zip) and older RomFS folders. Higher in the list wins when two mods change the same thing.'))}</p>
        ${error ? problem({ tone: 'danger', body: error }) : ''}
        ${wait ? problem({ tone: 'info', body: wait }) : ''}
        ${bulk}
        <div class="rows mods-rows">${entries}${emptyHtml}</div>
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
        const view = normalizeCeusMods(await api.ceusMods(action, name, path));
        loaderSupported = view.loaderSupported;
        mods = view.mods;
        loaded = true;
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
    if (!target || target.disabled) return;
    const { action, name } = target.dataset;
    if (action === 'update-ceus') {
      ceusStore.download();
      return;
    }
    if (action === 'check-ceus') {
      ceusStore.refresh({ refresh: true });
      return;
    }
    if (reason(store.state)) return;
    if (action === 'delete') {
      const m = mods.find((x) => (x.source || x.id) === name);
      const label = m?.name || name;
      if (!await confirm({
        title: t('Remove {name}?', { name: label }),
        html: `<p>${esc(t('This deletes the mod from your mods folder. To keep it, switch it off instead.'))}</p>`,
        ok: t('Remove'),
        danger: true,
      })) return;
    }
    await run(action, name);
  }

  body.addEventListener('click', click);
  const off = ctx?.on?.((s, why) => {
    if (reason(s) !== previous || why === 'ceus') draw(s);
    if (why !== 'drop' || !loaderSupported) return;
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
