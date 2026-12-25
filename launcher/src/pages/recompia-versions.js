// Recompia Versions sub-page (from Overview > At a glance > Version).
import { t } from '../i18n.js';
import { mountStub } from './_stub.js';

export function render(host, ctx) {
  return mountStub(host, ctx, { title: t('Versions') });
}
