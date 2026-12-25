// Behaviour tests for the close-window confirmation guard (src/close-guard.js) and window title config (E2/U17, E15).
// Run: node scripts/test-window-close.mjs   (from launcher/)
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { closePrompt, startCloseGuard } from '../src/close-guard.js';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');
let bad = 0;
const check = (ok, what) => {
  if (!ok) {
    console.log(`FAIL ${what}`);
    bad++;
  }
};

// 1. E15: tauri.conf.json window title is "Dittobyte" without changing productName or identifier.
const conf = JSON.parse(readFileSync(join(root, 'src-tauri/tauri.conf.json'), 'utf8'));
check(conf.app.windows[0].title === 'Dittobyte', 'window title is Dittobyte');
check(conf.productName === 'Recompia', 'productName unchanged');
check(conf.identifier === 'org.pkp-recomp.launcher', 'identifier unchanged');

// 2. closePrompt copy for every background activity
{
  const setup = closePrompt(['setup']);
  check(setup.title === 'Close Dittobyte?', 'close dialog title');
  check(setup.cancel === 'Keep open', 'default cancel label is Keep open');
  check(setup.ok === 'Close anyway', 'confirm label is Close anyway');
  check(setup.lines.length === 1 && setup.lines[0] === 'Setup stops and continues next time.', 'setup wording');

  const world = closePrompt(['world']);
  check(world.lines.length === 1 && world.lines[0] === 'Your world closes for everyone.', 'world wording');

  const multi = closePrompt(['setup', 'world', 'storage', 'update', 'download', 'setup']);
  check(multi.lines.length === 5, 'deduplicates and includes every active reason');
  check(multi.lines[0].includes('Setup'), 'setup line first');
  check(multi.lines[1].includes('world'), 'world line second');
  check(multi.lines[2].toLowerCase().includes('shader'), 'storage line third');
  check(multi.lines[3].toLowerCase().includes('update'), 'update line fourth');
  check(multi.lines[4].toLowerCase().includes('download'), 'download line fifth');

  const fallback = closePrompt([]);
  check(fallback.lines.length === 1 && fallback.lines[0].length > 0, 'empty reasons still produces a sentence');
}

// 3. startCloseGuard protocol: immediate ack, Keep open default focus, single dialog on re-click, close-answer reply.
{
  let handler = null;
  const emitted = [];
  const confirms = [];

  const listen = async (event, fn) => {
    check(event === 'close-requested', 'listens to close-requested');
    handler = fn;
    return () => { handler = null; };
  };
  const emit = async (event, payload) => {
    emitted.push({ event, payload });
  };

  let pendingResolve = null;
  const confirm = (opts) => new Promise((resolve) => {
    confirms.push(opts);
    pendingResolve = resolve;
  });

  await startCloseGuard({ listen, emit, confirm });
  check(typeof handler === 'function', 'close-requested handler registered');

  // First close request while setup runs: ack arrives BEFORE user answers, and Keep open is default (focusCancel: true).
  const p1 = handler({ payload: { id: 1, reasons: ['setup'] } });
  await Promise.resolve();
  await Promise.resolve();
  check(emitted.length === 1 && emitted[0].event === 'close-ack' && emitted[0].payload.id === 1, 'sends close-ack immediately before user answers');
  check(confirms.length === 1, 'opens one confirmation dialog');
  check(confirms[0].focusCancel === true && confirms[0].cancel === 'Keep open', 'Keep open is the default focused button');
  check(confirms[0].body === 'Setup stops and continues next time.', 'shows setup message');

  // User clicks Keep open -> close-answer { id: 1, close: false }
  pendingResolve(false);
  await p1;
  check(emitted.length === 2 && emitted[1].event === 'close-answer' && emitted[1].payload.id === 1 && emitted[1].payload.close === false, 'Keep open replies close: false');

  // Second close request while world runs, followed by a duplicate close click before answering:
  // must ack BOTH ids, must NOT open a second dialog, and must answer with the latest id.
  emitted.length = 0;
  confirms.length = 0;
  const p2 = handler({ payload: { id: 2, reasons: ['world'] } });
  await Promise.resolve();
  await Promise.resolve();
  const p3 = handler({ payload: { id: 3, reasons: ['world'] } });
  await p3;

  check(confirms.length === 1, 'duplicate close request while dialog open asks only once');
  check(emitted.filter((e) => e.event === 'close-ack').map((e) => e.payload.id).join(',') === '2,3', 'acks both initial and re-pinged close requests');
  check(emitted.filter((e) => e.event === 'close-answer').length === 0, 'does not answer until the user clicks');

  pendingResolve(true);
  await p2;
  const ans = emitted.filter((e) => e.event === 'close-answer');
  check(ans.length === 1 && ans[0].payload.id === 3 && ans[0].payload.close === true, 'Close anyway replies with latest id and close: true');
}

console.log(bad ? `TEST FAILED (${bad})` : 'window close guard tests passed');
process.exit(bad ? 1 : 0);
