// Pure view logic for the Ceus Mods page (Ceus Mod Loader). No DOM and no Tauri, so Node can test it.
import { t } from './i18n.js';

/** Normalizes the `ceus_mods` Rust reply (`{ loader_supported, mods }`). */
export function normalizeCeusMods(reply) {
  if (!reply || typeof reply !== 'object') {
    return { loaderSupported: true, mods: [] };
  }
  return {
    loaderSupported: reply.loader_supported !== false,
    mods: Array.isArray(reply.mods) ? reply.mods : [],
  };
}

/** Badges shown next to a Ceus mod's title. */
export function ceusModBadges(m) {
  const out = [];
  if (m?.error) out.push({ text: t('Problem'), kind: 'danger' });
  if (m?.has_code) {
    out.push(m.code_held
      ? { text: t('Code held'), kind: 'warn', icon: 'triangle-alert' }
      : { text: t('Contains code'), kind: 'warn', icon: 'code' });
  }
  if (m?.kind === 'romfs') out.push({ text: 'RomFS', kind: '' });
  return out;
}

/** Metadata summary parts for one Ceus mod row (version, authors, file count). */
export function ceusModMeta(m) {
  const parts = [];
  if (m?.version) parts.push(m.version);
  if (m?.authors) parts.push(t('By {authors}', { authors: m.authors }));
  if (typeof m?.files === 'number') parts.push(`${t('Files')} · ${m.files}`);
  return parts;
}

/** Explanation shown next to a code mod (installing never runs or allows code). */
export function ceusModCodeNote(m) {
  if (!m?.has_code) return '';
  if (m.code_held) {
    return t("This mod's code is held until you allow it in the game's Mods tab.");
  }
  return t("This mod brings code. Allow or manage it in the game's Mods tab.");
}

/** What the old-Ceus notice offers when the installed Ceus has no mod loader. */
export function oldCeusUpdateOffer(ceusState) {
  if (ceusState?.update && ceusState?.latest) {
    return { action: 'update-ceus', label: t('Update'), icon: 'download' };
  }
  return { action: 'check-ceus', label: t('Check for updates'), icon: 'refresh-cw' };
}
