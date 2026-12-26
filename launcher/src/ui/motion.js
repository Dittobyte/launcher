// The short entrance of a page or section that replaced another one.
import { motionOff } from '../motion-model.js';

/** Lets `el` settle into place. `fade: false` where glass inside it blurs what is behind (Overview): a see-through parent would cut the blur off. */
export function enter(el, { fade = true } = {}) {
  if (motionOff()) return;
  const from = fade ? { opacity: 0, translate: '0 8px' } : { translate: '0 8px' };
  const to = fade ? { opacity: 1, translate: '0 0' } : { translate: '0 0' };
  el?.animate?.([from, to], { duration: 180, easing: 'ease-out' });
}
