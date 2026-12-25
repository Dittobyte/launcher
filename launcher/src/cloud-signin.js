// The online account logic: reading state, remembering Skip, and following a sign-in while it waits.
// What each state means is cloud-signin-model.js; the work is cloud_signin.rs (a sign-in runs there on a thread of its own,
// and Launcher settings > Account reads its state about once a second while it waits). Leaving while it waits stops the sign-in.
import { api } from './api.js';
import { errText, toast } from './ui/index.js';
import { welcomeAtStart } from './cloud-signin-model.js';

/** The sign-in state, or null when the launcher cannot say. */
export const readAccount = () => api.cloudSigninState().catch((e) => { console.warn('cloud_signin_state', e); return null; });

/** Skip, remembered per install (launcher.json signin_skipped), and forgotten at the next sign-in or sign-out. */
export async function rememberSkip(on) {
  try {
    const cfg = await api.getConfig();
    if (!!cfg.signin_skipped !== on) await api.saveConfig({ config: { ...cfg, signin_skipped: on } });
  } catch (e) {
    console.warn('signin_skipped', e);
  }
}

/**
 * Whether an account notice is owed (welcomeAtStart). A device signed in some other way (the gateway's own signin)
 * forgets an old Skip here.
 */
export async function welcomeOwed() {
  const st = await readAccount();
  if (!st) return false;
  let skipped;
  try {
    skipped = !!(await api.getConfig()).signin_skipped;
  } catch (e) {
    console.warn('get_config', e);
    return false;
  }
  if (st.state === 'signed_in' && !st.needs_passkey && skipped) rememberSkip(false);   // a Skip of the new-passkey notice stays
  return welcomeAtStart(st, skipped);
}

/**
 * Follows a sign-in for Launcher settings > Account: hands every state to `take`, reading it again about once a second while it
 * waits and every 5 s otherwise. run(what): does `what` (start, stop, sign out), takes its answer, reads again. stop(): no more, and
 * a sign-in that waits is stopped, including one whose start answers only after that.
 */
export function follow(take) {
  const cancel = () => api.cloudSigninCancel().catch((e) => console.warn('cloud_signin_cancel', e));
  let timer = 0;
  let on = true;
  let last = null;
  const got = (st) => {
    last = st;
    if (on) take(st);
  };
  const poll = async () => {
    clearTimeout(timer);
    try {
      got(await api.cloudSigninState());
    } catch (e) {
      console.warn('cloud_signin_state', e);
    }
    if (on) timer = setTimeout(poll, last?.state === 'waiting' ? 1000 : 5000);
  };
  return {
    poll,
    async run(what) {
      try {
        const st = await what();
        if (!on && st?.state === 'waiting') cancel();
        got(st);
      } catch (e) {
        toast(errText(e), 'error');
      }
      if (on) poll();
    },
    stop() {
      on = false;
      clearTimeout(timer);
      if (last?.state === 'waiting') cancel();
    },
    get state() {
      return last;
    },
  };
}
