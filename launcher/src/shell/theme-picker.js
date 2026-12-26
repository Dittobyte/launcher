// The theme picker behind the palette button in the top bar: one press shows a theme at once, and the picker stays open to try more.
import { t } from '../i18n.js';
import { currentLook, onLook, setLook } from '../look-model.js';
import { themes } from '../theme-list.js';
import { esc, icon } from '../ui/index.js';

export function mountThemePicker({ onBeforeOpen } = {}) {
  const dlg = document.createElement('dialog');
  dlg.id = 'theme-dialog';
  dlg.className = 'dlg act-dlg theme-dlg';
  dlg.setAttribute('aria-label', t('Choose a theme'));
  dlg.innerHTML = `
    <div class="act-head">
      <h2>${esc(t('Choose a theme'))}</h2>
      <button type="button" id="theme-close" class="ib quiet" data-answer="" aria-label="${esc(t('Close'))}" title="${esc(t('Close'))}">${icon('x')}</button>
    </div>
    <div class="theme-list scroll" data-pad-scroll>${themes().map(({ id, name, colours: [back, panel, main] }) => `
      <button type="button" class="theme-item" data-any-click data-theme-id="${id}" data-focus-key="theme:${id}">
        <span class="theme-sample" style="--a:${back};--b:${panel};--c:${main}" aria-hidden="true"><i></i><i></i><i></i></span>
        <span class="theme-name">${esc(name)}</span>
      </button>`).join('')}
    </div>`;
  document.body.appendChild(dlg);

  let prevFocus = null;
  let openedAt = 0;
  const isOpen = () => !!(dlg.open || dlg.hasAttribute('open'));
  const item = (id) => dlg.querySelector(`[data-theme-id="${id}"]`);

  function sync() {
    for (const b of dlg.querySelectorAll('[data-theme-id]')) b.setAttribute('aria-pressed', String(b.dataset.themeId === currentLook()));
  }

  function open() {
    if (isOpen()) return;
    onBeforeOpen?.();
    prevFocus = document.activeElement;
    openedAt = Date.now();
    sync();
    if (typeof dlg.showModal === 'function') dlg.showModal();
    else dlg.setAttribute('open', '');
    item(currentLook())?.focus();
  }

  function onClosed() {
    if (prevFocus?.isConnected) prevFocus.focus?.({ preventScroll: true });
    prevFocus = null;
  }

  function close() {
    if (!isOpen()) return;
    if (typeof dlg.close === 'function') return dlg.close('');
    dlg.removeAttribute('open');
    onClosed();
  }

  dlg.addEventListener('close', onClosed);
  dlg.addEventListener('cancel', (e) => {
    e.preventDefault();
    close();
  });
  dlg.addEventListener('click', (e) => {
    if (e.target.closest('#theme-close')) return close();
    if (e.target === dlg) return Date.now() - openedAt > 500 ? close() : undefined;   // the second half of a double-click on the palette button
    const b = e.target.closest('[data-theme-id]');
    if (b) setLook(b.dataset.themeId);
  });
  dlg.addEventListener('keydown', (e) => {
    const step = { ArrowRight: 1, ArrowLeft: -1, ArrowDown: 3, ArrowUp: -3 }[e.key];
    if (step) {
      const all = [...dlg.querySelectorAll('[data-theme-id]')];
      const to = all[all.indexOf(document.activeElement) + step];
      if (to) to.focus();
      e.preventDefault();
    } else if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      close();
    }
  });
  onLook(sync);

  return { open, close, toggle: () => (isOpen() ? close() : open()) };
}
