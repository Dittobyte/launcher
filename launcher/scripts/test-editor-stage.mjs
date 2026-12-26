// The save editor's messages and input without a page (src/editor-stage-model.js) and the controller's pointer (src/gamepad-nav.js).
// Run: node scripts/test-editor-stage.mjs   (from launcher/)
import * as m from '../src/editor-stage-model.js';

let failures = 0;
const check = (ok, what) => { if (!ok) { failures++; console.log(`FAIL ${what}`); } };
const same = (a, b, what) => check(JSON.stringify(a) === JSON.stringify(b), `${what}: ${JSON.stringify(a)}`);

// messages, as editor/host/wire.py packs them
const json = new TextEncoder().encode('J{"t":"edited","edited":true}');
same(m.readMessage(json.buffer), { t: 'edited', edited: true }, 'a message');
const pic = Uint8Array.from([70, 1, 0, 2, 0, 0, 4, 48, 0, 0, 5, 208, 2, 9, 8]);
const got = m.readMessage(pic.buffer);
same([got.x, got.y, got.w, got.h, got.width, got.height, [...got.image]], [1, 2, 1024, 48, 1280, 720, [9, 8]], 'a part of the picture');
check(m.readMessage(new Uint8Array([70, 1]).buffer) === null && m.readMessage(new Uint8Array().buffer) === null && m.readMessage(new Uint8Array([74, 1]).buffer) === null, 'what is no message');

// keys
same(m.modifiers({ ctrlKey: true, shiftKey: true }), 'cs', 'Ctrl+Shift');
same(m.modifiers({ metaKey: true }, true), 'c', 'Command on a Mac is Ctrl');
same(m.modifiers({ ctrlKey: true, altKey: true, getModifierState: (k) => k === 'AltGraph' }), '', 'AltGr types');
same(['v', 'V', 's', 'F11', 'Dead', 'é', 'Tab'].map((key) => m.keyFor({ key, ctrlKey: true })), ['paste', 'paste', 'editor', 'page', 'page', 'editor', 'editor'], 'where a key goes');
same(m.keyFor({ key: 'a', isComposing: true }), 'page', 'an input method keeps its keys');

// clicks
const press = { x: 10, y: 10, b: 0, at: 1000 };
check(m.isDouble(press, { ...press, at: 1300, x: 12 }), 'a double click');
check(!m.isDouble(press, { ...press, at: 1600 }) && !m.isDouble(press, { ...press, at: 1100, b: 2 }) && !m.isDouble(null, press), 'no double click');

// what waits is joined, and the order stays
let q = [];
const move = (x) => ({ t: 'mouse', k: 'move', x, y: 0, b: 0, mod: '' });
for (const x of [move(1), move(2), { t: 'mouse', k: 'down', x: 2, y: 0, b: 0, mod: '' }, move(3), move(4), { t: 'wheel', x: 0, y: 0, dx: 0, dy: 5, mod: '' }, { t: 'wheel', x: 0, y: 0, dx: 1, dy: 5, mod: '' }, { t: 'wheel', x: 0, y: 0, dx: 0, dy: 5, mod: 'c' }]) q = m.queue(q, x);
same(q.map((e) => e.k ?? [e.dx, e.dy, e.mod]), ['move', 'down', 'move', [1, 10, ''], [0, 5, 'c']], 'joined messages');
same([q[0].x, q[2].x], [2, 4], 'the last move counts');

// the controller
same(m.stickMove(0.1, 0.1, 16), { dx: 0, dy: 0 }, 'a stick at rest');
const slow = m.stickMove(0.4, 0, 16), fast = m.stickMove(1, 0, 16);
check(slow.dx > 0 && fast.dx > 4 * slow.dx && fast.dy === 0, 'a stick at its edge is much faster');
same([m.preparePercent({ done: 1, total: 4 }), m.preparePercent({ done: 9, total: 4 }), m.preparePercent(null)], [25, 100, null], 'share of the preparation');

const { padPointer } = await import('../src/gamepad-nav.js');
const { BTN } = await import('../src/gamepad-nav-model.js');
globalThis.CustomEvent ??= class { constructor(type, init) { this.type = type; this.detail = init.detail; } };
const events = [];
const el = { dispatchEvent: (e) => events.push(e.detail) };
const state = (...down) => ({ down: new Set(down) });
check(!padPointer(el, { axes: [0.05, 0, 0, 0] }, state(), state(), 16) && !events.length, 'nothing pressed, nothing sent');
padPointer(el, { axes: [0, 0, 0, -1] }, state(BTN.X), state(BTN.A, BTN.LEFT), 16);
same(events[0], { x: -0.6, y: 0, scrollX: 0, scrollY: -1, ms: 16, down: [0], up: [2] }, 'A, X, the d-pad and the right stick');

console.log(failures ? `EDITOR STAGE TESTS FAILED (${failures})` : 'editor stage tests passed');
process.exit(failures ? 1 : 0);
