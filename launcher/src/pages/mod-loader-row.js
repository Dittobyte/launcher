// Mod loader status row and update prompt mounted on the Mods tab of any game that has a mod loader.
import { api } from '../api.js';
import { t } from '../i18n.js';
import { fromBackend } from '../backend-text.js';
import { loaderRowView, loadersForGame, modLoaderNoticesFor } from '../mod-loader-model.js';
import { onNoticesChange, renderNoticesHtml } from '../shell/notices.js';
import { componentStore } from '../component-store.js';
import { store } from '../store.js';
import { button, errText, esc, metaJoin, patchHtml, problem, progress, row, toast, toggleSwitch } from '../ui/index.js';

export function mountModLoader(host, ctx, { gameId }) {
  let alive = true;
  let savingAuto = false;

  function noticesOf(s) {
    return modLoaderNoticesFor(s, gameId, {
      onUpdate: (c) => componentStore.update(c.id),
      onWhatChanged: (c) => api.openLink({ url: c.release_url }).catch((e) => toast(errText(e), 'error')),
      onLater: (c) => componentStore.dismiss(c.id, c.available_version),
    });
  }

  function gameBusy(s) {
    return !!ctx?.game?.running?.(s);
  }

  function draw(s = store.state) {
    if (!alive) return;
    const loaders = loadersForGame(s.components, gameId);
    if (!loaders.length) {
      patchHtml(host, '');
      return;
    }
    const busy = gameBusy(s);
    const autoOn = s.modLoadersAutoUpdate !== false;
    const notices = noticesOf(s);
    const noticeHtml = notices.length ? `<div class="mod-loader-notices">${renderNoticesHtml(notices)}</div>` : '';

    const rowsHtml = loaders.map((c) => {
      const v = loaderRowView(c, { gameBusy: busy });
      const detailParts = [v.versionText, v.statusText].filter(Boolean);
      const controls = [];
      if (v.showUpdate) {
        controls.push(button(t('Update'), {
          variant: 'primary sm',
          icon: 'download',
          disabled: v.updateDisabled,
          reason: busy ? t('The game is running.') : '',
          attrs: { 'data-ml-act': 'update', 'data-ml-id': v.id, 'data-focus-key': `ml-upd:${v.id}` },
        }));
      }
      if (v.showTryAgain) {
        const isCheck = v.retryAction === 'check';
        controls.push(button(t('Try again'), {
          variant: 'sm',
          icon: 'refresh-cw',
          disabled: isCheck ? v.busy : v.updateDisabled,
          reason: !isCheck && busy ? t('The game is running.') : '',
          attrs: { 'data-ml-act': v.retryAction, 'data-ml-id': v.id, 'data-focus-key': `ml-retry:${v.id}` },
        }));
      }
      if (v.showWhatChanged) {
        controls.push(button(t('What changed'), {
          variant: 'quiet sm',
          icon: 'external-link',
          attrs: { 'data-ml-act': 'link', 'data-ml-url': v.releaseUrl, 'data-focus-key': `ml-notes:${v.id}` },
        }));
      }
      if (v.showCheckNow) {
        controls.push(button(t('Check now'), {
          variant: 'sm',
          icon: 'refresh-cw',
          busy: c.state === 'checking',
          disabled: !v.canCheck,
          reason: v.busy ? t('One moment') : '',
          attrs: { 'data-ml-act': 'check', 'data-ml-id': v.id, 'data-focus-key': `ml-check:${v.id}` },
        }));
      }

      const progHtml = v.updating
        ? `<div class="mod-loader-progress">${progress(v.pct, { label: t('Updating {name}', { name: v.name }) })}</div>`
        : '';
      const errHtml = v.errorText
        ? problem({
            tone: 'danger',
            body: fromBackend(v.errorText),
            cls: 'mod-loader-err',
          })
        : '';
      const autoRow = row(
        t('Update mod loaders automatically'),
        toggleSwitch(`ml-auto-${v.id}`, autoOn, {
          label: t('Update mod loaders automatically'),
          disabled: savingAuto,
          attrs: { 'data-ml-act': 'auto', 'data-focus-key': `ml-auto:${v.id}` },
        }),
      );

      return `<div class="mod-loader-card" data-loader-id="${esc(v.id)}" data-loader-state="${esc(c.state)}">
        ${row(v.name, controls.join(''), { detailHtml: metaJoin(detailParts), id: `ml-row-${v.id}` })}
        ${progHtml}
        ${errHtml}
        ${autoRow}
      </div>`;
    }).join('');

    patchHtml(host, `<section class="mods-section mod-loader-sec">
      ${noticeHtml}
      <div class="rows">${rowsHtml}</div>
    </section>`);
  }

  async function onClick(e) {
    const noticeAct = e.target.closest('[data-notice-act]');
    if (noticeAct) {
      noticesOf(store.state).find((n) => n.id === noticeAct.dataset.noticeAct)?.action?.();
      return;
    }
    const noticeSec = e.target.closest('[data-notice-sec]');
    if (noticeSec) {
      noticesOf(store.state).find((n) => n.id === noticeSec.dataset.noticeSec)?.secondaryAction?.();
      return;
    }
    const noticeDismiss = e.target.closest('[data-notice-dismiss]');
    if (noticeDismiss) {
      noticesOf(store.state).find((n) => n.id === noticeDismiss.dataset.noticeDismiss)?.onDismiss?.();
      return;
    }

    const btn = e.target.closest('[data-ml-act]');
    if (!btn || btn.disabled) return;
    const act = btn.dataset.mlAct;
    const id = btn.dataset.mlId;
    if (act === 'check' && id) {
      await componentStore.check(id);
    } else if (act === 'update' && id) {
      await componentStore.update(id);
    } else if (act === 'link' && btn.dataset.mlUrl) {
      api.openLink({ url: btn.dataset.mlUrl }).catch((err) => toast(errText(err), 'error'));
    } else if (act === 'auto') {
      const next = btn.getAttribute('aria-checked') !== 'true';
      savingAuto = true;
      draw();
      try {
        await componentStore.setAutoUpdate(next);
      } finally {
        savingAuto = false;
        draw();
      }
    }
  }

  host.addEventListener('click', onClick);
  const offStore = ctx?.on?.((s, why) => {
    if (['components', 'config', 'game', 'ceus', 'app', 'notices'].includes(why)) draw(s);
  });
  const offNotices = onNoticesChange(() => draw(store.state));
  draw(store.state);

  return {
    dispose() {
      alive = false;
      host.removeEventListener('click', onClick);
      offStore?.();
      offNotices?.();
    },
  };
}
