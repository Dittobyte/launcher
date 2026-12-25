// Shared Marquee UI renderer for setup and not-ready Overview states.
// Mounts into Overview (#ov-setup) when Recompia is not ready, and into recompia-setup.js as a sub-page.
// Patches live progress, toggles, estimates and preflight checks in place so focus, scroll and typed text stay intact.
import '../style/setup.css';
import { t } from '../i18n.js';
import { fromBackend } from '../backend-text.js';
import { needsFinish, setupStepOf, setupStepText } from '../action.js';
import { store } from '../store.js';
import { button, esc, icon, patchHtml, progress, row, steps, textField, toast, toggleSwitch } from '../ui/index.js';
import {
  SETUP_KINDS,
  candidateVerdict,
  coopSetupCopy,
  createEtaTracker,
  estimateText,
  nameOf,
  playTestNoteText,
  preflightFixFor,
  setupActionOf,
  setupHeading,
  setupStepLabels,
  sortPreflightChecks,
  viewOf,
} from '../setup-model.js';
import {
  cancelChange,
  getFlow,
  loadSaved,
  pickDlc,
  pickFolder,
  pickPackage,
  refreshCoopMeta,
  refreshOverviewMeta,
  refreshPreflight,
  resetFlowForMount,
  runCancelUnpack,
  runOpenGameDir,
  runOpenSetupLog,
  runPauseSetup,
  runStartSetup,
  saveGentle,
  saveOption,
  saveSmall,
  setFlowFlags,
  subscribeFlow,
  takePath,
} from './setup-flow.js';

const LAYOUT = `Game/
  base/
    exefs/    main, sdk, subsdk0, rtld, main.npdm
    romfs/
  updates/<version>/
    exefs/
    romfs/
  aoc/<add-on id>/romfs/    optional`;

function filesListHtml(s, flow) {
  const report = flow.report;
  const rows = [];

  if (report?.candidates?.length) {
    for (const c of report.candidates) {
      const v = candidateVerdict(c, report.chosen);
      const failSummary = !v.ok && v.failedChecks.length
        ? `${v.label}: ${v.failedChecks.slice(0, 2).map((k) => fromBackend(k.label)).join(', ')}`
        : v.label;
      const rightIcon = v.icon
        ? `<span class="row-icon ${v.ok ? 'ok' : 'bad'}">${icon(v.icon)}</span>`
        : '';
      rows.push(`<div class="row">
        <div class="row-text">
          <span class="row-label">${esc(nameOf(c.kind, c.version))}</span>
          <small class="row-detail">${esc(failSummary)}</small>
        </div>
        ${rightIcon}
      </div>`);
    }
  } else if (s.app?.dump) {
    rows.push(`<div class="row">
      <div class="row-text">
        <span class="row-label">${esc(nameOf(s.app.dump.kind, s.app.dump.version))}</span>
        <small class="row-detail">${esc(t('Will be used'))}</small>
      </div>
      <span class="row-icon ok">${icon('check')}</span>
    </div>`);
  }

  const aoc = report?.aoc ?? [];
  if (aoc.length) {
    rows.push(`<div class="row">
      <div class="row-text">
        <span class="row-label">${esc(t('Add-on content: {count} found', { count: aoc.length }))}</span>
        <small class="row-detail selectable">${esc(aoc.join(', '))}</small>
      </div>
      <span class="row-icon ok">${icon('check')}</span>
    </div>`);
  }

  if (!rows.length) return '';
  return `<div class="rows files">${rows.join('')}</div>`;
}

function candidateDetailHtml(c, chosen) {
  const v = candidateVerdict(c, chosen);
  const checks = (c.checks ?? []).map((k) => `<li class="${k.ok ? 'ok' : 'bad'}">${icon(k.ok ? 'circle-check' : 'circle-x')}<span>${esc(fromBackend(k.label))}</span></li>`);
  return `<div class="setup-cand-detail">
    <div class="setup-cand-head">
      <strong>${esc(nameOf(c.kind, c.version))}</strong>
      <span class="tag">${esc(v.label)}</span>
    </div>
    <div class="mono dim selectable">${esc(c.path)}</div>
    ${v.state === 'unneeded' || !checks.length ? '' : `<ul class="setup-cand-checks">${checks.join('')}</ul>`}
  </div>`;
}

function detailsHtml(flow) {
  const r = flow.report;
  const aoc = r?.aoc ?? [];
  return `<details class="setup-details" id="setup-details">
    <summary>${icon('chevron-right')}<span>${esc(t('Show details'))}</span></summary>
    <div class="setup-details-body">
      ${(r?.candidates ?? []).map((c) => candidateDetailHtml(c, r.chosen)).join('')}
      ${aoc.length ? `<p>${esc(t('Add-on content: {count} found', { count: aoc.length }))} (<span class="selectable">${aoc.map(esc).join(', ')}</span>)</p>` : ''}
      <pre class="setup-tree selectable">${esc(LAYOUT)}</pre>
      <p>${esc(t('The files must already be decrypted. The highest valid update is used, otherwise the base game.'))}</p>
      <p>${esc(t('A .nup or .nx is unpacked once into nup_dump next to the game and needs the free space of the full game. Add-ons (DLC) in it are unpacked to nup_dump/aoc and found on their own.'))}</p>
      <p>${esc(t('The launcher only reads this folder and never writes to it (a .nup or .nx is unpacked into its own copy).'))}</p>
      <p>${esc(t("DLC comes as a decrypted .nsp: press Add DLC (or drop the file here) and its add-on is unpacked into the folder pkp.ini's aoc_dir names, aoc next to the game when it names none."))}</p>
    </div>
  </details>`;
}

function pathFormHtml(flow) {
  return `<form class="setup-path-form" data-setup-form="path">
    ${textField('setup-path-input', flow.saved, 'C:/path/to/Game', { mono: true, label: t('Game files path') })}
    ${button(t('Use this path'), { type: 'submit' })}
    ${button(t('Cancel'), { variant: 'quiet', attrs: { 'data-setup-act': 'cancel-type' } })}
  </form>`;
}

function preflightChecksHtml(pre, flow, { canOpenSettings }) {
  if (!pre?.checks?.length) return '';
  const items = sortPreflightChecks(pre.checks);
  const rowsHtml = items.map((c) => {
    const isFail = c.level === 'fail';
    const isOk = c.level === 'ok';
    const fix = preflightFixFor(c, { gentle: flow.gentle, canOpenSettings });
    const title = fromBackend(c.title);
    const detail = fromBackend(c.detail);
    return `<div class="row">
      <span class="setup-check-icon${isOk ? ' ok' : ''}">${icon(isOk ? 'check' : 'triangle-alert')}</span>
      <div class="row-text">
        <span class="row-label">${esc(title)}${isFail ? `<span class="tag">${esc(t('Must be fixed'))}</span>` : ''}</span>
        ${detail ? `<small class="row-detail selectable">${esc(detail)}</small>` : ''}
      </div>
      ${fix ? `<div class="row-control">${button(fix.label, { variant: 'sm', icon: fix.icon, attrs: { 'data-setup-act': fix.action } })}</div>` : ''}
    </div>`;
  }).join('');

  const heading = pre.blocked ? t('Checks') : t('Check these before you start');
  return `<section>
    <h2>${esc(heading)}</h2>
    <div class="rows setup-checks-list">${rowsHtml}</div>
    ${!pre.blocked ? `<div class="acts">${button(t('Check again'), { variant: 'sm', icon: 'refresh-cw', busy: flow.checkingPreflight, disabled: flow.checkingPreflight, attrs: { 'data-setup-act': 'recheck-preflight' } })}</div>` : ''}
  </section>`;
}

function preflightBlockBannerHtml(pre, flow) {
  if (!pre?.blocked) return '';
  return `<div class="prob" role="alert">
    ${icon('triangle-alert')}
    <h2>${esc(t('Set up cannot start yet'))}</h2>
    <p>${esc(t('The game cannot start until the items marked below are fixed. Your saves and game files were not changed.'))}</p>
    <div class="acts">
      ${button(t('Check again'), { icon: 'refresh-cw', busy: flow.checkingPreflight, disabled: flow.checkingPreflight, attrs: { 'data-setup-act': 'recheck-preflight' } })}
    </div>
  </div>`;
}

function optionsSectionHtml(s, flow, { showSmall }) {
  const note = playTestNoteText(flow.playTestNote);
  const items = [];
  if (showSmall) {
    items.push(row(
      t('Packed shader files (about 20 GB smaller)'),
      toggleSwitch('setup-opt-small', flow.small, { attrs: { 'data-setup-opt': 'small' } }),
    ));
  }
  items.push(row(
    t('Slower, keeps the PC usable'),
    toggleSwitch('setup-opt-gentle', flow.gentle, { attrs: { 'data-setup-opt': 'gentle' } }),
  ));
  if (flow.canOptimize) {
    items.push(row(
      t('Optimized build (experimental): about 10 % less CPU work per frame. The first build takes about 2.5 times longer: it builds a test version and plays a short automatic session to learn how the game runs.'),
      toggleSwitch('setup-opt-optimize', flow.optimize, { attrs: { 'data-setup-opt': 'optimize' } }),
    ));
  }
  items.push(row(
    t('Tune for this CPU: about 3 to 5 % more fps. The game then only runs on this PC. No extra build time.'),
    toggleSwitch('setup-opt-tune', flow.tune, { attrs: { 'data-setup-opt': 'tune' } }),
  ));
  return `<section>
    <h2>${esc(t('Options'))}</h2>
    <div class="rows">${items.join('')}</div>
    ${note ? `<p class="setup-playtest-note">${esc(note)}</p>` : ''}
  </section>`;
}

function coopSectionHtml(flow) {
  const coop = flow.coop;
  if (!coop) return '';
  const copy = coopSetupCopy(coop);
  if (!copy) return '';
  const errLine = coop.error
    ? `<p class="setup-playtest-note selectable">${esc(t('The last try failed: {error}', { error: fromBackend(coop.error) }))}</p>`
    : '';
  return `<section>
    <h2>${esc(t('Co-op'))}</h2>
    <div class="rows">
      ${row(
        copy.title,
        copy.actionLabel
          ? button(copy.actionLabel, { variant: 'sm', icon: 'wrench', attrs: { 'data-setup-act': 'setup-coop' } })
          : `<span class="row-icon ok">${icon('check')}</span>`,
        { detail: copy.detail },
      )}
    </div>
    ${errLine}
  </section>`;
}

/**
 * Mounts the Marquee setup flow into `host`.
 * `opts.mode`: 'overview' (inside Recompia Overview when not ready) | 'subpage' (recompia-setup.js).
 */
export function mountSetupView(host, ctx, opts = {}) {
  const isSubpage = opts.mode === 'subpage';
  if (isSubpage) {
    resetFlowForMount({ change: !!opts.change, again: !!opts.again });
  }

  host.innerHTML = `<div class="setup-view" id="setup-view-root"></div>`;
  const root = host.querySelector('#setup-view-root');
  const eta = createEtaTracker();
  let shownView = '';
  let shownKey = '';
  let alive = true;

  const canOpenSettings = () => {
    const tabs = ctx?.game?.tabs?.(store.state, ctx.mode) ?? [];
    return tabs.some((tb) => tb.id === 'settings');
  };

  function primaryButtonHtml(s, view, flow) {
    const a = setupActionOf(s, view, flow.preflight);
    return button(a.label, {
      variant: 'primary',
      icon: a.icon,
      busy: a.busy,
      disabled: a.disabled,
      reason: a.reason,
      id: 'setup-primary-btn',
      attrs: { 'data-setup-act': 'primary', 'data-focus': '' },
    });
  }

  function renderViewMarkup(s, view, flow) {
    const kind = s.app?.readiness?.kind;
    const savedPath = flow.report?.path || s.app?.dump?.path || flow.saved;
    const canCancel = flow.changing && (s.app?.dump || flow.saved);

    switch (view) {
      case 'loading':
        return `<section><h2>${esc(t('Loading'))}</h2></section>`;

      case 'down':
        return `<div class="prob" role="alert">
          ${icon('triangle-alert')}
          <h2>${esc(t('The launcher is not answering'))}</h2>
          <p class="selectable">${esc(s.loadError)}</p>
          <div class="acts">
            ${button(t('Try again'), { variant: 'primary', icon: 'refresh-cw', attrs: { 'data-setup-act': 'refresh', 'data-focus': '' } })}
          </div>
        </div>`;

      case 'choose':
        return `<section>
          <h2>${esc(t('Choose your game files'))}</h2>
          <p class="setup-lead">${esc(t('You need your own copy of the game. None is included.'))}</p>
          <p class="setup-lead dim">${esc(t('The launcher only reads this folder and never writes to it (a .nup or .nx is unpacked into its own copy).'))}</p>
          <div class="acts">
            ${button(t('Choose a folder'), { variant: 'primary', icon: 'folder-open', attrs: { 'data-setup-act': 'folder', 'data-focus': '' } })}
            ${button(t('Choose a .nup or .nx file'), { icon: 'file-archive', attrs: { 'data-setup-act': 'package' } })}
            ${flow.typing ? '' : button(t('Enter a path'), { variant: 'quiet', attrs: { 'data-setup-act': 'type' } })}
            ${canCancel ? button(t('Cancel'), { variant: 'quiet', attrs: { 'data-setup-act': 'cancel-change' } }) : ''}
          </div>
          ${flow.typing ? pathFormHtml(flow) : ''}
          ${detailsHtml(flow)}
        </section>`;

      case 'checking':
        return `<section>
          <h2>${esc(t('Checking your game files'))}</h2>
          <div class="setup-checking">
            ${icon('loader-circle', 'spin')}
            <span class="mono dim cut selectable" title="${esc(typeof flow.checking === 'string' ? flow.checking : flow.saved)}">${esc(typeof flow.checking === 'string' ? flow.checking : flow.saved)}</span>
          </div>
        </section>`;

      case 'bad': {
        const errors = flow.error
          ? [flow.error]
          : flow.report?.errors?.length
            ? flow.report.errors.map(fromBackend)
            : [fromBackend(s.app?.readiness?.detail) || t('These files cannot be used.')];
        const foundHtml = filesListHtml(s, flow);
        return `<div class="prob" role="alert">
          ${icon('triangle-alert')}
          <h2>${esc(t('These game files will not work'))}</h2>
          ${errors.map((m) => `<p class="selectable">${esc(m)}</p>`).join('')}
          <div class="acts">
            ${button(t('Choose a folder'), { variant: 'primary', icon: 'folder-open', attrs: { 'data-setup-act': 'folder', 'data-focus': '' } })}
            ${button(t('Choose a .nup or .nx file'), { icon: 'file-archive', attrs: { 'data-setup-act': 'package' } })}
            ${flow.typing ? '' : button(t('Enter a path'), { variant: 'quiet', attrs: { 'data-setup-act': 'type' } })}
            ${s.app?.dump ? button(t('Cancel'), { variant: 'quiet', attrs: { 'data-setup-act': 'cancel-change' } }) : ''}
          </div>
          ${flow.typing ? pathFormHtml(flow) : ''}
        </div>
        ${flow.report?.path || foundHtml ? `<section>
          <h2>${esc(t('What was found'))}</h2>
          ${flow.report?.path ? `<p class="dim cut selectable setup-path-line" title="${esc(flow.report.path)}">${esc(flow.report.path)}</p>` : ''}
          ${foundHtml}
          ${detailsHtml(flow)}
        </section>` : `<section>${detailsHtml(flow)}</section>`}`;
      }

      case 'unpack':
        return `<section class="setup-progress">
          <h2>${esc(t('Unpacking your game files'))}</h2>
          <p class="setup-pc num" id="setup-pct"></p>
          ${progress(null, { label: t('Unpacking progress'), id: 'setup-bar' })}
          <p class="mono dim cut setup-msg" id="setup-unpack-file"></p>
          <div class="acts">
            ${button(t('Cancel'), { icon: 'x', attrs: { 'data-setup-act': 'cancel-unpack', 'data-focus': '' } })}
          </div>
        </section>`;

      case 'noexe':
        return `<div class="prob" role="alert">
          ${icon('triangle-alert')}
          <h2>${esc(t('The game is missing'))}</h2>
          <p class="selectable">${esc(fromBackend(s.app?.readiness?.detail))}</p>
          <div class="acts">
            ${canOpenSettings() ? button(t('Choose game folder'), { variant: 'primary', icon: 'folder-open', attrs: { 'data-setup-act': 'open-settings', 'data-focus': '' } }) : ''}
            ${button(t('Open folder'), { variant: canOpenSettings() ? '' : 'primary', icon: 'folder-open', attrs: { 'data-setup-act': 'open-game-dir' } })}
            ${button(t('Check again'), { variant: 'quiet', icon: 'refresh-cw', attrs: { 'data-setup-act': 'refresh' } })}
          </div>
        </div>`;

      case 'mixed':
        return `<div class="prob" role="alert">
          ${icon('triangle-alert')}
          <h2>${esc(t('Not ready'))}</h2>
          <p class="selectable">${esc(fromBackend(s.app?.readiness?.detail))}</p>
          <div class="acts">
            ${button(t('Check again'), { variant: 'primary', icon: 'refresh-cw', attrs: { 'data-setup-act': 'refresh', 'data-focus': '' } })}
            ${button(t('Open folder'), { icon: 'folder-open', attrs: { 'data-setup-act': 'open-game-dir' } })}
          </div>
        </div>`;

      case 'running':
        return `<section class="setup-progress">
          <h2>${esc(t('Setting up'))}</h2>
          <p class="setup-pc num" id="setup-pct"></p>
          ${progress(null, { label: t('Setup progress'), id: 'setup-bar' })}
          <p class="setup-meta-line num"><b id="setup-step-name"></b><span class="dim" id="setup-eta"></span></p>
          <p class="setup-msg dim num" id="setup-msg"></p>
          ${steps(setupStepLabels(s.setup?.progress?.phase), 0, { id: 'setup-steps' })}
          <div class="acts">
            ${button(t('Pause'), { icon: 'pause', id: 'setup-pause-btn', attrs: { 'data-setup-act': 'pause', 'data-focus': '' } })}
            ${button(t('Open setup log'), { icon: 'file-text', attrs: { 'data-setup-act': 'log' } })}
          </div>
          <p class="dim setup-note">${esc(t('You can go back or start another game. This goes on.'))} ${esc(t('Finished work is kept.'))}</p>
        </section>`;

      case 'error':
        return `<div class="prob" role="alert">
          ${icon('triangle-alert')}
          <h2>${esc(t('Setup stopped'))}</h2>
          <pre class="setup-error-pre selectable">${esc(fromBackend(s.setup?.progress?.message))}</pre>
          <p class="dim">${esc(t('Finished work is kept.'))}</p>
          <div class="acts">
            <span id="setup-primary-slot">${primaryButtonHtml(s, view, flow)}</span>
            ${button(t('Change game files'), { icon: 'folder-open', attrs: { 'data-setup-act': 'change' } })}
            ${button(t('Open setup log'), { icon: 'file-text', attrs: { 'data-setup-act': 'log' } })}
            ${s.app?.readiness?.kind === 'ready' ? button(t('Play'), { variant: 'quiet', icon: 'play', disabled: !!s.starting, reason: s.starting ? t('One moment') : '', attrs: { 'data-setup-act': 'play' } }) : ''}
          </div>
        </div>
        ${optionsSectionHtml(s, flow, { showSmall: false })}`;

      case 'paused':
        return `<div id="setup-preflight-banner"></div>
        <div id="setup-preflight-top"></div>
        <section>
          <h2>${esc(t('Setup paused'))}</h2>
          <p class="setup-lead dim">${esc(t('Finished work is kept.'))}</p>
          ${savedPath ? `<p class="dim cut selectable setup-path-line" title="${esc(savedPath)}">${esc(savedPath)}</p>` : ''}
          ${filesListHtml(s, flow)}
          <div class="acts">
            <span id="setup-primary-slot">${primaryButtonHtml(s, view, flow)}</span>
            ${button(t('Change'), { icon: 'folder-open', attrs: { 'data-setup-act': 'change' } })}
            ${button(t('Add DLC'), { icon: 'plus', attrs: { 'data-setup-act': 'dlc' } })}
            ${button(t('Open setup log'), { variant: 'quiet', icon: 'file-text', attrs: { 'data-setup-act': 'log' } })}
          </div>
          <p class="dim num setup-fact" id="setup-fact"></p>
          <small class="disabled-why" id="setup-disabled-why" hidden></small>
        </section>
        <div id="setup-preflight-warn"></div>
        ${optionsSectionHtml(s, flow, { showSmall: false })}
        ${detailsHtml(flow)}`;

      case 'setup': {
        const finish = needsFinish(kind);
        const showDetail = finish || !['setup', 'resume', 'ready'].includes(kind);
        return `<div id="setup-preflight-banner"></div>
        <div id="setup-preflight-top"></div>
        <section>
          <h2>${esc(setupHeading(s, flow))}</h2>
          ${showDetail && s.app?.readiness?.detail ? `<p class="setup-lead selectable">${esc(fromBackend(s.app.readiness.detail))}</p>` : ''}
          ${savedPath ? `<p class="dim cut selectable setup-path-line" title="${esc(savedPath)}">${esc(savedPath)}</p>` : ''}
          ${filesListHtml(s, flow)}
          <div class="acts">
            <span id="setup-primary-slot">${primaryButtonHtml(s, view, flow)}</span>
            ${button(t('Change'), { icon: 'folder-open', attrs: { 'data-setup-act': 'change' } })}
            ${button(t('Add DLC'), { icon: 'plus', attrs: { 'data-setup-act': 'dlc' } })}
            ${flow.again ? button(t('Cancel'), { variant: 'quiet', attrs: { 'data-setup-act': 'not-again' } }) : ''}
          </div>
          <p class="dim num setup-fact" id="setup-fact"></p>
          <small class="disabled-why" id="setup-disabled-why" hidden></small>
        </section>
        <div id="setup-preflight-warn"></div>
        ${optionsSectionHtml(s, flow, { showSmall: kind === 'setup' })}
        ${detailsHtml(flow)}`;
      }

      case 'done': {
        const note = playTestNoteText(flow.playTestNote);
        return `<section>
          <h2>${esc(s.setup?.progress?.state === 'done' ? t('Setup finished') : t('Ready to play'))}</h2>
          ${savedPath ? `<p class="dim cut selectable setup-path-line" title="${esc(savedPath)}">${esc(savedPath)}</p>` : ''}
          ${filesListHtml(s, flow)}
          ${note ? `<p class="setup-playtest-note">${esc(note)}</p>` : ''}
          <div class="acts">
            ${button(t('Set up again'), { icon: 'wrench', attrs: { 'data-setup-act': 'again', 'data-focus': '' } })}
            ${button(t('Change'), { icon: 'folder-open', attrs: { 'data-setup-act': 'change' } })}
            ${button(t('Add DLC'), { icon: 'plus', attrs: { 'data-setup-act': 'dlc' } })}
            ${button(t('Open setup log'), { variant: 'quiet', icon: 'file-text', attrs: { 'data-setup-act': 'log' } })}
          </div>
          ${detailsHtml(flow)}
        </section>
        ${coopSectionHtml(flow)}`;
      }

      default:
        return '';
    }
  }

  /** Computes a coarse key for structural changes so live ticks never rewrite mounted markup. */
  function structureKey(s, view, flow) {
    if (view === 'running' || view === 'unpack') return view;
    const kind = s.app?.readiness?.kind ?? '';
    const path = flow.report?.path || s.app?.dump?.path || flow.saved;
    const cands = (flow.report?.candidates ?? []).map((c) => `${c.path}:${c.ok}`).join('|');
    const aoc = (flow.report?.aoc ?? []).join(',');
    const coop = flow.coop ? `${flow.coop.state}:${flow.coop.error}` : '';
    return JSON.stringify([
      view, kind, path, cands, aoc,
      flow.typing, flow.changing, flow.again, flow.error, flow.canOptimize, flow.playTestNote,
      s.loadError, s.app?.readiness?.detail, view === 'error' ? s.setup?.progress?.message : '',
      coop,
    ]);
  }

  function patchLive(s, view, flow) {
    root.classList.toggle('setup-dropping', !!s.dragging && !['running', 'unpack', 'checking'].includes(view));

    // Patch build option switches in place
    for (const [id, on] of [
      ['setup-opt-small', flow.small],
      ['setup-opt-gentle', flow.gentle],
      ['setup-opt-optimize', flow.optimize],
      ['setup-opt-tune', flow.tune],
    ]) {
      const sw = root.querySelector(`#${id}`);
      if (sw) sw.setAttribute('aria-checked', on ? 'true' : 'false');
    }

    // Patch primary button & preflight regions in place
    if (view === 'setup' || view === 'paused' || view === 'error') {
      const priSlot = root.querySelector('#setup-primary-slot');
      if (priSlot) {
        const a = setupActionOf(s, view, flow.preflight);
        const btn = priSlot.querySelector('#setup-primary-btn');
        if (btn) {
          btn.disabled = !!a.disabled;
          btn.toggleAttribute('aria-busy', !!a.busy);
          if (a.disabled && a.reason) {
            btn.title = a.reason;
            btn.setAttribute('aria-description', a.reason);
          } else {
            btn.removeAttribute('title');
            btn.removeAttribute('aria-description');
          }
          const span = btn.querySelector('span');
          if (span && span.textContent !== a.label) span.textContent = a.label;
        }
        const whyEl = root.querySelector('#setup-disabled-why');
        if (whyEl) {
          const showWhy = !!a.disabled && !!a.reason;
          whyEl.textContent = showWhy ? a.reason : '';
          whyEl.hidden = !showWhy;
        }
      }

      const factEl = root.querySelector('#setup-fact');
      if (factEl) {
        const needBytes = flow.preflight?.need_bytes ?? null;
        const txt = estimateText(s, view, { gentle: flow.gentle, needBytes });
        if (factEl.textContent !== txt) factEl.textContent = txt;
      }

      const pre = flow.preflight;
      const bannerSlot = root.querySelector('#setup-preflight-banner');
      const topChecksSlot = root.querySelector('#setup-preflight-top');
      const warnChecksSlot = root.querySelector('#setup-preflight-warn');
      if (bannerSlot && topChecksSlot && warnChecksSlot) {
        const optsFix = { canOpenSettings: canOpenSettings() };
        if (pre?.blocked) {
          patchHtml(bannerSlot, preflightBlockBannerHtml(pre, flow));
          patchHtml(topChecksSlot, preflightChecksHtml(pre, flow, optsFix));
          patchHtml(warnChecksSlot, '');
        } else if (pre?.warnings > 0) {
          patchHtml(bannerSlot, '');
          patchHtml(topChecksSlot, '');
          patchHtml(warnChecksSlot, preflightChecksHtml(pre, flow, optsFix));
        } else {
          patchHtml(bannerSlot, '');
          patchHtml(topChecksSlot, '');
          patchHtml(warnChecksSlot, '');
        }
      }
    }

    // Patch running progress in place
    if (view === 'running') {
      const p = s.setup?.progress ?? {};
      const { step, pct } = setupStepOf(p);
      const pctEl = root.querySelector('#setup-pct');
      if (pctEl) pctEl.textContent = setupStepText(p);

      const barEl = root.querySelector('#setup-bar');
      if (barEl) {
        const fill = barEl.querySelector('i');
        if (pct === null) {
          barEl.setAttribute('data-indeterminate', '');
          barEl.removeAttribute('aria-valuenow');
        } else {
          barEl.removeAttribute('data-indeterminate');
          barEl.setAttribute('aria-valuenow', String(pct));
          if (fill) fill.style.width = `${pct}%`;
        }
      }

      const labels = setupStepLabels(p.phase);
      const stepNameEl = root.querySelector('#setup-step-name');
      if (stepNameEl) stepNameEl.textContent = labels[step] || labels[0];

      const etaEl = root.querySelector('#setup-eta');
      if (etaEl) {
        const etaTxt = eta.update(p);
        etaEl.textContent = etaTxt ? `· ${etaTxt}` : '';
      }

      const msgEl = root.querySelector('#setup-msg');
      if (msgEl) {
        const msg = fromBackend(p.message);
        msgEl.textContent = msg;
        msgEl.title = msg;
      }

      const stepList = root.querySelectorAll('#setup-steps li');
      for (const [i, li] of stepList.entries()) {
        const st = i < step ? 'done' : i === step ? 'now' : '';
        const lblText = labels[i] || '';
        if (li.dataset.state !== st || li.dataset.label !== lblText) {
          li.dataset.state = st;
          li.dataset.label = lblText;
          if (st === 'now') li.setAttribute('aria-current', 'step');
          else li.removeAttribute('aria-current');
          const markHtml = i < step ? icon('check') : `<span class="num">${i + 1}</span>`;
          li.innerHTML = `${markHtml}<span>${esc(lblText)}</span>`;
        }
      }

      const pauseBtn = root.querySelector('#setup-pause-btn');
      if (pauseBtn) {
        pauseBtn.disabled = !!flow.pausing;
        const sp = pauseBtn.querySelector('span');
        if (sp) sp.textContent = flow.pausing ? t('Pausing') : t('Pause');
      }
    }

    // Patch unpack progress in place
    if (view === 'unpack') {
      const n = s.unpack;
      const pct = n?.total ? Math.min(100, Math.floor((100 * n.done) / n.total)) : null;
      const pctEl = root.querySelector('#setup-pct');
      if (pctEl) pctEl.textContent = pct === null ? t('Reading') : `${pct}%`;
      const barEl = root.querySelector('#setup-bar');
      if (barEl) {
        const fill = barEl.querySelector('i');
        if (pct === null) {
          barEl.setAttribute('data-indeterminate', '');
          barEl.removeAttribute('aria-valuenow');
        } else {
          barEl.removeAttribute('data-indeterminate');
          barEl.setAttribute('aria-valuenow', String(pct));
          if (fill) fill.style.width = `${pct}%`;
        }
      }
      const fileEl = root.querySelector('#setup-unpack-file');
      if (fileEl) {
        fileEl.textContent = n?.file || '';
        fileEl.title = n?.file || '';
      }
    }
  }

  function draw() {
    if (!alive) return;
    const s = store.state;
    const flow = getFlow();
    const view = viewOf(s, flow);

    if (view === 'running') {
      if (flow.again) setFlowFlags({ again: false });
    } else {
      if (flow.pausing) flow.pausing = false;
      eta.reset();
    }

    if (view === 'setup' || view === 'paused') {
      refreshPreflight(false);
    }
    if (view === 'done' && shownView && shownView !== 'done') {
      refreshOverviewMeta();
      refreshCoopMeta();
    }

    const key = structureKey(s, view, flow);
    const moved = shownView !== '' && shownView !== 'loading' && shownView !== view;
    if (key !== shownKey) {
      shownKey = key;
      const html = renderViewMarkup(s, view, flow);
      if (root.dataset.html !== html) {
        root.innerHTML = html;
        root.dataset.html = html;
      }
    }
    shownView = view;
    patchLive(s, view, flow);

    if (moved) {
      root.querySelector('[data-focus]:not(:disabled)')?.focus({ preventScroll: true });
    }
  }

  const onSubmit = (e) => {
    const form = e.target.closest('[data-setup-form="path"]');
    if (!form) return;
    e.preventDefault();
    const input = form.querySelector('#setup-path-input');
    if (input) takePath(input.value);
  };

  const onClick = (e) => {
    const optBtn = e.target.closest('[data-setup-opt]');
    if (optBtn && !optBtn.disabled) {
      const next = optBtn.getAttribute('aria-checked') !== 'true';
      switch (optBtn.dataset.setupOpt) {
        case 'small': saveSmall(next); return;
        case 'gentle': saveGentle(next); return;
        case 'optimize': saveOption('optimized_build', next); return;
        case 'tune': saveOption('tune_cpu', next); return;
      }
    }

    const actBtn = e.target.closest('[data-setup-act]');
    if (!actBtn || actBtn.disabled) return;
    switch (actBtn.dataset.setupAct) {
      case 'folder': pickFolder(); return;
      case 'package': pickPackage(); return;
      case 'dlc': pickDlc(); return;
      case 'type':
        setFlowFlags({ typing: true });
        root.querySelector('#setup-path-input')?.focus();
        return;
      case 'cancel-type':
        setFlowFlags({ typing: false });
        return;
      case 'change':
        setFlowFlags({ changing: true, typing: false });
        return;
      case 'cancel-change':
        cancelChange();
        return;
      case 'again':
        setFlowFlags({ again: true });
        refreshPreflight(true);
        return;
      case 'not-again':
        setFlowFlags({ again: false });
        return;
      case 'home':
        ctx?.openTab?.('overview');
        return;
      case 'play':
        Promise.resolve(ctx?.runBeforePlay?.()).then((ok) => {
          if (ok !== false) store.play();
        });
        return;
      case 'open-settings':
        ctx?.openTab?.('settings');
        return;
      case 'open-game-dir':
        runOpenGameDir();
        return;
      case 'enable-gentle':
        saveGentle(true);
        toast(t('Slower, keeps the PC usable'), 'ok');
        return;
      case 'recheck-preflight':
        refreshPreflight(true);
        return;
      case 'refresh':
        store.refresh();
        return;
      case 'cancel-unpack':
        runCancelUnpack();
        return;
      case 'pause':
        runPauseSetup();
        return;
      case 'log':
        runOpenSetupLog();
        return;
      case 'setup-coop':
        runStartSetup({ coop: true });
        return;
      case 'primary': {
        const a = setupActionOf(store.state, shownView, getFlow().preflight);
        if (a.disabled) return;
        if (a.run === 'setup') runStartSetup();
        else if (a.run === 'refresh') store.refresh();
        else if (a.run === 'game-folder') ctx?.openTab?.('settings');
        else if (a.run === 'choose') setFlowFlags({ changing: true });
      }
    }
  };

  root.addEventListener('submit', onSubmit);
  root.addEventListener('click', onClick);

  const offFlow = subscribeFlow(() => draw());
  const offStore = store.subscribe((s, why) => {
    if (why === 'drop' && s.dropped?.length) takePath(s.dropped[0]);
    if (why === 'app' && SETUP_KINDS.has(s.app?.readiness?.kind)) refreshPreflight(false);
    draw();
  });

  loadSaved();
  draw();

  return () => {
    alive = false;
    root.removeEventListener('submit', onSubmit);
    root.removeEventListener('click', onClick);
    offFlow();
    offStore();
  };
}
