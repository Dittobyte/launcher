// Ceus game description for the Marquee shell.
import markUrl from '../art/ceus-mark.png';
import logoUrl from '../art/ceus-logo.png';
import * as mods from '../pages/ceus-mods.js';
import * as saves from '../pages/ceus-saves.js';
import * as about from '../pages/ceus-about.js';
import { t } from '../i18n.js';
import { LOOKS } from '../games.js';
import { ceusStore } from '../ceus-store.js';
import { busy, ceusTask, downloading, heroAction, playable, preparing, updateAction } from '../ceus-model.js';
import { sizeLine, versionOf } from '../release-model.js';
import * as overview from '../pages/ceus-overview.js';
import * as notes from '../pages/ceus-notes.js';
import * as settings from '../pages/ceus-settings.js';

function runCeus(run, ctx) {
  switch (run) {
    case 'play': return ceusStore.play();
    case 'prepare': return ceusStore.prepare();
    case 'dump': return ctx?.openGame ? ctx.openGame('ceus', { tab: 'overview' }) : ceusStore.chooseDump();
    case 'download': return ceusStore.download();
    case 'check': return ceusStore.refresh({ check: true });
    case 'retry': return ceusStore.refresh({ refresh: true });
  }
}

const HERO = LOOKS.ceus.arts[0];

export const ceus = {
  id: 'ceus',
  name: 'Ceus Legends',
  product: 'ceus',
  icon: markUrl,
  logo: logoUrl,
  colour: '#125947',
  colourSoft: '#d4f5e2',
  art: {
    hero: HERO?.url ?? null,
    heroArtist: HERO?.artist ?? '',
    heroPosition: HERO.position,
    heroBelowBar: true,
    card: LOOKS.ceus.card.url,
    cardArtist: LOOKS.ceus.card.artist,
    cardPosition: '64% 35%',
    griddbGame: LOOKS.ceus.griddbGame,
    curated: { bg: LOOKS.ceus.arts },
    logoScale: 1.15,
    motif: 2,
  },
  kind: t('Open-world adventure'),
  modes: null,

  installed(s) {
    return !!(s.ceus?.installed || playable(s.ceus));
  },

  hasUpdate(s) {
    return !!(s.ceus?.installed && !busy(s.ceus) && s.ceus.update);
  },

  running(s) {
    return !!s.ceus?.running;
  },

  hasCrash(s) {
    return !!s.ceusCrash;
  },

  task(s) {
    const tk = ceusTask(s.ceus);
    return tk ? { ...tk, tab: 'overview' } : null;
  },

  meta(s) {
    const c = s.ceus;
    if (!c) return [this.kind];
    if (!c.supported) return [this.kind, t('Not available')];
    const parts = [];
    const ver = (c.installed?.tag ? versionOf(c.installed.tag) : '') || (c.latest?.tag ? versionOf(c.latest.tag) : '');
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
      { id: 'mods', label: t('Mods') },
      { id: 'saves', label: t('Saves') },
      { id: 'about', label: t('About') },
      { id: 'settings', label: t('Settings') },
    ];
  },

  status(s) {
    const c = s.ceus;
    if (!c) return { text: t('Loading'), tone: 'normal' };
    if (!c.supported) return { text: t('Not available'), tone: 'normal' };
    const tk = ceusTask(c);
    if (tk) {
      const pct = tk.pct == null ? '' : ` ${tk.pct}%`;
      return { text: `${tk.label}${pct}`, tone: 'busy' };
    }
    if (c.running) return { text: t('Running'), tone: 'running' };
    if (this.hasCrash(s)) return { text: t('Stopped unexpectedly'), tone: 'error' };
    if (s.ceusPlayError) return { text: t('Could not start the game'), tone: 'error' };
    if (this.hasUpdate(s)) {
      const ver = c.latest?.tag ? versionOf(c.latest.tag) : '';
      return { text: ver ? `${t('Update')} ${ver}` : t('Update'), tone: 'update' };
    }
    if (playable(c)) return { text: t('Ready to play'), tone: 'normal' };
    if (c.installed && !c.dump && !c.rebuild) return { text: t('Choose game files'), tone: 'normal' };
    if (c.error) return { text: t('Not ready'), tone: 'error' };
    if (c.installed) return { text: t('Set up'), tone: 'normal' };
    if (c.release_error === 'not_public') return { text: t('Coming soon'), tone: 'normal' };
    if (c.release_error) return { text: t('Offline'), tone: 'error' };
    if (!c.latest) return { text: t('Not available yet'), tone: 'normal' };
    return { text: t('Not set up yet'), tone: 'new' };
  },

  primary(s) {
    const c = s.ceus;
    if (preparing(c)) {
      const pct = c.prepare.pct == null ? null : Math.max(0, Math.min(100, Math.round(c.prepare.pct)));
      return {
        label: pct == null ? t('Setting up') : t('Setting up {pct}%', { pct }),
        icon: 'loader-circle',
        disabled: false,
        busy: true,
        hideOnOverview: true,
        play: false,
        action: (ctx) => ctx?.openGame?.('ceus', { tab: 'overview' }),
      };
    }
    if (downloading(c)) {
      return {
        label: t('Cancel'),
        icon: 'x',
        disabled: false,
        busy: false,
        play: false,
        action: () => ceusStore.cancel(),
      };
    }
    const a = heroAction(c);
    return {
      label: a.label,
      icon: a.icon,
      disabled: a.disabled || !!s.ceusStarting,
      busy: a.busy || !!s.ceusStarting,
      reason: a.hint || (a.disabled ? a.label : ''),
      hideOnOverview: a.run === 'dump',
      play: a.run === 'play',
      install: a.run === 'download' || a.run === 'prepare',
      action: (ctx) => runCeus(a.run, ctx),
    };
  },

  secondary(s) {
    const u = updateAction(s.ceus);
    if (!u) return null;
    const ver = s.ceus?.latest?.tag ? versionOf(s.ceus.latest.tag) : '';
    return {
      label: ver ? `${u.label} · ${ver}` : u.label,
      icon: u.icon,
      kind: 'update',
      disabled: !!s.ceusStarting,
      reason: s.ceusStarting ? t('One moment') : '',
      action: (ctx) => runCeus(u.run, ctx),
    };
  },

  notices() {
    return [];
  },

  checkUpdates() {
    return ceusStore.refresh({ refresh: true });
  },

  findEntries(s) {
    return this.tabs(s).map(({ id, label }) => ({
      id: 'ceus:page:' + id, kind: 'page', gameId: 'ceus',
      title: 'Ceus Legends · ' + label, enTitle: 'Ceus Legends ' + id, subtitle: 'Ceus Legends',
      icon: 'gamepad-2', harmless: false, run: (ctx) => ctx.openGame('ceus', { tab: id }),
    }));
  },

  overview,
  pages: {
    mods: { title: t('Mods'), mod: mods },
    saves: { title: t('Saves'), mod: saves },
    settings: { title: t('Settings'), mod: settings },
    about: { title: t('About'), mod: about },
    notes: { title: t('Releases'), parentTab: 'overview', mod: notes },
  },
};
