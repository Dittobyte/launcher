import assert from 'node:assert/strict';
import { sections, editsFor, fieldLockedReason, supportsMinVersion, valueOf } from '../src/ceus-settings-model.js';

const fields = Object.values(sections).flat();
assert.equal(new Set(fields.map((f) => f.key)).size, fields.length);
for (const field of fields) {
  if (!field.choices) continue;
  const opts = field.choices.map((x) => (Array.isArray(x) ? x[0] : x));
  assert.ok(opts.includes(field.initial), field.key);
  assert.equal(new Set(opts).size, opts.length, field.key);
}
const edits = (key, value, values = { video_recommended: 'done' }) =>
  editsFor(
    fields.find((f) => f.key === key),
    value,
    values,
  );
const frameRate = sections.Video.find((f) => f.key === 'frame_rate');
assert.ok(frameRate && !frameRate.locked && frameRate.initial === '30' && frameRate.minVersion === '0.30.0');
assert.equal(valueOf(frameRate, {}), '30');
assert.equal(valueOf(frameRate, { frame_rate: '60' }), '60');
assert.equal(valueOf(frameRate, { frame_rate: '120' }), '30');
assert.deepEqual(edits('frame_rate', '60'), { frame_rate: '60' });
assert.equal(edits('frame_rate', '60', {}).video_recommended, 'auto');
assert.equal(supportsMinVersion('v0.28.0'), false);
assert.equal(supportsMinVersion('v0.29.0'), false);
assert.equal(supportsMinVersion('v0.30.0-alpha.1'), true);
assert.equal(supportsMinVersion('v0.30.0'), true);
assert.equal(supportsMinVersion('v0.31.0'), true);
assert.equal(supportsMinVersion(null), true);
assert.equal(fieldLockedReason(frameRate, 'v0.29.0'), 'Needs Ceus 0.30.0 or newer.');
assert.equal(fieldLockedReason(frameRate, 'v0.30.0'), '');

const remaster = sections.Graphics.find((f) => f.key === 'remaster');
assert.equal(remaster.group, 'Graphics remaster');
assert.equal(remaster.detail, 'Water and grass settings are in the game under Graphics.');
assert.equal(valueOf(remaster, {}), '0');
assert.ok(!fields.some((f) => f.key.startsWith('remaster_')));
assert.equal(remaster.minVersion, '0.31.0');
assert.equal(fieldLockedReason(remaster, 'v0.30.0'), 'Needs Ceus 0.31.0 or newer.');
for (const tag of ['v0.31.0-alpha.1', 'v0.31.0', null]) {
  assert.equal(fieldLockedReason(remaster, tag), '');
}
for (const value of ['0', '1']) assert.deepEqual(edits(remaster.key, value), { remaster: value });

const framegen = sections.Video.find((f) => f.key === 'framegen');
assert.ok(framegen.locked && framegen.detail === 'Not available yet.');
assert.equal(valueOf(framegen, { framegen: '1' }), '0');
assert.deepEqual(edits('framegen', '1'), {});
assert.ok(!fields.some((f) => f.key === 'fps60' || f.key === 'fps60_lock'));
const shaders = sections.Video.find((f) => f.key === 'gpu_prepare_shaders');
assert.equal(valueOf(shaders, {}), 'auto');
for (const [mode, value] of shaders.choices) {
  assert.equal(valueOf(shaders, edits(shaders.key, mode)), mode, value);
}
assert.equal(valueOf(shaders, { gpu_prepare_shaders: '0' }), 'off');
assert.equal(valueOf(shaders, { gpu_prepare_shaders: '1' }), 'on');
assert.equal(sections.Controller.length, 16);
assert.equal(sections.Keyboard.length, 24);
assert.equal(fields.filter((f) => f.key.startsWith('bind_mouse_')).length, 5);
assert.deepEqual(edits('bind_pad_a', 'south'), { bind_pad_a: 'south', bind_pad_b: 'east' });
assert.deepEqual(edits('bind_key_ls_up', 'J'), { bind_key_ls_up: 'J', bind_key_b: 'W' });
assert.deepEqual(edits('bind_key_a', 'none', { bind_key_b: 'none' }), { bind_key_a: 'none' });
assert.deepEqual(edits('volume', '1', {}), { volume: '1', volume_v2: '1', video_recommended: 'auto' });
assert.deepEqual(edits('present_mode', 'immediate'), { present_mode: 'immediate', vsync: '2' });
assert.equal(edits('resolution', '720p', {}).video_recommended, 'done');
assert.equal(edits('fullscreen', '1', {}).screen_mode_set, '1');
assert.equal(edits('aspect', 'original', {}).aspect_asked, '1');
assert.equal(
  valueOf(
    fields.find((f) => f.key === 'video_recommended'),
    { video_recommended: 'none' },
  ),
  'done',
);
console.log('Ceus settings and bindings passed');
