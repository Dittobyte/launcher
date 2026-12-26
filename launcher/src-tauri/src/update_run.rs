// SPDX-License-Identifier: GPL-3.0-or-later
//! One update from the press to the restart, for Recompia (update_cmds.rs) and for the launcher itself (launcher_update.rs): what has
//! to be idle, the swap (update.rs), the restart and the way back when the launcher does not start.

use std::path::Path;
use tauri::{AppHandle, Emitter, Manager};

use crate::config::{config_path, game_dir};
use crate::guard::{ensure_idle, Need};
use crate::paths::{exe_dir, launcher_path};
use crate::relay_cmds::stop_relay;
use crate::release_names::Product;
use crate::releases::Target;
use crate::states::States;
use crate::{rollback, setuplog, update};

/// What to install, decided once the update is claimed.
pub struct Plan {
    /// the version that is replaced
    pub from: String,
    pub target: Target,
    /// an older build than the installed one: the player's data is copied first
    pub older: bool,
    pub code: Box<dyn update::GameCode>,
}

/// An update, with its phases and its error in setup.log: otherwise the error lives only in the dialog, and a player's report of it
/// comes with a setup.log that ends at the last update that worked.
pub fn run(app: &AppHandle, st: &update::UpdateState, plan: &dyn Fn() -> Result<Plan, String>, play_after: bool) -> Result<(), String> {
    let started = std::time::Instant::now();
    let log = setuplog::SetupLog::open(&game_dir(app));
    let r = steps(app, st, plan, play_after, &log);
    if let Err(e) = &r {
        log.line(&format!("=== Update stopped: {e}"));
        let cancelled = e == update::CANCELLED;
        crate::notify::task_ended(app, "Dittobyte", "The update did not finish.", "", started.elapsed(), true, cancelled);
    }
    r
}

/// Work of the other games and of the co-op host that the restart at the end would cut off or lose track of.
fn other_work(app: &AppHandle) -> Option<String> {
    crate::zonith_cmds::busy_reason()
        .or_else(crate::crest_cmds::busy_reason)
        .or_else(crate::ceus_cmds::busy_reason)
        .map(String::from)
        .or_else(|| crate::world_server::is_running(app.world_server().inner()).then(|| "A co-op world server is running. Stop it first, then update.".into()))
        .or_else(|| crate::window::editor_dirty().then(|| crate::window::EDITOR_UNSAVED.into()))
}

fn steps(app: &AppHandle, st: &update::UpdateState, plan: &dyn Fn() -> Result<Plan, String>, play_after: bool, log: &setuplog::SetupLog) -> Result<(), String> {
    let _claim = st.claim().ok_or("An update is already running.")?;
    let awake = crate::keep_awake::hold("Updating Dittobyte");
    st.set_play_after(play_after);
    // Set up builds in the game folder the update prepares in. The game may run: the update downloads and prepares meanwhile, and
    // waits for it to close before files move (`busy`, asked until then)
    const SETUP_RUNS: &str = "Setup is running. Pause it first, then update.";
    if let Some(why) = other_work(app) {
        return Err(why);
    }
    ensure_idle(app, &[Need::Setup(SETUP_RUNS)])?;
    // asked until the files move: a game or world server may be started while the update downloads
    const GAME_RUNS: &str = "The game is running. Close it first, then update.";
    let busy = || {
        ensure_idle(app, &[Need::Setup(SETUP_RUNS), Need::Game(GAME_RUNS)])
            .err()
            .or_else(|| other_work(app))
            .or_else(|| app.world_server().any_client_running().then(|| GAME_RUNS.into()))
    };
    let Plan { from, target, older, code } = plan()?;
    let paths = update::Paths {
        install: exe_dir(),
        launcher: launcher_path().ok_or("Could not find the launcher's own file.")?,
        game_dir: game_dir(app),
    };
    log.line(&format!("=== Update of {} from v{from} to {}: started in {}", target.product.title(), target.tag, paths.install.display()));
    // one line per phase; the game build's own steps go to the log through GameStep
    let mut phase = String::new();
    let mut report = |p: update::Progress| {
        if p.phase != phase {
            phase.clone_from(&p.phase);
            log.line(&format!("update: {phase}"));
        }
        let _ = app.emit("update-progress", p);
    };
    // an older build: the player's data is copied first (rollback.rs), after the download and right before the files move; if the copy
    // cannot be made nothing is replaced
    let config_dir = config_path(app).ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
    let ready = || -> Result<(), String> {
        if older {
            rollback::backup(&paths.game_dir, &config_dir, &target.tag)?;
        }
        Ok(())
    };
    let started = std::time::Instant::now();
    let session = update::install(&target, &paths, st, &mut report, &update::Steps { busy: &busy, ready: &ready, code: &*code })?;
    crate::notify::task_ended(app, "Dittobyte", "Updated to {name}.", &updated_name(&target), started.elapsed(), false, false);
    report(update::Progress::of("restart", "", 0, 1));
    stop_relay(app);
    crate::single_instance::release();
    // the launcher: where the running one was, or its own name beside it after an update across the release rename
    if let Err(e) = update::relaunch(session.launcher(), &paths.install, target.product, st.play_after()) {
        return Err(match session.rollback(&*code) {
            Ok(()) => format!("The new launcher did not start ({}). The update was undone.", e),
            Err(left) => format!("The new launcher did not start ({}). {}", e, left),
        });
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.hide();
    }
    session.finish(&*code);
    drop(awake);
    crate::single_instance::spawn_exit_watchdog();
    app.exit(0);
    Ok(())
}

/// What the notification calls the new version: the tag for Recompia, as before; the launcher by name.
fn updated_name(t: &Target) -> String {
    match t.product {
        Product::Recompia => t.tag.clone(),
        Product::Launcher => format!("{} {}", t.product.title(), t.tag.trim_start_matches(['v', 'V'])),
    }
}
