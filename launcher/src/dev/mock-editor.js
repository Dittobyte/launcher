// The save editor for the pages without the launcher (mock.js): what it sends while it starts, then a still picture.
const text = (m) => new TextEncoder().encode(`J${JSON.stringify(m)}`).buffer;
let open = null;

async function picture(w, h) {
  const c = new OffscreenCanvas(w, h);
  const p = c.getContext('2d');
  p.fillStyle = '#16202e';
  p.fillRect(0, 0, w, h);
  p.fillStyle = '#cfe3ff';
  p.font = '24px sans-serif';
  p.fillText('Save editor (sample)', 40, 60);
  const png = new Uint8Array(await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer());
  const out = new Uint8Array(13 + png.length);
  const v = new DataView(out.buffer);
  out[0] = 'F'.charCodeAt(0);
  [0, 0, w, h, w, h].forEach((n, i) => v.setUint16(1 + 2 * i, n, true));
  out.set(png, 13);
  return out.buffer;
}

export async function openMockEditor(page) {
  open = page;
  (async () => {
    const steps = [{ t: 'unpack' }, ...Array.from({ length: 8 }, (_, i) => ({ t: 'prepare', done: i, total: 7 })), { t: 'starting' }, { t: 'ready' }];
    for (const m of steps) {
      if (open !== page) return;
      page.onmessage(text(m));
      await new Promise((r) => setTimeout(r, 300));
    }
    page.onmessage(await picture(1200, 700));
    page.onmessage(text({ t: 'shown' }));
  })();
  return null;
}

export function closeMockEditor() {
  open = null;
  return null;
}
