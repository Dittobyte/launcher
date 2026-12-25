// Compatibility bridge for kept modules (store.js, crest-store.js, online.js, update-300.js, and unreplaced legacy pages).
// New code should import directly from './ui/index.js'.
import { esc, icon } from './ui/icons.js';

export { errCode, errText, esc, faIcon, icon } from './ui/icons.js';
export { toast } from './ui/toast.js';
export { askText, confirm, formDialog } from './ui/dialog.js';
export { select, slider } from './ui/controls.js';

const optionOf = (o) => (Array.isArray(o) ? { value: o[0], label: o[1] ?? o[0] } : typeof o === 'object' ? o : { value: o, label: o });
const named = (label) => (label ? `aria-label="${esc(label)}"` : 'aria-labelledby="@"');

let rowId = 0;

export function row(label, control) {
  const id = `row-${++rowId}`;
  const target = /<(?:input|select)\b[^>]*?\bid="([^"]+)"/.exec(control)?.[1];
  return `<div class="row">
    <label class="row-label" id="${id}" ${target ? `for="${target}"` : ''}>${esc(label)}</label>
    <div class="row-control">${control.replaceAll('aria-labelledby="@"', `aria-labelledby="${id}"`)}</div>
  </div>`;
}

export function group(title, rows) {
  return `<section class="group">
    ${title ? `<h2 class="group-title">${esc(title)}</h2>` : ''}
    <div class="rows">${rows.join('')}</div>
  </section>`;
}

export function segmented(name, opts, value, { label = '', disabled = false } = {}) {
  const items = opts.map(optionOf).map((o) => `<label>
      <input type="radio" name="${esc(name)}" value="${esc(o.value)}" ${String(o.value) === String(value) ? 'checked' : ''} ${disabled || o.disabled ? 'disabled' : ''} />
      <span>${o.icon ?? ''}${esc(o.label)}</span>
    </label>`);
  return `<div class="seg" role="radiogroup" ${named(label)}>${items.join('')}</div>`;
}

export function toggle(id, on, { label = '', disabled = false } = {}) {
  return `<span class="toggle">
    <input type="checkbox" role="switch" id="${esc(id)}" ${on ? 'checked' : ''} ${disabled ? 'disabled' : ''} ${label ? named(label) : ''} />
    <span class="track"></span>
  </span>`;
}

export function field(id, value, placeholder = '', { type = 'text', mono = false, label = '', disabled = false } = {}) {
  return `<input class="field ${mono ? 'mono' : ''}" type="${esc(type)}" id="${esc(id)}" value="${esc(value)}" placeholder="${esc(placeholder)}" spellcheck="false" autocomplete="off" ${disabled ? 'disabled' : ''} ${label ? named(label) : ''} />`;
}
