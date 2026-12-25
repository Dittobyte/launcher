// Crest Settings tab (stub; avoids colliding with legacy pages/crest-settings.js).
import { t } from '../i18n.js';
import { mountStub } from './_stub.js';

export function render(host, ctx) {
  return mountStub(host, ctx, { title: t('Settings') });
}
