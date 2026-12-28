// Shows the notices of NOTICES.md (remote-notices-model.js) at the top of Games, a game's Overview and Link Play.
// Read at start from the last copy on this PC, then from GitHub, and again every ten minutes while the launcher is open.
import '../style/remote-notices.css';
import { api } from '../api.js';
import { language, t } from '../i18n.js';
import { LOOK_CLASSIC, LOOK_NEW, isClassic, onLook, setLook } from '../look-model.js';
import { saveLogs } from '../log-bundle.js';
import { render } from '../markdown.js';
import { parseNotices, placesOf, visibleNotices } from '../remote-notices-model.js';
import { DISCORD_URL, REPORT_URL } from '../launcher-settings-model.js';
import { openLinkOrReport } from '../report-dialog.js';
import { store } from '../store.js';
import { button, errText, esc, icon, iconButton, patchHtml, toast } from '../ui/index.js';

const CLOSED_KEY = 'dittobyte.closedNotices';
const EVERY_MS = 10 * 60 * 1000;
const ICONS = { info: 'info', warning: 'triangle-alert', important: 'circle-alert' };

let notices = [];
let closedNow = [];   // closed-notices.json, and what was closed since the start
let source = null;
let changed = () => {};
let router = null;
let openThemes = () => {};

function closedKeys() {
  try {
    const v = JSON.parse(globalThis.localStorage?.getItem(CLOSED_KEY) || '[]');
    return Array.isArray(v) ? [...v, ...closedNow] : closedNow;
  } catch {
    return closedNow;
  }
}

function close(key) {
  closedNow = [...closedNow.filter((k) => k !== key), key];
  try {
    globalThis.localStorage?.setItem(CLOSED_KEY, JSON.stringify([...new Set(closedKeys())].slice(-100)));
  } catch { /* the file below keeps it */ }
  api.closeNotices({ keys: [key] }).catch((e) => console.warn('close_notices', e));
  changed();
}

/** Reads the file of closed notices before any is shown. What only localStorage has (closed in an older launcher) goes into it. */
async function loadClosed() {
  try {
    const kept = await api.closedNotices();
    const missing = closedKeys().filter((k) => !kept.includes(k));
    closedNow = [...new Set([...kept, ...closedKeys()])];
    if (missing.length) await api.closeNotices({ keys: missing });
  } catch (e) {
    console.warn('closed_notices', e);
  }
}

async function load(refresh) {
  try {
    const text = await api.remoteNotices({ refresh });
    if (typeof text !== 'string' || !text || text === source) return;
    source = text;
    const parsed = parseNotices(text);
    for (const p of parsed.problems) console.warn('NOTICES.md', p);
    notices = parsed.notices;
    changed();
  } catch (e) {
    console.warn('remote_notices', e);
  }
}

/** Starts reading. `onChange` draws the shown page again; buttons that open a page use `pages`, the router. */
export function startRemoteNotices(onChange, pages, more = {}) {
  changed = onChange;
  router = pages;
  openThemes = more.openThemes ?? openThemes;
  onLook(() => changed());
  document.addEventListener('click', onClick);
  document.addEventListener('keydown', (e) => {
    if (e.key === 'Enter' && e.target.matches?.('.rn a[data-url]')) e.target.click();
  });
  loadClosed().then(() => load(false)).then(() => load(true));
  setInterval(() => load(true), EVERY_MS);
  globalThis.window?.addEventListener?.('online', () => load(true));
}

/** What the buttons of a notice do (BUTTONS in remote-notices-model.js); any other one is a link. */
const ACTIONS = {
  logs: { label: () => t('Save logs'), icon: 'file-archive', run: () => saveLogs() },
  report: { label: () => t('Report a problem'), icon: 'external-link', run: () => openLinkOrReport(REPORT_URL) },
  discord: { label: () => t('Join Discord'), icon: 'external-link', run: () => openLink(DISCORD_URL) },
  'classic look': { label: () => t('Use the classic look'), icon: 'image', run: () => setLook(LOOK_CLASSIC) },
  'new look': { label: () => t('Use the new look'), icon: 'image', run: () => setLook(LOOK_NEW) },
  themes: { label: () => t('Choose a theme'), icon: 'palette', run: () => openThemes() },
  'launcher settings': { label: () => t('Launcher settings'), icon: 'settings', run: () => router?.openLauncher() },
  mods: { label: () => t('Mods'), icon: 'chevron-right', run: () => router?.openGame('recompia', { tab: 'mods' }) },
  'co-op': { label: () => t('Co-op'), icon: 'chevron-right', run: () => router?.openGame('recompia', { mode: 'coop' }) },
  'link play': { label: () => t('Link Play'), icon: 'chevron-right', run: () => router?.openGame('recompia', { subpage: 'link-play' }) },
};

/** A look's button turns into the way back once that look is on. */
function buttonHtml({ action, label }) {
  const back = isClassic() ? { 'classic look': 'new look' }[action] : { 'new look': 'classic look' }[action];
  const act = ACTIONS[back ?? action];
  return button((!back && label) || act.label(), { variant: 'sm', icon: act?.icon ?? 'external-link', attrs: { 'data-rn': back ?? action, 'data-focus-key': `rn:${action}` } });
}

function noticeHtml(n) {
  return `<div class="rn rn-${n.kind}" role="${n.kind === 'important' ? 'alert' : 'status'}">
    ${icon(ICONS[n.kind])}
    <div class="rn-text">
      <strong>${esc(n.title)}</strong>
      ${n.body ? `<div class="md">${render(n.body)}</div>` : ''}
      ${n.buttons.length ? `<div class="acts">${n.buttons.map(buttonHtml).join('')}</div>` : ''}
    </div>
    ${n.close ? iconButton('x', t('Dismiss'), { variant: 'quiet', attrs: { 'data-rn': 'close', 'data-rn-key': n.key } }) : ''}
  </div>`;
}

/** Fills `slot` with the notices of the shown page. */
export function drawRemoteNotices(slot, route, mode) {
  if (!slot) return;
  const list = visibleNotices(notices, {
    places: placesOf(route, mode), version: store.state.app?.version || '', language, today: new Date().toISOString().slice(0, 10), closed: closedKeys(),
  });
  patchHtml(slot, list.map(noticeHtml).join(''));
  slot.hidden = !list.length;
}

function openLink(url) {
  api.openLink({ url }).catch((e) => toast(errText(e), 'error'));
}

function onClick(e) {
  const link = e.target.closest?.('.rn a[data-url]');
  if (link) return openLink(link.dataset.url);
  const btn = e.target.closest?.('[data-rn]');
  const action = btn?.dataset.rn;
  if (!action) return;
  if (action === 'close') return close(btn.dataset.rnKey);
  if (ACTIONS[action]) return ACTIONS[action].run();
  return openLink(action);
}
