// Shared helper for unbuilt tab and sub-page stubs. Does not export render().
import { t } from '../i18n.js';
import { button, esc } from '../ui/index.js';

/** Mounts a placeholder page showing its title, "Not built yet", and optional sub-page links. */
export function mountStub(host, ctx, { title, links = [] }) {
  const buttons = links.length
    ? `<div class="acts">${links.map((l) => button(l.label, { attrs: { 'data-subpage': l.subpage } })).join('')}</div>`
    : '';
  host.innerHTML = `<div class="one"><section class="stub-page">
    <h2>${esc(title)}</h2>
    <p class="dim">${esc(t('Not built yet'))}</p>
    ${buttons}
  </section></div>`;

  const onClick = (e) => {
    const btn = e.target.closest('[data-subpage]');
    if (btn && ctx?.openSubpage) ctx.openSubpage(btn.dataset.subpage);
  };
  host.addEventListener('click', onClick);
  return () => host.removeEventListener('click', onClick);
}
