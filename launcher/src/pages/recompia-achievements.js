// Recompia Achievements sub-page (from Overview > At a glance > Achievements).
import { t } from '../i18n.js';
import { mountStub } from './_stub.js';

export function render(host, ctx) {
  return mountStub(host, ctx, { title: t('Achievements') });
}
