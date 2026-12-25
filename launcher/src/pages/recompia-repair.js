// Recompia Repair sub-page (from Settings > Files).
import { t } from '../i18n.js';
import { mountStub } from './_stub.js';

export function render(host, ctx) {
  return mountStub(host, ctx, { title: t('Repair and reset') });
}
