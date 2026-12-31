// Ceus support, diagnostics and removal of the imported game.
import '../style/games.css';
import { api } from '../api.js';
import { busy, preparing } from '../ceus-model.js';
import { ceusStore } from '../ceus-store.js';
import { t } from '../i18n.js';
import { store } from '../store.js';
import { button, confirm, errText, esc, patchHtml, row, toast } from '../ui/index.js';

const repo = 'https://github.com/Dittobyte/Ceus';
const links = { project: repo, report: repo + '/issues', credits: repo + '/blob/main/CREDITS.md' };

export function render(host, ctx) {
  let pending = '';
  let alive = true;
  let timer;
  let lastPreparing;
  let readId = 0;
  host.innerHTML = `<div class="one">
    <div></div>
    <section>
      <div class="rows game-settings-rows">
        ${row(t('Setup log'), [
          button(t('Open setup log'), { variant: 'sm', icon: 'file-text', attrs: { 'data-ceus-about': 'open-log' } }),
          button(t('Copy log'), { variant: 'sm', icon: 'copy', attrs: { 'data-ceus-about': 'copy-log' } }),
        ].join(''))}
      </div>
      <pre class="tech-details-pre selectable" tabindex="0" aria-label="${esc(t('Setup log'))}"></pre>
    </section>
  </div>`;
  const body = host.firstElementChild.firstElementChild;
  const log = host.querySelector('pre');

  async function readLog() {
    const id = ++readId;
    clearTimeout(timer);
    let text;
    try {
      text = await api.ceusSetupLog({ open: false, full: false });
    } catch (e) {
      text = errText(e);
    }
    if (!alive || id !== readId) return;
    const follow = log.scrollHeight - log.scrollTop - log.clientHeight < 8;
    const next = text || t('No log output yet.');
    if (log.textContent !== next) {
      log.textContent = next;
      if (follow) log.scrollTop = log.scrollHeight;
    }
    if (preparing(store.state.ceus)) timer = setTimeout(readLog, 1500);
  }

  function draw(s = store.state) {
    if (!alive) return;
    const c = s.ceus;
    if (lastPreparing !== preparing(c)) {
      lastPreparing = preparing(c);
      void readLog();
    }
    const wait = busy(c) || s.ceusStarting || pending ? t('One moment') : '';
    const missing = c?.installed ? '' : t('Not installed');
    const removeReason = missing || wait || (c?.running ? t('The game is running.') : '');
    const action = (id, label, icon, reason = '') => button(label, {
      variant: 'sm', icon, busy: pending === id, disabled: !!reason, reason,
      attrs: { 'data-ceus-about': id },
    });
    const folder = (kind, label) => row(label, action(kind, t('Open folder'), 'folder-open', missing));
    patchHtml(body, `
      <section>
        <h2 class="page-title">${esc(t('About'))} Ceus Legends</h2>
        <div class="rows game-settings-rows">
          ${row(t('Version'), esc(c?.installed?.tag || t('Not installed')))}
          ${row(t('Source code'), action('project', 'GitHub', 'external-link'))}
          ${row(t('Credits'), action('credits', 'GitHub', 'external-link'), { detail: 'MIT' })}
          ${row(t('Report a bug'), action('report', t('Open'), 'external-link'))}
          ${row(t('Bug report'), action('export', t('Save logs'), 'file-archive', missing || wait),
            { detail: t('Review the logs and settings in the zip before sharing it.') })}
        </div>
      </section>
      <section>
        <h3 class="set-subhead">${esc(t('Files'))}</h3>
        <div class="rows game-settings-rows">
          ${folder('logs', t('Logs'))}
          ${folder('data', t('Data folder'))}
          ${folder('install', t('Installation folder'))}
          ${row(t('Remove game files'), action('remove', t('Remove'), 'trash-2', removeReason),
            { detail: t('Your original dump, saves, settings and mods are kept.'), reason: removeReason })}
        </div>
      </section>`);
  }

  async function click(event) {
    const btn = event.target.closest('[data-ceus-about]');
    if (!btn || btn.disabled) return;
    const kind = btn.dataset.ceusAbout;
    try {
      if (kind === 'open-log') return await api.ceusSetupLog({ open: true, full: false });
      if (kind === 'copy-log') {
        const text = await api.ceusSetupLog({ open: false, full: true });
        if (!text) return toast(t('No log output yet.'));
        await navigator.clipboard.writeText(text);
        return toast(t('Copied.'), 'ok');
      }
      if (Object.hasOwn(links, kind)) return await api.openLink({ url: links[kind] });
      if (kind !== 'remove' && kind !== 'export') return await api.ceusOpenFolder({ kind });
      if (pending) return;
      if (kind === 'remove' && !(await confirm({
        title: t('Remove game files?'),
        body: t('This removes the game files imported by Ceus. Set up the game again to play.') + ' ' + t('Your original dump, saves, settings and mods are kept.'),
        ok: t('Remove'), danger: true, focusCancel: true,
      }))) return;
      if (!alive) return;
      pending = kind;
      draw();
      if (kind === 'remove') {
        try {
          await api.ceusRemoveGameFiles();
          toast(t('Game files removed.'), 'ok');
        } finally {
          await ceusStore.refresh({ check: true });
        }
      } else {
        const path = await api.ceusExportLogs();
        toast(t('Saved to {path}', { path }), 'ok');
      }
    } catch (e) {
      toast(errText(e), 'error');
    } finally {
      if (pending === kind) {
        pending = '';
        draw();
      }
    }
  }

  host.addEventListener('click', click);
  const off = ctx?.on?.(draw);
  draw();
  return () => {
    alive = false;
    clearTimeout(timer);
    off?.();
    host.removeEventListener('click', click);
  };
}
