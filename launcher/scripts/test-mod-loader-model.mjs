// Pure unit tests for src/mod-loader-model.js (no DOM, no Tauri).
// Run: node scripts/test-mod-loader-model.mjs   (from launcher/)
import assert from 'node:assert/strict';
import {
  DISMISSED_KEY,
  hasModLoaderPrompt,
  isDismissed,
  loaderRowView,
  loadersForGame,
  loaderUpdatedText,
  modLoaderNoticesFor,
  modLoaderTaskFor,
  promptableLoaders,
  readDismissed,
  saveDismissed,
} from '../src/mod-loader-model.js';

function memoryStorage() {
  const m = new Map();
  return {
    getItem: (k) => (m.has(k) ? m.get(k) : null),
    setItem: (k, v) => m.set(k, String(v)),
  };
}

const COMPONENTS = [
  {
    id: 'modtopia',
    game_id: 'recompia',
    name: 'Modtopia',
    applicable: true,
    installed_version: '0.13.0',
    available_version: '0.14.0',
    available_tag: 'v0.14.0',
    release_url: 'https://github.com/Dittobyte/modtopia/releases/tag/v0.14.0',
    state: 'available',
    pct: null,
    error: null,
  },
  {
    id: 'ceus-modloader',
    game_id: 'ceus',
    name: 'Ceus Mod Loader',
    applicable: true,
    installed_version: '0.1.0',
    available_version: '0.2.0',
    available_tag: 'modloader-v0.2.0',
    release_url: 'https://github.com/Dittobyte/Ceus/releases/tag/modloader-v0.2.0',
    state: 'updating',
    pct: 62.4,
    error: null,
  },
  {
    id: 'hidden-loader',
    game_id: 'crest',
    name: 'Crest Loader',
    applicable: false,
    installed_version: null,
    available_version: '0.1.0',
    state: 'available',
  },
];

// 1. Applicable filtering per game
assert.equal(loadersForGame(COMPONENTS, 'recompia').length, 1);
assert.equal(loadersForGame(COMPONENTS, 'ceus').length, 1);
assert.equal(loadersForGame(COMPONENTS, 'crest').length, 0, 'inapplicable loader is hidden');

// 2. Live task descriptor while updating
const ceusTask = modLoaderTaskFor({ components: COMPONENTS }, 'ceus');
assert.deepEqual(ceusTask, { kind: 'mod-loader', label: 'Updating Ceus Mod Loader', pct: 62, tab: 'mods' });
assert.equal(modLoaderTaskFor({ components: COMPONENTS }, 'recompia'), null);

// 3. Manual update prompt, "Later" dismissal, and reappearing on next version
const storage = memoryStorage();
assert.deepEqual(readDismissed(storage), {});
assert.equal(hasModLoaderPrompt({ components: COMPONENTS, componentDismissed: {} }, 'recompia'), true);
assert.equal(hasModLoaderPrompt({ components: COMPONENTS, componentDismissed: {} }, 'ceus'), false);

const dismissed = saveDismissed('modtopia', '0.14.0', storage);
assert.equal(isDismissed('modtopia', '0.14.0', dismissed), true);
assert.equal(isDismissed('modtopia', '0.15.0', dismissed), false, 'next version reappears automatically');
assert.deepEqual(JSON.parse(storage.getItem(DISMISSED_KEY)), { modtopia: '0.14.0' });
assert.equal(hasModLoaderPrompt({ components: COMPONENTS, componentDismissed: dismissed }, 'recompia'), false);
assert.equal(promptableLoaders({ components: COMPONENTS, componentDismissed: dismissed }, 'recompia').length, 0);

const nextVersion = [{ ...COMPONENTS[0], available_version: '0.15.0' }];
assert.equal(hasModLoaderPrompt({ components: nextVersion, componentDismissed: dismissed }, 'recompia'), true);

// 4. Notices carry Update, What changed, and Later
let updated = '';
let opened = '';
let later = '';
const notices = modLoaderNoticesFor(
  { components: COMPONENTS, componentDismissed: {} },
  'recompia',
  {
    onUpdate: (c) => { updated = c.id; },
    onWhatChanged: (c) => { opened = c.release_url; },
    onLater: (c) => { later = c.available_version; },
  },
);
assert.equal(notices.length, 1);
assert.equal(notices[0].text, 'Modtopia 0.14.0 is available');
assert.equal(notices[0].actionLabel, 'Update');
assert.equal(notices[0].secondaryLabel, 'What changed');
assert.equal(notices[0].dismissLabel, 'Later');
notices[0].action();
notices[0].secondaryAction();
notices[0].onDismiss();
assert.equal(updated, 'modtopia');
assert.equal(opened, 'https://github.com/Dittobyte/modtopia/releases/tag/v0.14.0');
assert.equal(later, '0.14.0');

// 5. Completed update message
assert.equal(
  loaderUpdatedText({ name: 'Ceus Mod Loader', from: '0.1.0', to: '0.2.0' }),
  'Ceus Mod Loader updated: 0.1.0 to 0.2.0',
);
assert.equal(
  loaderUpdatedText({ name: 'Modtopia', from: null, to: '0.14.0' }),
  'Modtopia updated to 0.14.0',
);

// 6. Row view states
const vAvail = loaderRowView(COMPONENTS[0], { gameBusy: false });
assert.equal(vAvail.versionText, 'Version 0.13.0');
assert.equal(vAvail.showUpdate, true);
assert.equal(vAvail.canCheck, true);

const vUpd = loaderRowView(COMPONENTS[1], { gameBusy: false });
assert.equal(vUpd.updating, true);
assert.equal(vUpd.pct, 62);
assert.equal(vUpd.canCheck, false);

const vFail = loaderRowView({ ...COMPONENTS[0], state: 'failed', error: 'Checksum mismatch' }, { gameBusy: false });
assert.equal(vFail.showTryAgain, true);
assert.equal(vFail.retryAction, 'update');
assert.equal(vFail.errorText, 'Checksum mismatch');

const vCheckFail = loaderRowView({ ...COMPONENTS[0], state: 'check_failed', available_version: null, error: 'Could not reach GitHub' }, { gameBusy: false });
assert.equal(vCheckFail.statusText, 'Could not check for updates');
assert.equal(vCheckFail.showTryAgain, true);
assert.equal(vCheckFail.retryAction, 'check');
assert.equal(vCheckFail.showCheckNow, false);
assert.equal(vCheckFail.showUpdate, false);
assert.equal(vCheckFail.errorText, '');

const vCheckFailKnown = loaderRowView({ ...COMPONENTS[0], state: 'check_failed', error: 'Could not reach GitHub' }, { gameBusy: false });
assert.equal(vCheckFailKnown.statusText, 'Modtopia 0.14.0 is available · Could not check for updates');
assert.equal(vCheckFailKnown.showUpdate, true);
assert.equal(vCheckFailKnown.showWhatChanged, true);
assert.equal(vCheckFailKnown.showTryAgain, true);
assert.equal(vCheckFailKnown.retryAction, 'check');
assert.equal(hasModLoaderPrompt({ components: [{ ...COMPONENTS[0], state: 'check_failed' }], componentDismissed: {} }, 'recompia'), true);
assert.equal(hasModLoaderPrompt({ components: [{ ...COMPONENTS[0], state: 'check_failed', available_version: null }], componentDismissed: {} }, 'recompia'), false);

const vDef = loaderRowView({ ...COMPONENTS[0], state: 'deferred' }, { gameBusy: true });
assert.equal(vDef.statusText, 'Update waiting until the game closes');

const vOk = loaderRowView({ ...COMPONENTS[0], state: 'up_to_date', available_version: null }, { gameBusy: false });
assert.equal(vOk.statusText, 'Up to date');
assert.equal(vOk.showUpdate, false);

console.log('test-mod-loader-model passed');
