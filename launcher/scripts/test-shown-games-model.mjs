// Tests of the choice of games to show (src/shown-games-model.js). Run: node scripts/test-shown-games-model.mjs
import assert from 'node:assert/strict';
import { onShownGames, savedHidden, setGameShown, shownOf } from '../src/shown-games-model.js';

const makeStorage = (init = {}) => {
  const m = new Map(Object.entries(init));
  return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => m.set(k, String(v)), removeItem: (k) => m.delete(k), size: () => m.size };
};
const broken = { getItem() { throw new Error('no'); }, setItem() { throw new Error('no'); }, removeItem() { throw new Error('no'); } };
const KEY = 'dittobyte.hiddenGames';
const games = ['a', 'b', 'c'].map((id) => ({ id }));
const ids = (list) => list.map((g) => g.id).join('');

// nothing saved, or nothing usable: every game shows
for (const s of [makeStorage(), makeStorage({ [KEY]: '{oops' }), makeStorage({ [KEY]: '{"a":1}' }), makeStorage({ [KEY]: '[1,null]' }), null, broken]) {
  assert.equal(ids(shownOf(games, savedHidden(s))), 'abc');
}
// a game that is gone hides nothing, a new one shows, and hiding all shows all
assert.equal(ids(shownOf(games, savedHidden(makeStorage({ [KEY]: '["old","b"]' })))), 'ac');
assert.equal(ids(shownOf([...games, { id: 'new' }], new Set(['b']))), 'acnew');
assert.equal(ids(shownOf(games, new Set(['a', 'b', 'c']))), 'abc');

// hiding and showing is remembered and told; the last game stays; showing all leaves nothing behind
const storage = makeStorage();
let told = 0;
const off = onShownGames(() => told++);
assert.equal(setGameShown(games, 'b', false, { storage }), true);
assert.equal(setGameShown(games, 'c', false, { storage }), true);
assert.equal(ids(shownOf(games)), 'a');
assert.equal(setGameShown(games, 'a', false, { storage }), false);
assert.equal(ids(shownOf(games)), 'a');
assert.deepEqual([...savedHidden(storage)], ['b', 'c']);
setGameShown(games, 'b', true, { storage });
setGameShown(games, 'c', true, { storage });
assert.equal(storage.size(), 0);
assert.equal(told, 4);
off();
setGameShown(games, 'a', false, { storage: broken });   // storage that refuses writes still hides it for this start
assert.equal(ids(shownOf(games)), 'bc');
assert.equal(told, 4);
console.log('shown games ok');
