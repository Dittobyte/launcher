// Pure unit tests for src/ceus-mods-model.js (no DOM, no Tauri).
// Run: node scripts/test-ceus-mods-model.mjs   (from launcher/)
import assert from 'node:assert/strict';
import {
  ceusModBadges,
  ceusModCodeNote,
  ceusModMeta,
  normalizeCeusMods,
  oldCeusUpdateOffer,
} from '../src/ceus-mods-model.js';

// 1. Normalize replies
assert.deepEqual(normalizeCeusMods(null), { loaderSupported: true, mods: [] });
assert.deepEqual(normalizeCeusMods({ loader_supported: false, mods: [] }), { loaderSupported: false, mods: [] });
assert.equal(normalizeCeusMods({ loader_supported: true, mods: [{ id: 'a' }] }).mods.length, 1);

// 2. Badges and notes for code mods (held vs allowed), legacy romfs, and broken mods
const heldCode = { id: 'quiet_menus', version: '1.0.0', authors: 'Contributors', files: 6, has_code: true, code_held: true, kind: 'folder' };
const heldBadges = ceusModBadges(heldCode);
assert.ok(heldBadges.some((b) => b.text === 'Code held' && b.kind === 'warn'));
assert.ok(ceusModCodeNote(heldCode).includes("game's Mods tab"));
assert.deepEqual(ceusModMeta(heldCode), ['1.0.0', 'By Contributors', 'Files · 6']);

const allowedCode = { ...heldCode, code_held: false };
assert.ok(ceusModBadges(allowedCode).some((b) => b.text === 'Contains code'));
assert.ok(ceusModCodeNote(allowedCode).includes("game's Mods tab"));

const legacy = { id: 'fs-old', version: '', authors: '', files: 12, has_code: false, code_held: false, kind: 'romfs' };
assert.ok(ceusModBadges(legacy).some((b) => b.text === 'RomFS'));
assert.equal(ceusModCodeNote(legacy), '');
assert.deepEqual(ceusModMeta(legacy), ['Files · 12']);

const broken = { ...legacy, error: 'Duplicate id' };
assert.ok(ceusModBadges(broken).some((b) => b.text === 'Problem' && b.kind === 'danger'));

// 3. Old Ceus update offer
assert.equal(oldCeusUpdateOffer({ update: true, latest: { tag: 'v0.29.0' } }).action, 'update-ceus');
assert.equal(oldCeusUpdateOffer({ update: false, latest: null }).action, 'check-ceus');

console.log('test-ceus-mods-model passed');
