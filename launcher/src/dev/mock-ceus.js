// Dev-only scenarios: ?game=ceus&ceus=new|setup|ready|update|rebuild|offline|unsupported
import { emit } from '@tauri-apps/api/event';

const scenario = new URLSearchParams(location.search).get('ceus') || 'new';
const latest = { tag: 'v0.29.0', name: 'Ceus 0.29.0', date: '2026-12-26T12:00:00Z',
  url: 'https://github.com/Dittobyte/Ceus/releases', size: 140000000, asset: 'Ceus-0.29.0-win64.zip' };
const status = {
  supported: scenario !== 'unsupported',
  latest: scenario === 'offline' ? null : latest,
  releases: scenario === 'offline' ? [] : [{ ...latest, body: '- Setup and play from Dittobyte.' }],
  release_error: scenario === 'offline' ? 'offline' : null,
  installed: ['new', 'offline', 'unsupported'].includes(scenario) ? null : { tag: scenario === 'update' ? 'v0.28.0' : latest.tag },
  update: scenario === 'update', ready: ['ready', 'update'].includes(scenario), rebuild: scenario === 'rebuild',
  dump: ['ready', 'update'].includes(scenario) ? 'C:/Games/Dump' : '',
  job: null, prepare: null, running: false, error: null, party: [],
};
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
    case 'ceus_mods': return [];
    case 'ceus_remove_game_files': Object.assign(status, { ready: false, rebuild: false, dump: '' }); break;
    case 'ceus_setup_log': return args.open ? '' : status.prepare ? 'Ceus setup started.\nPreparing ' + status.prepare.pct + '%' : 'Ceus setup ended.';
    case 'ceus_export_logs': return 'C:/Reports/Ceus';
  }
  return null;
}
