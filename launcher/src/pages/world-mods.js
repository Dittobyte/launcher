// "Server mods" on an own world's page: the shared mods this world's server runs, switched here and nowhere else
// (src-tauri/src/world_mods.rs). Mounted by recompia-world.js; it loads its list when the world changes.
import { api } from '../api.js';
import { t } from '../i18n.js';
import { errText, esc, patchHtml, row, slider, toast, toggleSwitch } from '../ui/index.js';

/** Why the server cannot run a mod, or its version when it can. */
export function modDetail(m) {
  switch (m.problem) {
    case 'missing': return t('Not installed on this PC. Install it on the Mods page.');
    case 'not_allowed': return t('This mod has new code. Allow it on the Mods page.');
    case 'version': return t('Co-op needs version {version} of this mod.', { version: m.detail });
    case 'broken': return m.detail;
    default: return m.version;
  }
}

/** One row a mod, and one for each value while it is on. A mod that cannot run can still be switched off. */
export function modRowsHtml(mods, { locked = false, reason = '' } = {}) {
  return mods.map((m) => {
    const off = locked || (Boolean(m.problem) && !m.on);
    const head = row(m.name, toggleSwitch(`wm-${m.id}`, m.on, { label: m.name, disabled: off, reason: locked ? reason : '', attrs: { 'data-wm-switch': m.id } }), { detail: modDetail(m) });
    const values = m.on
      ? m.settings.map((s) => row(s.label, slider(`wm-${m.id}-${s.key}`, s.min, s.max, s.number, {
        step: s.step || 1, label: s.label, disabled: locked, reason, attrs: { 'data-wm-mod': m.id, 'data-wm-key': s.key },
      })))
      : [];
    return head + values.join('');
  }).join('');
}

export function mountWorldMods(host) {
  let world = '';
  let mods = null;
  let error = '';
  let running = false;
  let busy = false;
  let alive = true;

  host.innerHTML = `<h2>${esc(t('Server mods'))}</h2>
    <p class="dim">${esc(t('This world has its own list. Your Solo mods do not change it. Everyone who joins needs the same mods, versions and values.'))}</p>
    <p class="disabled-why" id="wm-why" hidden></p>
    <div class="rows world-settings" id="wm-rows"></div>`;
  const whyEl = host.querySelector('#wm-why');
  const rowsEl = host.querySelector('#wm-rows');

  function paint() {
    if (!alive) return;
    host.hidden = !world || (!mods && !error);
    const reason = running ? t('Stop the world server first.') : '';
    const why = error || reason;
    whyEl.textContent = why;
    whyEl.hidden = !why;
    patchHtml(rowsEl, mods ? modRowsHtml(mods, { locked: running || busy, reason }) : '');
  }

  async function take(ask) {
    const asked = world;
    try {
      const list = await ask(asked);
      if (!alive || asked !== world) return;
      mods = list;
      error = '';
    } catch (e) {
      if (!alive || asked !== world) return;
      if (mods) toast(errText(e), 'error'); else error = errText(e);
    }
  }

  async function change(fields) {
    if (busy || running) return;
    busy = true;
    paint();
    await take((worldDir) => api.worldServerSetMod({ worldDir, ...fields }));
    busy = false;
    paint();
  }

  const onClick = (e) => {
    const sw = e.target.closest?.('[data-wm-switch]');
    if (sw && !sw.disabled) change({ id: sw.dataset.wmSwitch, on: sw.getAttribute('aria-checked') !== 'true' });
  };
  const onChange = (e) => {
    const input = e.target;
    if (input.dataset?.wmKey) change({ id: input.dataset.wmMod, key: input.dataset.wmKey, number: Number(input.value) });
  };
  host.addEventListener('click', onClick);
  host.addEventListener('change', onChange);

  return {
    draw(worldDir, serverRunning) {
      const moved = worldDir !== world;
      if (!moved && serverRunning === running) return;
      const ended = running && !serverRunning;
      running = serverRunning;
      if (moved) { world = worldDir; mods = null; error = ''; }
      paint();
      if (world && (moved || ended)) take((dir) => api.worldServerMods({ worldDir: dir })).then(paint);
    },
    dispose() {
      alive = false;
      host.removeEventListener('click', onClick);
      host.removeEventListener('change', onChange);
    },
  };
}
