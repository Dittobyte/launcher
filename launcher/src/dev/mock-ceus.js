// Dev-only scenarios: ?game=ceus&ceus=new|setup|ready|update|rebuild|offline|unsupported|old
// Mods preset: &ceusmods=empty|mixed|held (default: empty)
import { emit } from '@tauri-apps/api/event';

const qs = new URLSearchParams(location.search);
const scenario = qs.get('ceus') || 'new';
const modsPreset = qs.get('ceusmods') || 'empty';
const isOld = scenario === 'old';
const latest = {
  tag: 'v0.30.0',
  name: 'Ceus 0.30.0',
  date: '2026-12-31T12:00:00Z',
  url: 'https://github.com/Dittobyte/Ceus/releases',
  size: 140000000,
  asset: 'Ceus-0.30.0-win64.zip',
};
const status = {
  supported: scenario !== 'unsupported',
  latest: scenario === 'offline' ? null : latest,
  releases: scenario === 'offline' ? [] : [{ ...latest, body: '- Ceus Mod Loader support and setup from Dittobyte.' }],
  release_error: scenario === 'offline' ? 'offline' : null,
  installed: ['new', 'offline', 'unsupported'].includes(scenario)
    ? null
    : { tag: ['update', 'old'].includes(scenario) ? 'v0.28.0' : latest.tag },
  update: ['update', 'old'].includes(scenario),
  ready: ['ready', 'update', 'old'].includes(scenario),
  rebuild: scenario === 'rebuild',
  dump: ['ready', 'update', 'old'].includes(scenario) ? 'C:/Games/Dump' : '',
  job: null,
  prepare: null,
  running: false,
  error: null,
  party: [],
};

const MIXED_MODS = [
  {
    id: 'lucky_charm',
    source: 'lucky-charm.pkmod',
    name: 'Lucky Charm',
    version: '1.2.0',
    authors: 'Ceus Contributors',
    description: 'Increases rare encounter rolls with a changes file.',
    kind: 'archive',
    files: 4,
    enabled: true,
    has_code: false,
    code_held: false,
    error: null,
    duplicate: false,
  },
  {
    id: 'quiet_menus',
    source: 'quiet-menus',
    name: 'Quiet Menus',
    version: '1.0.0',
    authors: 'Ceus Contributors',
    description: 'Mutes menu cursor and button sounds.',
    kind: 'folder',
    files: 6,
    enabled: true,
    has_code: true,
    code_held: true,
    error: null,
    duplicate: false,
  },
  {
    id: 'fs-hd-textures',
    source: 'HD Textures',
    name: 'HD Textures',
    version: '',
    authors: '',
    description: '',
    kind: 'romfs',
    files: 48,
    enabled: false,
    has_code: false,
    code_held: false,
    error: null,
    duplicate: false,
  },
];

let mockMods = modsPreset === 'mixed'
  ? structuredClone(MIXED_MODS)
  : modsPreset === 'held'
    ? [structuredClone(MIXED_MODS[1])]
    : [];

const settings = { values: {}, fonts: [] };
let generation = 0;

async function job(prepare) {
  const token = ++generation;
  const field = prepare ? 'prepare' : 'job';
  const event = prepare ? 'ceus-prepare' : 'ceus-progress';
  for (let pct = 0; pct <= 100; pct += 10) {
    if (token !== generation) return;
    status[field] = { state: prepare ? 'running' : 'download', pct };
    await emit(event, { ...status[field] });
    await new Promise((resolve) => setTimeout(resolve, 180));
  }
  if (token !== generation) return;
  if (prepare) Object.assign(status, { ready: true, rebuild: false, pending: false });
  else Object.assign(status, { installed: { tag: latest.tag }, update: false });
  status[field] = null;
  await emit(event, { state: 'done', pct: 100 });
}

function handleMods(action, name) {
  if (isOld) {
    if (action === 'list') return { loader_supported: false, mods: [] };
    throw 'Mods need a newer version of Ceus. Update Ceus first.';
  }
  if (action === 'enableAll' || action === 'disableAll') {
    for (const m of mockMods) m.enabled = action === 'enableAll';
  } else if (action !== 'list' && action !== 'open') {
    const i = mockMods.findIndex((m) => m.source === name || m.id === name);
    if (i >= 0) {
      if (action === 'up' && i > 0) [mockMods[i - 1], mockMods[i]] = [mockMods[i], mockMods[i - 1]];
      else if (action === 'down' && i + 1 < mockMods.length) [mockMods[i + 1], mockMods[i]] = [mockMods[i], mockMods[i + 1]];
      else if (action === 'enable' || action === 'disable') mockMods[i].enabled = action === 'enable';
      else if (action === 'delete') mockMods.splice(i, 1);
    }
  }
  return { loader_supported: true, mods: structuredClone(mockMods) };
}

export function ceusMock(cmd, args = {}) {
  switch (cmd) {
    case 'ceus_status': return structuredClone(status);
    case 'ceus_download': void job(false); break;
    case 'ceus_prepare': void job(true); break;
    case 'ceus_cancel': {
      ++generation;
      const event = status.prepare ? 'ceus-prepare' : 'ceus-progress';
      status.job = status.prepare = null;
      return emit(event, { state: 'cancelled' });
    }
    case 'ceus_set_dump': Object.assign(status, { dump: args.path, pending: !!args.path, ready: false }); break;
    case 'ceus_play':
      status.running = true;
      setTimeout(() => { status.running = false; emit('ceus-game', { state: 'exited', code: 0 }); }, 3500);
      return emit('ceus-game', { state: 'running' });
    case 'ceus_write_settings': Object.assign(settings.values, args.edits); return structuredClone(settings);
    case 'ceus_fonts': settings.fonts = args.folder ? ['example.bfttf'] : []; return structuredClone(settings);
    case 'ceus_settings': return structuredClone(settings);
    case 'ceus_saves': return { active: null, backups: [], message: '' };
    case 'ceus_mods': return handleMods(args.action || 'list', args.name || '');
    case 'ceus_remove_game_files': Object.assign(status, { ready: false, rebuild: false, dump: '' }); break;
    case 'ceus_setup_log': return args.open ? '' : status.prepare ? 'Ceus setup started.\nPreparing ' + status.prepare.pct + '%' : 'Ceus setup ended.';
    case 'ceus_export_logs': return 'C:/Reports/Ceus';
  }
  return null;
}
