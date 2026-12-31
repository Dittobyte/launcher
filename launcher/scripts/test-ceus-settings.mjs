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
const water = sections.Graphics.find((f) => f.key === 'remaster_water');
const vibrance = sections.Graphics[sections.Graphics.indexOf(water) + 1];
assert.equal(vibrance.key, 'remaster_water_vibrance');
assert.equal(valueOf(vibrance, {}), '70');
assert.deepEqual([vibrance.min, vibrance.max, vibrance.step], [0, 200, 5]);
assert.ok(fieldLockedReason(vibrance, null, {}));
assert.ok(fieldLockedReason(vibrance, null, { remaster: '1', remaster_water: '0' }));
assert.equal(fieldLockedReason(vibrance, null, { remaster: '1' }), '');
assert.ok(fieldLockedReason(vibrance, 'v0.30.0', { remaster: '1' }));
assert.equal(valueOf(vibrance, { remaster_water_vibrance: '202' }), '200');
assert.deepEqual(edits(vibrance.key, '0'), { remaster_water_vibrance: '0' });
const grass = sections.Graphics.find((f) => f.key === 'remaster_grass');
assert.equal(remaster.group, 'Graphics remaster');
assert.equal(valueOf(remaster, {}), '0');
assert.equal(valueOf(water, {}), '1');
assert.equal(valueOf(grass, {}), '1');
assert.deepEqual(water.choices, [['0', 'Original'], ['1', 'Painted']]);
assert.deepEqual(grass.choices, [['0', 'Original'], ['1', 'Painted']]);
for (const field of [remaster, water, grass]) {
  assert.equal(field.minVersion, '0.31.0');
  assert.equal(fieldLockedReason(field, 'v0.30.0'), 'Needs Ceus 0.31.0 or newer.');
  for (const tag of ['v0.31.0-alpha.1', 'v0.31.0', null]) {
    assert.equal(fieldLockedReason(field, tag, { remaster: '1' }), '');
  }
  for (const value of ['0', '1']) assert.deepEqual(edits(field.key, value), { [field.key]: value });
}
assert.ok(fieldLockedReason(water, 'v0.31.0'));
assert.ok(fieldLockedReason(grass, 'v0.31.0'));
assert.ok(fieldLockedReason(water, 'v0.31.0', { remaster: '0' }));
assert.ok(fieldLockedReason(grass, 'v0.31.0', { remaster: '0' }));
assert.equal(valueOf(water, { remaster: '0', remaster_water: '0' }), '0');
assert.equal(valueOf(grass, { remaster: '0', remaster_grass: '0' }), '0');

for (const [suffix, initial, min, max, step] of [
  ['wind', '0.3', 0, 2, 0.05],
  ['gust', '1750', 300, 2000, 50],
  ['speed', '72', 0, 300, 2],
  ['distance', '32', 8, 36, 1],
  ['height', '225', 50, 500, 5],
  ['colour', 'meadow'],
  ['vibrance', '100', 0, 200, 5],
  ['ground', '1'],
]) {
  const key = 'remaster_grass_' + suffix;
  const field = sections.Graphics.find((f) => f.key === key);
  assert.equal(valueOf(field, {}), initial);
  assert.ok(field.detail && fieldLockedReason(field, null, {}));
  assert.ok(fieldLockedReason(field, null, { remaster: '1', remaster_grass: '0' }));
  assert.equal(fieldLockedReason(field, null, { remaster: '1' }), '');
  assert.ok(fieldLockedReason(field, 'v0.30.0', { remaster: '1' }));
  assert.deepEqual(edits(key, initial), { [key]: initial });
  if (step) {
    assert.deepEqual([field.min, field.max, field.step], [min, max, step]);
    assert.equal(valueOf(field, { [key]: '-999' }), String(min));
    assert.equal(valueOf(field, { [key]: '9999' }), String(max));
    assert.equal(valueOf(field, { [key]: 'oops' }), initial);
  }
}

const grassColour = sections.Graphics.find((f) => f.key === 'remaster_grass_colour');
assert.deepEqual(grassColour.choices.map(([key]) => key), ['fresh', 'meadow', 'late_summer', 'dry']);
assert.equal(valueOf(grassColour, { remaster_grass_colour: 'other' }), 'meadow');
const height = sections.Graphics.find((f) => f.key === 'remaster_grass_height');
assert.equal(valueOf(height, { remaster_grass_height: '100' }), '100');
const wind = sections.Graphics.find((f) => f.key === 'remaster_grass_wind');
assert.equal(valueOf(wind, { remaster_grass_wind: '0.35' }), '0.35');
assert.equal(valueOf(wind, { remaster_grass_wind: '1.99' }), '2');
assert.deepEqual(edits(wind.key, '0.05'), { remaster_grass_wind: '0.05' });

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
