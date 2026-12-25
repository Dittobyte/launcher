// Launcher settings page: Language, Account, Steam, launcher options, About and Licences (stub).
import { t } from '../i18n.js';
import { mountStub } from './_stub.js';

export function render(host, ctx) {
  return mountStub(host, ctx, { title: t('Launcher settings') });
}
