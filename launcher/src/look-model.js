// The launcher's look: 'new' (default) or 'classic', the colours and layout of the launcher before 0.27. Only styles and
// Recompia's background picture differ; style/classic.css holds everything under :root[data-look="classic"].
export const LOOK_NEW = 'new';
export const LOOK_CLASSIC = 'classic';
const STORAGE_KEY = 'look';

export const normalizeLook = (v) => (v === LOOK_CLASSIC ? LOOK_CLASSIC : LOOK_NEW);

const defaultStorage = () => { try { return globalThis.localStorage ?? null; } catch { return null; } };

export function savedLook(storage = defaultStorage()) {
  try { return normalizeLook(storage?.getItem(STORAGE_KEY)); } catch { return LOOK_NEW; }
}

/** Shows `look` at once, without a reload. */
export function applyLook(look = savedLook(), root = globalThis.document?.documentElement) {
  const next = normalizeLook(look);
  if (root) {
    if (next === LOOK_CLASSIC) root.setAttribute('data-look', next);
    else root.removeAttribute('data-look');
  }
  return next;
}

/** Remembers and shows `look`. It still applies for this start when storage is unavailable. */
export function setLook(look, { storage = defaultStorage(), root } = {}) {
  const next = normalizeLook(look);
  try {
    if (next === LOOK_NEW) storage?.removeItem(STORAGE_KEY);
    else storage?.setItem(STORAGE_KEY, next);
  } catch { /* not remembered */ }
  return applyLook(next, root);
}

export const isClassic = (root = globalThis.document?.documentElement) => root?.getAttribute?.('data-look') === LOOK_CLASSIC;
