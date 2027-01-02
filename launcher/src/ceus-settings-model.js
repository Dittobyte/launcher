import { msg, t } from './i18n.js';
import { isNewer } from './markdown.js';

export const FRAME_RATE_MIN_VERSION = '0.30.0';
export const ENABLE_45FPS = true; // false leaves the choice out
const REMASTER_MIN_VERSION = '0.31.0';

/** Installed Ceus is at least minVersion (including prereleases of minVersion), or not installed yet. */
export function supportsMinVersion(installedTag, minVersion = FRAME_RATE_MIN_VERSION) {
  return !installedTag || !isNewer(`${minVersion}-0`, installedTag);
}

/** Reason a field cannot be changed right now, or '' when editable. */
export function fieldLockedReason(field, installedTag) {
  if (field.locked) return field.detail ? t(field.detail) : '';
  if (field.minVersion && !supportsMinVersion(installedTag, field.minVersion)) {
    return t('Needs Ceus {version} or newer.', { version: field.minVersion });
  }
  return '';
}

// Keys and defaults match Ceus runtime/settings.c, runtime/ceus_settings_rows.c and runtime/hle/bindings.c.
const pick = (key, label, initial, choices, opts = {}) => ({ key, label, initial, choices, ...opts });
const flag = (key, label, initial = false, opts = {}) => ({ key, label, initial: initial ? '1' : '0', ...opts });
const range = (key, label, initial, min, max, step, suffix, scale = 1, opts = {}) => ({
  key,
  label,
  initial: String(initial),
  min,
  max,
  step,
  suffix,
  scale,
  ...opts,
});

const on = (values, key, fallback = '0') => (values[key] ?? fallback) === '1';
const remasterOn = (v) => on(v, 'remaster', '0');
const waterOn = (v) => remasterOn(v) && on(v, 'remaster_water', '1');
const treesOn = (v) => remasterOn(v) && on(v, 'remaster_trees', '1');
const grassOn = (v) => remasterOn(v) && on(v, 'remaster_grass', '1');
const undergrowthOn = (v) => treesOn(v) && grassOn(v);
const paintedChoices = [
  ['0', msg('Original')],
  ['1', msg('Painted')],
];

const languages = [
  ['auto', 'Auto'],
  ['ja', '日本語'],
  ['en-US', 'English'],
  ['es', 'Español'],
  ['fr', 'Français'],
  ['de', 'Deutsch'],
  ['it', 'Italiano'],
  ['nl', 'Nederlands'],
  ['ru', 'Русский'],
  ['ko', '한국어'],
  ['zh-Hans', '简体中文'],
  ['zh-Hant', '繁體中文'],
];
const slots =
  'a b x y lstick rstick l r zl zr plus minus left up right down ls_up ls_down ls_left ls_right rs_up rs_down rs_left rs_right'.split(
    ' ',
  );
const labels = [
  'A',
  'B',
  'X',
  'Y',
  msg('Left stick press'),
  msg('Right stick press'),
  'L',
  'R',
  'ZL',
  'ZR',
  '+',
  '−',
  t('D-pad') + ' ←',
  t('D-pad') + ' ↑',
  t('D-pad') + ' →',
  t('D-pad') + ' ↓',
  t('Left stick') + ' ↑',
  t('Left stick') + ' ↓',
  t('Left stick') + ' ←',
  t('Left stick') + ' →',
  t('Right stick') + ' ↑',
  t('Right stick') + ' ↓',
  t('Right stick') + ' ←',
  t('Right stick') + ' →',
];
const pad =
  'east south north west lstick rstick lshoulder rshoulder ltrigger rtrigger start back dpad_left dpad_up dpad_right dpad_down'.split(
    ' ',
  );
const buttons = [...pad, ...'misc1 rpaddle1 lpaddle1 rpaddle2 lpaddle2 touchpad misc2 misc3 misc4 misc5 misc6'.split(' ')];
const buttonLabels = [
  '→ B / ○',
  '↓ A / ×',
  '↑ Y / △',
  '← X / □',
  msg('Left stick press'),
  msg('Right stick press'),
  msg('Left shoulder'),
  msg('Right shoulder'),
  msg('Left trigger'),
  msg('Right trigger'),
  'Start',
  'Back',
  t('D-pad') + ' ←',
  t('D-pad') + ' ↑',
  t('D-pad') + ' →',
  t('D-pad') + ' ↓',
  'Misc 1',
  'P1 (R)',
  'P1 (L)',
  'P2 (R)',
  'P2 (L)',
  msg('Touchpad'),
];
const padChoices = buttons.map((name, i) => [name, buttonLabels[i] ?? name]);
const keys = [
  'K',
  'J',
  'L',
  'I',
  'F',
  'Keypad 0',
  'Q',
  'E',
  '1',
  '3',
  'Return',
  'Backspace',
  'Left',
  'Up',
  'Right',
  'Down',
  'W',
  'S',
  'A',
  'D',
  'Keypad 8',
  'Keypad 5',
  'Keypad 4',
  'Keypad 6',
];
const keyChoices = [
  ['none', msg('Unbound')],
  ...'ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789',
  'Space',
  'Return',
  'Tab',
  'Backspace',
  'Left',
  'Up',
  'Right',
  'Down',
  'Left Shift',
  'Right Shift',
  'Left Ctrl',
  'Right Ctrl',
  'Left Alt',
  'Right Alt',
  'Home',
  'End',
  'PageUp',
  'PageDown',
  'Insert',
  'Delete',
  ...Array.from({ length: 10 }, (_, i) => 'Keypad ' + i),
  'Keypad Enter',
  ...'-=[];,./',
  'CapsLock',
  'Numlock',
  'ScrollLock',
  'Pause',
  'PrintScreen',
  'NonUSBackslash',
  'Application',
  'Keypad +',
  'Keypad -',
  'Keypad *',
  'Keypad /',
  'Keypad .',
  'Keypad =',
  'Left GUI',
  'Right GUI',
  ...Array.from({ length: 7 }, (_, i) => 'F' + (i + 2)),
  ...Array.from({ length: 12 }, (_, i) => 'F' + (i + 13)),
  String.fromCharCode(92),
  String.fromCharCode(96),
  "'",
  '#',
];
const mouseChoices = [['none', msg('Unbound')], ...slots.slice(0, 16).map((slot, i) => [slot, labels[i]])];

const remasterOpts = (extra = {}) => ({ minVersion: REMASTER_MIN_VERSION, ...extra });

// Compatibility schema for settings saved by earlier launcher versions.
export const savedSettings = {
  [msg('Video')]: [
    flag('fullscreen', 'Fullscreen', false),
    pick('aspect', 'Aspect ratio', 'unlocked', [
      ['unlocked', msg('Unlocked (ultrawide)')],
      ['original', msg('Original 16:9')],
    ]),
    pick(
      'frame_rate',
      msg('Frame rate'),
      '30',
      ENABLE_45FPS
        ? [
            ['30', '30'],
            ['45', '45'],
            ['60', '60'],
          ]
        : [
            ['30', '30'],
            ['60', '60'],
          ],
      {
        restart: true,
        minVersion: FRAME_RATE_MIN_VERSION,
        detail: msg('60 is smoothest; 45 is for handhelds and looks best on a screen with VRR or 90 Hz.'),
      },
    ),
    pick('resolution', 'Resolution', 'dynamic', [
      ['dynamic', msg('Auto (recommended)')],
      ['match', msg('Display')],
      ['720p', '720p'],
      ['1x', '1080p'],
      ['1.5x', '1440p'],
      ['2x', '4K'],
    ]),
    pick('present_mode', 'VSync', 'mailbox', [
      ['mailbox', 'Off'],
      ['fifo', 'On'],
    ]),
    flag('hdr', 'HDR', false),
    pick(
      'hdr_peak_nits',
      msg('HDR peak brightness'),
      '600',
      [
        ['400', '400 nits'],
        ['600', '600 nits'],
        ['800', '800 nits'],
        ['1000', '1000 nits'],
        ['1500', '1500 nits'],
      ],
      { visible: (v) => on(v, 'hdr', '0'), customUnit: ' nits' },
    ),
    pick(
      'hdr_paper_white_nits',
      msg('HDR menu brightness'),
      '200',
      [
        ['100', '100 nits'],
        ['150', '150 nits'],
        ['200', '200 nits'],
        ['250', '250 nits'],
        ['300', '300 nits'],
      ],
      { visible: (v) => on(v, 'hdr', '0'), customUnit: ' nits' },
    ),
    flag('show_fps', msg('Show FPS'), false),
  ],
  Graphics: [
    pick('draw_distance', msg('Draw distance'), 'high', [
      ['standard', msg('Standard (1×)')],
      ['high', msg('High (2.5×)')],
      ['ultra', 'Ultra (4×)'],
    ]),
    range('fov', msg('Field of view'), 60, 45, 90, 5, '°'),
    pick(
      'shadow_resolution',
      msg('Shadows'),
      '1',
      [
        ['1', msg('Standard')],
        ['2', 'High'],
        ['4', 'Ultra'],
      ],
      { restart: true, customUnit: 'x' },
    ),
    flag('shadow_soft', msg('Soft shadows'), false, { restart: true }),
    flag('game_ao', msg('Ambient occlusion'), false),
    pick('smoothing', msg('Smoothing'), 'off', [
      ['off', msg("Off (game's)")],
      ['smaa', 'SMAA'],
      ['fsr2', 'FSR'],
    ]),
    pick('sharpening', msg('Sharpening'), 'auto', [
      ['auto', 'Auto'],
      ['off', 'Off'],
      ['low', msg('Low')],
      ['medium', msg('Medium')],
      ['high', 'High'],
    ]),
    pick('tex_hd', msg('Textures'), '1', [
      ['0', msg('Original')],
      ['1', 'HD'],
    ]),
    pick('aniso16', msg('Texture filtering'), '1', [
      ['0', msg("Game's")],
      ['1', msg('High (16×)')],
    ]),
    pick('screen_filter', msg('Color filter'), 'hisui_vibrant', [
      ['off', msg('Off (original)')],
      ['gameboy', 'Game Boy'],
      ['gameboy_color', 'Game Boy Color'],
      ['grayscale', msg('Grayscale')],
      ['hisui_vibrant', 'Hisui Vibrant'],
      ['hisui_cinematic', 'Hisui Cinematic'],
    ]),
  ],
  [msg('Remaster')]: [
    flag('remaster', msg('Graphics remaster'), false, remasterOpts()),
    pick('remaster_light', msg('Light'), '0', paintedChoices, remasterOpts({ enabled: remasterOn })),
    flag('remaster_sun_shafts', msg('Sun shafts'), false, remasterOpts({ enabled: remasterOn })),
    pick('remaster_water', msg('Water'), '1', paintedChoices, remasterOpts({ enabled: remasterOn })),
    range('remaster_water_vibrance', msg('Water vibrance'), 70, 0, 200, 5, '%', 1, remasterOpts({ enabled: waterOn })),
    pick('remaster_trees', msg('Trees'), '1', paintedChoices, remasterOpts({ enabled: remasterOn })),
    range(
      'remaster_tree_density',
      msg('Tree density'),
      100,
      100,
      160,
      1,
      '%',
      1,
      remasterOpts({ enabled: treesOn, restart: true }),
    ),
    range('remaster_tree_sway', msg('Tree sway'), 100, 0, 300, 10, '%', 1, remasterOpts({ enabled: treesOn })),
    range(
      'remaster_debris_amount',
      msg('Logs and rocks'),
      100,
      0,
      200,
      5,
      '%',
      1,
      remasterOpts({ enabled: treesOn, restart: true }),
    ),
    pick('remaster_flowers', msg('Flowers'), '0', paintedChoices, remasterOpts({ enabled: remasterOn })),
    pick('remaster_grass', msg('Grass'), '1', paintedChoices, remasterOpts({ enabled: remasterOn })),
    range('remaster_grass_wind', msg('Wind'), 0.3, 0, 2, 0.05, 'x', 1, remasterOpts({ enabled: grassOn })),
    range('remaster_grass_gust', msg('Gust size'), 1750, 300, 2000, 50, ' cm', 1, remasterOpts({ enabled: grassOn })),
    range('remaster_grass_speed', msg('Gust speed'), 72, 0, 300, 2, ' cm/s', 1, remasterOpts({ enabled: grassOn })),
    range('remaster_grass_distance', msg('Grass distance'), 32, 8, 36, 1, ' m', 1, remasterOpts({ enabled: grassOn })),
    range('remaster_grass_height', msg('Grass height'), 225, 50, 500, 5, '%', 1, remasterOpts({ enabled: grassOn })),
    pick(
      'remaster_grass_colour',
      msg('Grass color'),
      'meadow',
      [
        ['fresh', msg('Fresh')],
        ['meadow', msg('Meadow')],
        ['late_summer', msg('Late summer')],
        ['dry', msg('Dry')],
      ],
      remasterOpts({ enabled: grassOn }),
    ),
    range('remaster_grass_vibrance', msg('Grass vibrance'), 100, 0, 200, 5, '%', 1, remasterOpts({ enabled: grassOn })),
    flag('remaster_grass_ground', msg('Match ground to grass'), true, remasterOpts({ enabled: grassOn })),
    range(
      'remaster_undergrowth_amount',
      msg('Undergrowth'),
      100,
      0,
      200,
      5,
      '%',
      1,
      remasterOpts({ enabled: undergrowthOn }),
    ),
    range(
      'remaster_undergrowth_distance',
      msg('Distance from trees'),
      12,
      2,
      20,
      1,
      ' m',
      1,
      remasterOpts({ enabled: undergrowthOn }),
    ),
    range('remaster_particles', msg('Ambient particles'), 100, 0, 200, 5, '%', 1, remasterOpts({ enabled: remasterOn })),
    flag('remaster_ground', msg('Stone and path textures'), true, remasterOpts({ enabled: remasterOn })),
  ],
  [msg('Audio')]: [
    range('volume', msg('Overall volume (Ceus)'), 3, 0, 800, 10, '%', 100),
    flag('reverb', msg('Room reverb'), true),
    flag('movie_audio', msg('Movie audio'), true),
  ],
  Controls: [
    flag('rumble', msg('Rumble'), true),
    pick(
      'rumble_strength',
      msg('Rumble strength'),
      '100',
      [
        ['25', '25%'],
        ['50', '50%'],
        ['75', '75%'],
        ['100', '100%'],
      ],
      { enabled: (v) => on(v, 'rumble', '1'), customUnit: '%' },
    ),
    pick('prompts', 'Button icons', 'auto', [
      ['auto', 'Auto'],
      ['nintendo', 'Nintendo'],
      ['xbox', 'Xbox'],
      ['playstation', 'PlayStation'],
      ['keyboard', 'Keyboard'],
      ['steamdeck', 'Steam Deck'],
    ]),
    flag('battle_abxy_position', msg('Battle moves by position')),
    flag('xbox_attack_layout', msg('Xbox attack layout'), false, { restart: true }),
    pick('menu_confirm', msg('Confirm button'), 'controller', [
      ['game', msg('Game layout')],
      ['controller', msg('Controller convention')],
    ]),
    flag('background_input', msg('Background input'), true),
    pick('rstick_snap', msg('Right stick snap'), '0', [
      ['0', 'Off'],
      ['10', '10°'],
      ['15', '15°'],
      ['20', '20°'],
      ['25', '25°'],
    ]),
    pick('mouse_camera', msg('Mouse camera'), 'captured', [
      ['off', 'Off'],
      ['hold', msg('Hold the right button')],
      ['captured', msg('Always')],
    ]),
    range('mouse_sens', msg('Mouse camera speed'), 1, 10, 500, 5, '%', 100),
    ...['left', 'right', 'middle', 'x1', 'x2'].map((name, i) =>
      pick(
        'bind_mouse_' + name,
        [msg('Left click'), msg('Right click'), msg('Middle click'), msg('Back button'), msg('Forward button')][i],
        ['zr', 'zl'][i] ?? 'none',
        mouseChoices,
        { enabled: (v) => (v.mouse_camera ?? 'captured') === 'captured' },
      ),
    ),
  ],
  Game: [
    pick('language', 'Game language', 'auto', languages, { restart: true }),
    pick('launcher_language', msg('In-game menu language'), 'auto', [
      ['auto', 'Auto'],
      ['en', 'English'],
      ['pt', 'Português'],
    ]),
  ],
  [msg('Troubleshooting')]: [
    pick(
      'gpu_prepare_shaders',
      msg('Shader loading'),
      'auto',
      [
        ['auto', 'Auto'],
        ['on', msg('Preload all')],
        ['off', msg('Quick Play')],
      ],
      {
        restart: true,
        detail: msg('Quick Play loads shaders as you play. Preload all prepares known shaders before startup to reduce stutter.'),
      },
    ),
    ...Object.entries({
      dynamic_vertex: msg('Dynamic vertex input'),
      overlap: msg('CPU / GPU overlap'),
      straight_shaders: msg('Straight-line shaders'),
      xfb_mirror: msg('Skinning mirror'),
      robust_access: msg('Robust GPU access'),
      texture_prefetch: msg('Early texture uploads'),
      pages_outside: msg('Wide page tracking'),
    }).map(([key, label]) =>
      pick(
        'gpu_' + key,
        label,
        'auto',
        [
          ['auto', 'Auto'],
          ['on', 'On'],
          ['off', 'Off'],
        ],
        { restart: true },
      ),
    ),
  ],
  Controller: pad.map((name, i) => pick('bind_pad_' + slots[i], labels[i], name, padChoices)),
  Keyboard: keys.map((name, i) => pick('bind_key_' + slots[i], labels[i], name, keyChoices)),
  Files: [],
};

// Only launcher-owned rows belong in the page, including on older installs.
export const sections = {
  Game: savedSettings.Game.filter((field) => field.key === 'launcher_language'),
  Files: [],
};

export function settingsTab(tab) {
  return Object.hasOwn(sections, tab) ? tab : 'Game';
}

export function valueOf(field, values) {
  if (field.locked) return field.initial;
  if (field.key === 'frame_rate') {
    if (ENABLE_45FPS && values.frame_rate === '45') return '45';
    return values.frame_rate === '60' ? '60' : '30';
  }
  if (field.key === 'resolution') {
    const res = values.resolution;
    if (!res || res === 'auto') return 'dynamic';
    if (res === '67%') return '75%';
    return res;
  }
  if (field.key === 'present_mode') {
    if (values.present_mode === 'fifo' || values.vsync === '1') return 'fifo';
    return 'mailbox';
  }
  if (field.key === 'smoothing') {
    if (values.temporal_aa === 'fsr3') return 'fsr3';
    if (values.temporal_aa === 'fsr2') return 'fsr2';
    if (values.antialias === 'smaa') return 'smaa';
    return 'off';
  }
  if (field.key === 'gpu_prepare_shaders') {
    const mode = values[field.key];
    if (mode === '1' || mode === 'on') return 'on';
    if (mode === '0' || mode === 'off') return 'off';
    return 'auto';
  }
  return values[field.key] ?? field.initial;
}

/** Label for a saved value that has no choice in the current menu, e.g. "Custom (75%)". */
export function customChoiceLabel(field, value) {
  const pretty =
    field.key === 'smoothing' && value === 'fsr3'
      ? 'FSR 3.1'
      : field.customUnit
        ? `${value}${field.customUnit}`
        : String(value);
  return t('Custom ({value})', { value: pretty });
}

export function editsFor(field, value, values) {
  if (field.locked) return {};
  if (field.key === 'smoothing') {
    if (value === 'fsr2') return { antialias: 'off', temporal_aa: 'fsr2' };
    if (value === 'smaa') return { antialias: 'smaa', temporal_aa: 'game' };
    return { antialias: 'off', temporal_aa: 'game' };
  }
  if (field.key === 'shadow_resolution') {
    return { shadow_resolution: value, shadow_sharpness: value };
  }
  const edits = { [field.key]: value };
  if (field.key === 'volume') edits.volume_v2 = '1';
  if (field.key === 'present_mode') edits.vsync = value === 'fifo' ? '1' : '0';
  // The in-game binding editor swaps the displaced button or key.
  const group = field.key.startsWith('bind_pad_')
    ? savedSettings.Controller
    : field.key.startsWith('bind_key_')
      ? savedSettings.Keyboard
      : [];
  const other = group.find((f) => f.key !== field.key && value !== 'none' && valueOf(f, values) === value);
  if (other) edits[other.key] = valueOf(field, values);
  return edits;
}
