// Recompia Co-op World sub-page (from Co-op Overview > Worlds).
import { t } from '../i18n.js';
import { mountStub } from './_stub.js';

export function render(host, ctx) {
  const title = ctx?.params?.name || t('Worlds');
  return mountStub(host, ctx, { title });
}
