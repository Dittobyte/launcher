import assert from 'node:assert/strict';
import {
  savedSettings as sections,
  sections as launcherSections,
  settingsTab,
  ENABLE_45FPS,
  customChoiceLabel,
  editsFor,
  fieldLockedReason,
  supportsMinVersion,
  valueOf,
} from '../src/ceus-settings-model.js';

// The launcher can read old settings without exposing them as controls.
assert.deepEqual(Object.keys(launcherSections), ['Game', 'Files']);
assert.deepEqual(Object.values(launcherSections).flat().map((f) => f.key), ['launcher_language']);
for (const tab of [...Object.keys(sections), 'unknown', 'constructor', undefined]) {
  assert.equal(settingsTab(tab), tab === 'Files' ? 'Files' : 'Game');
}
const [language] = launcherSections.Game;
assert.deepEqual(language.choices.map(([key]) => key), ['auto', 'en', 'pt']);
assert.equal(valueOf(language, {}), 'auto');
const stored = { frame_rate: '45', remaster: '1', bind_key_a: 'Q', resolution: '3x', launcher_language: 'pt' };
assert.equal(valueOf(language, stored), 'pt');
assert.deepEqual(editsFor(language, 'en', stored), { launcher_language: 'en' });
assert.equal(stored.launcher_language, 'pt');

// Compatibility checks for the saved settings schema.
const fields = Object.values(sections).flat();
assert.equal(new Set(fields.map((f) => f.key)).size, fields.length);
for (const field of fields) {
  if (!field.choices) continue;
  const opts = field.choices.map((x) => (Array.isArray(x) ? x[0] : x));
  assert.ok(opts.includes(field.initial), field.key);
  assert.equal(new Set(opts).size, opts.length, field.key);
}
const find = (key) => fields.find((f) => f.key === key);
const edits = (key, value, values = {}) => editsFor(find(key), value, values);

// Removed dead / overlapping keys are absent from the schema.
for (const removed of [
  'fps60',
  'fps60_lock',
  'framegen',
  'dynamic_res',
  'operation_mode',
  'upscaler',
  'xess_quality',
  'antialias',
  'temporal_aa',
  'shadow_sharpness',
  'ambient_occlusion',
  'ambient_occlusion_strength',
  'indirect_light',
  'indirect_light_strength',
  'water_reflections',
  'hud_decoupling',
  'controller_light',
  'video_recommended',
]) {
  assert.ok(!find(removed), `removed key still present: ${removed}`);
}

// Section order and Video rows.
assert.deepEqual(Object.keys(sections), [
  'Video',
  'Graphics',
  'Remaster',
  'Audio',
  'Controls',
  'Game',
  'Troubleshooting',
  'Controller',
  'Keyboard',
  'Files',
]);
assert.deepEqual(
  sections.Video.map((f) => f.key),
  ['fullscreen', 'aspect', 'frame_rate', 'resolution', 'present_mode', 'hdr', 'hdr_peak_nits', 'hdr_paper_white_nits', 'show_fps'],
);
assert.deepEqual(
  sections.Graphics.map((f) => f.key),
  ['draw_distance', 'fov', 'shadow_resolution', 'shadow_soft', 'game_ao', 'smoothing', 'sharpening', 'tex_hd', 'aniso16', 'screen_filter'],
);

// Frame rate: 30 / 60 (45 gated behind ENABLE_45FPS), restart flag, version gate.
const frameRate = find('frame_rate');
assert.ok(frameRate && !frameRate.locked && frameRate.initial === '30' && frameRate.restart === true);
assert.equal(frameRate.minVersion, '0.30.0');
assert.equal(valueOf(frameRate, {}), '30');
assert.equal(valueOf(frameRate, { frame_rate: '45' }), ENABLE_45FPS ? '45' : '30');
assert.equal(valueOf(frameRate, { frame_rate: '60' }), '60');
assert.equal(valueOf(frameRate, { frame_rate: '120' }), '30');
assert.deepEqual(edits('frame_rate', '60'), { frame_rate: '60' });
assert.equal(supportsMinVersion('v0.28.0'), false);
assert.equal(supportsMinVersion('v0.29.0'), false);
assert.equal(supportsMinVersion('v0.30.0-alpha.1'), true);
assert.equal(supportsMinVersion('v0.30.0'), true);
assert.equal(supportsMinVersion('v0.31.0'), true);
assert.equal(supportsMinVersion(null), true);
assert.equal(fieldLockedReason(frameRate, 'v0.29.0'), 'Needs Ceus 0.30.0 or newer.');
assert.equal(fieldLockedReason(frameRate, 'v0.30.0'), '');

// Resolution: Auto (dynamic) is default and first choice; old custom values stay intact and show as Custom (...).
const res = find('resolution');
assert.equal(res.initial, 'dynamic');
assert.deepEqual(
  res.choices.map((c) => c[0]),
  ['dynamic', 'match', '720p', '1x', '1.5x', '2x'],
);
assert.equal(valueOf(res, {}), 'dynamic');
assert.equal(valueOf(res, { resolution: 'auto' }), 'dynamic');
assert.equal(valueOf(res, { resolution: '75%' }), '75%');
assert.equal(valueOf(res, { resolution: '67%' }), '75%');
assert.equal(valueOf(res, { resolution: '3x' }), '3x');
assert.equal(customChoiceLabel(res, '75%'), 'Custom (75%)');
assert.equal(customChoiceLabel(res, '3x'), 'Custom (3x)');

// VSync: Off / On; old immediate becomes Off (mailbox).
const vsync = find('present_mode');
assert.equal(valueOf(vsync, {}), 'mailbox');
assert.equal(valueOf(vsync, { present_mode: 'immediate' }), 'mailbox');
assert.equal(valueOf(vsync, { present_mode: 'fifo' }), 'fifo');
assert.equal(valueOf(vsync, { vsync: '1' }), 'fifo');
assert.deepEqual(edits('present_mode', 'fifo'), { present_mode: 'fifo', vsync: '1' });
assert.deepEqual(edits('present_mode', 'mailbox'), { present_mode: 'mailbox', vsync: '0' });

// HDR brightness rows only visible when HDR is on.
const hdrPeak = find('hdr_peak_nits');
const hdrPaper = find('hdr_paper_white_nits');
assert.equal(hdrPeak.visible({}), false);
assert.equal(hdrPeak.visible({ hdr: '1' }), true);
assert.equal(hdrPaper.visible({ hdr: '0' }), false);
assert.equal(hdrPaper.visible({ hdr: '1' }), true);
assert.equal(customChoiceLabel(hdrPeak, '750'), 'Custom (750 nits)');

// Shadows combines shadow_resolution and shadow_sharpness; old 3x shows as Custom (3x).
const shadows = find('shadow_resolution');
assert.equal(shadows.restart, true);
assert.deepEqual(edits('shadow_resolution', '2'), { shadow_resolution: '2', shadow_sharpness: '2' });
assert.deepEqual(edits('shadow_resolution', '4'), { shadow_resolution: '4', shadow_sharpness: '4' });
assert.equal(customChoiceLabel(shadows, '3'), 'Custom (3x)');

// Smoothing combines antialias and temporal_aa; old fsr3 shows as Custom (FSR 3.1).
const smoothing = find('smoothing');
assert.equal(valueOf(smoothing, {}), 'off');
assert.equal(valueOf(smoothing, { antialias: 'smaa', temporal_aa: 'game' }), 'smaa');
assert.equal(valueOf(smoothing, { antialias: 'smaa', temporal_aa: 'fsr2' }), 'fsr2');
assert.equal(valueOf(smoothing, { antialias: 'off', temporal_aa: 'fsr3' }), 'fsr3');
assert.equal(customChoiceLabel(smoothing, 'fsr3'), 'Custom (FSR 3.1)');
assert.deepEqual(edits('smoothing', 'off'), { antialias: 'off', temporal_aa: 'game' });
assert.deepEqual(edits('smoothing', 'smaa'), { antialias: 'smaa', temporal_aa: 'game' });
assert.deepEqual(edits('smoothing', 'fsr2'), { antialias: 'off', temporal_aa: 'fsr2' });

// Working Ambient occlusion (game_ao) and Soft shadows (shadow_soft) are in Graphics.
const shadowSoft = find('shadow_soft');
assert.ok(shadowSoft && shadowSoft.initial === '0' && shadowSoft.restart === true);
assert.deepEqual(edits('shadow_soft', '1'), { shadow_soft: '1' });

const ao = find('game_ao');
assert.ok(ao && ao.initial === '0');
assert.deepEqual(edits('game_ao', '1'), { game_ao: '1' });

// Remaster tab has master switch + all 22 sub-rows, including Sun shafts, Tree sway, Flowers, Stone and path textures and Match ground to grass.
const remaster = find('remaster');
assert.equal(sections.Remaster[0].key, 'remaster');
assert.equal(sections.Remaster.length, 23);
assert.equal(remaster.minVersion, '0.31.0');
assert.equal(fieldLockedReason(remaster, 'v0.30.0'), 'Needs Ceus 0.31.0 or newer.');
assert.equal(find('remaster_grass_ground').label, 'Match ground to grass');
assert.equal(find('remaster_ground').label, 'Stone and path textures');
assert.equal(find('remaster_light').enabled({ remaster: '0' }), false);
assert.equal(find('remaster_light').enabled({ remaster: '1' }), true);
const sunShafts = find('remaster_sun_shafts');
assert.ok(sunShafts && sunShafts.initial === '0' && !sunShafts.restart);
assert.equal(sunShafts.enabled({ remaster: '0' }), false);
assert.equal(sunShafts.enabled({ remaster: '1' }), true);
assert.deepEqual(edits('remaster_sun_shafts', '1'), { remaster_sun_shafts: '1' });
const treeSway = find('remaster_tree_sway');
assert.ok(treeSway && treeSway.initial === '100' && treeSway.min === 0 && treeSway.max === 300 && treeSway.step === 10 && treeSway.suffix === '%' && !treeSway.restart);
assert.equal(treeSway.enabled({ remaster: '1', remaster_trees: '1' }), true);
assert.equal(treeSway.enabled({ remaster: '1', remaster_trees: '0' }), false);
assert.deepEqual(edits('remaster_tree_sway', '150'), { remaster_tree_sway: '150' });
const flowers = find('remaster_flowers');
assert.ok(flowers && flowers.initial === '0' && !flowers.restart);
assert.deepEqual(flowers.choices.map((c) => c[0]), ['0', '1']);
assert.equal(flowers.enabled({ remaster: '0' }), false);
assert.equal(flowers.enabled({ remaster: '1' }), true);
assert.deepEqual(edits('remaster_flowers', '1'), { remaster_flowers: '1' });
assert.equal(find('remaster_tree_density').restart, true);
assert.equal(find('remaster_debris_amount').restart, true);
assert.equal(find('remaster_undergrowth_amount').enabled({ remaster: '1', remaster_trees: '1', remaster_grass: '1' }), true);
assert.equal(find('remaster_undergrowth_amount').enabled({ remaster: '1', remaster_trees: '0', remaster_grass: '1' }), false);

// Troubleshooting has Shader loading + 7 gpu_* switches, all with restart: true.
assert.equal(sections.Troubleshooting.length, 8);
assert.ok(sections.Troubleshooting.every((f) => f.restart === true));
const shaders = find('gpu_prepare_shaders');
assert.equal(valueOf(shaders, {}), 'auto');
for (const [mode, value] of shaders.choices) {
  assert.equal(valueOf(shaders, edits(shaders.key, mode)), mode, value);
}
assert.equal(valueOf(shaders, { gpu_prepare_shaders: '0' }), 'off');
assert.equal(valueOf(shaders, { gpu_prepare_shaders: '1' }), 'on');

// Restart markers appear on exactly the expected rows.
const restartKeys = fields.filter((f) => f.restart).map((f) => f.key).sort();
assert.deepEqual(restartKeys, [
  'frame_rate',
  'gpu_dynamic_vertex',
  'gpu_overlap',
  'gpu_pages_outside',
  'gpu_prepare_shaders',
  'gpu_robust_access',
  'gpu_straight_shaders',
  'gpu_texture_prefetch',
  'gpu_xfb_mirror',
  'language',
  'remaster_debris_amount',
  'remaster_tree_density',
  'shadow_resolution',
  'shadow_soft',
  'xbox_attack_layout',
]);

// Bindings & volume.
assert.equal(sections.Controller.length, 16);
assert.equal(sections.Keyboard.length, 24);
assert.equal(fields.filter((f) => f.key.startsWith('bind_mouse_')).length, 5);
assert.deepEqual(edits('bind_pad_a', 'south'), { bind_pad_a: 'south', bind_pad_b: 'east' });
assert.deepEqual(edits('bind_key_ls_up', 'J'), { bind_key_ls_up: 'J', bind_key_b: 'W' });
assert.deepEqual(edits('bind_key_a', 'none', { bind_key_b: 'none' }), { bind_key_a: 'none' });
assert.deepEqual(edits('volume', '1', {}), { volume: '1', volume_v2: '1' });

console.log('Ceus settings and bindings passed');
