import '../style/games.css';
import { api } from '../api.js';
import { busy } from '../ceus-model.js';
import { sections, customChoiceLabel, editsFor, settingsTab, valueOf } from '../ceus-settings-model.js';
import { ceusStore } from '../ceus-store.js';
import { t } from '../i18n.js';
import { store } from '../store.js';
import { button, confirm, errText, esc, patchHtml, row, select, toast } from '../ui/index.js';

function languageRow(field, values, reason) {
  const label = t(field.label);
  const value = valueOf(field, values);
  const choices = field.choices.map(([key, name]) => [key, t(name)]);
  if (value && !choices.some(([key]) => key === value)) choices.push([value, customChoiceLabel(field, value)]);
  const id = 'ceus-' + field.key;
  const control = select(id, choices, value, {
    label, disabled: !!reason, reason, attrs: { 'data-ceus-key': field.key },
  });
  return row(label, control, { id: id + '-label' });
}

function files(c, fonts, reason) {
  const action = (key, title, why = reason) =>
    button(title, { variant: 'sm', disabled: !!why, reason: why, attrs: { 'data-ceus-action': key } });
  const needInstall = reason || (!c.installed ? t('Not installed') : '');
  const needDump = needInstall || (!c.dump && !c.ready && !c.rebuild ? t('Choose game files') : '');
  const setup = c.ready || c.rebuild ? t('Set up again') : t('Set up');
  return [
    row(t('Game files'), action('dump', t('Choose game files'), needInstall), {
      detail: c.dump || t('Not chosen yet'),
      reason: needInstall,
    }),
    row(setup, action('rebuild', setup, needDump), { detail: t('Your saves are kept.'), reason: needDump }),
    row(t('Data folder'), action('open', t('Open folder'), needInstall), { reason: needInstall }),
    row(t('Switch fonts'), action('import', t('Import')), {
      detail: fonts.join(', ') || t('Choose the folder with your Switch .bfttf or .ttf files.'),
    }),
    fonts.length ? row(t('Remove Switch fonts'), action('remove', t('Remove'))) : '',
  ].join('');
}

export function render(host, ctx) {
  host.innerHTML = `<div class="one"><section>
    <div class="set-head"><h2 class="page-title">${esc(t('Settings'))}</h2><span class="set-saved" role="status" aria-live="polite"></span></div>
    <p class="set-foot">${esc(t("Picture, sound and controls are in the game's own menu."))} ${esc(t('D-pad'))} ↑ → ${esc(t('Settings'))} → ${esc(t('Video'))} → ${esc(t('Frame rate'))}</p>
    <div class="game-cats" role="group" aria-label="${esc(t('Settings section'))}"></div>
    <p class="disabled-why"></p><div class="rows game-settings-rows"></div>
    <p class="set-foot">${esc(t('Changes apply next time the game starts'))}</p>
  </section></div>`;
  const tabs = host.querySelector('.game-cats');
  const rows = host.querySelector('.rows');
  const status = host.querySelector('.set-saved');
  const notice = host.querySelector('.disabled-why');
  let tab = settingsTab(ctx?.params?.tab);
  let snapshot,
    error = '',
    alive = true,
    serial = 0;
  let queue = Promise.resolve(true);
  const draw = () => {
    if (!alive) return;
    const c = store.state.ceus ?? {};
    const reason = c.running
      ? t('The game is running.')
      : busy(c) || store.state.ceusStarting
        ? t('One moment')
        : c.supported === false
          ? t('Not available')
          : '';
    notice.textContent = error || reason;
    if (!snapshot) {
      patchHtml(rows, error ? button(t('Try again'), { attrs: { 'data-ceus-action': 'retry' } }) : esc(t('Loading')));
      return;
    }
    patchHtml(
      tabs,
      Object.keys(sections)
        .map(
          (key) =>
            `<button type="button" id="ceus-tab-${key}" data-ceus-tab="${key}" aria-pressed="${key === tab}">${esc(t(key))}</button>`,
        )
        .join(''),
    );
    patchHtml(rows, tab === 'Files' ? files(c, snapshot.fonts, reason) : languageRow(sections.Game[0], snapshot.values, reason));
  };

  async function load() {
    const id = ++serial;
    try {
      const next = await api.ceusSettings();
      if (id === serial) {
        snapshot = next;
        error = '';
      }
    } catch (err) {
      if (id === serial) error = errText(err);
    }
    draw();
  }

  function save(job) {
    const id = ++serial;
    status.textContent = t('Saving…');
    queue = queue.then(async () => {
      try {
        const next = await job();
        if (id === serial && alive) {
          snapshot = next;
          error = '';
          status.textContent = t('Saved');
          draw();
        }
        return true;
      } catch (err) {
        if (alive && id === serial) {
          status.textContent = '';
          await load();
          error = errText(err);
          draw();
        } else toast(errText(err), 'error');
        return false;
      }
    });
  }

  function edit(el) {
    const field = sections[tab].find((f) => f.key === el.dataset.ceusKey);
    if (!field || !snapshot || el.disabled) return;
    const edits = editsFor(field, el.value, snapshot.values);
    Object.assign(snapshot.values, edits);
    draw();
    save(() => api.ceusWriteSettings({ edits }));
  }

  const click = async (e) => {
    const el = e.target.closest('button');
    if (!el || el.disabled) return;
    if (el.dataset.ceusTab) {
      tab = settingsTab(el.dataset.ceusTab);
      draw();
      return;
    }
    if (!el.dataset.ceusAction) return;
    try {
      await queue;
      switch (el.dataset.ceusAction) {
        case 'retry':
          return load();
        case 'dump':
          return ceusStore.chooseDump();
        case 'rebuild':
          return ceusStore.prepare({ rebuild: !!(store.state.ceus?.ready || store.state.ceus?.rebuild) });
        case 'open':
          return await api.ceusOpenDir();
        case 'import': {
          const folder = await api.pickFolder({ title: t('Switch fonts') });
          if (folder && alive) save(() => api.ceusFonts({ folder }));
          break;
        }
        case 'remove':
          if (
            await confirm({
              title: t('Remove Switch fonts'),
              body: t('Only the copies in Ceus will be removed.'),
              danger: true,
              ok: t('Remove'),
            })
          ) {
            if (alive) save(() => api.ceusFonts({ folder: null }));
          }
      }
    } catch (err) {
      toast(errText(err), 'error');
    }
  };
  const change = (e) => {
    if (e.target.dataset.ceusKey) edit(e.target);
  };
  host.addEventListener('click', click);
  host.addEventListener('change', change);
  ctx?.beforePlay?.(async () => {
    const ok = await queue;
    if (!ok) queue = Promise.resolve(true);
    return ok;
  });
  let wasRunning = !!store.state.ceus?.running;
  ctx?.on?.((s, why) => {
    if (why !== 'ceus') return;
    if (wasRunning && !s.ceus?.running) load();
    else draw();
    wasRunning = !!s.ceus?.running;
  });
  draw();
  load();
  return () => {
    alive = false;
    host.removeEventListener('click', click);
    host.removeEventListener('change', change);
  };
}
