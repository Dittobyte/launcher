// Games library view: tall growing cards up to 5 games, poster grid with filters and search from 6.
// Patches statuses and buttons in place on state updates so focus, hover and typed search text never reset.
import { t } from '../i18n.js';
import { getGames, orderedGames } from '../games/index.js';
import { button, esc, icon, iconButton, textField } from '../ui/index.js';
import { renderCover } from './art.js';

const FILTERS = [
  { id: 'all', label: () => t('All games'), match: () => true },
  { id: 'installed', label: () => t('Installed'), match: (g, s) => g.installed(s) },
  { id: 'updates', label: () => t('Updates'), match: (g, s) => g.hasUpdate(s) },
  { id: 'new', label: () => t('Not installed'), match: (g, s) => !g.installed(s) },
];

export function mountLibrary(host, router, makeCtx) {
  let activeFilter = 'all';
  let query = '';
  let mode = null;      // 'cards' | 'grid'
  let cardOrderKey = '';
  let gridItemsKey = '';

  function patchActionButton(btn, p, isSoft) {
    const html = `${icon(p.icon, p.busy ? 'spin' : '')}<span>${esc(p.label)}</span>`;
    if (btn.dataset.html !== html) {
      btn.innerHTML = html;
      btn.dataset.html = html;
    }
    btn.classList.toggle('soft', isSoft);
    btn.disabled = !!p.disabled;
    if (p.busy) btn.setAttribute('aria-busy', 'true');
    else btn.removeAttribute('aria-busy');
    if (p.disabled && p.reason) {
      btn.title = p.reason;
      btn.setAttribute('aria-description', p.reason);
    } else {
      btn.removeAttribute('title');
      btn.removeAttribute('aria-description');
    }
  }

  function renderCards(state) {
    const games = orderedGames(state, router.lastGameId);
    const key = games.map((g) => g.id).join(',');
    if (mode !== 'cards' || key !== cardOrderKey) {
      mode = 'cards';
      cardOrderKey = key;
      host.innerHTML = `<div class="cards" id="lib-cards">${games.map((g, i) => {
        const st = g.status(state);
        const p = g.primary(state, router.modeOf(g.id));
        const soft = i > 0;
        return `<article class="card" data-card="${esc(g.id)}" style="--c:${esc(g.colour)}">
          <button type="button" class="card-open" data-open-game="${esc(g.id)}" data-focus-key="lib-open:${esc(g.id)}" aria-label="${esc(t('Open {name}', { name: g.name }))}">
            <div class="cbox" style="view-transition-name:v-${esc(g.id)}">${renderCover(g, { off: !g.installed(state) && !g.task(state) })}</div>
          </button>
          <div class="card-ft">
            <span class="cd">${esc(g.name)}</span>
            <span class="card-status num${st.tone === 'update' || st.tone === 'busy' ? ' up' : ''}" data-card-status>${esc(st.text)}</span>
            ${button(p.label, {
              variant: soft ? 'primary soft' : 'primary',
              icon: p.icon,
              busy: p.busy,
              disabled: p.disabled,
              reason: p.reason,
              attrs: { 'data-card-play': g.id, 'data-focus-key': `lib-play:${g.id}` },
            })}
          </div>
        </article>`;
      }).join('')}</div>`;
      return;
    }

    // Patch statuses and buttons in place so hover growth and keyboard focus stay intact.
    for (let i = 0; i < games.length; i++) {
      const g = games[i];
      const card = host.querySelector(`[data-card="${CSS.escape(g.id)}"]`);
      if (!card) continue;
      const st = g.status(state);
      const stEl = card.querySelector('[data-card-status]');
      if (stEl) {
        stEl.textContent = st.text;
        stEl.classList.toggle('up', st.tone === 'update' || st.tone === 'busy');
      }
      const p = g.primary(state, router.modeOf(g.id));
      const playBtn = card.querySelector('[data-card-play]');
      if (playBtn) patchActionButton(playBtn, p, i > 0);
      const cv = card.querySelector('.cv');
      if (cv) cv.classList.toggle('off', !g.installed(state) && !g.task(state));
    }
  }

  function renderGridItems(state) {
    const all = orderedGames(state, router.lastGameId);
    const filter = FILTERS.find((f) => f.id === activeFilter) || FILTERS[0];
    const q = query.trim().toLowerCase();
    const filtered = all.filter((g) => filter.match(g, state) && (!q || g.name.toLowerCase().includes(q)));

    // Update filter counts and pressed states in place
    for (const f of FILTERS) {
      const btn = host.querySelector(`[data-lib-filter="${f.id}"]`);
      if (!btn) continue;
      btn.setAttribute('aria-pressed', activeFilter === f.id ? 'true' : 'false');
      const countEl = btn.querySelector('.n');
      if (countEl) countEl.textContent = String(all.filter((g) => f.match(g, state)).length);
    }

    const wrap = host.querySelector('#lib-wrap');
    if (!wrap) return;
    const key = filtered.map((g) => g.id).join(',');
    if (key !== gridItemsKey) {
      gridItemsKey = key;
      if (!filtered.length) {
        wrap.innerHTML = `<div class="lib-none"><span>${esc(t('No game matches.'))}</span>${button(t('Show all games'), { attrs: { 'data-lib-clear': '' } })}</div>`;
        return;
      }
      wrap.innerHTML = `<div class="lib-grid">${filtered.map((g) => {
        const st = g.status(state);
        const p = g.primary(state, router.modeOf(g.id));
        return `<article class="lib-item" data-item="${esc(g.id)}">
          <button type="button" class="lib-item-open" data-open-game="${esc(g.id)}" data-focus-key="lib-open:${esc(g.id)}" aria-label="${esc(t('Open {name}', { name: g.name }))}">
            <div class="cbox" style="view-transition-name:v-${esc(g.id)}">${renderCover(g, { off: !g.installed(state) && !g.task(state) })}</div>
          </button>
          <b class="lib-item-name cut" title="${esc(g.name)}">${esc(g.name)}</b>
          <small class="lib-item-status num cut${st.tone === 'update' || st.tone === 'busy' ? ' up' : ''}" data-item-status title="${esc(st.text)}">${esc(st.text)}</small>
          ${iconButton(p.icon, `${p.label} ${g.name}`, {
            round: true,
            disabled: p.disabled,
            reason: p.reason,
            attrs: { 'data-card-play': g.id, 'data-focus-key': `lib-play:${g.id}` },
          })}
        </article>`;
      }).join('')}</div>`;
      return;
    }

    for (const g of filtered) {
      const item = wrap.querySelector(`[data-item="${CSS.escape(g.id)}"]`);
      if (!item) continue;
      const st = g.status(state);
      const stEl = item.querySelector('[data-item-status]');
      if (stEl) {
        stEl.textContent = st.text;
        stEl.title = st.text;
        stEl.classList.toggle('up', st.tone === 'update' || st.tone === 'busy');
      }
      const p = g.primary(state, router.modeOf(g.id));
      const playBtn = item.querySelector('[data-card-play]');
      if (playBtn) {
        playBtn.disabled = !!p.disabled;
        playBtn.setAttribute('aria-label', `${p.label} ${g.name}`);
        playBtn.title = p.disabled && p.reason ? p.reason : p.label;
      }
    }
  }

  function renderGrid(state) {
    if (mode !== 'grid') {
      mode = 'grid';
      gridItemsKey = '__init__';
      const filterButtons = FILTERS.map((f) =>
        `<button type="button" data-lib-filter="${f.id}" aria-pressed="${activeFilter === f.id ? 'true' : 'false'}">${esc(f.label())} <span class="num n">0</span></button>`,
      ).join('');
      host.innerHTML = `
        <div class="lib-filters" role="toolbar" aria-label="${esc(t('Games'))}">
          ${filterButtons}
          ${textField('lib-search', query, t('Find a game'), { search: true, label: t('Find a game') })}
        </div>
        <div class="lib-wrap scroll" id="lib-wrap"></div>`;
    }
    renderGridItems(state);
  }

  function update(state) {
    if (getGames().length <= 5) renderCards(state);
    else renderGrid(state);
  }

  function refreshArt(state) {
    const games = getGames();
    for (const g of games) {
      const box = host.querySelector(`[data-open-game="${CSS.escape(g.id)}"] .cbox`);
      if (box) box.innerHTML = renderCover(g, { off: !g.installed(state) && !g.task(state) });
    }
  }

  const onClick = (e) => {
    const open = e.target.closest('[data-open-game]');
    if (open) {
      router.openGame(open.dataset.openGame, { tab: 'overview', remember: true });
      return;
    }
    const play = e.target.closest('[data-card-play]');
    if (play && !play.disabled) {
      const id = play.dataset.cardPlay;
      const g = getGames().find((x) => x.id === id);
      if (!g) return;
      const p = g.primary(makeCtx().state, router.modeOf(id));
      if (!p.disabled && typeof p.action === 'function') {
        if (p.play && typeof router.runBeforePlay === 'function') {
          router.runBeforePlay().then((ok) => {
            if (!ok) return;
            const fresh = g.primary(makeCtx().state, router.modeOf(id));
            if (!fresh.disabled && typeof fresh.action === 'function') fresh.action(makeCtx(g));
          });
        } else {
          p.action(makeCtx(g));
        }
      }
      return;
    }
    const flt = e.target.closest('[data-lib-filter]');
    if (flt) {
      activeFilter = flt.dataset.libFilter;
      renderGridItems(makeCtx().state);
      return;
    }
    if (e.target.closest('[data-lib-clear]')) {
      activeFilter = 'all';
      query = '';
      const input = host.querySelector('#lib-search');
      if (input) input.value = '';
      renderGridItems(makeCtx().state);
      input?.focus();
    }
  };

  const onInput = (e) => {
    if (e.target.id === 'lib-search') {
      query = e.target.value;
      renderGridItems(makeCtx().state);
    }
  };

  host.addEventListener('click', onClick);
  host.addEventListener('input', onInput);

  return {
    update,
    refreshArt,
    dispose() {
      host.removeEventListener('click', onClick);
      host.removeEventListener('input', onInput);
    },
  };
}
