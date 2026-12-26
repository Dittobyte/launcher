// SPDX-License-Identifier: GPL-3.0-or-later
//! The launcher's own update, on its own version and its own releases (`Dittobyte/launcher`), whatever version of a game is installed.
//! update_schedule.rs asks at every start and every five minutes; the player installs it with one press. The package holds only the
//! launcher's files (release_names.rs), so no game is built again and no shader, save or setting is touched.

use tauri::AppHandle;

use crate::error::CmdError;
use crate::release_names::{Product, Suffixes};
use crate::releases;
use crate::states::UpdateArg;
use crate::update_check::{check_latest_with, CheckFailure, CheckOutcome, LiveTransport};
use crate::update_run::{self, Plan};
use crate::update_schedule::{latest_target, wall_secs};
use crate::{update, update_cmds};

/// The running launcher's version when it updates itself. None: a dev build, or an install RecompLauncher keeps (managed.rs).
fn own_version(app: &AppHandle) -> Option<String> {
    let version = app.package_info().version.to_string();
    (!crate::managed::by_recomplauncher() && !releases::is_dev_version(&version)).then_some(version)
}

pub fn check(app: &AppHandle) -> Result<CheckOutcome, CheckFailure> {
    let Some(version) = own_version(app) else {
        return Ok(CheckOutcome::UpToDate { latest_tag: String::new() });
    };
    check_latest_with(&mut LiveTransport::new(&version), Product::Launcher, &version, Suffixes::HERE, wall_secs())
}

/// Installs the launcher update the last check found and restarts into it. Progress and errors as `install_update`'s
/// ("update-progress"): one update runs at a time, whichever product it is.
#[tauri::command]
pub async fn install_launcher_update(app: AppHandle, state: UpdateArg<'_>) -> Result<(), CmdError> {
    let st = state.inner().clone();
    let job = move || {
        let plan = || {
            let from = own_version(&app).ok_or("This build does not update itself.")?;
            let target = latest_target(Product::Launcher, &from).ok_or("No update is available right now.")?;
            Ok(Plan { from, target, older: false, code: Box::new(update::NoGameCode) })
        };
        update_run::run(&app, &st, &plan, false)
    };
    tauri::async_runtime::spawn_blocking(job).await.map_err(|e| e.to_string())?.map_err(update_cmds::update_error)
}
