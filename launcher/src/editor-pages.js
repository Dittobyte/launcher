// Loads the save editor's own page from the unpacked editor (editor_app.rs `editor-ui`) and gives it what it needs of the launcher:
// the controls, the translations and the way to its program. The page itself is Pokopia Editor's launcher/web.
import { convertFileSrc } from '@tauri-apps/api/core';
import { api } from './api.js';
import { t } from './i18n.js';
import * as ui from './ui/index.js';

const SCHEME = 'editor-ui';

/** Messages to the editor, in order: one call at a time, what comes meanwhile goes together. */
export function sender(input) {
  let waiting = [];
  let sending = false;
  return async (m) => {
    waiting.push(JSON.stringify(m));
    if (sending) return;
    sending = true;
    while (waiting.length) {
      const lines = waiting.join('\n');
      waiting = [];
      try { await input({ lines }); } catch { /* it has closed; the channel says so */ }
    }
    sending = false;
  };
}

/** `module`: the page module's path in the protocol. Returns { mount(root) }, once its styles are there too. */
export async function loadPages(module) {
  // convertFileSrc writes "/" as %2F; the module's own imports need the folders
  const url = convertFileSrc(module, SCHEME).replaceAll('%2F', '/');
  const [{ mount }] = await Promise.all([import(/* @vite-ignore */ url), styles(new URL('editor.css', url).href)]);
  const { button, iconButton, progress, select, slider, toast, toggleSwitch } = ui;
  const host = { ui: { button, iconButton, progress, select, slider, toast, toggleSwitch }, t, send: sender(api.editorInput) };
  return { mount: (root) => mount(root, host) };
}

function styles(href) {
  document.querySelectorAll('link[data-editor-ui]').forEach((l) => { if (l.href !== href) l.remove(); });
  if (document.querySelector('link[data-editor-ui]')) return null;
  return new Promise((done, failed) => {
    const l = Object.assign(document.createElement('link'), { rel: 'stylesheet', href, onload: done });
    l.onerror = () => { l.remove(); failed(new Error('editor.css')); };
    l.dataset.editorUi = '';
    document.head.append(l);
  });
}
