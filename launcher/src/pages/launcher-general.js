// Launcher settings > General: language, theme and animations (apply at once), shown games, start behaviour, Discord, mod updates and the
// launcher's own updates (Recompia's channel and versions are on its Versions page).
import { api } from '../api.js';
import { AUTO, LANGUAGES, savedLanguage, setLanguage, t } from '../i18n.js';
import { store } from '../store.js';
import { componentStore } from '../component-store.js';
import { updateStatusParts } from '../launcher-settings-model.js';
import { LAUNCHER_RELEASES_URL, checkErrorNotice, diskNewerNotice, launcherUpdateAction, updateErrorText } from '../updates-model.js';
import { button, errText, esc, metaJoin, patchHtml, problem, row, select, toast, toggleSwitch } from '../ui/index.js';
import { currentLook, onLook, setLook } from '../look-model.js';
import { themes } from '../theme-list.js';
import { currentMotion, setMotion } from '../motion-model.js';
import { setGameShown } from '../shown-games-model.js';
import { getGames, shownGames } from '../games/index.js';
import { setReopenRoute } from '../shell/router.js';

export function mountGeneral(host, ctx) {
  let cfg = { minimize_on_play: false, discord_presence: false, notify_on_done: true, mods_auto_update: false, mod_loaders_auto_update: true };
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
      ${row(
        t('Theme'),
        select('launcher-theme', themes().map((x) => [x.id, x.name]), currentLook(), { label: t('Theme') }),
        { detail: t('Colours and style of the launcher. Everything works the same in each one.') },
      )}
      ${row(
        t('Animations'),
        select('launcher-motion', [['full', t('On')], ['still', t('On, but backgrounds stay still')], ['off', t('Off')]], currentMotion(), { label: t('Animations') }),
        { detail: t('Choose still backgrounds if moving pictures make you feel unwell. Nothing moves while your system has animations switched off.') },
      )}
      ${row(t('Quick Start (experimental)'), toggleSwitch('launcher-quick', false, { label: t('Quick Start (experimental)') }),
        { detail: t('Play while the remaining shaders compile. New areas or effects may briefly stutter. Turn this off to finish setup before playing.') })}
      ${row(t('Minimise while playing'), toggleSwitch('launcher-minimize', false, { label: t('Minimise while playing') }))}
      ${row(t('Show on Discord while playing'), toggleSwitch('launcher-discord', false, { label: t('Show on Discord while playing') }))}
      ${row(
        t('Notify when setup or an update finishes'),
        toggleSwitch('launcher-notify', true, { label: t('Notify when setup or an update finishes') }),
        { detail: t('Shows a system notification when long work finishes or fails while the launcher is in the background.') },
      )}
      ${row(
        t('Update mods automatically'),
        toggleSwitch('launcher-mods-auto', false, { label: t('Update mods automatically') }),
        { detail: t('Once each time the launcher starts, from the mod hub. Mods you switched off stay off.') },
      )}
      ${row(
        t('Update mod loaders automatically'),
        toggleSwitch('launcher-loaders-auto', true, { label: t('Update mod loaders automatically') }),
        { detail: t("Updates each game's mod loader in the background when a new version comes out. Switch off to choose when to update.") },
      )}
    </div>
  </section>
  <section>
    <h2>${esc(t('Shown games'))}</h2>
    <p class="ls-lead">${esc(t('Games you switch off are hidden in the launcher. They stay installed and keep their saves.'))}</p>
    <div class="rows" id="lg-shown-games"></div>
  </section>
  <section>
    <h2>${esc(t('Updates'))}</h2>
    <div id="lg-updates-alerts"></div>
    <div class="rows" id="lg-updates-rows"></div>
  </section>`;

  const minBtn = host.querySelector('#launcher-minimize');
  const discordBtn = host.querySelector('#launcher-discord');
  const notifyBtn = host.querySelector('#launcher-notify');
  const quickBtn = host.querySelector('#launcher-quick');
  const modsAutoBtn = host.querySelector('#launcher-mods-auto');
  const loadersAutoBtn = host.querySelector('#launcher-loaders-auto');
  const shownHost = host.querySelector('#lg-shown-games');
  const updatesAlertsHost = host.querySelector('#lg-updates-alerts');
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
    if (notifyBtn) {
      notifyBtn.setAttribute('aria-checked', cfg.notify_on_done !== false ? 'true' : 'false');
      notifyBtn.disabled = saving.has('notify_on_done');
    }
    if (quickBtn) {
      quickBtn.setAttribute('aria-checked', cfg.quick_shaders ? 'true' : 'false');
      quickBtn.disabled = saving.has('quick_shaders');
    }
    if (modsAutoBtn) {
      modsAutoBtn.setAttribute('aria-checked', cfg.mods_auto_update ? 'true' : 'false');
      modsAutoBtn.disabled = saving.has('mods_auto_update');
    }
    if (loadersAutoBtn) {
      loadersAutoBtn.setAttribute('aria-checked', cfg.mod_loaders_auto_update !== false ? 'true' : 'false');
      loadersAutoBtn.disabled = saving.has('mod_loaders_auto_update');
    }
  }

  function drawShownGames() {
    const shown = shownGames();
    patchHtml(shownHost, getGames().map((g) => {
      const on = shown.includes(g);
      const last = on && shown.length === 1;
      const reason = last ? t('At least one game has to stay shown.') : '';
      return row(
        g.name,
        toggleSwitch(`launcher-show-${g.id}`, on, { label: g.name, disabled: last, reason, attrs: { 'data-show-game': g.id } }),
        { reason },
      );
    }).join(''));
  }

  function drawUpdates() {
    const s = store.state;
    const chk = s.launcherCheck;
    const isChecking = checking || chk?.state === 'checking';
    const act = launcherUpdateAction(s);
    const statusParts = [
      s.app?.launcher_version ? t('Version {version}', { version: s.app.launcher_version }) : '',
      ...(s.launcherUpdate ? [act.label] : updateStatusParts({ checking: isChecking, checked, check: chk })),
    ].filter(Boolean);
    const updBtns = [
      act?.run === 'update' ? button(t('Update'), { variant: 'primary sm', icon: 'download', attrs: { 'data-lg': 'install-update' } }) : '',
      s.launcherUpdate ? button(t('Cancel'), { variant: 'sm', icon: 'x', attrs: { 'data-lg': 'cancel-update' } }) : button(t('Check now'), {
        variant: 'sm',
        icon: 'refresh-cw',
        busy: isChecking,
        disabled: isChecking,
        reason: isChecking ? t('Checking') : '',
        attrs: { 'data-lg': 'check-updates' },
      }),
    ].join('');

    const errNotice = checkErrorNotice(chk);
    const diskNotice = diskNewerNotice(chk);
    const manual = (url) => button(t('Download it yourself'), { variant: 'quiet sm', icon: 'external-link', attrs: { 'data-lg': 'download-manual', 'data-url': url } });
    const alertsHtml = [
      s.launcherUpdateError ? problem({
        tone: 'danger',
        title: t('The update did not finish'),
        body: updateErrorText(s.launcherUpdateError),
        actions: manual(LAUNCHER_RELEASES_URL),
      }) : '',
      diskNotice ? problem({
        tone: 'warn',
        title: diskNotice.title,
        body: diskNotice.body,
        actions: button(diskNotice.actionLabel, { variant: 'sm', icon: 'refresh-cw', attrs: { 'data-lg': 'restart-launcher' } }),
      }) : '',
      errNotice ? problem({
        tone: 'warn',
        title: errNotice.title,
        body: errNotice.reason,
        actions: [
          button(t('Try again'), { variant: 'sm', icon: 'refresh-cw', disabled: isChecking, reason: isChecking ? t('Checking') : '', attrs: { 'data-lg': 'check-updates' } }),
          manual(errNotice.url),
        ].join(''),
      }) : '',
    ].join('');
    patchHtml(updatesAlertsHost, alertsHtml);
    patchHtml(updatesHost, row(t('Launcher updates'), updBtns, { detailHtml: metaJoin(statusParts) }));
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
        if (key === 'quick_shaders') await store.refresh();
        if (key === 'mod_loaders_auto_update') {
          store.patch({ modLoadersAutoUpdate: !!next }, 'config');
          if (next) {
            for (const c of store.state.components || []) {
              if (c.applicable && c.state === 'available') componentStore.check(c.id);
            }
          }
        }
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
      setReopenRoute({ view: 'launcher', section: 'general' });
      setLanguage(el.value);
      return;
    }
    if (el.id === 'launcher-theme') {
      setLook(el.value);
      return;
    }
    if (el.id === 'launcher-motion') {
      setMotion(el.value);
    }
  };

  const onClick = async (e) => {
    const sw = e.target.closest('button[role="switch"]');
    if (sw && !sw.disabled) {
      const next = sw.getAttribute('aria-checked') !== 'true';
      if (sw.dataset.showGame) {
        setGameShown(getGames(), sw.dataset.showGame, next);
        drawShownGames();
        return;
      }
      if (sw.id === 'launcher-minimize') return void saveToggle('minimize_on_play', next);
      if (sw.id === 'launcher-discord') return void saveToggle('discord_presence', next);
      if (sw.id === 'launcher-notify') return void saveToggle('notify_on_done', next);
      if (sw.id === 'launcher-quick') return void saveToggle('quick_shaders', next);
      if (sw.id === 'launcher-mods-auto') return void saveToggle('mods_auto_update', next);
      if (sw.id === 'launcher-loaders-auto') return void saveToggle('mod_loaders_auto_update', next);
    }

    const actBtn = e.target.closest('[data-lg]');
    if (!actBtn || actBtn.disabled) return;
    switch (actBtn.dataset.lg) {
      case 'check-updates': {
        checking = true;
        drawUpdates();
        try {
          await store.checkLauncherUpdate({ manual: true });
        } finally {
          checking = false;
          checked = true;
          if (alive) drawUpdates();
        }
        return;
      }
      case 'install-update':
        store.installLauncherUpdate();
        return;
      case 'cancel-update':
        store.cancelUpdate();
        return;
      case 'restart-launcher':
        store.restartLauncher();
        return;
      case 'download-manual':
        api.openLink({ url: actBtn.dataset.url || LAUNCHER_RELEASES_URL }).catch((err) => toast(errText(err), 'error'));
        return;
    }
  };

  host.addEventListener('change', onChange);
  host.addEventListener('click', onClick);

  const offStore = ctx.on(() => {
    if (alive) drawUpdates();
  });

  const ageTimer = setInterval(() => {
    if (alive && store.state.launcherCheck?.last_checked_at) drawUpdates();
  }, 30_000);

  drawShownGames();
  drawUpdates();
  api.getConfig()
    .then((c) => {
      if (!alive || !c) return;
      cfg = c;
      syncSwitches();
    })
    .catch((e) => toast(errText(e), 'error'));

  const offLook = onLook((id) => {
    const pick = host.querySelector('#launcher-theme');
    if (pick) pick.value = id;
  });

  return () => {
    alive = false;
    offLook();
    clearInterval(ageTimer);
    host.removeEventListener('change', onChange);
    host.removeEventListener('click', onClick);
    offStore?.();
  };
}
