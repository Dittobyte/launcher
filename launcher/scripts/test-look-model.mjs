// Tests of the launcher's themes (src/look-model.js, src/theme-list.js). Run: node scripts/test-look-model.mjs
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { DEFAULT_THEME, THEME_IDS, applyLook, currentLook, isClassic, normalizeLook, onLook, savedLook, setLook } from '../src/look-model.js';
import { themes } from '../src/theme-list.js';

const makeStorage = (init = {}) => {
  const m = new Map(Object.entries(init));
  return { getItem: (k) => m.get(k) ?? null, setItem: (k, v) => m.set(k, String(v)), removeItem: (k) => m.delete(k), size: () => m.size };
};
const makeRoot = () => {
  const m = new Map();
  return { getAttribute: (k) => m.get(k) ?? null, setAttribute: (k, v) => m.set(k, v), toggleAttribute: (k, on) => (on ? m.set(k, '') : m.delete(k)) };
};
const broken = { getItem() { throw new Error('no'); }, setItem() { throw new Error('no'); }, removeItem() { throw new Error('no'); } };

// Ocean is the default, also for anything unknown and without storage; 0.27.1's "classic" stays classic
assert.equal(DEFAULT_THEME, 'ocean');
for (const s of [makeStorage(), makeStorage({ look: 'purple' }), makeStorage({ look: 'toString' }), null, broken]) assert.equal(savedLook(s), 'ocean');
assert.equal(savedLook(makeStorage({ look: 'classic' })), 'classic');
assert.equal(normalizeLook(undefined), 'ocean');

// choosing one shows and remembers it, tells the others, and the default leaves nothing behind
const storage = makeStorage();
const root = makeRoot();
const heard = [];
const off = onLook((id) => heard.push(id));
setLook('graphite', { storage, root });
assert.deepEqual([root.getAttribute('data-look'), root.getAttribute('data-theme'), root.getAttribute('data-soft'), savedLook(storage)], ['frosted', 'graphite', '', 'graphite']);
setLook('classic', { storage, root });
assert.deepEqual([root.getAttribute('data-look'), root.getAttribute('data-soft'), isClassic()], ['classic', null, true]);
setLook('new', { storage, root });   // away from classic: back to the theme before it
assert.deepEqual([currentLook(), savedLook(storage), isClassic()], ['graphite', 'graphite', false]);
setLook('ocean', { storage, root });
assert.equal(storage.size(), 0);
off();
setLook('toybox', { storage: broken, root });   // storage that refuses writes still shows it for this start
assert.equal(root.getAttribute('data-theme'), 'toybox');
assert.deepEqual(heard, ['graphite', 'classic', 'graphite', 'ocean']);
applyLook('ocean', root);

// every theme is in the picker, and every style and colour set has its rules
assert.deepEqual(themes().map((x) => x.id), THEME_IDS);
const dir = new URL('../src/style/', import.meta.url);
const css = readdirSync(dir).filter((f) => f.endsWith('.css')).map((f) => readFileSync(new URL(f, dir), 'utf8')).join('\n');
for (const id of THEME_IDS) {
  applyLook(id, root);
  const style = root.getAttribute('data-look');
  assert.ok(css.includes(`[data-look="${style}"]`), `${id}: no style ${style}`);
  if (style === 'frosted') assert.ok(css.includes(`[data-theme="${id}"]`), `${id}: no colours`);
}

// text on every frosted colour set is easy to read (WCAG 4.5:1), on the page, a card and the main button
const lum = (h) => { const [r, g, b] = [1, 3, 5].map((i) => parseInt(h.slice(i, i + 2), 16) / 255).map((s) => (s <= 0.03928 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4)); return 0.2126 * r + 0.7152 * g + 0.0722 * b; };
const contrast = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
const block = (sel) => css.slice(css.indexOf(sel)).match(/\{([^}]*)\}/)[1];
for (const sel of [...THEME_IDS.slice(0, 8).map((id) => `:root[data-theme="${id}"]`), ':root[data-look="toybox"]', ':root[data-look="sticker"]', ':root[data-look="arcade"]']) {
  const v = (name) => block(sel).match(new RegExp(`--${name}: (#[0-9a-f]{6})`))[1];
  for (const [a, b] of [['ink', 'bg'], ['ink', 'surface'], ['dim', 'bg'], ['dim', 'surface'], ['dim', 'bar'], ['acc-ink', 'acc'], ['acc', 'surface']]) {
    assert.ok(contrast(v(a), v(b)) >= 4.5, `${sel} ${a} on ${b}: ${contrast(v(a), v(b)).toFixed(2)}`);
  }
}
console.log('themes ok');
