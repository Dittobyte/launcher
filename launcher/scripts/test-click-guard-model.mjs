// Unit tests for src/click-guard-model.js (pure double-click & shifting-button guard).
// Run: node scripts/test-click-guard-model.mjs   (from launcher/)
import assert from 'node:assert/strict';
import { GUARD_MS, createClickGuard, nearPoint, rectsDiffer } from '../src/click-guard-model.js';

assert.equal(GUARD_MS, 500);
assert.equal(rectsDiffer({ left: 10, top: 10, right: 110, bottom: 50, width: 100, height: 40 }, { left: 10, top: 10, right: 110, bottom: 50, width: 100, height: 40 }), false);
assert.equal(rectsDiffer({ left: 10, top: 10, right: 110, bottom: 50, width: 100, height: 40 }, { left: 10, top: 10, right: 200, bottom: 50, width: 190, height: 40 }), true);
assert.equal(nearPoint({ x: 100, y: 100 }, { x: 110, y: 105 }, 28), true);
assert.equal(nearPoint({ x: 100, y: 100 }, { x: 250, y: 100 }, 28), false);

// 1. Deliberate first click is never swallowed or delayed
{
  const g = createClickGuard();
  const btn = {};
  const rect = { left: 10, top: 20, right: 120, bottom: 66, width: 110, height: 46 };
  assert.equal(g.checkClick({ el: btn, sig: 'Install', rect, pt: { x: 50, y: 40 }, isPointer: true, now: 100 }).block, false);
}

// 2. Action change on same button blocks 100, 200, 300 ms clicks; allows after 500 ms
{
  const g = createClickGuard();
  const btn = {};
  const rect = { left: 10, top: 20, right: 120, bottom: 66, width: 110, height: 46 };
  assert.equal(g.checkClick({ el: btn, sig: 'Install', rect, pt: { x: 50, y: 40 }, isPointer: true, now: 1000 }).block, false);
  g.noteButtonMutation(btn, 'Cancel', rect, 1005);
  for (const dt of [100, 200, 300, 499]) {
    assert.equal(g.checkClick({ el: btn, sig: 'Cancel', rect, pt: { x: 50, y: 40 }, isPointer: true, now: 1000 + dt }).block, true, `should block at +${dt}ms`);
  }
  assert.equal(g.checkClick({ el: btn, sig: 'Cancel', rect, pt: { x: 50, y: 40 }, isPointer: true, now: 1510 }).block, false, 'should allow after 500ms');
}

// 2b. A button that always does the same (a game's tab) works right after the start, though it was just redrawn for the first time
{
  const rect = { left: 10, top: 20, right: 120, bottom: 66, width: 110, height: 46 };
  for (const [fixed, block] of [[true, false], [false, true]]) {
    const g = createClickGuard();
    const btn = {};
    g.noteButtonMutation(btn, 'top-game|crest', rect, 1000, fixed);
    assert.equal(g.checkClick({ el: btn, sig: 'top-game|crest', rect, pt: { x: 50, y: 40 }, isPointer: true, now: 1100 }).block, block);
  }
}

// 3. Different button sliding under stationary pointer blocks < 500 ms
{
  const g = createClickGuard();
  const updBtn = {};
  const coopBtn = {};
  const r1 = { left: 776, top: 270, right: 851, bottom: 316, width: 75, height: 46 };
  assert.equal(g.checkClick({ el: updBtn, sig: 'Update', rect: r1, pt: { x: 800, y: 290 }, isPointer: true, now: 2000 }).block, false);
  for (const dt of [100, 200, 300]) {
    assert.equal(g.checkClick({ el: coopBtn, sig: 'Co-op', rect: r1, pt: { x: 800, y: 290 }, isPointer: true, now: 2000 + dt }).block, true);
  }
  assert.equal(g.checkClick({ el: coopBtn, sig: 'Co-op', rect: r1, pt: { x: 800, y: 290 }, isPointer: true, now: 2550 }).block, false);
}

// 4. Dialog opening under pointer blocks clicks for 500 ms
{
  const g = createClickGuard();
  const dlg = {};
  const okBtn = {};
  const rect = { left: 400, top: 300, right: 520, bottom: 346, width: 120, height: 46 };
  g.noteDialogOpen(dlg, 3000);
  for (const dt of [100, 200, 300]) {
    assert.equal(g.checkClick({ el: okBtn, sig: 'OK', rect, pt: { x: 450, y: 320 }, dialog: dlg, isPointer: true, now: 3000 + dt }).block, true);
  }
  assert.equal(g.checkClick({ el: okBtn, sig: 'OK', rect, pt: { x: 450, y: 320 }, dialog: dlg, isPointer: true, now: 3505 }).block, false);
}

// 5. Intentional click on a different button far away is NOT blocked
{
  const g = createClickGuard();
  const tab1 = {};
  const tab2 = {};
  const r1 = { left: 20, top: 270, right: 100, bottom: 316, width: 80, height: 46 };
  const r2 = { left: 160, top: 270, right: 240, bottom: 316, width: 80, height: 46 };
  assert.equal(g.checkClick({ el: tab1, sig: 'Mods', rect: r1, pt: { x: 60, y: 290 }, isPointer: true, now: 4000 }).block, false);
  assert.equal(g.checkClick({ el: tab2, sig: 'Saves', rect: r2, pt: { x: 200, y: 290 }, isPointer: true, now: 4150 }).block, false);
}

// 6. Keyboard/controller activation blocks rapid repeat after action changed
{
  const g = createClickGuard();
  const btn = {};
  assert.equal(g.checkClick({ el: btn, sig: 'Install', isPointer: false, now: 5000 }).block, false);
  assert.equal(g.checkClick({ el: btn, sig: 'Cancel', isPointer: false, now: 5200 }).block, true);
  assert.equal(g.checkClick({ el: btn, sig: 'Cancel', isPointer: false, now: 5750 }).block, false);
}

// 7. A button that grows under the pointer (a card on Games) still does the same: a click on it always counts
{
  const small = { left: 10, top: 20, right: 210, bottom: 66, width: 200, height: 46 };
  const grown = { left: 5, top: 20, right: 305, bottom: 66, width: 300, height: 46 };
  const pt = { x: 100, y: 40 };
  const click = (g, el, now) => g.checkClick({ el, sig: 'Play', rect: grown, pt, isPointer: true, now }).block;
  const still = createClickGuard();
  const btn = {};
  still.notePointerMove(btn, 'Play', small, pt, 1000);
  assert.equal(click(still, btn, 1200), false, 'the pointer rested while the card grew');
  const moving = createClickGuard();
  moving.notePointerMove(btn, 'Play', small, pt, 1000);
  moving.notePointerMove(btn, 'Play', grown, { x: 101, y: 40 }, 1200);
  moving.noteButtonMutation(btn, 'Play', { ...grown, right: 320, width: 315 }, 1210);
  assert.equal(click(moving, btn, 1250), false, 'the pointer moved while the card grew');
}

// 8. Another button that slid under a resting pointer is guarded once, not until the pointer moves
{
  const g = createClickGuard();
  const [cover, play] = [{}, {}];
  const rect = { left: 10, top: 20, right: 210, bottom: 66, width: 200, height: 46 };
  const pt = { x: 100, y: 40 };
  g.notePointerMove(cover, 'Open', rect, pt, 1000);
  assert.equal(g.checkClick({ el: play, sig: 'Play', rect, pt, isPointer: true, now: 2000 }).block, true);
  assert.equal(g.checkClick({ el: play, sig: 'Play', rect, pt, isPointer: true, now: 2300 }).block, true);
  assert.equal(g.checkClick({ el: play, sig: 'Play', rect, pt, isPointer: true, now: 2600 }).block, false);
}

console.log('click guard model tests passed');
