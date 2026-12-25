// Pure HTML builders for Recompia Settings rows, group sections, banners and search results (Marquee controls).
import { num, t } from '../i18n.js';
import { fromBackend } from '../backend-text.js';
import { store } from '../store.js';
import {
  button, esc, icon, problem, progress, segmented, select, slider, textField, toggleSwitch,
} from '../ui/index.js';
import {
  customStart, isAvailable, isEnabled, isVisible, optionsFor, readAll, shownChoice,
} from '../settings-schema.js';
import { recompiaGroups, searchSettings } from '../settings-places.js';
import { busyReason } from './settings-state.js';

const GROUPS = recompiaGroups();

function clockInput(minutes) {
  const picked = new Date(Date.now() + minutes * 60000);
  return new Date(picked.getTime() - picked.getTimezoneOffset() * 60000).toISOString().slice(0, 16);
}

function clockReadout(minutes) {
  if (!minutes) return t('Matches this PC');
  const left = Math.abs(minutes);
  const days = Math.floor(left / 1440);
  const hours = Math.floor((left % 1440) / 60);
  const mins = left % 60;
  const parts = [...(days ? [`${days} d`] : []), ...(hours ? [`${hours} h`] : []), ...(mins ? [`${mins} min`] : [])];
  return t(minutes > 0 ? '{time} ahead of this PC' : '{time} behind this PC', { time: parts.join(' ') });
}

function fieldDisabledReason(f, src, e) {
  if (f.lock?.(e)) return t('Downloading DLSS');
  if (!isAvailable(f, src)) {
    if (f.id === 'game_clock') return t('Turn off the timed event above to set the date and time.');
    return t('Available after the first start of the game');
  }
  return '';
}

function actionDisabledReason(a, e) {
  if (!a.disabled) return '';
  switch (a.act) {
    case 'dlss-get': return t('Downloading DLSS');
    case 'setup-again': return !store.state.app?.dump ? t('Choose your game files first.') : busyReason(e, t('Not ready'));
    case 'compact-shaders':
    case 'expand-shaders':
      return !e.storage?.complete ? t('Set up the game first.') : busyReason(e, t('Not ready'));
    case 'repair-open':
    case 'repair-undo':
      return busyReason(e, t('Not ready'));
    case 'play-without-mods':
      return busyReason(e, t('Not ready'));
    default:
      return busyReason(e);
  }
}

function numberInput(id, value, min, max, label, disabled, reason) {
  const dis = disabled ? ` disabled${reason ? ` title="${esc(reason)}" aria-description="${esc(reason)}"` : ''}` : '';
  return `<input class="field set-num" type="number" id="${esc(id)}" value="${esc(value)}" min="${min}" max="${max}" step="1" aria-label="${esc(label)}" spellcheck="false" autocomplete="off"${dis} />`;
}

const CONTROL = {
  segmented: (_st, f, value, e, off, reason) =>
    segmented(f.id, optionsFor(f, value, e), value, { label: f.label, disabled: off, reason }),
  select: (_st, f, value, e, off, reason) =>
    select(f.id, optionsFor(f, value, e), shownChoice(f, value), { label: f.label, disabled: off, reason }),
  toggle: (_st, f, value, _e, off, reason) =>
    toggleSwitch(f.id, value, { label: f.label, disabled: off, reason, attrs: { 'data-toggle': f.id } }),
  slider: (_st, f, value, _e, off, reason) =>
    slider(f.id, f.min, f.max, value, { step: f.step, suffix: f.suffix ?? '', label: f.label, disabled: off, reason }),
  choice: (st, f, value, e, off, reason) => {
    const open = st.customOpen.has(f.id) || shownChoice(f, value) === 'custom';
    const c = f.custom;
    return `${select(f.id, optionsFor(f, value, e), open ? 'custom' : value, { label: f.label, disabled: off, reason })}
      ${open ? `${numberInput(`${f.id}--custom`, customStart(f, value), c.min, c.max, c.label, off, reason)}<span class="set-unit">${esc(c.suffix)}</span>` : ''}`;
  },
  size: (st, f, value, e, off, reason) => {
    const open = st.customOpen.has(f.id) || shownChoice(f, value) === 'custom';
    const [w, h] = String(value).split('x');
    return `${select(f.id, optionsFor(f, value, e), open ? 'custom' : value, { label: f.label, disabled: off, reason })}
      ${open ? `${numberInput(`${f.id}--w`, w, f.min, f.max, t('Window width'), off, reason)}<span class="set-unit">×</span>${numberInput(`${f.id}--h`, h, f.min, f.max, t('Window height'), off, reason)}` : ''}`;
  },
  path: (_st, f, value, e, off, reason) => {
    const holder = f.placeholder(e);
    return `<div class="set-path">
      ${textField(f.id, value, holder, {
        mono: true,
        label: f.label,
        disabled: off,
        reason,
        attrs: { title: value || holder, 'data-path': '' },
      })}
      ${button(t('Browse'), { variant: 'sm', disabled: off, reason, attrs: { 'data-act': 'browse', 'data-arg': f.id } })}
      ${f.open ? button(t('Open'), { variant: 'sm', icon: 'folder-open', attrs: { 'data-act': 'open', 'data-arg': f.open } }) : ''}
    </div>`;
  },
  text: (_st, f, value, e, off, reason) =>
    textField(f.id, value, f.placeholder?.(e) ?? '', {
      label: f.label,
      disabled: off,
      reason,
      attrs: { maxlength: 32 },
    }),
  clock: (_st, f, value, _e, off, reason) => `<div class="set-clock-ctl">
    <input class="field set-clock" type="datetime-local" id="${esc(f.id)}" value="${esc(clockInput(value))}" step="60" aria-label="${esc(f.label)}"${off ? ` disabled title="${esc(reason)}"` : ''} />
    ${button(t('Real time'), { variant: 'sm', icon: 'rotate-ccw', disabled: off, reason, attrs: { 'data-act': 'clock-real', 'data-arg': f.id } })}
    <span class="set-value">${esc(clockReadout(value))}</span>
  </div>`,
};

function actionsOf(r, e) {
  return typeof r.actions === 'function' ? r.actions(e) : r.actions ?? [];
}

function infoControl(r, e) {
  const value = typeof r.value === 'function' ? r.value(e) : r.value;
  const actions = actionsOf(r, e);
  const btns = actions.map((a) => button(a.label, {
    variant: a.primary ? 'sm' : 'sm',
    icon: a.icon,
    disabled: !!a.disabled,
    reason: actionDisabledReason(a, e),
    attrs: {
      'data-act': a.act,
      'data-arg': a.arg || false,
      'data-name': a.name || false,
      'data-focus-key': a.act === 'repair-open' ? 'open-repair' : a.act === 'change-files' ? 'open-setup' : false,
    },
  })).join('');
  const valHtml = value
    ? `<span class="set-value cut${r.mono ? ' mono' : ''}${r.selectable ? ' selectable' : ''}" title="${esc(value)}">${esc(value)}</span>`
    : '';
  return valHtml + btns;
}

function extraProgressHtml(r, e) {
  if (r.id === 'shader_storage' && e.repack) {
    const p = e.repack;
    const pct = p.total ? Math.min(100, Math.round((100 * p.done) / p.total)) : null;
    const what = p.kind === 'expand' ? t('Unpacking shader files') : t('Packing shader files');
    const line = p.total
      ? t('{what}: {done} of {total}', { what, done: num(p.done), total: num(p.total) })
      : `${what}...`;
    return `<div class="set-progress">${progress(pct, { label: what })}<span class="row-detail num">${esc(line)}</span></div>`;
  }
  if (r.id === 'dlss_file' && e.dlssBusy) {
    const p = e.dlssProgress;
    const pct = p?.total ? Math.min(100, Math.round((100 * p.done) / p.total)) : null;
    const msg = p?.message ? fromBackend(p.message) : t('Downloading DLSS');
    return `<div class="set-progress">${progress(pct, { label: t('Downloading DLSS') })}<span class="row-detail num">${esc(msg)}</span></div>`;
  }
  return '';
}

function glyphsControl(r, values, e) {
  const g = r.glyphs(values);
  if (g.text) return `<span class="set-value">${esc(g.text)}</span>`;
  if (!e.promptIcons) return `<span class="set-value">${esc(t('No icon pack in the game folder'))}</span>`;
  return `<div class="set-glyphs">${g.items.map(({ button: btnName, icon: icName }) => {
    const url = icName ? e.promptIcons(icName) : '';
    const tip = url
      ? t('Switch {button} shows this icon', { button: btnName })
      : t("Switch {button} keeps the game's own icon", { button: btnName });
    return `<figure class="set-glyph" title="${esc(tip)}">${url ? `<img src="${url}" alt="" />` : '<span class="set-glyph-none"></span>'}<figcaption>${esc(btnName)}</figcaption></figure>`;
  }).join('')}</div>`;
}

function rowWrap(r, cls, controlHtml, { detail = '', reason = '', below = '' } = {}) {
  const target = /<(?:input|select)\b[^>]*?\bid="([^"]+)"/.exec(controlHtml)?.[1];
  const tag = target ? 'label' : 'span';
  const forAttr = target ? ` for="${esc(target)}"` : '';
  const badge = r.badge ? `<span class="set-badge">${esc(r.badge)}</span>` : '';
  return `<div class="row ${cls}" data-row="${esc(r.id)}">
    <div class="row-text">
      <${tag} class="row-label" id="lbl-${esc(r.id)}"${forAttr}>${esc(r.label)}${badge}</${tag}>
      ${detail ? `<small class="row-detail">${esc(detail)}</small>` : ''}
      ${reason ? `<small class="disabled-why">${esc(reason)}</small>` : ''}
      ${below}
    </div>
    <div class="row-control">${controlHtml}</div>
  </div>`;
}

function noteRow(r, e) {
  const n = r.note(e);
  if (!n?.text) return '';
  const ic = n.kind ? icon(n.kind === 'danger' ? 'circle-x' : 'circle-check') : '';
  return `<div class="set-note ${esc(n.kind ?? '')}" data-row="${esc(r.id)}">
    ${ic}<p>${esc(n.text)}${n.path ? ` <span class="mono selectable">${esc(n.path)}</span>` : ''}</p>
  </div>`;
}

function infoDisabledReason(r, e) {
  const actions = actionsOf(r, e);
  if (!actions.length) return '';
  const disabled = actions.filter((a) => a.disabled);
  if (!disabled.length) return '';
  return actionDisabledReason(disabled[0], e);
}

function renderRow(st, r, values, e) {
  if (r.type === 'note') return noteRow(r, e);
  if (r.type === 'glyphs') return rowWrap(r, 'set-glyphrow', glyphsControl(r, values, e));
  if (r.type === 'keycap') return rowWrap(r, '', `<kbd class="set-key">${esc(r.key)}</kbd>`);
  if (r.type === 'info') {
    const below = extraProgressHtml(r, e);
    const reason = infoDisabledReason(r, e);
    return rowWrap(r, 'set-info', infoControl(r, e), { reason, below });
  }
  const off = !isEnabled(r, st.src, e);
  const reason = off ? fieldDisabledReason(r, st.src, e) : '';
  const cls = r.type === 'path' ? 'set-pathrow' : r.type === 'clock' ? 'set-clockrow' : '';
  const ctl = CONTROL[r.type](st, r, values[r.id], e, off, reason);
  return rowWrap(r, cls, ctl, { reason });
}

function bannerHtml(st, groupObj, values, e) {
  const parts = [];
  if (st.writeError) {
    parts.push(problem({
      tone: 'danger',
      icon: 'circle-x',
      body: st.writeError,
      attrs: { 'data-banner': 'err' },
    }));
  }
  const waiting = groupObj
    ? groupObj.subgroups.some((sg) => sg.rows.filter((r) => isVisible(r, values, e)).some((r) => r.at && !isAvailable(r, st.src) && r.id !== 'game_clock'))
    : st.src.controls_exists === false;
  const noExe = (!groupObj || groupObj.id === 'files') && ['no_exe', 'no_runtime'].includes(store.state.app?.readiness?.kind);
  const text = waiting
    ? t('Available after the first start of the game')
    : noExe
      ? fromBackend(store.state.app.readiness.detail)
      : e.gameBusy
        ? (groupObj?.id === 'files'
            ? t('The game is running. Close it to run setup, repair, or shader changes. Other changes apply next time the game starts.')
            : t('Changes apply next time the game starts'))
        : '';
  if (text) {
    const warn = noExe && !waiting;
    parts.push(problem({
      tone: warn ? 'warn' : 'info',
      body: text,
      attrs: { 'data-banner': text },
    }));
  }
  return parts.join('');
}

function subgroupHtml(st, title, rows, values, e) {
  if (!rows.length) return '';
  return `<div class="set-group">
    ${title ? `<h3 class="set-subhead">${esc(title)}</h3>` : ''}
    <div class="rows">${rows.map((r) => renderRow(st, r, values, e)).join('')}</div>
  </div>`;
}

function searchExtraRow(extra) {
  const badge = extra.badge ? `<span class="set-badge">${esc(extra.badge)}</span>` : '';
  return `<div class="row set-extra-row" data-row="extra:${esc(extra.id)}">
    <div class="row-text">
      <span class="row-label">${esc(extra.label)}${badge}</span>
      <small class="row-detail">${esc(extra.noteText || `${t('Mods')} · ${t('Built in')}`)}</small>
    </div>
    <div class="row-control">
      ${button(t('Open'), { variant: 'sm', icon: 'chevron-right', attrs: { 'data-open-extra': extra.id } })}
    </div>
  </div>`;
}

function searchSavesRow(item) {
  return `<div class="row set-extra-row" data-row="saves:${esc(item.id)}">
    <div class="row-text">
      <span class="row-label">${esc(item.label)}</span>
      <small class="row-detail">${esc(item.detail)}</small>
    </div>
    <div class="row-control">
      ${button(t('Open'), { variant: 'sm', icon: 'chevron-right', attrs: { 'data-open-saves': item.section, 'data-open-saves-row': item.id } })}
    </div>
  </div>`;
}

/** Renders either the active Settings group or cross-group search results (including built-in extras and Saves links). */
export function settingsBodyHtml(st, e) {
  const values = readAll(st.src);
  const q = st.query.trim();

  if (q) {
    const { groups, extras, saves } = searchSettings(q, values, e);
    const out = [bannerHtml(st, null, values, e)];
    for (const g of groups) {
      for (const sg of g.subgroups) {
        const heading = sg.title ? `${g.label} · ${sg.title}` : g.label;
        out.push(subgroupHtml(st, heading, sg.rows, values, e));
      }
    }
    if (saves.length) {
      out.push(`<div class="set-group">
        <h3 class="set-subhead">${esc(t('Saves'))}</h3>
        <div class="rows">${saves.map(searchSavesRow).join('')}</div>
      </div>`);
    }
    if (extras.length) {
      out.push(`<div class="set-group">
        <h3 class="set-subhead">${esc(`${t('Mods')} · ${t('Built in')}`)}</h3>
        <div class="rows">${extras.map(searchExtraRow).join('')}</div>
      </div>`);
    }
    if (!groups.length && !extras.length && !saves.length) {
      out.push(`<p class="dim set-empty" data-row="empty">${esc(t('Nothing matches "{query}".', { query: q }))}</p>`);
    }
    return out.join('');
  }

  const groupObj = GROUPS.find((g) => g.id === st.group) || GROUPS[0];
  const sections = groupObj.subgroups.map((sg) => {
    const visible = sg.rows.filter((r) => isVisible(r, values, e));
    return subgroupHtml(st, sg.title, visible, values, e);
  });
  return bannerHtml(st, groupObj, values, e) + sections.join('');
}
