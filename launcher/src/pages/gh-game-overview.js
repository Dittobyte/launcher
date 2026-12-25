// Shared Overview renderer for GitHub-released Dittobyte games.
// Takes a game's description (`spec`) and names no game itself. Patches regions in place so focus and scroll stay intact.
import '../style/games.css';
import { t } from '../i18n.js';
import { formatDate, highlights } from '../markdown.js';
import { notesOf, versionOf } from '../release-model.js';
import { store } from '../store.js';
import { button, esc, icon, iconButton, progress, steps } from '../ui/index.js';

function patchHtml(node, html) {
  if (!node) return;
  if (node.dataset.html !== html) {
    node.innerHTML = html;
    node.dataset.html = html;
  }
}

function renderAlert(alert) {
  if (!alert) return '';
  const cls = alert.tone === 'warn' ? ' warn' : alert.tone === 'info' ? ' info' : '';
  const ic = alert.icon || (alert.tone === 'warn' ? 'triangle-alert' : alert.tone === 'info' ? 'info' : 'circle-x');
  const role = alert.tone === 'info' ? 'status' : 'alert';
  return `<div class="alert-block${cls}" role="${role}">
    <div class="alert-head">
      ${icon(ic)}
      <h2>${esc(alert.title)}</h2>
      ${alert.dismissible ? iconButton('x', t('Dismiss'), { variant: 'quiet', attrs: { 'data-game-act': 'dismiss-error' } }) : ''}
    </div>
    ${alert.detail ? `<p class="alert-detail selectable">${esc(alert.detail)}</p>` : ''}
    ${alert.path ? `<p class="game-path" title="${esc(alert.path)}">${esc(alert.path)}</p>` : ''}
    ${alert.actions?.length ? `<div class="acts">${alert.actions.map((a) => button(a.label, {
      variant: a.variant ?? '',
      icon: a.icon ?? '',
      disabled: !!a.disabled,
      reason: a.reason ?? '',
      attrs: { 'data-game-act': a.act, ...(a.focusKey ? { 'data-focus-key': a.focusKey } : {}) },
    })).join('')}</div>` : ''}
  </div>`;
}

function renderSetupCard(card) {
  if (!card) return '';
  const stepHtml = card.steps?.items?.length
    ? `<div class="game-steps-wrap">${steps(card.steps.items, card.steps.current)}</div>`
    : '';
  return `<section>
    <h2>${esc(card.title)}</h2>
    ${card.lines?.length ? `<div class="ov-copy">${card.lines.map((l, i) => `<p${i > 0 ? ' class="dim"' : ''}>${esc(l)}</p>`).join('')}</div>` : ''}
    ${card.path ? `<p class="game-path" title="${esc(card.path)}">${esc(card.path)}</p>` : ''}
    ${stepHtml}
    ${card.actions?.length ? `<div class="acts">${card.actions.map((a) => button(a.label, {
      variant: a.variant ?? '',
      icon: a.icon ?? '',
      disabled: !!a.disabled,
      reason: a.reason ?? '',
      attrs: { 'data-game-act': a.act, ...(a.focusKey ? { 'data-focus-key': a.focusKey } : {}) },
    })).join('')}</div>` : ''}
  </section>`;
}

function renderRunningBanner(g) {
  if (!g?.running) return '';
  return `<div class="alert-block info" role="status">
    <div class="alert-head">${icon('gamepad-2')}<h2>${esc(t('Running'))}</h2></div>
    <p class="alert-detail">${esc(t('The game is running.'))}</p>
  </div>`;
}

function renderReleaseSection(g, spec) {
  if (!g || !g.supported) return '';
  const releases = notesOf(g);
  const target = g.update && g.latest
    ? releases.find((r) => r.tag === g.latest.tag) || releases[0] || null
    : releases[0] || null;

  if (!target) {
    if (g.release_error === 'not_public') return '';
    if (!g.installed && !spec.playable(g)) return '';
    return `<section>
      <h2>${esc(t('What changed'))}</h2>
      <p class="dim">${esc(t('Patch notes load when you are online.'))}</p>
      <div class="acts">
        ${button(t('Try again'), { variant: 'sm', icon: 'refresh-cw', attrs: { 'data-game-act': 'refresh-notes' } })}
      </div>
    </section>`;
  }

  const ver = versionOf(target.tag);
  const dateStr = formatDate(target.date);
  const heading = g.update && g.latest?.tag === target.tag
    ? t('New in {version}', { version: ver })
    : t('What changed');
  const lines = highlights(target.body, 5);
  const metaParts = [g.update ? '' : ver, dateStr].filter(Boolean);

  return `<section>
    <h2>${esc(heading)}</h2>
    ${metaParts.length ? `<p class="news-meta num cut" title="${esc(metaParts.join(' · '))}">${esc(metaParts.join(' · '))}</p>` : ''}
    ${lines.length
      ? `<ul class="news-list">${lines.map((l) => `<li>${esc(l)}</li>`).join('')}</ul>`
      : `<p class="dim">${esc(target.name || ver)}</p>`}
    <div class="acts">
      ${button(t('Releases'), { variant: 'sm quiet', attrs: { 'data-subpage': spec.notesSubpage || 'notes', 'data-focus-key': 'ov-notes' } })}
    </div>
  </section>`;
}

function renderFacts(rows) {
  if (!rows?.length) return '';
  return `<h2>${esc(t('At a glance'))}</h2><dl>${rows.map((r) => {
    const valCls = r.mono ? 'game-path cut' : 'num';
    const titleAttr = r.title ? ` title="${esc(r.title)}"` : '';
    let dd = `<span class="${valCls}"${titleAttr}>${esc(r.value)}</span>`;
    if (r.subpage) {
      dd = `<button type="button" class="facts-link" data-subpage="${esc(r.subpage)}" data-focus-key="fact-${esc(r.subpage)}">${esc(r.value)}${icon('chevron-right')}</button>`;
    } else if (r.openTab) {
      dd = `<button type="button" class="facts-link" data-open-tab="${esc(r.openTab)}" data-focus-key="fact-${esc(r.openTab)}">${esc(r.value)}${icon('chevron-right')}</button>`;
    }
    return `<div class="facts-row"><dt>${esc(r.label)}</dt><dd${titleAttr}>${dd}</dd></div>`;
  }).join('')}</dl>`;
}

export function renderGameOverview(host, ctx, spec) {
  host.innerHTML = `<div class="two">
    <div id="ov-main">
      <div id="ov-alerts"></div>
      <div id="ov-live" hidden></div>
      <div id="ov-body"></div>
    </div>
    <aside class="facts" id="ov-facts" aria-label="${esc(t('At a glance'))}"></aside>
  </div>`;

  const alertsEl = host.querySelector('#ov-alerts');
  const liveEl = host.querySelector('#ov-live');
  const bodyEl = host.querySelector('#ov-body');
  const factsEl = host.querySelector('#ov-facts');

  let liveKind = '';

  function drawLive(g, starting) {
    const tk = spec.taskInfo(g);
    if (!tk) {
      liveEl.hidden = true;
      liveKind = '';
      return;
    }
    liveEl.hidden = false;
    if (liveKind !== tk.kind) {
      liveKind = tk.kind;
      liveEl.innerHTML = `<section class="task-block">
        <h2 id="ov-task-head">${esc(tk.heading)}</h2>
        <p class="task-pc num" id="ov-task-pc"></p>
        ${progress(null, { label: tk.heading, id: 'ov-task-bar' })}
        <p class="task-msg num" id="ov-task-msg"></p>
        <div id="ov-task-steps"></div>
        <p class="task-sub" id="ov-task-sub"></p>
        <div class="acts" id="ov-task-acts"></div>
      </section>`;
    }

    const headEl = liveEl.querySelector('#ov-task-head');
    if (headEl && headEl.textContent !== tk.heading) headEl.textContent = tk.heading;

    const pcEl = liveEl.querySelector('#ov-task-pc');
    if (pcEl) pcEl.textContent = tk.pct == null ? '…' : `${tk.pct}%`;

    const barEl = liveEl.querySelector('#ov-task-bar');
    if (barEl) {
      const fillEl = barEl.querySelector('i');
      if (tk.pct == null) {
        barEl.setAttribute('data-indeterminate', '');
        barEl.removeAttribute('aria-valuenow');
      } else {
        barEl.removeAttribute('data-indeterminate');
        barEl.setAttribute('aria-valuenow', String(tk.pct));
        if (fillEl) fillEl.style.width = `${tk.pct}%`;
      }
    }

    const msgEl = liveEl.querySelector('#ov-task-msg');
    if (msgEl) {
      msgEl.textContent = tk.message || '';
      msgEl.title = tk.message || '';
      msgEl.hidden = !tk.message;
    }

    const stepsEl = liveEl.querySelector('#ov-task-steps');
    if (stepsEl) {
      const html = tk.steps?.items?.length ? steps(tk.steps.items, tk.steps.current) : '';
      patchHtml(stepsEl, html);
    }

    const subEl = liveEl.querySelector('#ov-task-sub');
    if (subEl) {
      const sub = tk.sub ?? t('You can go back or start another game. This goes on.');
      subEl.textContent = sub;
      subEl.hidden = !sub;
    }

    const actsEl = liveEl.querySelector('#ov-task-acts');
    if (actsEl) {
      const actsHtml = button(t('Cancel'), { variant: 'sm', icon: 'x', disabled: starting, attrs: { 'data-game-act': 'cancel' } });
      patchHtml(actsEl, actsHtml);
    }
  }

  function draw(s) {
    const g = spec.status(s);
    const starting = !!spec.starting(s);
    const alert = spec.alert(g, starting);
    patchHtml(alertsEl, renderAlert(alert));
    drawLive(g, starting);

    const running = renderRunningBanner(g);
    const setupHtml = spec.busy(g) ? '' : renderSetupCard(spec.setupCard(g, starting));
    const notesHtml = renderReleaseSection(g, spec);
    patchHtml(bodyEl, running + setupHtml + notesHtml);

    patchHtml(factsEl, renderFacts(spec.facts(g, s, ctx)));
  }

  const onClick = (e) => {
    const sub = e.target.closest('[data-subpage]');
    if (sub) {
      ctx?.openSubpage?.(sub.dataset.subpage);
      return;
    }
    const tab = e.target.closest('[data-open-tab]');
    if (tab) {
      ctx?.openTab?.(tab.dataset.openTab);
      return;
    }
    const act = e.target.closest('[data-game-act]');
    if (!act || act.disabled) return;
    spec.onAction(act.dataset.gameAct, ctx, () => draw(store.state));
  };

  host.addEventListener('click', onClick);
  ctx?.on?.(draw);
  draw(store.state);
  const unmount = spec.onMount?.(ctx, () => draw(store.state));

  return () => {
    host.removeEventListener('click', onClick);
    if (typeof unmount === 'function') unmount();
  };
}
