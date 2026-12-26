// Tests of the animations choice (src/motion-model.js) and of its rules in style/motion.css. Run: node scripts/test-motion-model.mjs
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { MOTIONS, applyMotion, currentMotion, motionOff, savedMotion, setMotion } from '../src/motion-model.js';
import { enter } from '../src/ui/motion.js';

const makeStorage = (init = {}) => {
  const m = new Map(Object.entries(init));
  return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => m.set(k, String(v)), removeItem: (k) => m.delete(k), size: () => m.size };
};
const broken = { getItem() { throw new Error('no'); }, setItem() { throw new Error('no'); }, removeItem() { throw new Error('no'); } };
const attrs = {};
const root = { setAttribute: (k, v) => { attrs[k] = v; } };
let played = 0;
const el = { animate: () => played++ };

for (const s of [makeStorage(), makeStorage({ 'dittobyte.motion': 'wild' }), null, broken]) assert.equal(savedMotion(s), 'full');

const storage = makeStorage();
setMotion('still', { storage, root });
assert.deepEqual([attrs['data-motion'], savedMotion(storage), motionOff()], ['still', 'still', false]);
enter(el);
setMotion('off', { storage, root });
assert.deepEqual([attrs['data-motion'], savedMotion(storage), motionOff()], ['off', 'off', true]);
enter(el);
assert.equal(played, 1);
setMotion('full', { storage, root });
assert.equal(storage.size(), 0);
setMotion('still', { storage: broken, root });
assert.equal(attrs['data-motion'], 'still');

// the system's wish wins over the choice, and does not change it
globalThis.matchMedia = () => ({ matches: true });
applyMotion('full', root);
assert.deepEqual([attrs['data-motion'], currentMotion(), motionOff()], ['off', 'full', true]);

// every choice has its rules, and the pictures drift in "full" only
const css = readFileSync(new URL('../src/style/motion.css', import.meta.url), 'utf8');
for (const m of MOTIONS) assert.ok(css.includes(`[data-motion="${m}"]`), m);
for (const [, sel] of css.matchAll(/([^{}]+)\{[^{}]*animation: drift/g)) assert.ok(sel.includes(':root[data-motion="full"]') && !sel.includes('still'), sel);
console.log('motion ok');
