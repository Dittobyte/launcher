// Tests of the launcher's look setting (src/look-model.js). Run: node scripts/test-look-model.mjs
import assert from 'node:assert/strict';
import { applyLook, isClassic, normalizeLook, savedLook, setLook } from '../src/look-model.js';

const makeStorage = (init = {}) => {
  const m = new Map(Object.entries(init));
  return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => m.set(k, String(v)), removeItem: (k) => m.delete(k), size: () => m.size };
};
const makeRoot = () => {
  const m = new Map();
  return { getAttribute: (k) => m.get(k) ?? null, setAttribute: (k, v) => m.set(k, v), removeAttribute: (k) => m.delete(k) };
};
const broken = { getItem() { throw new Error('no'); }, setItem() { throw new Error('no'); }, removeItem() { throw new Error('no'); } };

// new is the default, also for anything unknown and without storage
assert.equal(savedLook(makeStorage()), 'new');
assert.equal(savedLook(makeStorage({ look: 'purple' })), 'new');
assert.equal(savedLook(null), 'new');
assert.equal(savedLook(broken), 'new');
assert.equal(normalizeLook(undefined), 'new');

// choosing one shows and remembers it, and back again leaves nothing behind
const storage = makeStorage();
const root = makeRoot();
assert.equal(setLook('classic', { storage, root }), 'classic');
assert.equal(isClassic(root), true);
assert.equal(savedLook(storage), 'classic');
const nextStart = makeRoot();
applyLook(savedLook(storage), nextStart);
assert.equal(isClassic(nextStart), true);
setLook('new', { storage, root });
assert.equal(isClassic(root), false);
assert.equal(storage.size(), 0);

// storage that refuses writes still shows the look for this start
setLook('classic', { storage: broken, root });
assert.equal(isClassic(root), true);

console.log('look model ok');
