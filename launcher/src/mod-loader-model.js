// Pure logic for mod loader updates across every game (no DOM and no Tauri imports, so Node can test it).
import { t } from './i18n.js';

export const DISMISSED_KEY = 'modLoaderDismissed';

/** Reads `{ [componentId]: version }` dismissed via "Later" from storage. */
export function readDismissed(storage = globalThis.localStorage) {
  try {
    const raw = storage?.getItem?.(DISMISSED_KEY);
    if (!raw) return {};
    const parsed = JSON.parse(raw);
    return parsed && typeof parsed === 'object' && !Array.isArray(parsed) ? parsed : {};
  } catch {
    return {};
  }
}

/** Saves a dismissed version for `id` (hides that version until a newer one arrives). */
export function saveDismissed(id, version, storage = globalThis.localStorage) {
  if (!id || !version) return readDismissed(storage);
  const next = { ...readDismissed(storage), [id]: String(version) };
  try {
    storage?.setItem?.(DISMISSED_KEY, JSON.stringify(next));
  } catch { /* ignore */ }
  return next;
}

/** True when `version` of `id` was hidden with "Later". A newer version automatically shows again. */
export function isDismissed(id, version, dismissed = {}) {
  return !!(id && version && dismissed?.[id] === String(version));
}

/** Applicable mod loaders registered for `gameId`. */
export function loadersForGame(components, gameId) {
  if (!Array.isArray(components) || !gameId) return [];
  return components.filter((c) => c && c.applicable && c.game_id === gameId);
}

/** Live task descriptor for top bar / library when any loader for `gameId` is updating. */
export function modLoaderTaskFor(state, gameId) {
  const updating = loadersForGame(state?.components, gameId).find((c) => c.state === 'updating');
  if (!updating) return null;
  const pct = updating.pct == null ? null : Math.max(0, Math.min(100, Math.round(updating.pct)));
  return {
    kind: 'mod-loader',
    label: t('Updating {name}', { name: updating.name }),
    pct,
    tab: 'mods',
  };
}

/** Loaders for `gameId` that currently have a visible (not hidden by "Later") update prompt. */
export function promptableLoaders(state, gameId, dismissed = state?.componentDismissed) {
  return loadersForGame(state?.components, gameId).filter(
    (c) => (c.state === 'available' || c.state === 'check_failed')
      && c.available_version
      && !isDismissed(c.id, c.available_version, dismissed),
  );
}

/** True when a game should show the update mark for a waiting mod loader update. */
export function hasModLoaderPrompt(state, gameId, dismissed = state?.componentDismissed) {
  return promptableLoaders(state, gameId, dismissed).length > 0;
}

/** Overview / Mods page notice objects for waiting mod loader updates of `gameId`. */
export function modLoaderNoticesFor(state, gameId, { onUpdate, onWhatChanged, onLater } = {}) {
  return promptableLoaders(state, gameId).map((c) => ({
    id: `mod-loader:${c.id}:${c.available_version}`,
    icon: 'download',
    text: t('{name} {version} is available', { name: c.name, version: c.available_version }),
    actionLabel: t('Update'),
    action: () => onUpdate?.(c),
    secondaryLabel: c.release_url ? t('What changed') : '',
    secondaryAction: c.release_url ? () => onWhatChanged?.(c) : null,
    dismissLabel: t('Later'),
    onDismiss: () => onLater?.(c),
  }));
}

/** Toast and Activity message after a mod loader finishes updating. */
export function loaderUpdatedText(payload) {
  if (!payload?.name || !payload?.to) return '';
  return payload.from
    ? t('{name} updated: {from} to {to}', { name: payload.name, from: payload.from, to: payload.to })
    : t('{name} updated to {to}', { name: payload.name, to: payload.to });
}

/** View model for one mod loader row on a game's Mods page. */
export function loaderRowView(c, { gameBusy = false } = {}) {
  const versionText = c.installed_version ? t('Version {version}', { version: c.installed_version }) : '';
  const pct = c.pct == null ? null : Math.max(0, Math.min(100, Math.round(c.pct)));
  let statusText = '';
  let tone = 'normal';

  switch (c.state) {
    case 'checking':
      statusText = t('Checking');
      tone = 'busy';
      break;
    case 'updating':
      statusText = pct == null ? t('Updating {name}', { name: c.name }) : `${t('Updating {name}', { name: c.name })} · ${pct}%`;
      tone = 'busy';
      break;
    case 'available':
      statusText = c.available_version
        ? t('{name} {version} is available', { name: c.name, version: c.available_version })
        : t('Update available');
      tone = 'update';
      break;
    case 'deferred':
      statusText = t('Update waiting until the game closes');
      tone = 'info';
      break;
    case 'check_failed':
      statusText = c.available_version
        ? `${t('{name} {version} is available', { name: c.name, version: c.available_version })} · ${t('Could not check for updates')}`
        : t('Could not check for updates');
      tone = 'muted';
      break;
    case 'failed':
      statusText = t('Update failed');
      tone = 'error';
      break;
    case 'up_to_date':
      statusText = t('Up to date');
      tone = 'ok';
      break;
    default:
      statusText = '';
      break;
  }

  const busy = c.state === 'checking' || c.state === 'updating';
  const hasKnownUpdate = (c.state === 'available' || c.state === 'check_failed') && !!c.available_version;
  return {
    id: c.id,
    name: c.name,
    versionText,
    statusText,
    tone,
    pct,
    busy,
    updating: c.state === 'updating',
    canCheck: !busy,
    showCheckNow: c.state !== 'check_failed',
    showUpdate: (c.state === 'available' || hasKnownUpdate) && !gameBusy,
    showWhatChanged: !!c.release_url && (c.state === 'available' || hasKnownUpdate),
    updateDisabled: busy || gameBusy,
    showTryAgain: c.state === 'failed' || c.state === 'check_failed',
    retryAction: c.state === 'check_failed' ? 'check' : 'update',
    errorText: c.state === 'failed' ? (c.error || '') : '',
    releaseUrl: c.release_url || '',
    availableVersion: c.available_version || '',
  };
}
