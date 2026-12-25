// Crest game description for the Marquee shell.
import markUrl from '../art/crest-mark.png';
import logoUrl from '../art/crest-logo.png';
import { t } from '../i18n.js';
import { LOOKS } from '../games.js';
import { crestStore } from '../crest-store.js';
import { busy, crestTask, heroAction, playable, updateAction } from '../crest-model.js';
import { sizeLine, versionOf } from '../release-model.js';
import * as overview from '../pages/crest-overview.js';
import * as settings from '../pages/crest-settings-page.js';

function runCrest(run) {
  switch (run) {
    case 'play': return crestStore.play();
    case 'prepare': return crestStore.prepare();
    case 'dump': return crestStore.chooseDump('folder');
    case 'download': return crestStore.download();
    case 'check': return crestStore.refresh({ check: true });
    case 'retry': return crestStore.refresh({ refresh: true });
  }
}

export const crest = {
  id: 'crest',
  name: 'Crest',
  product: 'crest',
  icon: markUrl,
  logo: logoUrl,
  colour: '#5a3f94',
  colourSoft: '#f1e2ff',
  art: {
    hero: LOOKS.crest.arts[0]?.url ?? null,
    heroPosition: '50% 22%',
    cardPosition: '33% 50%',
    griddbGame: LOOKS.crest.griddbGame,
    curated: { bg: LOOKS.crest.arts },
    motif: 2,
  },
  kind: t('Tactical role-playing'),
  modes: null,

  installed(s) {
    return !!(s.crest?.installed || playable(s.crest));
  },

  hasUpdate(s) {
    return !!(s.crest?.installed && !busy(s.crest) && s.crest.update);
  },

  running(s) {
    return !!s.crest?.running;
  },

  task(s) {
    const tk = crestTask(s.crest);
    return tk ? { ...tk, tab: 'overview' } : null;
  },

  meta(s) {
    const c = s.crest;
    if (!c) return [this.kind];
    const parts = [];
    const ver = c.host?.version || (c.installed?.tag ? versionOf(c.installed.tag) : '') || (c.latest?.tag ? versionOf(c.latest.tag) : '');
    if (ver) parts.push(ver);
    if (!this.installed(s)) {
      parts.unshift(this.kind);
      if (c.latest?.size) parts.push(sizeLine(c.latest.size));
    }
    return parts;
  },

  tabs(s) {
    if (!this.installed(s)) return [{ id: 'overview', label: t('Overview') }];
    return [
      { id: 'overview', label: t('Overview') },
      { id: 'settings', label: t('Settings') },
    ];
  },

  status(s) {
    const c = s.crest;
    if (!c) return { text: t('Loading'), tone: 'normal' };
    const tk = crestTask(c);
    if (tk) {
      const pct = tk.pct == null ? '' : ` ${tk.pct}%`;
      return { text: `${tk.label}${pct}`, tone: 'busy' };
    }
    if (c.running) return { text: t('Running'), tone: 'running' };
    if (this.hasUpdate(s)) {
      const ver = c.latest?.tag ? versionOf(c.latest.tag) : '';
      return { text: ver ? `${t('Update')} ${ver}` : t('Update'), tone: 'update' };
    }
    if (playable(c)) return { text: t('Ready to play'), tone: 'normal' };
    if (c.installed) return { text: t('Set up'), tone: 'normal' };
    if (c.release_error === 'not_public') return { text: t('Coming soon'), tone: 'normal' };
    return { text: t('Not set up yet'), tone: 'new' };
  },

  primary(s) {
    const c = s.crest;
    if (busy(c)) {
      return {
        label: t('Cancel'),
        icon: 'x',
        disabled: false,
        busy: false,
        play: false,
        action: () => crestStore.cancel(),
      };
    }
    const a = heroAction(c);
    return {
      label: a.label,
      icon: a.icon,
      disabled: a.disabled || !!s.crestStarting,
      busy: a.busy || !!s.crestStarting,
      reason: a.hint || (a.disabled ? a.label : ''),
      play: a.run === 'play',
      action: () => runCrest(a.run),
    };
  },

  secondary(s) {
    const u = updateAction(s.crest);
    if (!u) return null;
    const ver = s.crest?.latest?.tag ? versionOf(s.crest.latest.tag) : '';
    return {
      label: ver ? `${u.label} · ${ver}` : u.label,
      icon: u.icon,
      kind: 'update',
      disabled: !!s.crestStarting,
      reason: s.crestStarting ? t('One moment') : '',
      action: () => runCrest(u.run),
    };
  },

  notices() {
    return [];
  },

  overview,
  pages: {
    settings: { title: t('Settings'), mod: settings },
  },
};
