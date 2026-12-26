// Shows the save editor, a program without a window, in the page: draws the parts of its picture as they come, and gives it the mouse,
// touch, wheel, keyboard, clipboard and controller. A clear text field lies over the picture: it has the focus, so the keyboard, an
// input method and a paste arrive as in any text field. The pure part is in editor-stage-model.js.
import { api } from './api.js';
import { isDouble, keyFor, modifiers, queue, readMessage, stickMove } from './editor-stage-model.js';

const MAC = typeof navigator !== 'undefined' && /mac/i.test(navigator.platform || '');

/**
 * Fills `root`. `label`: the field's name for a screen reader. `on(message)` gets the editor's messages that are not about the picture.
 * Returns { receive(buffer), focus(), dispose() }: `receive` takes every message of the channel.
 */
export function mountStage(root, { label, on }) {
  root.innerHTML = '<canvas></canvas><textarea class="ed-input" data-pad-pointer autocomplete="off" autocorrect="off" autocapitalize="off" spellcheck="false" inputmode="none"></textarea><i class="ed-pointer" hidden></i>';
  const canvas = root.querySelector('canvas');
  const input = root.querySelector('textarea');
  const pointer = root.querySelector('.ed-pointer');
  input.setAttribute('aria-label', label);
  const paper = canvas.getContext('2d', { alpha: false });
  let gone = false;
  let drawing = Promise.resolve();
  let ackWaits = false;
  let waiting = [];
  let sending = false;
  let lastPress = null;
  let at = null;                 // the controller's pointer in CSS pixels
  const held = new Map();        // keys that are down: code -> key
  const fingers = new Map();     // touches: id -> { x, y }

  // ---- to the editor: one call at a time, so nothing overtakes
  async function flush() {
    if (sending) return;
    sending = true;
    while (waiting.length && !gone) {
      const lines = waiting.map((m) => JSON.stringify(m)).join('\n');
      waiting = [];
      try { await api.editorInput({ lines }); } catch { /* it has closed; the channel says so */ }
    }
    sending = false;
  }
  const send = (m) => { if (!gone) { waiting = queue(waiting, m); flush(); } };

  const place = (x, y) => {
    const r = root.getBoundingClientRect();
    return { x: (x - r.left) / Math.max(1, r.width), y: (y - r.top) / Math.max(1, r.height) };
  };
  const mouse = (k, e, b = 0) => send({ t: 'mouse', k, ...place(e.clientX, e.clientY), b, mod: modifiers(e, MAC) });
  const press = (e, b) => {
    const now = { x: e.clientX, y: e.clientY, b, at: performance.now() };
    const dbl = isDouble(lastPress, now);
    lastPress = dbl ? null : now;
    mouse(dbl ? 'dbl' : 'down', e, b);
  };

  function resize() {
    const r = root.getBoundingClientRect();
    if (r.width > 1 && r.height > 1) send({ t: 'size', w: Math.round(r.width), h: Math.round(r.height), dpr: window.devicePixelRatio || 1 });
  }

  // ---- from the editor
  function acknowledge() {
    if (document.hidden) { ackWaits = true; return; }   // no picture is made for a page nobody sees
    ackWaits = false;
    send({ t: 'ack' });
  }

  async function draw(m) {
    const picture = await createImageBitmap(new Blob([m.image]));
    if (!gone) {
      if (canvas.width !== m.width || canvas.height !== m.height) { canvas.width = m.width; canvas.height = m.height; }
      paper.drawImage(picture, m.x, m.y);
    }
    picture.close();
  }

  function receive(buffer) {
    const m = readMessage(buffer);
    if (!m || gone) return;
    if (m.t === 'picture') drawing = drawing.then(() => draw(m)).catch((e) => console.error('save editor picture', e));
    else if (m.t === 'shown') drawing = drawing.then(acknowledge);
    else if (m.t === 'cursor') {
      input.style.cursor = m.css;
      input.inputMode = m.css === 'text' ? 'text' : 'none';   // an on-screen keyboard only over a text field
    } else if (m.t === 'clip') navigator.clipboard?.writeText(m.text).catch(() => {});
    else {
      if (m.t === 'ready') resize();
      on(m);
    }
  }

  // ---- the page's events
  const handlers = {
    pointerdown(e) {
      e.preventDefault();
      input.focus({ preventScroll: true });
      hidePad();
      try { input.setPointerCapture(e.pointerId); } catch { /* let go already */ }
      if (e.pointerType === 'touch') {
        fingers.set(e.pointerId, { x: e.clientX, y: e.clientY });
        if (fingers.size === 2) return mouse('up', e);     // the first finger's press becomes a two finger scroll
        if (fingers.size > 2) return;
        mouse('move', e);
      }
      press(e, e.button);
    },
    pointermove(e) {
      const finger = fingers.get(e.pointerId);
      if (finger && fingers.size > 1) {
        const dx = (finger.x - e.clientX) / fingers.size, dy = (finger.y - e.clientY) / fingers.size;
        fingers.set(e.pointerId, { x: e.clientX, y: e.clientY });
        send({ t: 'wheel', ...place(e.clientX, e.clientY), dx, dy, mod: '' });
        return;
      }
      if (e.movementX || e.movementY || e.pointerType === 'touch') hidePad();
      mouse('move', e);
    },
    pointerup(e) {
      const many = fingers.size > 1;
      fingers.delete(e.pointerId);
      if (!many) mouse('up', e, e.button);
    },
    pointercancel(e) {
      const many = fingers.size > 1;
      fingers.delete(e.pointerId);
      if (!many) mouse('up', e);
    },
    pointerleave() { send({ t: 'leave' }); },
    contextmenu(e) { e.preventDefault(); },
    wheel(e) {
      e.preventDefault();
      const unit = e.deltaMode === 1 ? 33 : e.deltaMode === 2 ? 600 : 1;
      send({ t: 'wheel', ...place(e.clientX, e.clientY), dx: e.deltaX * unit, dy: e.deltaY * unit, mod: modifiers(e, MAC) });
    },
    keydown(e) {
      const what = keyFor(e, MAC);
      if (what === 'page') return;
      e.stopPropagation();
      if (what === 'paste') return;
      e.preventDefault();
      held.set(e.code || e.key, e.key);
      send({ t: 'key', k: 'down', key: e.key, mod: modifiers(e, MAC) });
    },
    keyup(e) {
      const id = e.code || e.key;
      if (!held.has(id)) return;
      const key = held.get(id);
      held.delete(id);
      e.preventDefault();
      e.stopPropagation();
      send({ t: 'key', k: 'up', key, mod: modifiers(e, MAC) });
    },
    // an on-screen keyboard and an input method give text without keys
    input(e) {
      if (e.isComposing) return;
      const text = input.value;
      input.value = '';
      if (text) send({ t: 'text', text });
    },
    compositionend() {
      const text = input.value;
      input.value = '';
      if (text) send({ t: 'text', text });
    },
    paste(e) {
      e.preventDefault();
      e.stopPropagation();
      send({ t: 'paste', text: e.clipboardData?.getData('text') ?? '' });
    },
    blur() {
      for (const key of held.values()) send({ t: 'key', k: 'up', key, mod: '' });
      held.clear();
    },
    // gamepad-nav.js: what the controller does while the field has the focus
    'pad-pointer': (e) => pad(e.detail),
  };

  // ---- the controller: the left stick or the d-pad moves a pointer, A is the left button, X the right one, the right stick scrolls
  function hidePad() { pointer.hidden = true; at = null; }
  function pad({ x, y, scrollX, scrollY, ms, down, up }) {
    const r = root.getBoundingClientRect();
    const first = !at;
    at ??= { x: r.width / 2, y: r.height / 2 };
    const { dx, dy } = stickMove(x, y, ms);
    at = { x: Math.max(0, Math.min(r.width - 1, at.x + dx)), y: Math.max(0, Math.min(r.height - 1, at.y + dy)) };
    pointer.hidden = false;
    pointer.style.transform = `translate(${at.x}px, ${at.y}px)`;
    const e = { clientX: r.left + at.x, clientY: r.top + at.y };
    if (first || dx || dy) mouse('move', e);
    for (const b of down) press(e, b);
    for (const b of up) mouse('up', e, b);
    if (scrollX || scrollY) send({ t: 'wheel', ...place(e.clientX, e.clientY), dx: scrollX * ms * 0.9, dy: scrollY * ms * 0.9, mod: '' });
  }

  const onVisible = () => { if (!document.hidden && ackWaits) acknowledge(); };
  for (const [name, fn] of Object.entries(handlers)) input.addEventListener(name, fn, name === 'wheel' ? { passive: false } : undefined);
  document.addEventListener('visibilitychange', onVisible);
  const sizes = new ResizeObserver(resize);
  sizes.observe(root);

  return {
    receive,
    focus: () => input.focus({ preventScroll: true }),
    dispose() {
      gone = true;
      sizes.disconnect();
      document.removeEventListener('visibilitychange', onVisible);
      root.innerHTML = '';
    },
  };
}
