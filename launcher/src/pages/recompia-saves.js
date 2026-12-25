// Recompia Saves tab: profiles, import, backups (stub).
import { t } from '../i18n.js';
import { mountStub } from './_stub.js';

export function render(host, ctx) {
  return mountStub(host, ctx, {
    title: t('Saves'),
    links: [{ label: t('Save Editor'), subpage: 'save-editor' }],
  });
}
