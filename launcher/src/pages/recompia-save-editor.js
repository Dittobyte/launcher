// Recompia Save Editor sub-page (from Saves).
import { t } from '../i18n.js';
import { mountStub } from './_stub.js';

export function render(host, ctx) {
  return mountStub(host, ctx, { title: t('Save Editor') });
}
