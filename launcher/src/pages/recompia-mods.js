// Recompia Mods tab: Installed, Browse, Built in (stub).
import { t } from '../i18n.js';
import { mountStub } from './_stub.js';

export function render(host, ctx) {
  return mountStub(host, ctx, { title: t('Mods') });
}
