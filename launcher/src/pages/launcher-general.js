// Launcher settings > General: language (applies at once), start behaviour, Discord, mod and launcher update options.
import { api } from '../api.js';
import { AUTO, LANGUAGES, savedLanguage, setLanguage, t } from '../i18n.js';
import { store } from '../store.js';
import { canUpdate } from '../action.js';
import { REPORT_URL, updateStatusText } from '../launcher-settings-model.js';
import { loadPicker, onPicker, onPickerChange, pickerChannel, pickerHtml, pickerVersion } from './version-picker.js';
import { pickerNote } from '../version-model.js';
import { button, errText, esc, row, select, toast, toggleSwitch } from '../ui/index.js';

function patchHtml(node, html) {
  if (!node) return;
  if (node.dataset.html !== html) {
    node.innerHTML = html;
    node.dataset.html = html;
  }
}

export function mountGeneral(host, ctx) {
  let cfg = { minimize_on_play: false, discord_presence: false, mods_auto_update: false };
  let checking = false;
  let checked = false;
  let saving = new Set();
  let saveQueue = Promise.resolve();
  let alive = true;

  const langOptions = [
    [AUTO, t('Automatic (system language)')],
    ...LANGUAGES.map((l) => [l.code, l.name]),
  ];

  host.innerHTML = `<section>
    <h2>${esc(t('General'))}</h2>
    <div class="rows">
      ${row(t('Language'), select('launcher-language', langOptions, savedLanguage(), { label: t('Language') }))}
      ${row(t('Minimise while playing'), toggleSwitch('launcher-minimize', false, { label: t('Minimise while playing') }))}
      ${row(t('Show on Discord while playing'), toggleSwitch('launcher-discord', false, { label: t('Show on Discord while playing') }))}
      ${row(
        t('Update mods by themselves'),
        toggleSwitch('launcher-mods-auto', false, { label: t('Update mods by themselves') }),
        { detail: t('Once each time the launcher starts, from the mod hub. Mods you switched off stay off.') },
      )}
    </div>
  </section>
  <section>
    <h2>${esc(t('Updates'))}</h2>
    <div class="rows" id="lg-updates-rows"></div>
  </section>`;

  const minBtn = host.querySelector('#launcher-minimize');
  const discordBtn = host.querySelector('#launcher-discord');
  const modsAutoBtn = host.querySelector('#launcher-mods-auto');
  const updatesHost = host.querySelector('#lg-updates-rows');

  function syncSwitches() {
    if (minBtn) {
      minBtn.setAttribute('aria-checked', cfg.minimize_on_play ? 'true' : 'false');
      minBtn.disabled = saving.has('minimize_on_play');
    }
    if (discordBtn) {
      discordBtn.setAttribute('aria-checked', cfg.discord_presence ? 'true' : 'false');
      discordBtn.disabled = saving.has('discord_presence');
    }
    if (modsAutoBtn) {
      modsAutoBtn.setAttribute('aria-checked', cfg.mods_auto_update ? 'true' : 'false');
      modsAutoBtn.disabled = saving.has('mods_auto_update');
    }
  }

  function drawUpdates() {
    const s = store.state;
    const status = updateStatusText({
      checking,
      checked,
      update: s.news?.update ?? null,
      releases: s.news?.releases ?? [],
      version: s.app?.version ?? '',
    });
    const updBtns = [
      ...(canUpdate(s) ? [button(t('Update'), { variant: 'primary sm', icon: 'download', attrs: { 'data-lg': 'install-update' } })] : []),
      button(t('Check for updates'), {
        variant: 'sm',
        icon: 'refresh-cw',
        busy: checking,
        disabled: checking,
        reason: checking ? t('Checking') : '',
        attrs: { 'data-lg': 'check-updates' },
      }),
    ].join('');

    const channel = pickerChannel();
    const note = pickerNote(channel, pickerVersion());
    const experimentalRow = channel === 'experimental'
      ? row(
          t('Experimental help'),
          button(t('Report a problem'), { variant: 'sm', icon: 'external-link', attrs: { 'data-lg': 'report' } })
            + button(t('Show pkp.log'), { variant: 'sm', icon: 'file-text', attrs: { 'data-lg': 'open-log' } }),
          { detail: t("What to test is listed with each Experimental build in What's New.") },
        )
      : '';

    const html = [
      row(t('Launcher updates'), updBtns, { detail: status }),
      row(t('Update channel'), `<div class="ls-picker">${pickerHtml()}</div>`, { detail: note }),
      experimentalRow,
    ].join('');
    patchHtml(updatesHost, html);
  }

  function saveToggle(key, next) {
    if (saving.has(key)) return;
    const prev = !!cfg[key];
    cfg = { ...cfg, [key]: next };
    saving.add(key);
    syncSwitches();
    saveQueue = saveQueue.then(async () => {
      try {
        const fresh = await api.getConfig();
        const updated = { ...fresh, [key]: next };
        await api.saveConfig({ config: updated });
        cfg = updated;
        toast(t('Saved'), 'ok');
      } catch (e) {
        cfg = { ...cfg, [key]: prev };
        toast(errText(e), 'error');
      } finally {
        saving.delete(key);
        if (alive) syncSwitches();
      }
    });
  }

  const onChange = (e) => {
    const el = e.target;
    if (el.id === 'launcher-language') {
      setLanguage(el.value);
      return;
    }
    onPickerChange(el);
  };

  const onClick = async (e) => {
    const sw = e.target.closest('button[role="switch"]');
    if (sw && !sw.disabled) {
      const next = sw.getAttribute('aria-checked') !== 'true';
      if (sw.id === 'launcher-minimize') return void saveToggle('minimize_on_play', next);
      if (sw.id === 'launcher-discord') return void saveToggle('discord_presence', next);
      if (sw.id === 'launcher-mods-auto') return void saveToggle('mods_auto_update', next);
    }

    const actBtn = e.target.closest('[data-lg]');
    if (!actBtn || actBtn.disabled) return;
    switch (actBtn.dataset.lg) {
      case 'check-updates': {
        checking = true;
        drawUpdates();
        try {
          await store.refreshNews(true);
          await loadPicker(true);
        } finally {
          checking = false;
          checked = true;
          if (alive) drawUpdates();
        }
        return;
      }
      case 'install-update':
        store.installUpdate();
        return;
      case 'report':
        api.openLink({ url: REPORT_URL }).catch((err) => toast(errText(err), 'error'));
        return;
      case 'open-log':
        api.openGameFile({ name: 'pkp.log' }).catch((err) => toast(errText(err), 'error'));
        return;
    }
  };

  host.addEventListener('change', onChange);
  host.addEventListener('click', onClick);

  const offStore = ctx.on(() => {
    if (alive) drawUpdates();
  });
  const offPicker = onPicker(() => {
    if (alive) drawUpdates();
  });

  drawUpdates();
  api.getConfig()
    .then((c) => {
      if (!alive || !c) return;
      cfg = c;
      syncSwitches();
    })
    .catch((e) => toast(errText(e), 'error'));
  loadPicker();

  return () => {
    alive = false;
    host.removeEventListener('change', onChange);
    host.removeEventListener('click', onClick);
    offPicker();
    offStore?.();
  };
}
