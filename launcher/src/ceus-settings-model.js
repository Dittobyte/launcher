import { msg, t } from './i18n.js';
import { isNewer } from './markdown.js';

export const FRAME_RATE_MIN_VERSION = '0.30.0';
const REMASTER_MIN_VERSION = '0.31.0';

/** Installed Ceus is at least minVersion (including prereleases of minVersion), or not installed yet. */
export function supportsMinVersion(installedTag, minVersion = FRAME_RATE_MIN_VERSION) {
  return !installedTag || !isNewer(`${minVersion}-0`, installedTag);
}

/** Reason a field cannot be changed right now, or '' when editable. */
export function fieldLockedReason(field, installedTag, values = {}) {
  if (field.locked) return field.detail ? t(field.detail) : '';
  if (field.minVersion && !supportsMinVersion(installedTag, field.minVersion)) {
    return t('Needs Ceus {version} or newer.', { version: field.minVersion });
  }
  if (field.key === 'remaster_water' && values.remaster !== '1') {
    return t('Turn on graphics remaster to change the water.');
  }
  if (field.key === 'remaster_water_vibrance' && (values.remaster !== '1' || values.remaster_water === '0')) {
    return t('Select painted water to change this setting.');
  }
  if (field.key === 'remaster_grass' && values.remaster !== '1') {
    return t('Turn on graphics remaster to change the grass.');
  }
  if (field.key.startsWith('remaster_grass_') && (values.remaster !== '1' || values.remaster_grass === '0')) {
    return t('Select painted grass to change this setting.');
  }
  return '';
}

// Keys and defaults match Ceus runtime/settings.c and runtime/hle/bindings.c.
const pick = (key, label, initial, choices, detail) => ({ key, label, initial, choices, detail });
const flag = (key, label, initial = false, detail) => ({ key, label, initial: initial ? '1' : '0', detail });
const range = (key, label, initial, min, max, step, suffix, scale = 1) => ({
  key,
  label,
  initial: String(initial),
  min,
  max,
  step,
  suffix,
  scale,
});
const levels = [
  ['0', 'Off'],
  ['1', msg('Low')],
  ['2', msg('Medium')],
  ['3', 'High'],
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

export const sections = {
  Game: [
    pick('fullscreen', msg('Window mode'), '0', [
      ['0', 'Windowed'],
      ['1', 'Fullscreen'],
    ]),
    pick('aspect', 'Aspect ratio', 'unlocked', [
      ['original', msg('Original (16:9)')],
      ['unlocked', msg('Unlocked (ultrawide)')],
    ]),
    pick(
      'video_recommended',
      msg('Video settings'),
      'auto',
      [
        ['auto', msg('Recommended for this PC')],
        ['done', 'Custom'],
      ],
      msg('On the next launch, Ceus chooses resolution, frame rate and texture filtering for your hardware.'),
    ),
    pick('language', 'Game language', 'auto', languages),
    pick('launcher_language', msg('In-game menu language'), 'auto', [
      ['auto', 'Auto'],
      ['en', 'English'],
      ['pt', 'Português'],
    ]),
    pick('draw_distance', msg('Draw distance'), 'high', [
      ['standard', msg('Standard (1×)')],
      ['high', msg('High (2.5×)')],
      ['ultra', 'Ultra (4×)'],
    ]),
    range('fov', msg('Field of view'), 60, 45, 90, 5, '°'),
    range('volume', 'Volume', 3, 0, 800, 10, '%', 100),
    flag('reverb', msg('Room reverb'), true),
    flag('movie_audio', msg('Movie audio'), true),
  ],
  [msg('Video')]: [
    pick('resolution', 'Resolution', 'auto', [
      ['auto', 'Auto'],
      ['match', 'Match display'],
      ['dynamic', msg('Dynamic resolution')],
      '25%',
      '50%',
      '75%',
      '720p',
      '1x',
      '1.5x',
      '2x',
      '3x',
      '4x',
    ]),
    {
      ...pick(
        'frame_rate',
        msg('Frame rate'),
        '30',
        [
          ['30', '30'],
          ['60', '60'],
        ],
        msg('60 is smoother and needs a faster PC. Game speed stays the same.'),
      ),
      minVersion: FRAME_RATE_MIN_VERSION,
    },
    flag('show_fps', msg('Show FPS')),
    { ...flag('framegen', msg('Frame generation'), false, msg('Not available yet.')), locked: true },
    pick(
      'gpu_prepare_shaders',
      msg('Shader loading'),
      'auto',
      [
        ['auto', 'Auto'],
        ['off', msg('Quick Play')],
        ['on', msg('Preload all')],
      ],
      msg('Quick Play loads shaders as you play. Preload all prepares known shaders before startup to reduce stutter.'),
    ),
    pick('present_mode', 'VSync', 'mailbox', [
      ['mailbox', msg('Off (low latency)')],
      ['fifo', 'On'],
      ['immediate', msg('Off (unlimited)')],
    ]),
    pick('operation_mode', msg('Console mode'), 'auto', [
      ['auto', 'Auto'],
      ['docked', msg('Docked')],
      ['handheld', msg('Handheld')],
    ]),
    pick('dynamic_res', msg('Dynamic resolution'), 'off', [
      ['off', 'Off'],
      ['game', 'Game'],
    ]),
    pick('screen_filter', msg('Color filter'), 'hisui_vibrant', [
      ['off', 'Off'],
      ['hisui_vibrant', 'Hisui Vibrant'],
      ['hisui_cinematic', 'Hisui Cinematic'],
      ['gameboy', 'Game Boy'],
      ['gameboy_color', 'Game Boy Color'],
      ['grayscale', msg('Grayscale')],
    ]),
    flag('hdr', 'HDR'),
    range('hdr_peak_nits', msg('Peak brightness'), 600, 200, 10000, 50, ' nits'),
    range('hdr_paper_white_nits', msg('Paper white'), 200, 80, 500, 10, ' nits'),
  ],
  Graphics: [
    pick('upscaler', 'Upscaler', 'auto', [
      ['auto', 'Auto'],
      ['bilinear', msg('Bilinear')],
      ['fsr1', 'AMD FSR 1'],
      ['xess', 'Intel XeSS'],
    ]),
    pick(
      'xess_quality',
      msg('XeSS quality'),
      '3',
      ['Ultra performance', 'Performance', 'Balanced', 'Quality', msg('Ultra quality'), msg('Native AA')].map((v, i) => [
        String(i),
        v,
      ]),
    ),
    pick('antialias', msg('Anti-aliasing'), 'off', [
      ['off', 'Off'],
      ['smaa', 'SMAA'],
    ]),
    pick('temporal_aa', msg('Temporal anti-aliasing'), 'game', [
      ['game', 'Game'],
      ['fsr2', 'AMD FSR 2'],
      ['fsr3', 'AMD FSR 3.1'],
    ]),
    pick('sharpening', msg('Sharpening'), 'auto', [
      ['auto', 'Auto'],
      ['off', 'Off'],
      ['low', msg('Low')],
      ['medium', msg('Medium')],
      ['high', 'High'],
    ]),
    flag('aniso16', msg('Anisotropic filtering (16×)')),
    flag('tex_hd', msg('HD textures'), true),
    range('shadow_resolution', msg('Shadow resolution'), 1, 1, 4, 1, '×'),
    range('shadow_sharpness', msg('Shadow sharpness'), 1, 1, 4, 1, '×'),
    pick('ambient_occlusion', msg('Ambient occlusion'), '1', levels),
    range('ambient_occlusion_strength', msg('Ambient occlusion strength'), 100, 25, 100, 5, '%'),
    pick('indirect_light', msg('Indirect lighting'), '0', levels),
    range('indirect_light_strength', msg('Indirect light strength'), 100, 50, 300, 5, '%'),
    flag('water_reflections', msg('Water reflections')),
    {
      group: msg('Graphics remaster'),
      ...flag('remaster', msg('Enable remaster'), false, msg('This new feature may cause visual glitches.')),
      minVersion: REMASTER_MIN_VERSION,
    },
    {
      ...pick(
        'remaster_water',
        msg('Water'),
        '1',
        [
          ['0', msg('Original')],
          ['1', msg('Painted')],
        ],
        msg('Foam and rings around characters may need a restart.'),
      ),
      minVersion: REMASTER_MIN_VERSION,
    },
    {
      ...range('remaster_water_vibrance', msg('Water vibrance'), 70, 0, 200, 5, '%'),
      detail: msg('Changes the intensity of the water colors.'),
      minVersion: REMASTER_MIN_VERSION,
    },
    {
      ...pick(
        'remaster_grass',
        msg('Grass'),
        '1',
        [
          ['0', msg('Original')],
          ['1', msg('Painted')],
        ],
      ),
      minVersion: REMASTER_MIN_VERSION,
    },
    ...[
      {
        ...range('remaster_grass_wind', msg('Wind'), 0.3, 0, 2, 0.05, 'x'),
        detail: msg('Sets how much the grass bends in the wind.'),
      },
      {
        ...range('remaster_grass_gust', msg('Gust size'), 1750, 300, 2000, 50, ' cm'),
        detail: msg('Sets the width of each gust.'),
      },
      {
        ...range('remaster_grass_speed', msg('Gust speed'), 72, 0, 300, 2, ' cm/s'),
        detail: msg('Sets how fast gusts cross the grass.'),
      },
      {
        ...range('remaster_grass_distance', msg('Grass distance'), 32, 8, 36, 1, ' m'),
        detail: msg('Sets how far away blades disappear.'),
      },
      {
        ...range('remaster_grass_height', msg('Grass height'), 225, 50, 500, 5, '%'),
        detail: msg('Changes only the height of short grass.'),
      },
      {
        ...pick('remaster_grass_colour', msg('Grass colour'), 'meadow', [
          ['fresh', msg('Fresh')],
          ['meadow', msg('Meadow')],
          ['late_summer', msg('Late summer')],
          ['dry', msg('Dry')],
        ]),
        detail: msg('Selects a palette for grass and painted ground.'),
      },
      {
        ...range('remaster_grass_vibrance', msg('Grass vibrance'), 100, 0, 200, 5, '%'),
        detail: msg('Sets the colour intensity of grass and painted ground.'),
      },
      flag('remaster_grass_ground', msg('Painted ground'), true, msg('Matches the ground to the painted grass.')),
    ].map((field) => ({ ...field, minVersion: REMASTER_MIN_VERSION })),
  ],
  [msg('Compatibility')]: Object.entries({
    dynamic_vertex: msg('Dynamic vertex input'),
    overlap: msg('CPU and GPU overlap'),
    straight_shaders: msg('Straight shaders'),
    xfb_mirror: msg('Transform feedback mirror'),
    robust_access: msg('Robust access'),
    texture_prefetch: msg('Texture prefetch'),
    pages_outside: msg('Pages outside'),
  }).map(([key, label]) =>
    pick('gpu_' + key, label, 'auto', [
      ['auto', 'Auto'],
      ['on', 'On'],
      ['off', 'Off'],
    ]),
  ),
  Controls: [
    pick('prompts', 'Button icons', 'auto', [
      ['auto', 'Auto'],
      ['nintendo', 'Nintendo'],
      ['xbox', 'Xbox'],
      ['playstation', 'PlayStation'],
      ['keyboard', 'Keyboard'],
      ['steamdeck', 'Steam Deck'],
    ]),
    pick('menu_confirm', msg('Menu confirm button'), 'controller', [
      ['controller', 'Controller'],
      ['game', 'Game'],
    ]),
    flag('battle_abxy_position', msg('Battle moves by position')),
    flag('xbox_attack_layout', msg('Xbox attack layout')),
    flag('rumble', msg('Rumble'), true),
    range('rumble_strength', msg('Rumble strength'), 100, 25, 100, 25, '%'),
    flag('controller_light', msg('Controller light'), true),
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
      ['hold', msg('Hold')],
      ['captured', msg('Captured')],
    ]),
    range('mouse_sens', msg('Camera speed'), 1, 10, 500, 5, '%', 100),
    ...['left', 'right', 'middle', 'x1', 'x2'].map((name, i) =>
      pick(
        'bind_mouse_' + name,
        [msg('Left click'), msg('Right click'), msg('Middle click'), msg('Back button'), msg('Forward button')][i],
        ['zr', 'zl'][i] ?? 'none',
        mouseChoices,
      ),
    ),
  ],
  Controller: pad.map((name, i) => pick('bind_pad_' + slots[i], labels[i], name, padChoices)),
  Keyboard: keys.map((name, i) => pick('bind_key_' + slots[i], labels[i], name, keyChoices)),
  Files: [],
};

export function valueOf(field, values) {
  if (field.locked) return field.initial;
  if (field.key === 'remaster_grass_colour' && !field.choices.some(([key]) => key === values[field.key])) {
    return field.initial;
  }
  if (field.key.startsWith('remaster_') && field.scale) {
    const n = Number(values[field.key] ?? field.initial);
    if (!Number.isFinite(n) || values[field.key] === '') return field.initial;
    const stepped = Math.round((n - field.min) / field.step) * field.step + field.min;
    return String(Number(Math.min(field.max, Math.max(field.min, stepped)).toFixed(2)));
  }
  if (field.key === 'frame_rate') {
    return values.frame_rate === '60' ? '60' : '30';
  }
  if (field.key === 'gpu_prepare_shaders') {
    const mode = values[field.key];
    if (mode === '1' || mode === 'on') return 'on';
    if (mode === '0' || mode === 'off') return 'off';
    return 'auto';
  }
  if (field.key === 'video_recommended') {
    return values.video_recommended === 'auto' || !Object.keys(values).length ? 'auto' : 'done';
  }
  return values[field.key] ?? field.initial;
}

export function editsFor(field, value, values) {
  if (field.locked) return {};
  const edits = { [field.key]: value };
  if (!Object.keys(values).length) edits.video_recommended ??= 'auto';
  if (['resolution', 'aniso16'].includes(field.key)) edits.video_recommended = 'done';
  if (field.key === 'aspect') edits.aspect_asked = '1';
  if (field.key === 'fullscreen') edits.screen_mode_set = '1';
  if (field.key === 'volume') edits.volume_v2 = '1';
  if (field.key === 'present_mode') edits.vsync = String(['mailbox', 'fifo', 'immediate'].indexOf(value));
  // The in-game binding editor swaps the displaced button or key.
  const group = field.key.startsWith('bind_pad_')
    ? sections.Controller
    : field.key.startsWith('bind_key_')
      ? sections.Keyboard
      : [];
  const other = group.find((f) => f.key !== field.key && value !== 'none' && valueOf(f, values) === value);
  if (other) edits[other.key] = valueOf(field, values);
  return edits;
}
