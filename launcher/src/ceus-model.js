import { t } from './i18n.js';
import { sizeLine } from './release-model.js';

const pctOf = (p) => (p?.pct == null ? null : Math.max(0, Math.min(100, Math.round(p.pct))));

/** A download or unpack is under way. */
export const downloading = (c) => !!c?.job && ['download', 'unpack'].includes(c.job.state);
/** Set up is under way. */
export const preparing = (c) => c?.prepare?.state === 'running';
/** Either of Ceus's jobs runs (one at a time). */
export const busy = (c) => downloading(c) || preparing(c);

/** Set up says the game is ready: Play starts it. */
export const playable = (c) => !!(c?.installed && c.ready && !c.rebuild);

/** What the button beside Play offers: the newer release, or null. Play is never taken away by an update on offer. */
export function updateAction(c) {
  if (!playable(c) || busy(c) || c.running || !c.update || !c.latest) return null;
  return { run: 'download', label: t('Update'), icon: 'download' };
}

const button = (label, icon, run, hint = '', extra = {}) => ({ label, icon, run, disabled: run === null, busy: false, hint, ...extra });
const working = (label) => ({ label, icon: 'loader-circle', run: null, disabled: true, busy: true, hint: '' });

export function heroAction(c) {
  if (!c) return working(t('Loading'));
  if (!c.supported) return button(t('Not available'), 'circle-x', null, 'Windows · Linux');
  if (downloading(c)) {
    const pct = pctOf(c.job);
    const what = c.job.state === 'unpack' ? t('Unpacking') : t('Downloading');
    return working(pct == null ? what : `${what} ${pct}%`);
  }
  if (preparing(c)) {
    const pct = pctOf(c.prepare);
    return { ...working(pct == null ? t('Setting up') : `${t('Setting up')} ${pct}%`), hint: c.prepare.message ?? '' };
  }
  if (c.running) return working(t('Running'));
  if (!c.installed) {
    if (c.latest) return button(t('Install'), 'download', 'download', sizeLine(c.latest.size));
    if (c.release_error === 'not_public') return button(t('Coming soon'), 'clock', null, t('Coming soon'));
    if (c.release_error) return button(t('Try again'), 'refresh-cw', 'retry', t('Could not reach GitHub'));
    return button(t('Not available yet'), 'clock', null, t('Not available yet'));
  }
  if (playable(c)) return button(t('Play'), 'play', 'play');
  if (c.update && c.latest) return button(t('Update'), 'download', 'download', sizeLine(c.latest.size));
  if (c.error) return button(t('Try again'), 'refresh-cw', 'check', c.error);
  if (!c.dump && !c.rebuild) return button(t('Choose game files'), 'folder-open', 'dump');
  return button(t('Set up'), 'wrench', 'prepare');
}

export function ceusTask(c) {
  if (!busy(c)) return null;
  const job = preparing(c) ? c.prepare : c.job;
  const label = preparing(c) ? t('Setting up') : job.state === 'unpack' ? t('Unpacking') : t('Downloading');
  return { kind: 'ceus', label: `${label} Ceus Legends`, pct: pctOf(job) };
}
