// Game artwork loader and no-art finished fallback for cards and headers.
// Fetches SteamGridDB heroes through api.griddbHero in Tauri and caches them per URL.
// In offline or browser-mock mode, renders a finished colour + motif + logo fallback with zero network errors.
import { convertFileSrc } from '@tauri-apps/api/core';
import { api } from '../api.js';
import { esc } from '../ui/index.js';

const SHAPES = [
  '<circle cx="100" cy="120" r="74"/>',
  '<path d="M0 60h200v26H0zM0 112h200v26H0zM0 164h200v26H0z"/>',
  '<path d="M0 200L100 40l100 160z"/>',
  '<path d="M100 40a80 80 0 010 160z M100 120a40 40 0 01-80 0z"/>',
  '<path d="M20 40h76v76H20zM104 124h76v76h-76z"/>',
  '<path d="M0 200a100 100 0 01200 0h-40a60 60 0 00-120 0z"/>',
];

const cache = new Map();     // heroUrl -> resolved local protocol src (or '')
const inflight = new Map();  // heroUrl -> Promise
const listeners = new Set();

const isTauri = () => typeof window !== 'undefined' && !!window.__TAURI_INTERNALS__;

function griddbUrl(file) {
  try {
    return convertFileSrc(file, 'griddb-data');
  } catch {
    return '';
  }
}

/** Subscribes to art-loaded updates so mounted cards/headers can upgrade in place. */
export function onArtLoaded(fn) {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

/** Returns the cached local URL for `game`, or triggers a background fetch in Tauri and returns ''. */
export function resolvedHeroSrc(game) {
  const url = game?.art?.heroUrl;
  if (!url || !isTauri()) return '';
  if (cache.has(url)) return cache.get(url);
  if (!inflight.has(url)) {
    const p = api.griddbHero({ url })
      .then((file) => {
        const src = file ? griddbUrl(file) : '';
        cache.set(url, src);
        if (src) for (const fn of [...listeners]) fn(game.id, src);
      })
      .catch(() => {
        cache.set(url, '');
      })
      .finally(() => inflight.delete(url));
    inflight.set(url, p);
  }
  return '';
}

const motifShape = (game) => SHAPES[(game?.art?.motif ?? 0) % SHAPES.length];

/** Renders a card/grid cover box (.cv) with hero art crop if available, or a finished colour + logo fallback. */
export function renderCover(game, { off = false } = {}) {
  const src = resolvedHeroSrc(game);
  const pos = game.art?.cardPosition || '50% 50%';
  const motif = `<svg class="cv-motif" viewBox="0 0 200 200" preserveAspectRatio="xMidYMid slice" fill="${esc(game.colourSoft || '#ffffff')}" aria-hidden="true">${motifShape(game)}</svg>`;
  const logo = game.logo ? `<img class="cv-logo" src="${esc(game.logo)}" alt="" />` : '';
  const img = src ? `<img class="cv-art" src="${esc(src)}" style="object-position:${esc(pos)}" alt="" onerror="this.parentElement.classList.remove('has-art');this.remove();" />` : '';
  return `<div class="cv${off ? ' off' : ''}${src ? ' has-art' : ''}" style="--c:${esc(game.colour)};--c-soft:${esc(game.colourSoft || '#ffffff')}">${motif}${logo}${img}</div>`;
}

/** Renders the game header background (.stage-art) with hero art if available, or a finished colour + motif + logo fallback. */
export function renderStageArt(game, { off = false } = {}) {
  const src = resolvedHeroSrc(game);
  const pos = game.art?.heroPosition || '50% 35%';
  const shape = motifShape(game);
  const motif = `<svg class="stage-motif" viewBox="0 0 600 200" preserveAspectRatio="xMidYMid slice" fill="${esc(game.colourSoft || '#ffffff')}" aria-hidden="true"><g transform="translate(0)">${shape}</g><g transform="translate(200)">${shape}</g><g transform="translate(400)">${shape}</g></svg>`;
  const logo = game.logo ? `<img class="stage-logo" src="${esc(game.logo)}" alt="" />` : '';
  const fallback = `<div class="stage-fallback">${motif}${logo}</div>`;
  const img = src ? `<img class="stage-hero" src="${esc(src)}" style="object-position:${esc(pos)}" alt="" onerror="this.remove();" />` : '';
  return `<div class="stage-art${off ? ' off' : ''}" style="--c:${esc(game.colour)};--c-soft:${esc(game.colourSoft || '#ffffff')}">${fallback}${img}</div>`;
}
