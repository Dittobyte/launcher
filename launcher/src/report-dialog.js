// "Report a bug": one line from the player, then the launcher sends it with the logs (src-tauri/src/report.rs). Every place that reports a
// Recompia problem comes through here. A build that cannot send, or a report GitHub refuses, goes the way it went before: `fallback`.
import { api } from './api.js';
import { t } from './i18n.js';
import { BUG_CHOOSE_URL, REPORT_URL } from './launcher-settings-model.js';
import { askText, errText, toast } from './ui/index.js';

const TEXT_MAX = 300;   // report.rs TEXT_MAX
const TEXT_MIN = 4;     // a letter typed to get past the window helps nobody

/** Asks for the line and sends it. `crash`: from the message after a crash, so the same crash is counted, not opened twice. */
export async function reportBug({ crash = false, fallback }) {
  if ((await api.reportReady().catch(() => false)) !== true) return fallback();
  const text = await askText({
    title: t('Report a bug'),
    body: t('This sends your line, the logs, the game settings and facts about this PC (system, graphics card) to the developers. Names, room codes and IP addresses are taken out first.'),
    label: t('What went wrong?'),
    ok: t('Send'),
    max: TEXT_MAX,
    min: TEXT_MIN,
    placeholder: t('In a few words: what happened, and where?'),
    required: true,
    requiredReason: t('In a few words: what happened, and where?'),
  });
  if (text === null) return undefined;
  toast(t('Sending the report...'));
  try {
    const { state, number } = await api.sendReport({ text, crash });
    if (state === 'sent') return toast(t('Report {number} was sent. Thank you.', { number }), 'ok');
    if (state === 'kept') return toast(t('There is no connection right now. The report is sent later.'), 'ok');
  } catch (e) {
    toast(errText(e), 'error');
  }
  return fallback();
}

/** Opens a link of a page; one of Recompia's two bug form links asks for a report instead when this build can send one. */
export function openLinkOrReport(url) {
  const open = () => api.openLink({ url }).catch((e) => toast(errText(e), 'error'));
  return url === REPORT_URL || url === BUG_CHOOSE_URL ? reportBug({ fallback: open }) : open();
}
