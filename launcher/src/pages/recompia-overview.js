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
import { RELEASES_PAGE_URL, checkErrorNotice, diskNewerNotice } from '../updates-model.js';
import { store } from '../store.js';
import { dismissNotice, getNotices, onNoticesChange, renderNoticesHtml } from '../shell/notices.js';
import { button, errText, esc, icon, patchHtml, problem, progress, select, toast } from '../ui/index.js';
import { mountSetupView } from './setup-view.js';
import { mountCoopOverview } from './world-overview.js';

const REPORT_LABEL = {
  'pkp_crash.txt': () => t('Crash report'),
  'pkp_freeze.txt': () => t('Freeze report'),
  'pkp_fatal.txt': () => t('Error report'),
  'pkp.log': () => t('Game log'),
  'pkp_stderr.txt': () => t('Error output'),
};

function repackLine(r) {
  const what = r.kind === 'expand' ? t('Unpacking shader files') : t('Packing shader files');
  return r.total ? t('{what}: {done} of {total}', { what, done: num(r.done), total: num(r.total) }) : `${what}...`;
}

function crashBlock(game, s, meta) {
  const files = (game.files ?? []).filter((f) => f.fresh || f.name === 'pkp.log');
  const canPlay = s.app?.readiness?.kind === 'ready' && !s.starting;
  const lastBackup = meta?.backups?.last?.created ? formatDate(meta.backups.last.created) : '';
  const backupLine = lastBackup
    ? t('Your last backup is from {when}.', { when: lastBackup })
    : meta?.backups
      ? t('Automatic backups are off. You can turn them on under Saves.')
      : '';
  const bodyHtml = `<p class="problem-body">${esc(t('The game closed on its own. Your save stays as it was at your last in-game save.'))}${backupLine ? ` ${esc(backupLine)}` : ''}</p>`;
  const actions = [
    ...files.map((f) => button(REPORT_LABEL[f.name]?.() ?? f.name, { variant: 'sm', icon: 'file-text', attrs: { 'data-open-file': f.name, title: f.name } })),
    button(t('Start without mods'), {
      variant: 'sm',
      icon: 'play',
      disabled: !canPlay,
      reason: canPlay ? t('Starts the game once without mods. Your mods and their settings stay as they are.') : t('Not ready'),
      attrs: { 'data-ov': 'play-without-mods' },
    }),
    meta?.backups && !lastBackup
      ? button(t('Open Saves'), { variant: 'quiet sm', attrs: { 'data-open-tab': 'saves' } })
      : '',
  ].join('');
  return problem({
    tone: 'danger',
    title: t('The game stopped unexpectedly'),
    bodyHtml,
    details: fromBackend(game.message),
    dismiss: { label: t('Dismiss'), attrs: { 'data-ov': 'dismiss-crash' } },
    actions,
  });
}

function playErrorBlock(s) {
  if (!s.playError) return '';
  const canPlay = s.app?.readiness?.kind === 'ready' && !s.starting;
  return problem({
    tone: 'danger',
    title: t('Could not start the game'),
    body: s.playError,
    dismiss: { label: t('Dismiss'), attrs: { 'data-ov': 'dismiss-play-error' } },
    actions: button(t('Try again'), { variant: 'sm', icon: 'play', disabled: !canPlay, reason: canPlay ? '' : t('Not ready'), attrs: { 'data-ov': 'retry-play' } }),
  });
}

function updateErrorBlock(s) {
  const ok = canUpdate(s);
  return problem({
    tone: 'danger',
    title: t('The update did not finish'),
    body: t('Your current version and saves were not changed. Try again in a moment.'),
    details: s.updateError || '',
    actions: [
      button(t('Try again'), { variant: 'sm', icon: 'refresh-cw', disabled: !ok, reason: ok ? '' : t('One moment'), attrs: { 'data-ov': 'install-update' } }),
      button(t('Download it yourself'), { variant: 'quiet sm', icon: 'external-link', attrs: { 'data-ov': 'download-manual', 'data-url': RELEASES_PAGE_URL } }),
    ].join(''),
  });
}

function updateCheckErrorBlock(s) {
  const notice = checkErrorNotice(s.updateCheck, { dismissedAt: s.updateCheckErrorDismissedAt });
  if (!notice) return '';
  const checking = s.updateCheck?.state === 'checking';
  return problem({
    tone: 'warn',
    title: notice.title,
    body: notice.reason,
    dismiss: { label: t('Dismiss'), attrs: { 'data-ov': 'dismiss-check-error' } },
    actions: [
      button(t('Try again'), { variant: 'sm', icon: 'refresh-cw', disabled: checking, reason: checking ? t('Checking') : '', attrs: { 'data-ov': 'retry-check' } }),
      button(t('Download it yourself'), { variant: 'quiet sm', icon: 'external-link', attrs: { 'data-ov': 'download-manual', 'data-url': notice.url } }),
    ].join(''),
  });
}

function diskNewerBlock(s) {
  const notice = diskNewerNotice(s.updateCheck);
  if (!notice) return '';
  return problem({
    tone: 'warn',
    title: notice.title,
    body: notice.body,
    actions: button(notice.actionLabel, { variant: 'sm', icon: 'refresh-cw', attrs: { 'data-ov': 'restart-launcher' } }),
  });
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
  const lines = highlights(target.body, 3);
  const metaParts = [version && !upd ? version : '', build, dateStr].filter(Boolean);

  return `<section>
    <h2>${esc(heading)}</h2>
    ${metaParts.length ? `<p class="news-meta num cut" title="${esc(metaParts.join(' · '))}">${metaParts.map(esc).join('<span class="meta-dot" aria-hidden="true">·</span>')}</p>` : ''}
    ${lines.length
      ? `<ul class="news-list">${lines.map((l) => `<li>${esc(l)}</li>`).join('')}</ul>`
      : `<p class="dim">${esc(target.name || version)}</p>`}
    <div class="acts">
      ${button(t('Versions'), { variant: 'sm quiet', attrs: { 'data-subpage': 'versions' } })}
    </div>
  </section>`;
}

function runningBanner(s) {
  const phase = gamePhase(s.game);
  if (!['starting', 'finishing'].includes(phase)) return '';
  const raw = fromBackend(s.game?.message) || '';
  const isPidLine = /^pkp(?:\.exe)? started \(process \d+\)/i.test(s.game?.message || '');
  return problem({
    tone: 'info',
    icon: 'loader-circle',
    iconSpin: true,
    title: phase === 'starting' ? t('Starting') : t('Finishing up'),
    body: isPidLine ? t('The game is starting.') : raw,
    details: isPidLine ? raw : '',
  });
}

// Module-level cache of async facts so returning from a sub-page renders synchronously and restores focus at once.
const cachedMeta = {
  profiles: null,
  playTimes: null,
  mods: null,
  backups: null,
  achievements: null,
  online: null,
  coop: { worlds: null, status: null, setup: null },
};

export function render(host, ctx) {
  const mode = ctx?.mode || 'solo';

  host.innerHTML = `<div class="two" id="ov-layout">
    <div id="ov-main">
      <div id="ov-alerts"></div>
      <div id="ov-live" hidden></div>
      <div id="ov-setup" hidden></div>
      <div id="ov-notices"></div>
      <div id="ov-body"></div>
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
    ...cachedMeta,
  };
  const coopView = mode === 'coop' ? mountCoopOverview(bodyEl, factsEl, ctx) : null;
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
      meta.profiles = cachedMeta.profiles = profiles;
      meta.playTimes = cachedMeta.playTimes = times;
      if (profiles && times && times[profiles.active] != null) {
        if (store.state.recompiaPlayTime !== times[profiles.active]) {
          store.patch({ recompiaPlayTime: times[profiles.active] }, 'playtime');
        }
      }
      drawFacts(store.state);
    });

    api.modsList({ active: true }).then((m) => {
      if (!alive) return;
      meta.mods = cachedMeta.mods = m;
      drawFacts(store.state);
    }).catch(() => {});

    api.backupStatus().then((b) => {
      if (!alive) return;
      meta.backups = cachedMeta.backups = b;
      drawAlerts(store.state);
      drawFacts(store.state);
    }).catch(() => {});

    api.achievementsView({ refresh: false }).then((a) => {
      if (!alive) return;
      meta.achievements = cachedMeta.achievements = a;
      drawFacts(store.state);
    }).catch(() => {});

    api.readSettings().then((d) => {
      if (!alive) return;
      meta.online = cachedMeta.online = onlineOn(d?.pkp);
      drawFacts(store.state);
    }).catch(() => {});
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
        <div class="task-pc-row">
          <p class="task-pc num" id="ov-task-pc"></p>
          <div class="acts" id="ov-task-acts"></div>
        </div>
        ${progress(null, { label: heading, id: 'ov-task-bar' })}
        <p class="task-msg num" id="ov-task-msg"></p>
        <p class="task-sub" id="ov-task-sub"></p>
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
    const crashed = s.game?.state === 'exited' && s.game.crashed && !s.crashDismissed;
    const html = (crashed ? crashBlock(s.game, s, meta) : '')
      + (s.playError ? playErrorBlock(s) : '')
      + (s.updateError ? updateErrorBlock(s) : '')
      + diskNewerBlock(s)
      + updateCheckErrorBlock(s);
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
    if (coopView) {
      coopView.draw(s);
      return;
    }
    patchHtml(bodyEl, running + releaseSection(s));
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
    if (isNotReadyOverview(s) || coopView) return;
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

    if (meta.backups) {
      const when = meta.backups.last?.created ? formatDate(meta.backups.last.created) : '';
      const label = when || t('None, turn on');
      rows.push(`<div class="facts-row"><dt>${esc(t('Last backup'))}</dt><dd${when ? ' class="num"' : ''}>
        <button type="button" class="facts-link" data-open-tab="saves" data-focus-key="fact-saves">${esc(label)}${icon('chevron-right')}</button>
      </dd></div>`);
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
    const fileBtn = e.target.closest('[data-open-file]');
    if (fileBtn) {
      api.openGameFile({ name: fileBtn.dataset.openFile }).catch((err) => toast(errText(err), 'error'));
      return;
    }

    const actBtn = e.target.closest('[data-ov]');
    if (!actBtn || actBtn.disabled) return;
    switch (actBtn.dataset.ov) {
      case 'dismiss-crash':
        store.patch({ crashDismissed: true }, 'game');
        return;
      case 'dismiss-play-error':
        store.patch({ playError: null }, 'game');
        return;
      case 'retry-play':
        if ((await ctx?.runBeforePlay?.()) === false) return;
        store.play();
        return;
      case 'play-without-mods':
        if ((await ctx?.runBeforePlay?.()) === false) return;
        store.play({ withoutMods: true });
        return;
      case 'install-update':
        store.installUpdate();
        return;
      case 'retry-check':
        store.checkUpdates({ manual: true });
        return;
      case 'dismiss-check-error':
        store.dismissCheckError();
        return;
      case 'download-manual':
        api.openLink({ url: actBtn.dataset.url || RELEASES_PAGE_URL }).catch((err) => toast(errText(err), 'error'));
        return;
      case 'restart-launcher':
        store.restartLauncher();
        return;
      case 'refresh-news':
        store.refreshNews(true);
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
    coopView?.dispose?.();
    disposeSetup?.();
    disposeSetup = null;
    host.removeEventListener('click', onClick);
    host.removeEventListener('change', onChange);
    offNotices?.();
    offStore?.();
  };
}
