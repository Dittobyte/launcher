// Recompia Settings tab: searchable game settings and Files (stub).
import { t } from '../i18n.js';
import { mountStub } from './_stub.js';

export function render(host, ctx) {
  return mountStub(host, ctx, {
    title: t('Settings'),
    links: [
      { label: t('Repair and reset'), subpage: 'repair' },
      { label: t('Choose game files'), subpage: 'setup' },
    ],
  });
}
