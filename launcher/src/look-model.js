// The launcher's themes. A theme has a style (how things are shaped, data-look on <html>) and, for the frosted ones, a colour set
// (data-theme). Only styles and Recompia's background picture differ: pages and functions are the same in all of them.
//   style/themes.css         shared by every style but classic (data-soft)
//   style/theme-<style>.css  frosted (with its colour sets), toybox, sticker, arcade
//   style/classic*.css       the launcher before 0.27
// No translations here: main.js needs this before the language is read (theme-list.js has the names).

export const LOOK_CLASSIC = 'classic';
/** Not a theme: "away from classic", to the theme before it or the default one. */
export const LOOK_NEW = 'new';
export const DEFAULT_THEME = 'ocean';
const STORAGE_KEY = 'look';

const STYLES = {
  ocean: 'frosted', graphite: 'frosted', meadow: 'frosted', midnight: 'frosted', violet: 'frosted', berry: 'frosted', plum: 'frosted', daylight: 'frosted',
  toybox: 'toybox', sticker: 'sticker', arcade: 'arcade', [LOOK_CLASSIC]: 'classic',
};
export const THEME_IDS = Object.keys(STYLES);
const listeners = new Set();
let shown = DEFAULT_THEME;
let beforeClassic = DEFAULT_THEME;

export const normalizeLook = (v) => (v === LOOK_NEW ? beforeClassic : Object.hasOwn(STYLES, v ?? '') ? v : DEFAULT_THEME);

const defaultStorage = () => { try { return globalThis.localStorage ?? null; } catch { return null; } };

export function savedLook(storage = defaultStorage()) {
  try { return normalizeLook(storage?.getItem(STORAGE_KEY)); } catch { return DEFAULT_THEME; }
}

/** WebKitGTK draws see-through blur slowly on some graphics cards, so Linux gets denser glass without it. */
const plainGlass = (nav = globalThis.navigator) => /Linux/i.test(nav?.userAgent || '') && !/Android/i.test(nav?.userAgent || '');

/** Shows a theme at once, without a reload. */
export function applyLook(look = savedLook(), root = globalThis.document?.documentElement) {
  const next = normalizeLook(look);
  if (root) {
    root.setAttribute('data-look', STYLES[next]);
    root.setAttribute('data-theme', next);
    root.toggleAttribute('data-soft', next !== LOOK_CLASSIC);
    root.toggleAttribute('data-plain-glass', plainGlass());
  }
  shown = next;
  if (next !== LOOK_CLASSIC) beforeClassic = next;
  return next;
}

/** Remembers and shows a theme. It still applies for this start when storage is unavailable. */
export function setLook(look, { storage = defaultStorage(), root } = {}) {
  const next = normalizeLook(look);
  try {
    if (next === DEFAULT_THEME) storage?.removeItem(STORAGE_KEY);
    else storage?.setItem(STORAGE_KEY, next);
  } catch { /* not remembered */ }
  applyLook(next, root);
  for (const fn of [...listeners]) fn(next);
  return next;
}

/** Calls `fn(id)` after another theme was chosen. Returns how to stop. */
export function onLook(fn) {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

export const currentLook = () => shown;
export const isClassic = () => shown === LOOK_CLASSIC;
