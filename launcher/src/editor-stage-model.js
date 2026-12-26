// The save editor's picture and input, without a page (editor-stage.js has the page's part). The messages are those of
// editor/host/wire.py and editor/host/stage.py.

/** One message of the editor: { t: 'picture', x, y, w, h, width, height, image: Uint8Array } or the editor's own object. Null: neither. */
export function readMessage(buffer) {
  const bytes = buffer instanceof Uint8Array ? buffer : new Uint8Array(buffer);
  const kind = String.fromCharCode(bytes[0] ?? 0);
  if (kind === 'J') {
    try { return JSON.parse(new TextDecoder().decode(bytes.subarray(1))); } catch { return null; }
  }
  if (kind !== 'F' || bytes.length < 13) return null;
  const v = new DataView(bytes.buffer, bytes.byteOffset + 1, 12);
  const [x, y, w, h, width, height] = [0, 2, 4, 6, 8, 10].map((at) => v.getUint16(at, true));
  return { t: 'picture', x, y, w, h, width, height, image: bytes.subarray(13) };
}

/** The modifier keys of an event, as letters. On a Mac the Command key does what Ctrl does elsewhere; AltGr types a character. */
export function modifiers(e, mac = false) {
  if (e.getModifierState?.('AltGraph')) return e.shiftKey ? 's' : '';
  const ctrl = mac ? e.metaKey : e.ctrlKey;
  const meta = mac ? e.ctrlKey : e.metaKey;
  return `${ctrl ? 'c' : ''}${e.shiftKey ? 's' : ''}${e.altKey ? 'a' : ''}${meta ? 'm' : ''}`;
}

/** What a key does: 'page' (left to the launcher and the system), 'paste' (comes as a paste event) or 'editor'. */
export function keyFor(e, mac = false) {
  if (e.isComposing || e.key === 'Process' || e.key === 'Dead' || e.key === 'Unidentified') return 'page';
  if (/^F(5|11|12)$/.test(e.key) || (e.altKey && (e.key === 'F4' || e.key === 'Tab'))) return 'page';
  if (/^v$/i.test(e.key) && (mac ? e.metaKey : e.ctrlKey) && !e.altKey) return 'paste';
  return 'editor';
}

/** Whether a press is the second of a double click. `last` and the press: { x, y, b, at } with x and y in CSS pixels, at in ms. */
export const isDouble = (last, press) => Boolean(last) && last.b === press.b && press.at - last.at < 450
  && Math.abs(last.x - press.x) < 6 && Math.abs(last.y - press.y) < 6;

/** Joins what waits to be sent: of moves in a row only the last counts, wheel turns at one place add up. */
export function queue(waiting, m) {
  const last = waiting[waiting.length - 1];
  if (last && last.t === m.t && last.mod === m.mod) {
    if (m.t === 'mouse' && m.k === 'move' && last.k === 'move') { waiting[waiting.length - 1] = m; return waiting; }
    if (m.t === 'wheel') { waiting[waiting.length - 1] = { ...m, dx: last.dx + m.dx, dy: last.dy + m.dy }; return waiting; }
    if (m.t === 'size') { waiting[waiting.length - 1] = m; return waiting; }
  }
  waiting.push(m);
  return waiting;
}

const DEAD = 0.18;
/** How far a stick moves the pointer in `ms`, in CSS pixels: slow near the middle, fast at the edge. */
export function stickMove(x, y, ms) {
  const r = Math.hypot(x, y);
  if (r < DEAD) return { dx: 0, dy: 0 };
  const speed = Math.min(1, (r - DEAD) / (1 - DEAD)) ** 2 * 1.1 + 0.04;   // CSS pixels per ms
  return { dx: (x / r) * speed * ms, dy: (y / r) * speed * ms };
}

/** Percentage (0..100) of a preparation, or null when it is not known. */
export function preparePercent(progress) {
  if (!progress?.total) return null;
  return Math.max(0, Math.min(100, Math.round((100 * (Number(progress.done) || 0)) / progress.total)));
}
