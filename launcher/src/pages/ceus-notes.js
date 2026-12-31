// Ceus Release Notes sub-page (delegates to shared gh-game-notes.js).
import { t } from '../i18n.js';
import { busy } from '../ceus-model.js';
import { ceusStore } from '../ceus-store.js';
import { renderGameNotes } from './gh-game-notes.js';

export function render(host, ctx) {
  return renderGameNotes(host, ctx, {
    name: 'Ceus Legends',
    status: (s) => s.ceus,
    busy,
    starting: (s) => s.ceusStarting,
    download: () => ceusStore.download(),
    refresh: () => ceusStore.refresh({ refresh: true }),
    notOut: t('Not available yet'),
  });
}
