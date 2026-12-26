// Holds the slow drift of the games' pictures while nobody looks at it: another window has the focus, or a game runs.
import { applyMotion, currentMotion } from '../motion-model.js';

export function mountMotion(root = document.documentElement) {
  let gameRuns = false;
  const sync = () => root.toggleAttribute('data-motion-hold', gameRuns || document.hidden || !document.hasFocus());

  window.addEventListener('focus', sync);
  window.addEventListener('blur', sync);
  document.addEventListener('visibilitychange', sync);
  matchMedia('(prefers-reduced-motion: reduce)').addEventListener?.('change', () => applyMotion(currentMotion()));
  sync();

  return {
    setGameRuns(on) {
      if (on === gameRuns) return;
      gameRuns = on;
      sync();
    },
  };
}
