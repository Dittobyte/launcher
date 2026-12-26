// Recompia Save Editor sub-page: opens the active profile's save in Pokopia Editor (GPL-3.0, github.com/cycalo/Pokopia-Editor), a
// program with its own window. Rust (editor_cmds.rs) downloads it the first time, keeps it current and backs the save up first; this
// page shows the download, whether the editor is open, and what went wrong.
import '../style/saves.css';
import { api } from '../api.js';
import { t } from '../i18n.js';
import { store } from '../store.js';
import { activeProfileName, editorView, isGameBusy } from '../saves-model.js';
import { button, errText, esc, problem, progress, toast } from '../ui/index.js';

const PROJECT_URL = 'https://github.com/cycalo/Pokopia-Editor';

export async function render(el, ctx) {
  let gone = false;
  let status = null;        // editor_status; null until it answered
  let opening = false;      // an Open click is on its way to Rust
  let error = '';
  let profile = '';

  function draw() {
    if (gone) return;
    const view = editorView({ status, job: store.state.editorJob, open: store.state.editorOpen, opening, gameBusy: isGameBusy(store.state) });
    const title = profile ? t('Edit save: {name}', { name: profile }) : t('Save Editor');
    const failed = error
      ? problem({ tone: 'danger', icon: 'circle-x', title: t('Save Editor'), body: error, cls: 'saves-banner', id: 'ed-error' })
      : '';
    const about = `<p class="saves-note">${esc(t('Pokopia Editor by cycalo is downloaded from GitHub the first time and updates by itself after that.'))}${
      status?.installed ? ` <span class="num" id="ed-version">${esc(status.installed)}</span>` : ''}</p>`;
    let main;
    if (view.kind === 'loading') {
      main = `<p class="saves-empty">${esc(t('Loading'))}</p>`;
    } else if (view.kind === 'unsupported') {
      main = problem({ tone: 'info', title: t('Save Editor'), body: t('The save editor has no version for this system.'), cls: 'saves-banner', id: 'ed-unsupported' });
    } else if (view.kind === 'download') {
      main = `<div class="task-block" id="ed-download">
        <p class="task-pc num">${view.pct == null ? '…' : `${view.pct}%`}</p>
        ${progress(view.pct, { label: t('Downloading the save editor') })}
        <p class="task-msg">${esc(t('Downloading the save editor'))}</p>
        <div class="acts">${button(t('Cancel'), { variant: 'sm', id: 'ed-cancel' })}</div>
      </div>`;
    } else if (view.kind === 'open') {
      main = problem({ tone: 'info', title: t('Save Editor'), body: t('The save editor is open. Save your changes there and close it first.'), cls: 'saves-banner', id: 'ed-running' });
    } else {
      main = `<p class="saves-note">${esc(t('The save editor opens in its own window with this save. A backup is made first.'))}</p>
        <div class="acts">
          ${button(view.download ? t('Download and open') : t('Open the save editor'), {
            variant: 'primary', icon: view.download ? 'download' : 'pencil', id: 'ed-open', busy: opening, disabled: view.disabled,
            reason: view.gameBusy ? t('The game must be closed.') : opening ? t('One moment') : '',
          })}
          ${button(t('Open on GitHub'), { variant: 'sm', icon: 'external-link', id: 'ed-project' })}
        </div>
        ${view.gameBusy ? `<p class="disabled-why">${esc(t('The game must be closed.'))}</p>` : ''}`;
    }
    el.innerHTML = `<div class="one"><section id="save-editor">
      <h2 class="page-title" id="ed-title">${esc(title)}</h2>
      ${failed}${main}${view.kind === 'unsupported' ? '' : about}
    </section></div>`;
  }

  async function refresh() {
    try {
      const s = await api.editorStatus();
      if (gone) return;
      status = s;
      store.patch({ editorOpen: s.open, editorJob: s.job ?? null }, 'editor');
    } catch (e) {
      error = errText(e);
    }
    draw();
  }

  async function open() {
    if (opening) return;
    opening = true;
    error = '';
    draw();
    try {
      await api.editorOpen();
    } catch (e) {
      error = errText(e);
    }
    opening = false;
    await refresh();
  }

  const onClick = (e) => {
    const id = e.target.closest('button')?.id;
    if (id === 'ed-open') open();
    else if (id === 'ed-cancel') api.editorCancel().catch((err) => toast(errText(err), 'error'));
    else if (id === 'ed-project') api.openLink({ url: PROJECT_URL }).catch((err) => toast(errText(err), 'error'));
  };
  el.addEventListener('click', onClick);

  let wasBusy = null;
  ctx?.on?.((s, why) => {
    const busy = isGameBusy(s);
    if (why === 'editor' || busy !== wasBusy) draw();
    wasBusy = busy;
  });

  draw();
  api.profilesList().then((p) => { profile = activeProfileName(p); draw(); }, () => {});
  await refresh();

  return () => {
    gone = true;
    el.removeEventListener('click', onClick);
  };
}
