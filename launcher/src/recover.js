// Runtime recovery coordinator: persists crash streaks per game/version in localStorage
// and runs "Report this problem" (log bundle + folder + clean GitHub issue form URL).
import { api } from './api.js';
import { t } from './i18n.js';
import { PUBLIC_RELAY } from './linkplay-model.js';
import {
  clearEntry,
  getEntry,
  issueUrlFor,
  loadRecoveryStore,
  recordPlayExit,
  recordPlayFailure,
  recordPlayStart,
  saveRecoveryStore,
} from './recover-model.js';
import { reportBug } from './report-dialog.js';
import { errText, toast } from './ui/index.js';

let data = loadRecoveryStore();

function commit(next) {
  data = next;
  saveRecoveryStore(data);
}

export function reloadRecovery() {
  data = loadRecoveryStore();
  return data;
}

export function getRecoveryEntry(gameId, version) {
  return getEntry(data, gameId, version);
}

export function notePlayStart(gameId, version, step = 'retry', now = Date.now()) {
  commit(recordPlayStart(data, gameId, version, { step, now }));
}

export function notePlayFailure(gameId, version, step = 'retry') {
  commit(recordPlayFailure(data, gameId, version, { step }));
}

export function notePlayExit(gameId, version, { crashed = false, now = Date.now() } = {}) {
  commit(recordPlayExit(data, gameId, version, { crashed, now }));
}

export function resetRecovery(gameId, version) {
  commit(clearEntry(data, gameId, version));
}

/**
 * "Report this problem": Recompia's reports are sent by the launcher when this build can (report-dialog.js); every other one goes through
 * the game's issue form.
 */
export function reportProblem(gameId, { crash = false } = {}) {
  const fallback = () => openIssueForm(gameId);
  return gameId === 'recompia' ? reportBug({ crash, fallback }) : fallback();
}

/**
 * Makes the log bundle (Recompia, which also opens its folder) or opens the game folder (Zonith/Crest),
 * then opens that game's clean GitHub issue form URL with no personal data or paths in the address.
 */
async function openIssueForm(gameId) {
  const url = issueUrlFor(gameId);
  if (gameId === 'recompia') {
    try {
      const { path } = await api.saveLogBundle({ publicRelay: PUBLIC_RELAY });
      toast(t('Saved {path}. Attach it to your bug report.', { path }), 'ok');
    } catch (e) {
      toast(errText(e), 'error');
    }
  } else if (gameId === 'zonith') {
    await api.zonithOpenDir().catch(() => {});
  } else if (gameId === 'ceus') {
    await api.ceusOpenDir().catch(() => {});
  } else if (gameId === 'crest') {
    await api.crestOpenDir().catch(() => {});
  }
  try {
    await api.openLink({ url });
  } catch (e) {
    toast(errText(e), 'error');
  }
}
