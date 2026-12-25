// Recompia Overview page: handles every launcher state (not set up, bad files, setup running/paused/error,
// preflight warn/block, ready, update, updating, running, crash, offline, mixed release, no exe, repack, unpack,
// co-op worlds & Link Play) on real store and backend API data. Patches regions in place so focus and scroll stay intact.
import { api } from '../api.js';
import { t, num } from '../i18n.js';
import { fromBackend } from '../backend-text.js';
import { canCancelUpdate, canUpdate, gamePhase, needsFinish, setupStepOf, updatePlayable } from '../action.js';
import { formatDate, highlights, parseReleaseName } from '../markdown.js';
import { onlineOn, setOnline } from '../online.js';
import { playTimeText } from '../play-time-model.js';
import { store } from '../store.js';
import { dismissNotice, getNotices, onNoticesChange, renderNoticesHtml } from '../shell/notices.js';
import { button, errText, esc, icon, iconButton, progress, select, steps, toast } from '../ui/index.js';

const REPORT_LABEL = {
  'pkp_crash.txt': () => t('Crash report'),
  'pkp_freeze.txt': () => t('Freeze report'),
  'pkp_fatal.txt': () => t('Error report'),
  'pkp.log': () => t('Game log'),
  'pkp_stderr.txt': () => t('Error output'),
};

const SETUP_STEPS = () => [t('Build game'), t('Translate shaders'), t('First run')];
const SETUP_KINDS = new Set(['setup', 'resume', 'rebuild', 'retranslate', 'rebase', 'mods']);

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

function preflightHtml(pre) {
  if (!pre?.checks?.length) return '';
  const items = pre.checks.filter((c) => c.level !== 'ok');
  if (!items.length) return '';
  return `<ul class="preflight-list">${items.map((c) => {
    const fail = c.level === 'fail';
    return `<li class="preflight-item ${fail ? 'fail' : 'warn'}">
      ${icon(fail ? 'circle-x' : 'triangle-alert')}
      <div>
        <strong>${esc(fromBackend(c.title))}</strong>
        <span>${esc(fromBackend(c.detail))}</span>
      </div>
    </li>`;
  }).join('')}</ul>`;
}

function setupOrStatusSection(s, preflight) {
  if (!s.app) {
    if (s.loadError) {
      return `<section>
        <div class="alert-block" role="alert">
          <div class="alert-head">${icon('circle-x')}<h2>${esc(t('The launcher is not answering'))}</h2></div>
          <p class="alert-detail selectable">${esc(s.loadError)}</p>
          <div class="acts">${button(t('Try again'), { icon: 'refresh-cw', attrs: { 'data-ov': 'refresh' } })}</div>
        </div>
      </section>`;
    }
    return `<section><h2>${esc(t('Loading'))}</h2></section>`;
  }

  const ready = s.app.readiness;
  const kind = ready?.kind;
  const p = s.setup?.progress;

  if (kind === 'no_files') {
    return `<section>
      <h2>${esc(t('Choose your game files'))}</h2>
      <div class="ov-copy">
        <p>${esc(t('You need your own copy of the game. None is included.'))}</p>
        ${ready.detail ? `<p class="dim">${esc(fromBackend(ready.detail))}</p>` : ''}
      </div>
      <div class="acts">
        ${button(t('Choose game files'), { variant: 'primary', icon: 'folder-open', attrs: { 'data-subpage': 'setup' } })}
      </div>
    </section>`;
  }

  if (kind === 'bad_files') {
    return `<section>
      <div class="alert-block" role="alert">
        <div class="alert-head">${icon('circle-x')}<h2>${esc(t('These game files will not work'))}</h2></div>
        <p class="alert-detail selectable">${esc(fromBackend(ready.detail))}</p>
        <div class="acts">
          ${button(t('Choose game files'), { variant: 'primary', icon: 'folder-open', attrs: { 'data-subpage': 'setup' } })}
        </div>
      </div>
    </section>`;
  }

  if (kind === 'no_exe' || kind === 'no_runtime') {
    return `<section>
      <div class="alert-block" role="alert">
        <div class="alert-head">${icon('circle-x')}<h2>${esc(t('The game is missing'))}</h2></div>
        <p class="alert-detail selectable">${esc(fromBackend(ready.detail))}</p>
        <div class="acts">
          ${button(t('Choose game folder'), { icon: 'folder-open', attrs: { 'data-open-tab': 'settings' } })}
        </div>
      </div>
    </section>`;
  }

  if (kind === 'mixed_release') {
    return `<section>
      <div class="alert-block" role="alert">
        <div class="alert-head">${icon('circle-alert')}<h2>${esc(t('Not ready'))}</h2></div>
        <p class="alert-detail selectable">${esc(fromBackend(ready.detail))}</p>
      </div>
    </section>`;
  }

  if (p?.state === 'error') {
    return `<section>
      <div class="alert-block" role="alert">
        <div class="alert-head">${icon('circle-x')}<h2>${esc(t('Setup stopped'))}</h2></div>
        <p class="alert-detail selectable mono">${esc(fromBackend(p.message))}</p>
        <div class="acts">
          ${button(t('Try again'), { icon: 'rotate-ccw', attrs: { 'data-ov': 'start-setup' } })}
          ${button(t('Open setup log'), { variant: 'quiet', icon: 'file-text', attrs: { 'data-ov': 'setup-log' } })}
          ${button(t('Change game files'), { variant: 'quiet', icon: 'folder-open', attrs: { 'data-subpage': 'setup' } })}
        </div>
      </div>
    </section>`;
  }

  if (p?.state === 'cancelled') {
    return `<section>
      <h2>${esc(t('Setup paused'))}</h2>
      <div class="ov-copy">
        <p>${esc(t('Finished work is kept.'))}</p>
        ${ready?.detail ? `<p class="dim">${esc(fromBackend(ready.detail))}</p>` : ''}
      </div>
      ${preflightHtml(preflight)}
      <div class="acts">
        ${button(t('Continue setup'), { icon: 'wrench', attrs: { 'data-ov': 'start-setup' } })}
        ${button(t('Open setup log'), { variant: 'quiet', icon: 'file-text', attrs: { 'data-ov': 'setup-log' } })}
        ${button(t('Change game files'), { variant: 'quiet', icon: 'folder-open', attrs: { 'data-subpage': 'setup' } })}
      </div>
    </section>`;
  }

  if (SETUP_KINDS.has(kind)) {
    const finish = needsFinish(kind);
    const title = kind === 'mods' ? t('Set up again') : finish ? t('Finish the update') : kind === 'resume' ? t('Continue setup') : t('Set up the game');
    const actionLabel = kind === 'mods' ? t('Set up again') : finish ? t('Finish update') : kind === 'resume' ? t('Continue setup') : t('Set up');
    return `<section>
      <h2>${esc(title)}</h2>
      ${ready?.detail ? `<div class="ov-copy"><p>${esc(fromBackend(ready.detail))}</p></div>` : ''}
      ${preflightHtml(preflight)}
      <div class="acts">
        ${button(actionLabel, { icon: 'wrench', attrs: { 'data-ov': 'start-setup' } })}
        ${button(t('Choose game files'), { variant: 'quiet', icon: 'folder-open', attrs: { 'data-subpage': 'setup' } })}
      </div>
    </section>`;
  }

  return '';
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

  host.innerHTML = `<div class="two">
    <div id="ov-main">
      <div id="ov-alerts"></div>
      <div id="ov-live" hidden></div>
      <div id="ov-body"></div>
      <div id="ov-notices"></div>
    </div>
    <aside class="facts" id="ov-facts" aria-label="${esc(t('At a glance'))}"></aside>
  </div>`;

  const alertsEl = host.querySelector('#ov-alerts');
  const liveEl = host.querySelector('#ov-live');
  const bodyEl = host.querySelector('#ov-body');
  const noticesEl = host.querySelector('#ov-notices');
  const factsEl = host.querySelector('#ov-facts');

  // Async metadata loaded from real backend commands (never invented)
  const meta = {
    preflight: null,
    preflightKind: '',
    ...cachedMeta,
    coop: { ...cachedMeta.coop },
  };
  let liveKind = '';
  let alive = true;
  let lastPhase = gamePhase(store.state.game);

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

    if (mode === 'coop') {
      Promise.all([
        api.worldServerWorlds().catch(() => []),
        api.worldServerStatus({ tailLines: 0 }).catch(() => null),
        api.coopSetup().catch(() => null),
      ]).then(([worlds, status, setup]) => {
        if (!alive) return;
        meta.coop = cachedMeta.coop = { worlds, status, setup };
        drawBody(store.state);
      });
    }
  }

  function maybeLoadPreflight(s) {
    const kind = s.app?.readiness?.kind || '';
    if (!SETUP_KINDS.has(kind)) {
      meta.preflight = null;
      meta.preflightKind = '';
      return;
    }
    if (meta.preflightKind === kind) return;
    meta.preflightKind = kind;
    api.preflight().then((pre) => {
      if (!alive || meta.preflightKind !== kind) return;
      meta.preflight = pre;
      drawBody(store.state);
    }).catch(() => {});
  }

  function drawLiveTask(s) {
    const tk = s.task;
    if (!tk) {
      liveEl.hidden = true;
      liveKind = '';
      return;
    }
    liveEl.hidden = false;
    const isSetup = tk.kind === 'setup';
    const isUpdate = tk.kind === 'update';
    const isRepack = tk.kind === 'repack';
    const isUnpack = tk.kind === 'unpack';

    if (liveKind !== tk.kind) {
      liveKind = tk.kind;
      const heading = isUpdate ? t('Updating')
        : isSetup ? t('Setting up')
        : isRepack ? (s.repack?.kind === 'expand' ? t('Unpacking shaders') : t('Packing shaders'))
        : isUnpack ? t('Unpacking your game files')
        : tk.label;
      liveEl.innerHTML = `<section class="task-block">
        <h2>${esc(heading)}</h2>
        <p class="task-pc num" id="ov-task-pc"></p>
        ${progress(null, { label: heading, id: 'ov-task-bar' })}
        <p class="task-msg num" id="ov-task-msg"></p>
        ${isSetup ? steps(SETUP_STEPS(), 0, { id: 'ov-task-steps' }) : ''}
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
      const msg = isSetup ? (fromBackend(s.setup?.progress?.message) || tk.label)
        : isRepack ? repackLine(s.repack)
        : isUnpack ? (s.unpack?.file || tk.label)
        : tk.label;
      msgEl.textContent = msg;
      msgEl.title = msg;
    }

    if (isSetup) {
      const { step } = setupStepOf(s.setup.progress);
      const list = liveEl.querySelectorAll('#ov-task-steps li');
      for (const [i, li] of list.entries()) {
        const state = i < step ? 'done' : i === step ? 'now' : '';
        if (li.dataset.state !== state) {
          li.dataset.state = state;
          if (state === 'now') li.setAttribute('aria-current', 'step');
          else li.removeAttribute('aria-current');
          const markHtml = i < step ? icon('check') : `<span class="num">${i + 1}</span>`;
          li.firstElementChild.outerHTML = markHtml;
        }
      }
    }

    const subEl = liveEl.querySelector('#ov-task-sub');
    if (subEl) {
      const subText = isUpdate && updatePlayable(s)
        ? t('You can play while the update is prepared. It is installed once the game is closed.')
        : isSetup
          ? t('You can go back or start another game. This goes on.')
          : '';
      subEl.textContent = subText;
      subEl.hidden = !subText;
    }

    const actsEl = liveEl.querySelector('#ov-task-acts');
    if (actsEl) {
      let actsHtml = '';
      if (isSetup) {
        actsHtml = button(t('Pause'), { variant: 'sm', icon: 'pause', attrs: { 'data-ov': 'pause-setup' } })
          + button(t('Open setup log'), { variant: 'quiet sm', icon: 'file-text', attrs: { 'data-ov': 'setup-log' } });
      } else if (isUpdate && canCancelUpdate(s)) {
        actsHtml = button(t('Cancel'), { variant: 'sm', icon: 'x', attrs: { 'data-ov': 'cancel-update' } });
      } else if (isRepack) {
        actsHtml = button(t('Stop'), { variant: 'sm', icon: 'square', attrs: { 'data-ov': 'stop-repack' } });
      } else if (isUnpack) {
        actsHtml = button(t('Cancel'), { variant: 'sm', icon: 'x', attrs: { 'data-ov': 'cancel-unpack' } });
      }
      patchHtml(actsEl, actsHtml);
    }
  }

  function drawAlerts(s) {
    const crashed = s.game?.state === 'exited' && s.game.crashed && !crashDismissed;
    const html = (crashed ? crashBlock(s.game, s) : '') + (s.updateError ? updateErrorBlock(s) : '');
    patchHtml(alertsEl, html);
  }

  function drawBody(s) {
    const running = runningBanner(s);
    const kind = s.app?.readiness?.kind;
    if (s.task?.kind === 'setup') {
      patchHtml(bodyEl, running);
      return;
    }
    if (!s.app || kind !== 'ready') {
      patchHtml(bodyEl, running + setupOrStatusSection(s, meta.preflight));
      return;
    }
    const content = mode === 'coop' ? coopSection(meta.coop) : releaseSection(s);
    patchHtml(bodyEl, running + content);
  }

  function drawNotices(s) {
    const list = typeof ctx?.game?.notices === 'function' ? getNotices(ctx.game, s, ctx) : [];
    patchHtml(noticesEl, renderNoticesHtml(list));
  }

  function drawFacts(s) {
    const rows = [];
    if (s.app?.version) {
      rows.push(`<div class="facts-row"><dt>${esc(t('Version'))}</dt><dd class="num">
        <button type="button" class="facts-link" data-subpage="versions" data-focus-key="fact-versions">${esc(s.app.version)}${icon('chevron-right')}</button>
      </dd></div>`);
    }

    const kind = s.app?.readiness?.kind;
    if (kind && kind !== 'ready' && typeof ctx?.game?.status === 'function') {
      rows.push(`<div class="facts-row"><dt>${esc(t('Status'))}</dt><dd>${esc(ctx.game.status(s).text)}</dd></div>`);
    }

    const installed = !!kind && !['no_files', 'bad_files'].includes(kind);
    if (installed && meta.profiles && meta.playTimes) {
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

    if (kind === 'ready' && meta.mods?.mods) {
      const total = meta.mods.mods.length;
      const enabled = meta.mods.mods.filter((m) => m.enabled).length;
      rows.push(`<div class="facts-row"><dt>${esc(t('Mods on'))}</dt><dd class="num">
        <button type="button" class="facts-link" data-open-tab="mods" data-focus-key="fact-mods">${esc(t('{on} of {total}', { on: enabled, total }))}${icon('chevron-right')}</button>
      </dd></div>`);
    }

    if (kind === 'ready' && meta.backups?.last?.created) {
      const when = formatDate(meta.backups.last.created);
      if (when) {
        rows.push(`<div class="facts-row"><dt>${esc(t('Last backup'))}</dt><dd class="num">
          <button type="button" class="facts-link" data-open-tab="saves" data-focus-key="fact-saves">${esc(when)}${icon('chevron-right')}</button>
        </dd></div>`);
      }
    }

    if (kind === 'ready' && meta.achievements?.list?.length) {
      const earned = Object.keys(meta.achievements.earned ?? {}).length;
      const total = meta.achievements.list.length;
      rows.push(`<div class="facts-row"><dt>${esc(t('Achievements'))}</dt><dd class="num">
        <button type="button" class="facts-link" data-subpage="achievements" data-focus-key="fact-achievements">${esc(t('{on} of {total}', { on: earned, total }))}${icon('chevron-right')}</button>
      </dd></div>`);
    }

    if (kind === 'ready' && meta.online !== null) {
      const label = meta.online ? t('Online: shown') : t('Online: hidden');
      rows.push(`<div class="facts-row"><dt>${esc(t('Online'))}</dt><dd>
        <button type="button" class="facts-link" data-ov="toggle-online" aria-pressed="${meta.online ? 'true' : 'false'}" title="${esc(t('Share that I am online'))}">${esc(label)}</button>
      </dd></div>`);
    }

    const html = rows.length ? `<h2>${esc(t('At a glance'))}</h2><dl>${rows.join('')}</dl>` : '';
    patchHtml(factsEl, html);
  }

  function drawAll(s) {
    maybeLoadPreflight(s);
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
      case 'refresh':
        store.refresh();
        return;
      case 'refresh-news':
        store.refreshNews(true);
        return;
      case 'start-setup':
        store.startSetup();
        return;
      case 'setup-coop':
        store.startSetup({ coop: true });
        return;
      case 'pause-setup':
        store.pauseSetup();
        return;
      case 'cancel-update':
        store.cancelUpdate();
        return;
      case 'stop-repack':
        store.cancelRepack();
        return;
      case 'cancel-unpack':
        store.cancelUnpack().catch((err) => toast(errText(err), 'error'));
        return;
      case 'setup-log':
        api.openSetupLog().catch((err) => toast(errText(err), 'error'));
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
    if ((lastPhase === 'running' || lastPhase === 'finishing') && phase !== lastPhase) loadFacts();
    lastPhase = phase;
    drawAll(s);
  });
  const offNotices = onNoticesChange(() => drawNotices(store.state));

  drawAll(store.state);
  loadFacts();

  return () => {
    alive = false;
    host.removeEventListener('click', onClick);
    host.removeEventListener('change', onChange);
    offNotices?.();
    offStore?.();
  };
}
