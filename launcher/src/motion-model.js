// How much the launcher moves (Launcher settings > General > Animations), as data-motion on <html>; style/motion.css reads it.
//   full    everything, also the slow drift of the games' pictures
//   still   the same without the drift
//   off     nothing moves; always so while the system asks for reduced motion
// Per PC, in localStorage like the theme. No DOM needed: Node runs it (scripts/test-motion-model.mjs).
export const MOTIONS = ['full', 'still', 'off'];
export const DEFAULT_MOTION = 'full';
const STORAGE_KEY = 'dittobyte.motion';
let chosen = null;

const defaultStorage = () => { try { return globalThis.localStorage ?? null; } catch { return null; } };
const normalize = (v) => (MOTIONS.includes(v) ? v : DEFAULT_MOTION);

export const systemReduced = () => typeof globalThis.matchMedia === 'function'
  && !!globalThis.matchMedia('(prefers-reduced-motion: reduce)')?.matches;

export function savedMotion(storage = defaultStorage()) {
  try { return normalize(storage?.getItem(STORAGE_KEY)); } catch { return DEFAULT_MOTION; }
}

/** The player's choice, whatever the system asks for. */
export const currentMotion = () => (chosen ??= savedMotion());

/** Nothing may move: chosen here or asked for by the system. */
export const motionOff = () => systemReduced() || currentMotion() === 'off';

/** Shows a choice at once. Without one: the saved choice, read again. */
export function applyMotion(motion = savedMotion(), root = globalThis.document?.documentElement) {
  chosen = normalize(motion);
  root?.setAttribute('data-motion', motionOff() ? 'off' : chosen);
  return chosen;
}

/** Remembers and shows a choice. It still applies for this start when storage is unavailable. */
export function setMotion(motion, { storage = defaultStorage(), root } = {}) {
  const next = normalize(motion);
  try {
    if (next === DEFAULT_MOTION) storage?.removeItem(STORAGE_KEY);
    else storage?.setItem(STORAGE_KEY, next);
  } catch { /* not remembered */ }
  return applyMotion(next, root);
}
