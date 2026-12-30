// The texts of "Report a bug" inside the game, in the player's language. The game reads them from a file (src-tauri/src/report_game.rs),
// because it has no translations of its own; the keys are the game's (runtime/src/gfx/play/play_report.cpp).
import { t } from './i18n.js';

export const reportTexts = () => ({
  title: t('Report a bug'),
  about: t('This sends your line, the logs, the game settings and facts about this PC (system, graphics card) to the developers. Names, room codes and IP addresses are taken out first.'),
  again: t('Press {key} again for the settings.'),
  guide: t('In a few words: what happened, and where?'),
  send: t('Send'),
  picture: t('Add a picture of the game'),
  sending: t('Sending the report...'),
  sent: t('Report {number} was sent. Thank you.'),
  kept: t('There is no connection right now. The report is sent later.'),
  closed: t('The report is sent when the launcher is open.'),
  saved: t('The report could not be sent. The logs are saved in {path}.'),
  failed: t('The report could not be sent.'),
});
