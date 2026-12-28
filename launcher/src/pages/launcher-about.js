// Launcher settings > About: the launcher's version and its notes, bug report zip, licences, picture credits with artists,
// thanks to the co-op testers, links.
import { api } from '../api.js';
import { t } from '../i18n.js';
import { store } from '../store.js';
import { getGames } from '../games/index.js';
import { LOOKS } from '../games.js';
import { saveLogs } from '../log-bundle.js';
import { openLinkOrReport } from '../report-dialog.js';
import { BUG_CHOOSE_URL, COOP_THANKS, DISCORD_URL, LAUNCHER_SOURCE_URL, PRIVACY_URL, pictureCredits } from '../launcher-settings-model.js';
import { button, errText, esc, metaJoin, patchHtml, row, toast } from '../ui/index.js';

export function mountAbout(host, ctx) {
  let showCredits = false;
  let showThanks = false;
  let savingLogs = false;
  let alive = true;

  host.innerHTML = `<section>
    <h2>${esc(t('About'))}</h2>
    <div id="la-about-body"></div>
  </section>`;

  const body = host.querySelector('#la-about-body');

  function creditsBoxHtml(credits) {
    if (!showCredits) return '';
    const list = credits.map((c) => row(c.name, `<span class="ls-row-value selectable">${esc(c.line)}</span>`)).join('');
    return `<div class="ls-panel-box">
      <div class="ls-panel-box-head">
        <h3>${esc(t('Picture credits'))}</h3>
        ${button(t('Close'), { variant: 'quiet sm', icon: 'x', attrs: { 'data-ab': 'toggle-credits' } })}
      </div>
      <div class="rows">${list}</div>
    </div>`;
  }

  function thanksBoxHtml() {
    if (!showThanks) return '';
    const names = (list) => `<span class="ls-row-value selectable">${esc(list.join(', '))}</span>`;
    return `<div class="ls-panel-box">
      <div class="ls-panel-box-head">
        <h3>${esc(t('Co-op testers'))}</h3>
        ${button(t('Close'), { variant: 'quiet sm', icon: 'x', attrs: { 'data-ab': 'toggle-thanks' } })}
      </div>
      <div class="rows">${row(t('Special thanks'), names(COOP_THANKS.special))}${row(t('Bug reports on GitHub'), names(COOP_THANKS.reporters))}</div>
    </div>`;
  }

  function draw() {
    const s = store.state;
    const version = s.app?.launcher_version ?? '';
    const credits = pictureCredits(getGames(), LOOKS);
    const artistParts = credits.filter((c) => c.artist).map((c) => `${c.name}: ${c.artist}`);
    const sourceUrl = version ? `${LAUNCHER_SOURCE_URL}/tree/v${version}` : LAUNCHER_SOURCE_URL;
    const cliUrl = `${LAUNCHER_SOURCE_URL}/blob/${version ? `v${version}` : 'main'}/docs/command-line.md`;

    const mainRows = [
      row(
        t('Version'),
        `${version ? `<span class="ls-row-value num selectable">${esc(version)}</span>` : ''}${button(t('What changed'), { variant: 'sm', icon: 'external-link', attrs: { 'data-ab': 'open-url', 'data-focus-key': 'about-notes', 'data-url': `${LAUNCHER_SOURCE_URL}/releases${version ? `/tag/v${version}` : ''}` } })}`,
        { detail: version ? [`Dittobyte launcher ${version}`, s.app?.version ? `Recompia ${s.app.version}` : ''].filter(Boolean).join(' · ') : '' },
      ),
      row(
        t('Bug report'),
        button(t('Save logs'), {
          variant: 'sm',
          icon: 'file-archive',
          busy: savingLogs,
          disabled: savingLogs,
          reason: savingLogs ? t('One moment') : '',
          attrs: { 'data-ab': 'save-logs' },
        }),
        { detail: t('Logs, settings and co-op save info in one zip. Room codes and invites are left out.') },
      ),
      row(
        t('Licence'),
        `<span class="ls-row-value selectable">GPL-3.0-or-later</span>`,
        { detail: `${t('Built with')}: Tauri 2, Lucide (ISC), Instrument Sans (OFL)` },
      ),
      row(
        t('Licences'),
        button(t('Open folder'), { variant: 'sm', icon: 'folder-open', attrs: { 'data-ab': 'licences' } }),
      ),
      row(
        t('Picture credits'),
        button(showCredits ? t('Hide') : t('Show'), { variant: 'sm', attrs: { 'data-ab': 'toggle-credits', 'aria-expanded': showCredits ? 'true' : 'false' } }),
        artistParts.length
          ? { detailHtml: metaJoin(artistParts) }
          : { detail: t('Game art from SteamGridDB, by its artists.') },
      ),
      creditsBoxHtml(credits),
      row(
        t('Co-op testers'),
        button(showThanks ? t('Hide') : t('Show'), { variant: 'sm', attrs: { 'data-ab': 'toggle-thanks', 'aria-expanded': showThanks ? 'true' : 'false' } }),
        { detail: t('Thank you to everyone who tested co-op and reported its bugs.') },
      ),
      thanksBoxHtml(),
    ].join('');

    const linkRows = [
      row(t('Source code'), button('GitHub', { variant: 'sm', icon: 'external-link', attrs: { 'data-ab': 'open-url', 'data-url': sourceUrl } })),
      row(t('Command line options'), button('GitHub', { variant: 'sm', icon: 'external-link', attrs: { 'data-ab': 'open-url', 'data-url': cliUrl } })),
      row(t('Privacy'), button('GitHub', { variant: 'sm', icon: 'external-link', attrs: { 'data-ab': 'open-url', 'data-url': PRIVACY_URL } })),
      row(
        t('Community'),
        button(t('Join Discord'), { variant: 'sm', icon: 'external-link', attrs: { 'data-ab': 'open-url', 'data-url': DISCORD_URL } }),
        { detail: t('Recompia Discord: help, testing and chat') },
      ),
      row(t('Report a bug'), button(t('Open'), { variant: 'sm', icon: 'external-link', attrs: { 'data-ab': 'open-url', 'data-url': BUG_CHOOSE_URL } })),
    ].join('');

    const html = `
      <div class="rows">${mainRows}</div>
      <section>
        <h3>${esc(t('Links'))}</h3>
        <div class="rows">${linkRows}</div>
      </section>
      <p class="ls-legal">${esc(t('No game files are included. You need your own copy of the game, from a console you own. This project is not affiliated with or endorsed by Nintendo, The Pokemon Company or Koei Tecmo.'))}</p>
    `;
    patchHtml(body, html);
  }

  const onClick = async (e) => {
    const btn = e.target.closest('[data-ab]');
    if (!btn || btn.disabled) return;
    switch (btn.dataset.ab) {
      case 'toggle-credits':
        showCredits = !showCredits;
        draw();
        return;
      case 'toggle-thanks':
        showThanks = !showThanks;
        draw();
        return;
      case 'save-logs':
        if (savingLogs) return;
        savingLogs = true;
        draw();
        try {
          await saveLogs();
        } finally {
          savingLogs = false;
          if (alive) draw();
        }
        return;
      case 'licences':
        api.openLicensesDir().catch((err) => toast(errText(err), 'error'));
        return;
      case 'open-url':
        if (btn.dataset.url) openLinkOrReport(btn.dataset.url);
        return;
    }
  };

  host.addEventListener('click', onClick);
  const offStore = ctx.on(() => {
    if (alive) draw();
  });
  draw();

  return () => {
    alive = false;
    host.removeEventListener('click', onClick);
    offStore?.();
  };
}
