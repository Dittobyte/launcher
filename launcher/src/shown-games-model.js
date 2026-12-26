// Which games the player wants to see (Launcher settings > General > Shown games). The hidden ones are kept, not the shown ones, so a
// game a later launcher adds shows up by itself. Per PC, in localStorage like the theme. Pure: Node runs it (scripts/test-shown-games-model.mjs).
const STORAGE_KEY = 'dittobyte.hiddenGames';
const listeners = new Set();
let hidden = null;   // Set of game ids, read at first use

const defaultStorage = () => { try { return globalThis.localStorage ?? null; } catch { return null; } };

export function savedHidden(storage = defaultStorage()) {
  try {
    const ids = JSON.parse(storage?.getItem(STORAGE_KEY) || '[]');
    return new Set(Array.isArray(ids) ? ids.filter((id) => typeof id === 'string') : []);
  } catch {
    return new Set();
  }
}

const hiddenNow = () => (hidden ??= savedHidden());

/** The games to show, in their order. Never none: a choice that would hide every game shows them all. */
export function shownOf(games, ids = hiddenNow()) {
  const shown = games.filter((g) => !ids.has(g.id));
  return shown.length ? shown : games;
}

/** Shows or hides a game and remembers it. The last game shown cannot be hidden (returns false). */
export function setGameShown(games, id, show, { storage = defaultStorage() } = {}) {
  const next = new Set(hiddenNow());
  if (show) next.delete(id);
  else next.add(id);
  if (!games.some((g) => !next.has(g.id))) return false;
  hidden = next;
  try {
    if (next.size) storage?.setItem(STORAGE_KEY, JSON.stringify([...next]));
    else storage?.removeItem(STORAGE_KEY);
  } catch { /* applies for this start */ }
  for (const fn of [...listeners]) fn();
  return true;
}

/** Calls `fn()` after a game was shown or hidden. Returns how to stop. */
export function onShownGames(fn) {
  listeners.add(fn);
  return () => listeners.delete(fn);
}
