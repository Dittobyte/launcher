import { t } from '../i18n.js';
import { api } from '../api.js';
import { button, confirm, errText, esc, progress, select, toast } from '../ui/index.js';
import { catalogReader, experimentView } from '../experiment-model.js';
import '../style/experiments.css';

const readCatalog = catalogReader((game) => api.experimentCatalog({ game }));

// A preview never changes the running game. Rust validates the exact release
// again, installs it separately and restarts only after committing the selection.
export function mountExperiments(host, game, name, onActive) {
  let catalog;
  let pending = false;
  let expanded = !!onActive;
  let preview = '';
  let alive = true;
  let failure = '';

  function draw() {
    if (!alive) return;
    if (!catalog) {
      host.innerHTML = failure
        ? '<div class="experiment-head"><span>' + esc(failure) + '</span>' + button(t('Retry'), { variant: 'sm', attrs: { 'data-exp': 'retry' } }) + '</div>'
        : '<span class="dim">' + esc(t('Checking release channel…')) + '</span>';
      return;
    }
    const { active, choices, error } = catalog;
    const current = active?.tag || '';
    const { choice, canSwitch } = experimentView(catalog, preview);
    const activeName = choices.find((item) => item.tag === current)?.name || current;
    const title = active ? t('Experimental') : t('Stable');
    const heading = '<div class="experiment-head"><span class="experiment-label">' + esc(t('Release channel')) + '</span>'
      + '<strong class="experiment-badge' + (active ? ' is-test' : '') + '">' + esc(title) + '</strong>'
      + (active ? '<span class="experiment-name">' + esc(activeName) + '</span>' : '')
      + button(expanded ? t('Close') : t('Change'), { variant: 'sm', disabled: pending, attrs: { 'data-exp': 'toggle', 'aria-expanded': String(expanded) } }) + '</div>';
    if (!expanded) {
      host.innerHTML = heading;
      return;
    }
    const options = [{ value: '', label: t('Stable') }, ...choices.map((c) => ({
      value: c.tag, label: t('Experimental') + ' · ' + c.name,
    }))];
    if (current && !choices.some((c) => c.tag === current)) options.push({ value: current, label: t('Experimental') + ' · ' + current });
    const notes = [];
    if (preview) {
      const entry = choice || active;
      if (entry?.min_launcher) notes.push(t('Requires launcher {version} or newer.', { version: entry.min_launcher }));
      if (entry?.features?.includes('four-player-coop')) notes.push(t('Host up to four players. Everyone needs this build. Use a new test world.'));
      if (game === 'zonith') notes.push(t('Choose a new folder in Zonith setup. Keep your stable game separate.'));
      notes.push(t('Experimental builds may have bugs. Keep your test progress separate.'));
    } else if (active) notes.push(t('Return to your stable installation. The experimental files stay separate.'));
    else if (!choices.length && !error) notes.push(t('No experiments are available for {name} right now.', { name }));
    const reason = failure || choice?.reason || error || '';
    host.innerHTML = heading + '<div class="experiment-body">'
      + select('experiment-' + game, options, preview, { label: t('Release channel'), disabled: pending })
      + (notes.length ? '<p class="dim">' + esc(notes.join(' ')) + '</p>' : '')
      + (reason ? '<p role="status">' + esc(reason) + '</p>' : '')
      + (pending ? progress(null, { label: t('Switching…') }) : '')
      + '<div class="acts">'
      + (preview !== current ? button(pending ? t('Switching…') : preview ? t('Install and restart') : t('Return to Stable'), {
        disabled: pending || !canSwitch, reason: choice?.reason || '', variant: 'primary sm', attrs: { 'data-exp': 'apply' },
      }) : '')
      + button(t('Refresh'), { variant: 'quiet sm', disabled: pending, attrs: { 'data-exp': 'retry' } })
      + '</div></div>';
  }

  async function load(refresh = false) {
    failure = '';
    pending = true;
    draw();
    try {
      catalog = await readCatalog(game, refresh);
      if (!alive) return;
      preview = catalog.active?.tag || '';
      onActive?.(catalog.active);
    } catch (e) {
      failure = errText(e);
    } finally {
      pending = false;
      draw();
    }
  }

  async function click(e) {
    const action = e.target.closest('[data-exp]')?.dataset.exp;
    if (!action || pending) return;
    if (action === 'retry') return load(true);
    if (action === 'toggle') {
      expanded = !expanded;
      preview = catalog.active?.tag || '';
      failure = '';
      draw();
      host.querySelector(expanded ? 'select' : '[data-exp="toggle"]')?.focus();
      return;
    }
    if (action !== 'apply' || !experimentView(catalog, preview).canSwitch) return;
    const tag = preview;
    const ok = await confirm({
      title: tag ? t('Test {name} on {tag}?', { name, tag }) : t('Return {name} to Stable?', { name }),
      body: t('The launcher will restart. Your other games will keep their current channels.'),
      ok: tag ? t('Install and restart') : t('Return to Stable'), focusCancel: true,
    });
    if (!ok || !alive) return;
    pending = true;
    failure = '';
    draw();
    try {
      await api.switchExperiment({ game, tag });
    } catch (err) {
      pending = false;
      failure = errText(err);
      if (!alive) toast(failure, 'error');
      draw();
    }
  }
  function change(e) {
    if (pending || e.target.id !== 'experiment-' + game) return;
    preview = e.target.value;
    failure = '';
    draw();
    host.querySelector('select')?.focus();
  }
  host.classList.add('experiment');
  host.addEventListener('click', click);
  host.addEventListener('change', change);
  load();
  return () => {
    alive = false;
    host.removeEventListener('click', click);
    host.removeEventListener('change', change);
  };
}
