// SPDX-License-Identifier: GPL-3.0-or-later
//! Recompia's update commands: the releases, the background check, one-click update, picking a build (releases.rs and update.rs hold
//! the logic). The launcher's own update is launcher_update.rs.

use tauri::AppHandle;

use crate::config::{config_path, load_config};
use crate::error::{self, CmdError};
use crate::release_names::{Product, Suffixes};
use crate::releases::{self, Channel};
use crate::states::{States, UpdateArg};
use crate::update_check::{check_latest_with, CheckFailure, CheckOutcome, LiveTransport};
use crate::update_game::GameStep;
use crate::update_run::{self, Plan};
use crate::update_schedule::{latest_target, wall_secs};
use crate::update;

/// The installed Recompia that updates compare with (recompia_version.rs), not the launcher's version. None: no package beside the
/// launcher, a dev build, or an install RecompLauncher keeps (managed.rs), which takes its updates from that launcher only.
pub fn update_version(app: &AppHandle) -> Option<String> {
    // The experiment installer owns this package. The legacy updater swaps
    // files beside the launcher, which would change the stable installation.
    if crate::experiments::active("recompia").is_some() {
        return None;
    }
    if crate::managed::by_recomplauncher() || releases::is_dev_version(&app.package_info().version.to_string()) {
        #[cfg(debug_assertions)]
        if let Ok(v) = std::env::var("PKP_LAUNCHER_UPDATE_CHECK_AS") {
            return Some(v); // debug builds only: pretend this is the installed version (dev builds otherwise skip the check)
        }
        return None;
    }
    crate::recompia_version::here()
}

/// The releases (releases.rs load_releases) from this session's copy, the network or the cache file.
pub fn releases_of(app: &AppHandle, refresh: bool) -> Vec<releases::GhRelease> {
    releases_for(app, refresh, Channel::parse(&load_config(app).channel))
}

/// The version the Update button compares with: None on Stable with a version the player picked (config.rs `picked_version`).
fn update_current(app: &AppHandle) -> Option<String> {
    let cfg = load_config(app);
    update_version(app).filter(|v| follows_latest(&cfg.channel, &cfg.picked_version, v))
}

/// Whether updates are offered: on Stable with Latest picked, and always on Experimental, where only the next build of the same test or
/// a newer stable release counts as one (releases.rs `follows_on`). A picked Stable version counts only while it is the version
/// installed (`installed`): a pick whose install never finished (the launcher was closed or crashed during it), or one an older launcher
/// updated away from (it knows no picks), is Latest again, so a player is never left on a pin they do not have.
pub fn follows_latest(channel: &str, picked: &str, installed: &str) -> bool {
    let bare = |v: &str| v.trim().trim_start_matches(['v', 'V']).to_string();
    Channel::parse(channel) == Channel::Experimental || (picked.trim().is_empty() || bare(picked) != bare(installed))
}

#[cfg(test)]
mod tests {
    use super::follows_latest;

    #[test]
    fn only_a_picked_stable_version_takes_no_updates() {
        assert!(follows_latest("stable", "", "0.15.1"), "Latest");
        assert!(follows_latest("", "", "0.15.1"), "no channel: Stable, Latest");
        assert!(follows_latest("testing", "", "0.16.0-beta.1"), "the retired Testing: Stable, Latest");
        assert!(!follows_latest("stable", "v0.15.0", "0.15.0"), "a picked version stays");
        assert!(!follows_latest("stable", " V0.15.0 ", "0.15.0"));
        assert!(follows_latest("stable", "v0.15.0", "0.15.1"), "a pick that is not installed (install cut off, or updated away) is Latest");
        assert!(follows_latest("experimental", "v0.16.0-beta.1", "0.16.0-beta.1"), "a tester hears of the next build of their test");
        assert!(follows_latest("experimental", "", "0.16.0-beta.1"));
    }
}

/// Recompia's patch notes and its update, if there is one. Never fails: an empty list at worst.
#[tauri::command]
pub async fn get_releases(app: AppHandle, refresh: Option<bool>) -> releases::Releases {
    tauri::async_runtime::spawn_blocking(move || releases::view_here(&releases_of(&app, refresh.unwrap_or(false)), update_current(&app).as_deref())).await.unwrap_or_default()
}

/// A build the player picked (releases.rs target_for_tag) instead of the newest newer one. `accepted`: the player confirmed the warning for
/// an older build (the dialogs ask; this side refuses without it).
pub struct Wanted {
    pub tag: String,
    pub channel: Channel,
    pub accepted: bool,
}

/// The update check on Experimental: `/releases/latest` knows no prereleases, so it reads the list.
fn check_experimental(app: &AppHandle, current: &str) -> Result<CheckOutcome, CheckFailure> {
    let cache = config_path(app).map(|p| p.with_file_name("releases.json")).unwrap_or_default();
    let list = releases::fetch_recent(&app.releases(), &cache, &app.package_info().version.to_string())?;
    Ok(releases::check_list(&list, current, Suffixes::HERE))
}

pub fn releases_for(app: &AppHandle, refresh: bool, channel: Channel) -> Vec<releases::GhRelease> {
    let cache = config_path(app).map(|p| p.with_file_name("releases.json")).unwrap_or_default();
    releases::load_releases(&app.releases(), &cache, &app.package_info().version.to_string(), refresh, channel)
}

fn all_releases_for(app: &AppHandle, refresh: bool, channel: Channel) -> Vec<releases::GhRelease> {
    let cache = config_path(app).map(|p| p.with_file_name("releases.json")).unwrap_or_default();
    releases::load_all_releases(&app.releases(), &cache, &app.package_info().version.to_string(), refresh, channel)
}

/// The background check of Recompia (update_schedule.rs): the newest release on Stable, the next build of the same test on Experimental.
pub fn check(app: &AppHandle) -> Result<CheckOutcome, CheckFailure> {
    let Some(installed) = update_version(app) else {
        return Ok(CheckOutcome::UpToDate { latest_tag: String::new() });
    };
    let cfg = load_config(app);
    if !follows_latest(&cfg.channel, &cfg.picked_version, &installed) {
        return Ok(CheckOutcome::NotFollowing);
    }
    if Channel::parse(&cfg.channel) == Channel::Experimental {
        return check_experimental(app, &installed);
    }
    let mut transport = LiveTransport::new(&app.package_info().version.to_string());
    check_latest_with(&mut transport, Product::Recompia, &installed, Suffixes::HERE, wall_secs())
}

/// Installs the update of Recompia, or the build the player picked (update_run.rs does the work).
fn run_update(app: &AppHandle, st: &update::UpdateState, wanted: Option<Wanted>, play_after: bool) -> Result<(), String> {
    if wanted.as_ref().is_some_and(|w| w.channel == Channel::Experimental) {
        return Err("Choose an experiment from the game's channel selector.".into());
    }
    let plan = || {
        let from = update_version(app).ok_or("This build does not update itself.")?;
        let (target, older) = match &wanted {
            None => {
                update_current(app).ok_or("Updates only come on Stable with Latest picked. To move to another version, pick it next to Play.")?;
                let t = latest_target(Product::Recompia, &from)
                    .or_else(|| releases::target_here(&releases_of(app, false), &from))
                    .ok_or("No update is available right now.")?;
                (t, false)
            }
            Some(w) => {
                let t = releases::target_for_tag_here(&all_releases_for(app, false, w.channel), &w.tag).ok_or("That build cannot be installed on this system.")?;
                (t, releases::check_pick(&from, &w.tag, w.accepted)?)
            }
        };
        if releases::Version::parse(&target.tag).is_none() || target.tag.contains('-') {
            return Err("Only stable versions can replace this installation.".into());
        }
        let code = Box::new(GameStep::new(&load_config(app), &target.tag));
        Ok(Plan { from, target, older, code })
    };
    update_run::run(app, st, &plan, play_after)
}

/// One-click update (update.rs). Emits "update-progress" (update::Progress); on success the launcher restarts and the page hears
/// nothing more. `play_after`: remember for this one update run to start the play countdown once the updated launcher opens.
/// The Err of a cancel has the code error::UPDATE_CANCELLED.
#[tauri::command]
pub async fn install_update(app: AppHandle, state: UpdateArg<'_>, play_after: Option<bool>) -> Result<(), CmdError> {
    let st = state.inner().clone();
    let after = play_after.unwrap_or(false);
    tauri::async_runtime::spawn_blocking(move || run_update(&app, &st, None, after)).await.map_err(|e| e.to_string())?.map_err(update_error)
}

/// Toggles the one-run "Play when it's done" flag for the currently running update (clears automatically when the update ends).
#[tauri::command]
pub fn set_update_play_after(state: UpdateArg, play_after: bool) {
    if state.busy() {
        state.set_play_after(play_after);
    }
}

/// A cancelled update carries the code the page matches; every other failure is plain.
pub fn update_error(message: String) -> CmdError {
    CmdError::coded_if(message, update::CANCELLED, error::UPDATE_CANCELLED)
}

/// The builds a channel's version picker offers (releases.rs pickable: Stable the releases, Experimental every prerelease), newest
/// first, with their notes and what going to each one means (releases.rs builds). Works for a channel that is not saved yet, so
/// joining Experimental can list its builds first. From this session's copy of the list unless `refresh`. Empty for a build that
/// takes no updates.
#[tauri::command]
pub async fn list_builds(app: AppHandle, channel: String, refresh: Option<bool>) -> Vec<releases::Build> {
    tauri::async_runtime::spawn_blocking(move || {
        let Some(version) = update_version(&app) else { return Vec::new() };
        let channel = Channel::parse(&channel);
        if channel == Channel::Experimental { return Vec::new(); }
        releases::builds_here(&releases::pickable(all_releases_for(&app, refresh.unwrap_or(false), channel), channel), &version)
    }).await.unwrap_or_default()
}

/// Installs the build the player picked (an older one only with `accepted`); the same steps and restart as the update.
#[tauri::command]
pub async fn install_version(app: AppHandle, state: UpdateArg<'_>, tag: String, channel: String, accepted: bool) -> Result<(), CmdError> {
    let st = state.inner().clone();
    let wanted = Wanted { tag, channel: Channel::parse(&channel), accepted };
    tauri::async_runtime::spawn_blocking(move || run_update(&app, &st, Some(wanted), false)).await.map_err(|e| e.to_string())?.map_err(update_error)
}

/// Stops a running update until its files start to move (downloading, unpacking, preparing the game, waiting for it to close); the
/// install stays as it was, and the game code prepared so far is kept for the next update.
#[tauri::command]
pub fn cancel_update(state: UpdateArg) {
    state.cancel();
}
