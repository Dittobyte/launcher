// The world server's console: quick commands, its log and a line for commands. On the world's own page and, while a server runs, on the
// co-op Overview. Mounted once and patched in place, so polling never replaces the command line or moves the log's scroll position.
import '../style/worlds.css';
import { t } from '../i18n.js';
import { button, esc, patchHtml, toast } from '../ui/index.js';
import { copyWithFeedback } from './world-shared.js';
import { coopStore } from './world-state.js';

/** Fills `sectionEl` (a hidden <section>); `worldDir()` is the world the commands are for. `stop`: with a Stop server button, for a page that
 *  has none of its own (the page handles `data-world-common`). */
export function mountWorldConsole(sectionEl, worldDir, { stop = false } = {}) {
  sectionEl.innerHTML = `<h2>${esc(t('Server console'))}</h2>
    <p class="disabled-why" id="w-console-why" hidden></p>
    <div class="acts" id="w-console-acts"></div>
    <pre class="world-log selectable" id="ws-log"></pre>
    <div class="world-console-input">
      <input class="field mono" id="ws-cmd-input" type="text" placeholder="${esc(t('Type a console command (for example: help, list, save, backup)'))}" autocomplete="off" spellcheck="false" />
      ${button(t('Send'), { variant: 'sm', icon: 'send', id: 'ws-cmd-send', attrs: { 'data-w-act': 'send-cmd' } })}
    </div>`;
  const whyEl = sectionEl.querySelector('#w-console-why');
  const actsEl = sectionEl.querySelector('#w-console-acts');
  const logEl = sectionEl.querySelector('#ws-log');
  const inputEl = sectionEl.querySelector('#ws-cmd-input');
  const sendEl = sectionEl.querySelector('#ws-cmd-send');

  function updateLog(logTail) {
    const atBottom = logEl.scrollHeight - logEl.scrollTop - logEl.clientHeight < 24;
    const text = logTail.length ? logTail.join('\n') : t('No log output yet.');
    if (logEl.textContent !== text) {
      logEl.textContent = text;
      if (atBottom) logEl.scrollTop = logEl.scrollHeight;
    }
  }

  /** `live`: this world's server runs; without it the log can still be read and copied. */
  function draw({ show, live, stopping, logTail }) {
    sectionEl.hidden = !show;
    if (!show) return;
    const off = !live || stopping;
    const reason = !live ? t('Server stopped') : stopping ? t('Stopping...') : '';
    const busy = !!coopStore.state.busy;
    whyEl.textContent = reason;
    whyEl.hidden = !off;
    patchHtml(actsEl, [
      button(t('Players'), { variant: 'sm', icon: 'users', disabled: off, reason, attrs: { 'data-w-cmd': 'list' } }),
      button(t('Save'), { variant: 'sm', icon: 'save', disabled: off, reason, attrs: { 'data-w-cmd': 'save' } }),
      button(t('Backup'), { variant: 'sm', icon: 'file-archive', disabled: off, reason, attrs: { 'data-w-cmd': 'backup' } }),
      button(t('Gather logs'), { variant: 'sm', icon: 'file-text', disabled: off, reason, attrs: { 'data-w-cmd': 'gather-logs' } }),
      button(t('Copy log'), { variant: 'quiet sm', icon: 'copy', attrs: { 'data-w-act': 'copy-log' } }),
      stop && live ? button(stopping ? t('Stopping...') : t('Stop server'), {
        variant: 'danger sm', icon: 'square', disabled: off || busy, reason: reason || (busy ? t('One moment') : ''), attrs: { 'data-world-common': 'stop-server' },
      }) : '',
    ].join(''));
    updateLog(logTail ?? []);
    inputEl.disabled = off;
    sendEl.disabled = off;
  }

  async function send() {
    const line = inputEl.value.trim();
    if (!line) return;
    inputEl.value = '';
    await coopStore.sendCommand(line, worldDir());
  }

  const onClick = async (e) => {
    const cmdBtn = e.target.closest('[data-w-cmd]');
    if (cmdBtn && !cmdBtn.disabled) {
      await coopStore.sendCommand(cmdBtn.dataset.wCmd, worldDir());
      return;
    }
    const actBtn = e.target.closest('[data-w-act]');
    if (!actBtn || actBtn.disabled) return;
    if (actBtn.dataset.wAct === 'send-cmd') {
      await send();
    } else if (actBtn.dataset.wAct === 'copy-log') {
      const tail = coopStore.state.status?.logTail ?? [];
      if (!tail.length) return toast(t('No log output yet.'), 'error');
      await copyWithFeedback(actBtn, tail.join('\n'), t('Server log copied'));
    }
  };
  const onKeydown = (e) => {
    if (e.target !== inputEl || e.key !== 'Enter') return;
    e.preventDefault();
    send();
  };
  sectionEl.addEventListener('click', onClick);
  sectionEl.addEventListener('keydown', onKeydown);

  return {
    draw,
    dispose() {
      sectionEl.removeEventListener('click', onClick);
      sectionEl.removeEventListener('keydown', onKeydown);
    },
  };
}
