// Recompia Overview page: delegates not-ready, setup, unpack and preflight states to setup-view.js (in .one layout),
// and shows ready states (release notes, co-op worlds, crash report, update/repack progress, notices and At a glance).
import { api } from '../api.js';
import { t, num } from '../i18n.js';
import { fromBackend } from '../backend-text.js';
import { canCancelUpdate, canUpdate, gamePhase, updatePlayable } from '../action.js';
import { formatDate, highlights, parseReleaseName } from '../markdown.js';
import { onlineOn, setOnline } from '../online.js';
import { playTimeText } from '../play-time-model.js';
import { isNotReadyOverview, isSetupRunning } from '../setup-model.js';
import { store } from '../store.js';
import { dismissNotice, getNotices, onNoticesChange, renderNoticesHtml } from '../shell/notices.js';
import { button, errText, esc, icon, iconButton, progress, select, toast } from '../ui/index.js';
import { mountSetupView } from './setup-view.js';

const REPORT_LABEL = {
  'pkp_crash.txt': () => t('Crash report'),
  'pkp_freeze.txt': () => t('Freeze report'),
  'pkp_fatal.txt': () => t('Error report'),
  'pkp.log': () => t('Game log'),
  'pkp_stderr.txt': () => t('Error output'),
};

let crashDismissed = false;
store.subscribe((s) => {
  if (s.game?.state !== 'exited') crashDismissed = false;
});

function patchHtml(node, html) {
  if (!node) return;
  if (node.dataset.html !== html) {
    node.innerHTML = html;
    node.dataset.html = html;
  }
}

function repackLine(r) {
  const what = r.kind === 'expand' ? t('Unpacking shader files') : t('Packing shader files');
  return r.total ? t('{what}: {done} of {total}', { what, done: num(r.done), total: num(r.total) }) : `${what}...`;
}

function crashBlock(game, s) {
  const files = (game.files ?? []).filter((f) => f.fresh || f.name === 'pkp.log');
  const canPlay = s.app?.readiness?.kind === 'ready' && !s.starting;
  return `<div class="alert-block" role="alert">
    <div class="alert-head">
      ${icon('circle-alert')}
      <h2>${esc(t('The game stopped unexpectedly'))}</h2>
      ${iconButton('x', t('Dismiss'), { variant: 'quiet', attrs: { 'data-ov': 'dismiss-crash' } })}
    </div>
    <p class="alert-detail selectable">${esc(fromBackend(game.message))}</p>
    <div class="acts">
      ${files.map((f) => button(REPORT_LABEL[f.name]?.() ?? f.name, { variant: 'sm', icon: 'file-text', attrs: { 'data-open-file': f.name, title: f.name } })).join('')}
      ${button(t('Start without mods'), {
        variant: 'sm',
        icon: 'play',
        disabled: !canPlay,
        reason: canPlay ? t('Starts the game once without mods. Your mods and their settings stay as they are.') : t('Not ready'),
        attrs: { 'data-ov': 'play-without-mods' },
      })}
    </div>
  </div>`;
}

function updateErrorBlock(s) {
  const ok = canUpdate(s);
  return `<div class="alert-block" role="alert">
    <div class="alert-head">
      ${icon('circle-alert')}
      <h2>${esc(t('The update did not finish'))}</h2>
    </div>
    <p class="alert-detail selectable">${esc(s.updateError)}</p>
    <div class="acts">
      ${button(t('Try again'), { variant: 'sm', icon: 'refresh-cw', disabled: !ok, reason: ok ? '' : t('One moment'), attrs: { 'data-ov': 'install-update' } })}
    </div>
  </div>`;
}

function releaseSection(s) {
  const upd = s.news?.update;
  const releases = s.news?.releases ?? [];
  const target = upd
    ? releases.find((r) => r.tag === upd.tag) || upd
    : releases[0] || null;

  if (!target) {
    return `<section>
      <h2>${esc(t('What changed'))}</h2>
      <p class="dim">${esc(t('Release notes are unavailable while offline.'))}</p>
      <div class="acts">
        ${button(t('Try again'), { variant: 'sm', icon: 'refresh-cw', attrs: { 'data-ov': 'refresh-news' } })}
        ${button(t('Versions'), { variant: 'quiet sm', attrs: { 'data-subpage': 'versions' } })}
      </div>
    </section>`;
  }

  const { version, build } = parseReleaseName(target.name, target.tag);
  const dateStr = formatDate(target.date);
  const heading = upd ? t('New in {version}', { version: version || upd.tag }) : t('What changed');
  const lines = highlights(target.body, 5);
  const metaParts = [version && !upd ? version : '', build, dateStr].filter(Boolean);

  return `<section>
    <h2>${esc(heading)}</h2>
    ${metaParts.length ? `<p class="news-meta num cut" title="${esc(metaParts.join(' · '))}">${esc(metaParts.join(' · '))}</p>` : ''}
    ${lines.length
      ? `<ul class="news-list">${lines.map((l) => `<li>${esc(l)}</li>`).join('')}</ul>`
      : `<p class="dim">${esc(target.name || version)}</p>`}
    <div class="acts">
      ${button(t('Versions'), { variant: 'sm quiet', attrs: { 'data-subpage': 'versions' } })}
    </div>
  </section>`;
}

function coopSection(coop) {
  const setupAlert = coop.setup && coop.setup.state !== 'ready'
    ? `<div class="alert-block ${coop.setup.error ? '' : 'warn'}">
        <div class="alert-head">${icon('triangle-alert')}<h2>${esc(coop.setup.state === 'old' ? t('Update co-op') : t('Set up'))}</h2></div>
        <p class="alert-detail">${esc(coop.setup.error ? fromBackend(coop.setup.error) : t('Co-op needs its programs set up once before hosting or joining.'))}</p>
        <div class="acts">${button(coop.setup.state === 'old' ? t('Update co-op') : t('Set up'), { variant: 'sm', icon: 'wrench', attrs: { 'data-ov': 'setup-coop' } })}</div>
      </div>`
    : '';

  const worlds = coop.worlds ?? [];
  const runningDir = coop.status?.running ? coop.status.worldDir : '';
  const list = worlds.length
    ? `<div class="rows">${worlds.map((w) => {
        const isLive = runningDir && runningDir === w.path;
        const detail = isLive ? t('Running') : w.has_save ? t('Ready to play') : t('Needs one-time setup');
        return `<div class="row">
          <div class="row-text">
            <span class="row-label">${esc(w.name)}</span>
            <small class="row-detail">${esc(detail)}</small>
          </div>
          <div class="row-control">
            ${button(t('Open'), { variant: 'sm', icon: 'chevron-right', attrs: { 'data-world-open': w.path, 'data-world-name': w.name } })}
          </div>
        </div>`;
      }).join('')}</div>`
    : `<p class="dim">${esc(t('No worlds yet.'))}</p>`;

  return `${setupAlert}<section>
    <h2>${esc(t('Worlds'))}</h2>
    ${list}
    <div class="acts">
      ${button(t('Link Play'), { variant: 'sm', icon: 'link', attrs: { 'data-subpage': 'link-play' } })}
    </div>
  </section>`;
}

function runningBanner(s) {
  const phase = gamePhase(s.game);
  if (!['starting', 'running', 'finishing'].includes(phase)) return '';
  const label = phase === 'running' ? t('Running') : phase === 'starting' ? t('Starting') : t('Finishing up');
  return `<div class="alert-block info">
    <div class="alert-head">${icon(phase === 'running' ? 'gamepad-2' : 'loader-circle', phase === 'running' ? '' : 'spin')}<h2>${esc(label)}</h2></div>
    ${s.game?.message ? `<p class="alert-detail">${esc(fromBackend(s.game.message))}</p>` : ''}
  </div>`;
}

export function render(host, ctx) {
  const mode = ctx?.mode || 'solo';

  host.innerHTML = `<div class="two" id="ov-layout">
    <div id="ov-main">
      <div id="ov-alerts"></div>
      <div id="ov-live" hidden></div>
      <div id="ov-setup" hidden></div>
      <div id="ov-body"></div>
      <div id="ov-notices"></div>
    </div>
    <aside class="facts" id="ov-facts" aria-label="${esc(t('At a glance'))}"></aside>
  </div>`;

  const layoutEl = host.querySelector('#ov-layout');
  const alertsEl = host.querySelector('#ov-alerts');
  const liveEl = host.querySelector('#ov-live');
  const setupEl = host.querySelector('#ov-setup');
  const bodyEl = host.querySelector('#ov-body');
  const noticesEl = host.querySelector('#ov-notices');
  const factsEl = host.querySelector('#ov-facts');

  // Async metadata loaded from real backend commands (never invented)
  const meta = {
    profiles: null,
    playTimes: null,
    mods: null,
    backups: null,
    achievements: null,
    online: null,
    coop: { worlds: null, status: null, setup: null },
  };
  let liveKind = '';
  let disposeSetup = null;
  let alive = true;
  let lastPhase = gamePhase(store.state.game);
  let wasSetupRunning = isSetupRunning(store.state);

  function loadFacts() {
    Promise.all([
      api.profilesList().catch(() => null),
      api.profilesPlayTime().catch(() => null),
    ]).then(([profiles, times]) => {
      if (!alive) return;
      meta.profiles = profiles;
      meta.playTimes = times;
      if (profiles && times && times[profiles.active] != null) {
        if (store.state.recompiaPlayTime !== times[profiles.active]) {
          store.patch({ recompiaPlayTime: times[profiles.active] }, 'playtime');
        }
      }
      drawFacts(store.state);
    });

    api.modsList({ active: true }).then((m) => {
      if (!alive) return;
      meta.mods = m;
      drawFacts(store.state);
    }).catch(() => {});

    api.backupStatus().then((b) => {
      if (!alive) return;
      meta.backups = b;
      drawFacts(store.state);
    }).catch(() => {});

    api.achievementsView({ refresh: false }).then((a) => {
      if (!alive) return;
      meta.achievements = a;
      drawFacts(store.state);
    }).catch(() => {});

    api.readSettings().then((d) => {
      if (!alive) return;
      meta.online = onlineOn(d?.pkp);
      drawFacts(store.state);
    }).catch(() => {});

    if (mode === 'coop') {
      Promise.all([
        api.worldServerWorlds().catch(() => []),
        api.worldServerStatus({ tailLines: 0 }).catch(() => null),
        api.coopSetup().catch(() => null),
      ]).then(([worlds, status, setup]) => {
        if (!alive) return;
        meta.coop = { worlds, status, setup };
        drawBody(store.state);
      });
    }
  }

  function drawLiveTask(s) {
    const tk = s.task;
    if (!tk || tk.kind === 'setup' || tk.kind === 'unpack') {
      liveEl.hidden = true;
      liveKind = '';
      return;
    }
    liveEl.hidden = false;
    const isUpdate = tk.kind === 'update';
    const isRepack = tk.kind === 'repack';

    if (liveKind !== tk.kind) {
      liveKind = tk.kind;
      const heading = isUpdate ? t('Updating')
        : isRepack ? (s.repack?.kind === 'expand' ? t('Unpacking shaders') : t('Packing shaders'))
        : tk.label;
      liveEl.innerHTML = `<section class="task-block">
        <h2>${esc(heading)}</h2>
        <p class="task-pc num" id="ov-task-pc"></p>
        ${progress(null, { label: heading, id: 'ov-task-bar' })}
        <p class="task-msg num" id="ov-task-msg"></p>
        <p class="task-sub" id="ov-task-sub"></p>
        <div class="acts" id="ov-task-acts"></div>
      </section>`;
    }

    const pct = tk.pct;
    const pcEl = liveEl.querySelector('#ov-task-pc');
    if (pcEl) pcEl.textContent = pct == null ? '…' : `${pct}%`;

    const barEl = liveEl.querySelector('#ov-task-bar');
    if (barEl) {
      const fillEl = barEl.querySelector('i');
      if (pct == null) {
        barEl.setAttribute('data-indeterminate', '');
        barEl.removeAttribute('aria-valuenow');
      } else {
        barEl.removeAttribute('data-indeterminate');
        barEl.setAttribute('aria-valuenow', String(pct));
        if (fillEl) fillEl.style.width = `${pct}%`;
      }
    }

    const msgEl = liveEl.querySelector('#ov-task-msg');
    if (msgEl) {
      const msg = isRepack ? repackLine(s.repack) : tk.label;
      msgEl.textContent = msg;
      msgEl.title = msg;
    }

    const subEl = liveEl.querySelector('#ov-task-sub');
    if (subEl) {
      const subText = isUpdate && updatePlayable(s)
        ? t('You can play while the update is prepared. It is installed once the game is closed.')
        : '';
      subEl.textContent = subText;
      subEl.hidden = !subText;
    }

    const actsEl = liveEl.querySelector('#ov-task-acts');
    if (actsEl) {
      let actsHtml = '';
      if (isUpdate && canCancelUpdate(s)) {
        actsHtml = button(t('Cancel'), { variant: 'sm', icon: 'x', attrs: { 'data-ov': 'cancel-update' } });
      } else if (isRepack) {
        actsHtml = button(t('Stop'), { variant: 'sm', icon: 'square', attrs: { 'data-ov': 'stop-repack' } });
      }
      patchHtml(actsEl, actsHtml);
    }
  }

  function drawAlerts(s) {
    const crashed = s.game?.state === 'exited' && s.game.crashed && !crashDismissed;
    const html = (crashed ? crashBlock(s.game, s) : '') + (s.updateError ? updateErrorBlock(s) : '');
    patchHtml(alertsEl, html);
  }

  function syncSetupMount(s) {
    const notReady = isNotReadyOverview(s);
    layoutEl.className = notReady ? 'one' : 'two';
    factsEl.hidden = notReady;
    setupEl.hidden = !notReady;
    bodyEl.hidden = notReady;

    if (notReady) {
      if (!disposeSetup) {
        disposeSetup = mountSetupView(setupEl, ctx, { mode: 'overview' });
      }
    } else if (disposeSetup) {
      disposeSetup();
      disposeSetup = null;
      setupEl.innerHTML = '';
    }
  }

  function drawBody(s) {
    if (isNotReadyOverview(s)) {
      patchHtml(bodyEl, '');
      return;
    }
    const running = runningBanner(s);
    const content = mode === 'coop' ? coopSection(meta.coop) : releaseSection(s);
    patchHtml(bodyEl, running + content);
  }

  function drawNotices(s) {
    if (isNotReadyOverview(s)) {
      patchHtml(noticesEl, '');
      return;
    }
    const list = typeof ctx?.game?.notices === 'function' ? getNotices(ctx.game, s, ctx) : [];
    patchHtml(noticesEl, renderNoticesHtml(list));
  }

  function drawFacts(s) {
    if (isNotReadyOverview(s)) return;
    const rows = [];
    if (s.app?.version) {
      rows.push(`<div class="facts-row"><dt>${esc(t('Version'))}</dt><dd class="num">
        <button type="button" class="facts-link" data-subpage="versions" data-focus-key="fact-versions">${esc(s.app.version)}${icon('chevron-right')}</button>
      </dd></div>`);
    }

    if (meta.profiles && meta.playTimes) {
      const secs = meta.playTimes[meta.profiles.active];
      if (secs != null) {
        rows.push(`<div class="facts-row"><dt>${esc(t('Time played'))}</dt><dd class="num">${esc(playTimeText(secs))}</dd></div>`);
      }
      if (meta.profiles.profiles?.length > 1) {
        const busy = ['starting', 'running', 'finishing'].includes(gamePhase(s.game));
        rows.push(`<div class="facts-row"><dt>${esc(t('Profile'))}</dt><dd>${select('ov-profile', meta.profiles.profiles.map((p) => [p.id, p.name]), meta.profiles.active, {
          label: t('Profile'),
          cls: 'facts-select',
          disabled: busy,
          reason: busy ? t('Close the game to switch profiles.') : '',
        })}</dd></div>`);
      }
    }

    if (meta.mods?.mods) {
      const total = meta.mods.mods.length;
      const enabled = meta.mods.mods.filter((m) => m.enabled).length;
      rows.push(`<div class="facts-row"><dt>${esc(t('Mods on'))}</dt><dd class="num">
        <button type="button" class="facts-link" data-open-tab="mods" data-focus-key="fact-mods">${esc(t('{on} of {total}', { on: enabled, total }))}${icon('chevron-right')}</button>
      </dd></div>`);
    }

    if (meta.backups?.last?.created) {
      const when = formatDate(meta.backups.last.created);
      if (when) {
        rows.push(`<div class="facts-row"><dt>${esc(t('Last backup'))}</dt><dd class="num">
          <button type="button" class="facts-link" data-open-tab="saves" data-focus-key="fact-saves">${esc(when)}${icon('chevron-right')}</button>
        </dd></div>`);
      }
    }

    if (meta.achievements?.list?.length) {
      const earned = Object.keys(meta.achievements.earned ?? {}).length;
      const total = meta.achievements.list.length;
      rows.push(`<div class="facts-row"><dt>${esc(t('Achievements'))}</dt><dd class="num">
        <button type="button" class="facts-link" data-subpage="achievements" data-focus-key="fact-achievements">${esc(t('{on} of {total}', { on: earned, total }))}${icon('chevron-right')}</button>
      </dd></div>`);
    }

    if (meta.online !== null) {
      const label = meta.online ? t('Online: shown') : t('Online: hidden');
      rows.push(`<div class="facts-row"><dt>${esc(t('Online'))}</dt><dd>
        <button type="button" class="facts-link" data-ov="toggle-online" aria-pressed="${meta.online ? 'true' : 'false'}" title="${esc(t('Share that I am online'))}">${esc(label)}</button>
      </dd></div>`);
    }

    const html = rows.length ? `<h2>${esc(t('At a glance'))}</h2><dl>${rows.join('')}</dl>` : '';
    patchHtml(factsEl, html);
  }

  function drawAll(s) {
    syncSetupMount(s);
    drawAlerts(s);
    drawLiveTask(s);
    drawBody(s);
    drawNotices(s);
    drawFacts(s);
  }

  const onClick = async (e) => {
    const noticeAct = e.target.closest('[data-notice-act]');
    if (noticeAct) {
      const list = typeof ctx?.game?.notices === 'function' ? getNotices(ctx.game, store.state, ctx) : [];
      const item = list.find((n) => n.id === noticeAct.dataset.noticeAct);
      item?.action?.();
      return;
    }
    const noticeDismiss = e.target.closest('[data-notice-dismiss]');
    if (noticeDismiss) {
      const list = typeof ctx?.game?.notices === 'function' ? getNotices(ctx.game, store.state, ctx) : [];
      const item = list.find((n) => n.id === noticeDismiss.dataset.noticeDismiss);
      dismissNotice(noticeDismiss.dataset.noticeDismiss, item?.onDismiss);
      return;
    }

    const sub = e.target.closest('[data-subpage]');
    if (sub) {
      ctx?.openSubpage?.(sub.dataset.subpage);
      return;
    }
    const openTab = e.target.closest('[data-open-tab]');
    if (openTab) {
      ctx?.openTab?.(openTab.dataset.openTab);
      return;
    }
    const worldBtn = e.target.closest('[data-world-open]');
    if (worldBtn) {
      ctx?.openSubpage?.('world', { path: worldBtn.dataset.worldOpen, name: worldBtn.dataset.worldName });
      return;
    }
    const fileBtn = e.target.closest('[data-open-file]');
    if (fileBtn) {
      api.openGameFile({ name: fileBtn.dataset.openFile }).catch((err) => toast(errText(err), 'error'));
      return;
    }

    const actBtn = e.target.closest('[data-ov]');
    if (!actBtn || actBtn.disabled) return;
    switch (actBtn.dataset.ov) {
      case 'dismiss-crash':
        crashDismissed = true;
        drawAlerts(store.state);
        return;
      case 'play-without-mods':
        store.play({ withoutMods: true });
        return;
      case 'install-update':
        store.installUpdate();
        return;
      case 'refresh-news':
        store.refreshNews(true);
        return;
      case 'setup-coop':
        store.startSetup({ coop: true });
        return;
      case 'cancel-update':
        store.cancelUpdate();
        return;
      case 'stop-repack':
        store.cancelRepack();
        return;
      case 'toggle-online': {
        const next = !meta.online;
        try {
          await setOnline(next);
          meta.online = next;
          drawFacts(store.state);
          toast(next ? t('You will show as online while you play') : t('You no longer show as online'), 'ok');
        } catch (err) {
          toast(errText(err), 'error');
        }
      }
    }
  };

  const onChange = async (e) => {
    if (e.target.id !== 'ov-profile') return;
    try {
      await api.profileSelect({ id: e.target.value });
      loadFacts();
      store.refreshNotices();
    } catch (err) {
      toast(errText(err), 'error');
    }
  };

  host.addEventListener('click', onClick);
  host.addEventListener('change', onChange);

  const offStore = ctx?.on?.((s) => {
    const phase = gamePhase(s.game);
    const setupNow = isSetupRunning(s);
    if ((lastPhase === 'running' || lastPhase === 'finishing') && phase !== lastPhase) loadFacts();
    if (wasSetupRunning && !setupNow) loadFacts();
    lastPhase = phase;
    wasSetupRunning = setupNow;
    drawAll(s);
  });
  const offNotices = onNoticesChange(() => drawNotices(store.state));

  drawAll(store.state);
  loadFacts();

  return () => {
    alive = false;
    disposeSetup?.();
    disposeSetup = null;
    host.removeEventListener('click', onClick);
    host.removeEventListener('change', onChange);
    offNotices?.();
    offStore?.();
  };
}
