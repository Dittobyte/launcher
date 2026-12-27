// Recompia Save Editor sub-page: the active profile's save in Pokopia Editor (GPL-3.0, github.com/cycalo/Pokopia-Editor), which runs
// without a window. It brings its own page (`pages` message; loaded by editor-pages.js); one that does not is drawn here as a picture
// (editor-stage.js). Rust (editor_cmds.rs) unpacks and starts it and backs the save up first. The
// editor lives as long as this page: leaving it, or pressing Play, closes it, after a question when there are unsaved edits.
import '../style/saves.css';
import { Channel } from '@tauri-apps/api/core';
import { api } from '../api.js';
import { language, t } from '../i18n.js';
import { store } from '../store.js';
import { loadPages } from '../editor-pages.js';
import { mountStage } from '../editor-stage.js';
import { preparePercent, readMessage } from '../editor-stage-model.js';
import { isGameBusy } from '../saves-model.js';
import { button, confirm, errText, esc, problem, progress } from '../ui/index.js';

export async function render(el, ctx) {
  let gone = false;
  let stage = null;
  let run = 0;             // counts the starts: a message of an earlier editor is not this one's
  let running = false;
  let dirty = false;
  let waitsForGame = false;
  let pages = null;        // the editor's own page module, when it has one

  function stop() {
    stage?.dispose();
    stage = null;
    running = dirty = false;
  }

  /** A page instead of the editor. */
  function card({ tone = 'info', body, action = '' }) {
    if (gone) return;
    stop();
    el.innerHTML = `<div class="one">${problem({
      tone, icon: tone === 'danger' ? 'circle-x' : undefined, title: t('Save Editor'), body, cls: 'saves-banner', id: 'ed-card',
      actions: action ? button(action, { variant: 'primary', icon: 'pencil', id: 'ed-open' }) : '',
    })}</div>`;
    el.querySelector('#ed-open')?.addEventListener('click', start);
  }

  function wait(text, pct = null) {
    const box = el.querySelector('#ed-wait');
    if (!box) return;
    box.hidden = !text;
    if (!text) return;
    box.innerHTML = `<div class="task-block">
      <p class="task-pc num">${pct == null ? '…' : `${pct}%`}</p>
      ${progress(pct, { label: text })}
      <p class="task-msg">${esc(text)}</p>
      <p class="saves-note">${esc(t('Pokopia Editor by cycalo'))}</p>
    </div>`;
  }

  function onMessage(m) {
    if (m.t === 'pages') pages = m.module;
    else if (m.t === 'unpack') wait(t('Unpacking the save editor. This happens once per version.'));
    else if (m.t === 'prepare') wait(t("Making the editor's names and pictures from your game files. This happens once per version."), preparePercent(m));
    else if (m.t === 'starting') wait(t('Starting the save editor'));
    else if (m.t === 'ready') { if (pages) showPages(); else { wait(''); stage?.focus(); } }
    else if (m.t === 'edited') dirty = Boolean(m.edited);
    else if (m.t === 'ended') {
      if (m.error) card({ tone: 'danger', body: t('The save editor stopped: {error}', { error: errText(m.error) }), action: t('Open the save editor') });
      else card({ body: t('The save editor is closed.'), action: t('Open the save editor') });
    }
  }

  /** The editor's own page takes the place of its picture. */
  async function showPages() {
    const mine = run;
    try {
      const { mount } = await loadPages(pages);
      if (gone || mine !== run) return;
      stage?.dispose();
      wait('');
      stage = mount(el.querySelector('#ed-stage'));
      stage.focus();
    } catch (e) {
      if (gone || mine !== run) return;
      console.error('save editor pages', e);
      await close();
      card({ tone: 'danger', body: t('The save editor stopped: {error}', { error: errText(e) }), action: t('Try again') });
    }
  }

  async function start() {
    if (gone || running) return;
    if (isGameBusy(store.state)) {
      waitsForGame = true;
      return card({ body: t('The game is running. Close it first, then edit the save.') });
    }
    waitsForGame = false;
    pages = null;
    running = true;
    const mine = ++run;
    el.innerHTML = `<div class="ed-root"><div class="ed-stage" id="ed-stage"></div><div class="ed-wait" id="ed-wait"></div></div>`;
    const view = mountStage(el.querySelector('#ed-stage'), { label: t('Save Editor'), on: onMessage });
    stage = view;
    wait(t('Starting the save editor'));
    const page = new Channel();
    page.onmessage = (buffer) => {
      if (mine !== run || !stage) return;
      if (stage !== view) {              // the editor's own page takes everything; the launcher needs only these two
        const m = readMessage(buffer);
        if (m?.t === 'edited' || m?.t === 'ended') return onMessage(m);
      }
      stage.receive(buffer);
    };
    try {
      await api.editorOpen({ page, language });
    } catch (e) {
      if (mine === run && !gone) card({ tone: 'danger', body: errText(e), action: t('Try again') });
    }
  }

  /** Ends the editor and waits until its save is free. */
  async function close() {
    run++;
    stop();
    try { await api.editorClose(); } catch (e) { console.error('editor_close', e); }
  }

  ctx?.beforeLeave?.(async () => {
    if (dirty && !await confirm({
      title: t('Leave without saving?'),
      body: t('You have unsaved changes in the save editor. Leaving now will discard them. Your save on disk has not been changed.'),
      ok: t('Leave'),
      cancel: t('Cancel'),
      danger: true,
      focusCancel: true,
    })) return false;
    if (running) await close();
    return true;
  });

  ctx?.beforePlay?.(async (opts = {}) => {
    if (dirty) {
      if (opts.automatic) return false;
      if (!await confirm({
        title: t('Play with unsaved save edits?'),
        body: t('You have unsaved changes in the save editor. They are lost when the game starts.'),
        ok: t('Play anyway'),
        cancel: t('Cancel'),
        danger: true,
        focusCancel: true,
      })) return false;
    }
    if (running) {
      await close();
      card({ body: t('The save editor is closed.'), action: t('Open the save editor') });
    }
    return true;
  });

  ctx?.on?.((s) => { if (waitsForGame && !isGameBusy(s)) start(); });

  start();
  return () => {
    gone = true;
    if (running) close();
    else stop();
  };
}
