// "Report a bug" (src/report-dialog.js): who sends, who falls back, and that nothing is sent without a press.
// Run: node scripts/test-report-dialog.mjs   (from launcher/)
import assert from 'node:assert/strict';

const calls = [];
let answers = {};
let press = 'ok';
let opened = 0;

// the few parts of a page askText and toast use
class El {
  constructor() { this.on = {}; this.value = ''; this.style = {}; this.dataset = {}; this.classList = { add() {}, remove() {}, toggle() {} }; this.returnValue = ''; this.parts = {}; this.children = []; }
  setAttribute() {} removeAttribute() {} appendChild(c) { return c; } append() {} prepend() {} remove() {} focus() {} select() {} contains() { return false; }
  querySelector(sel) { return (this.parts[sel] ??= new El()); }
  querySelectorAll() { return []; }
  addEventListener(type, fn) { this.on[type] = fn; }
  close(v) { this.returnValue = v; this.on.close?.(); }
  showModal() {
    opened++;
    queueMicrotask(() => {
      this.querySelector('#ask-text').value = '  the roof is gone ';
      if (press === 'ok') this.querySelector('form').on.submit({ preventDefault() {} });
      else if (press === 'cancel') this.close('');
    });
  }
}
const body = new El();
globalThis.document = { body, activeElement: null, documentElement: new El(), createElement: () => new El(), getElementById: () => new El(), querySelector: () => new El(), addEventListener() {} };
globalThis.window = globalThis;
globalThis.localStorage = { getItem: () => null, setItem() {} };
globalThis.matchMedia = () => ({ matches: false, addEventListener() {} });
globalThis.requestAnimationFrame = (fn) => setTimeout(fn, 0);
globalThis.__TAURI_INTERNALS__ = {
  invoke: async (cmd, args) => {
    calls.push([cmd, args]);
    if (!(cmd in answers)) throw `unknown command ${cmd}`;
    return typeof answers[cmd] === 'function' ? answers[cmd]() : answers[cmd];
  },
  transformCallback: () => 0,
};

const { openLinkOrReport, reportBug } = await import('../src/report-dialog.js');
const { BUG_CHOOSE_URL, REPORT_URL } = await import('../src/launcher-settings-model.js');

async function run(next, opts = {}, button = 'ok') {
  answers = next;
  press = button;
  calls.length = 0;
  opened = 0;
  let fell = 0;
  await reportBug({ ...opts, fallback: () => { fell++; } });
  return { fell, opened, sent: calls.filter(([c]) => c === 'send_report').map(([, a]) => a) };
}

assert.deepEqual(await run({ report_ready: false }), { fell: 1, opened: 0, sent: [] }, 'a build that cannot send goes the old way');
assert.deepEqual(await run({}), { fell: 1, opened: 0, sent: [] }, 'an older back end too');
assert.deepEqual(await run({ report_ready: true }, {}, 'cancel'), { fell: 0, opened: 1, sent: [] }, 'Cancel sends nothing and opens nothing');
const line = { text: 'the roof is gone', crash: true };
for (const state of ['sent', 'kept']) {
  assert.deepEqual(await run({ report_ready: true, send_report: { state, number: 7 } }, { crash: true }), { fell: 0, opened: 1, sent: [line] }, state);
}
assert.equal((await run({ report_ready: true, send_report: { state: 'refused', number: null } })).fell, 1, 'a refused report goes the old way');
assert.equal((await run({ report_ready: true, send_report: () => { throw 'no logs'; } })).fell, 1, 'so does a failed one');

answers = { report_ready: false, open_link: null };
for (const url of [REPORT_URL, BUG_CHOOSE_URL, 'https://github.com/Dittobyte/launcher']) {
  calls.length = 0;
  await openLinkOrReport(url);
  assert.deepEqual(calls.filter(([c]) => c === 'open_link'), [['open_link', { url }]]);
}
answers = { report_ready: true, open_link: null };
press = 'cancel';
opened = calls.length = 0;
await openLinkOrReport('https://github.com/Dittobyte/launcher');
assert.equal(opened, 0, 'only the bug form links ask for a report');
await openLinkOrReport(REPORT_URL);
assert.equal(opened, 1);
assert.equal(calls.filter(([c]) => c === 'open_link').length, 1);

// one letter does not enable Send
{
  const { askText } = await import('../src/ui/dialog.js');
  press = 'wait';
  let made;
  const create = document.createElement;
  document.createElement = () => (made = new El());
  askText({ required: true, min: 4, placeholder: 'x' });
  document.createElement = create;
  await Promise.resolve();
  const [input, ok] = [made.querySelector('#ask-text'), made.querySelector('[data-answer="ok"]')];
  for (const [value, off] of [['q', true], ['  1  ', true], ['lag ', true], ['lag!', false], ['闪退', false], ['튕김', false]]) {
    input.value = value;
    input.on.input();
    assert.equal(ok.disabled, off, value);
  }
}
console.log('report dialog: ok');
