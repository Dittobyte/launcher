# Page module guide

How every tab and sub-page under `launcher/src/pages/` plugs into the Marquee shell.

## Signature

A page module exports one function, `render(host, ctx)`, and optionally returns a cleanup function:

```js
import { t } from '../i18n.js';
import { button, esc } from '../ui/index.js';

export function render(host, ctx) {
  host.innerHTML = `<div class="one"><section>
    <h2>${esc(t('My page'))}</h2>
    <div id="body"></div>
  </section></div>`;

  const body = host.querySelector('#body');
  const patch = (s) => { /* update only changed nodes */ };

  ctx.on(patch);
  patch(ctx.state);

  const onClick = (e) => { /* delegate on host */ };
  host.addEventListener('click', onClick);

  return () => {
    host.removeEventListener('click', onClick);
  };
}
```

## Registering a page

- **Game tab or sub-page:** import the module in `src/games/<id>.js` and list it in `overview` or `pages[id] = { title, parentTab?, mod }`. Tabs appear in `tabs(state, mode)`. Sub-pages name their `parentTab` (for the Back link).
- **Launcher settings:** edit `src/pages/launcher-settings.js` directly.
- Never hardcode a game id in `src/shell/`. All per-game behaviour belongs in `src/games/<id>.js` and its page modules.

## `ctx` properties

| Property | Purpose |
|---|---|
| `ctx.game` | Active game descriptor (`null` on Launcher settings) |
| `ctx.tab` | Active tab id (`'overview'`, `'mods'`, `'saves'`, `'settings'`) |
| `ctx.subpage` | Active sub-page id or `null` |
| `ctx.params` | Parameters passed to `openSubpage(id, params)` (default `{}`) |
| `ctx.mode` | Active game mode (`'solo'` / `'coop'`) or `null` |
| `ctx.state` | Live getter for `store.state` (read-only) |
| `ctx.on(fn)` | Subscribe `fn(state, why)` to `store`; auto-cleaned when leaving |
| `ctx.openTab(tabId)` | Switch to another tab of the active game |
| `ctx.openSubpage(id, params)` | Open a sub-page inside the tab (saves focus and scroll) |
| `ctx.openLauncher(section)` | Open Launcher settings |
| `ctx.openGame(gameId, opts)` | Switch to another game |
| `ctx.back()` | Go back and restore previous focus and scroll |
| `ctx.notice(item)` | Raise a dismissible notice `{ id, icon, text, actionLabel, action, onDismiss }` on Overview |
| `ctx.dismissNotice(id)` | Dismiss an Overview notice |

## Updating without losing focus, scroll or typed text

Events arrive many times a second during setup, updates and shader packing.

1. Mount static markup (`<input>`, `<select>`, section containers) once inside `render()`.
2. On `ctx.on(patch)`, update only text/attributes or compare cached HTML (`if (node.dataset.html !== html)`) before replacing a small sub-container.
3. Never replace `host.innerHTML` or an ancestor of a focused input inside a subscriber.
4. Put stable `data-focus-key="..."` attributes on navigation buttons so `router.back()` returns focus to the exact button that opened a sub-page.

## Controls, notices and styles

- Import UI primitives from `../ui/index.js` (`button`, `iconButton`, `row`, `toggleSwitch`, `segmented`, `select`, `stepper`, `slider`, `textField`, `progress`, `steps`, `confirm`, `toast`, `icon`, `esc`).
- Use `toast(msg, 'ok' | 'error')` for short transient feedback, `ctx.notice(...)` for dismissible Overview notices, and `confirm(...)` only for actions that cannot be undone.
- Always pass `reason` when disabling a control so players know why it is disabled.
- Put page-specific CSS in `src/style/<area>.css` using tokens from `src/style/tokens.css`, and import it from your page module (or `main.js` if shared). Never invent new accent colours or drop below 13px text / 36px target height.
- Call Rust only through `../api.js`, never `invoke()` directly. Keep pure logic in `*-model.js`.
