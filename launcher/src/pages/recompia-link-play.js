// Recompia Link Play sub-page (from Co-op Overview).
import { t } from '../i18n.js';
import { mountStub } from './_stub.js';

export function render(host, ctx) {
  return mountStub(host, ctx, { title: t('Link Play') });
}
