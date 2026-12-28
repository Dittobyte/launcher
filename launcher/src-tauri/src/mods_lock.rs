// SPDX-License-Identifier: GPL-3.0-or-later
//! The mods the launcher keeps on (the repo owner's call): Community Achievements (2026-11-12) and Recompia Events (2026-12-26), one row
//! each in `KEPT`. A kept mod is installed from the mod hub or from the launcher's own copy (mods_carried.rs), switched on and kept on until
//! the player unlocks it; the achievements' `share` setting has a lock of its own. Launcher options hold the locks (config.rs
//! `achievements_unlocked`, `achievements_sharing_unlocked`, `events_unlocked`; off = locked, the default).
//!
//! - Keeping (`keep`, `keep_all`): at every launcher start, when Set up finishes and when the player locks again. With the game set
//!   up (host.rs `game_exe` in the game folder), a game version and a system the mod is made for, and the mod locked: a missing mod is installed through the Browse install path
//!   (mods_install.rs `install_best`: the launcher's own copy unless the hub's is newer; the hub's from its server only, size and SHA-256
//!   checked) with the player's yes recorded for that one id (the launcher fetched it, as a Browse install), switched on and its sharing
//!   on, with no question (the owner's call). Installed but off: switched on, unless its code is not allowed (a file that did not come
//!   through the launcher stays the player's question). Sharing locked and off: on again. Neither source has it (offline with no copy of
//!   its own) or a failed download: nothing, the next start tries again; never an error, never in Play's way, and never in the way of the
//!   other kept mods. Unlocked and removed stays removed ("deleted stays deleted").
//! - Guarding (`check_*`): while locked, the commands refuse to switch the mod off or remove it, and to switch sharing off; the pages
//!   show the rows locked (`mark`) with an Unlock action and its question.
//! - The game: the locks go into pkp.ini `[mods] locked` / `locked_settings` (runtime/docs/CONFIG.md; `mirror`), which the in-game Mods
//!   tab reads to show the rows locked. pkp.ini is only written when it exists (Set up makes it) and the value changed.

use serde::Serialize;
use std::path::Path;

use crate::config::Config;
use crate::ini::Ini;
use crate::mods::{self, ModView, ModsView};
use crate::mods_catalog::Catalog;
use crate::modtopia_ffi as ffi;
use crate::settings::{self, PKP_INI};

/// The mod's sharing setting (its mod.toml: "Share my achievements with other players").
pub const SHARE: &str = "share";

/// What both mods' packages have code for (`bin/<system>/`; mods_carried.rs tests it).
pub const PLATFORMS: &[&str] = &["windows-x64", "linux-x64"];

/// One mod the launcher keeps installed and on.
pub struct Kept {
    /// its lock's name for the pages and `mods_set_lock`
    pub what: &'static str,
    pub id: &'static str,
    pub name: &'static str,
    /// why it cannot be switched off or removed now
    refusal: &'static str,
    /// its setting that is kept on under the lock "sharing"
    share: Option<&'static str>,
    /// the game versions it is made for: on another one it is not installed or switched on
    games: &'static [&'static str],
    /// the systems it has code for (`ffi::platform_tag`): on another one it is not installed or switched on
    platforms: &'static [&'static str],
    locked: fn(&Locks) -> bool,
    set_unlocked: fn(&mut Config, bool),
}

pub const ACHIEVEMENTS: Kept = Kept {
    what: "mod",
    id: crate::achievements::MOD_ID,
    name: "Community Achievements",
    refusal: "Community Achievements is locked: unlock it first to switch it off or remove it.",
    share: Some(SHARE),
    games: &["2.0.1", "3.0.0"],
    platforms: PLATFORMS,
    locked: |l| l.kept,
    set_unlocked: |c, v| c.achievements_unlocked = v,
};
/// Seasonal and community events (`catalog/recompia-events` in Dittobyte/modtopia).
pub const EVENTS: Kept = Kept {
    what: "events",
    id: "recompia_events",
    name: "Recompia Events",
    refusal: "Recompia Events is locked: unlock it first to switch it off or remove it.",
    share: None,
    games: &["3.0.0"],
    platforms: PLATFORMS,
    locked: |l| l.events,
    set_unlocked: |c, v| c.events_unlocked = v,
};
pub const KEPT: [&Kept; 2] = [&ACHIEVEMENTS, &EVENTS];

impl Kept {
    /// The game is set up in `game_dir` (`pkp.exe` on Windows, `pkp` on Linux and macOS) and the mod is made for it and this system.
    fn ready(&self, game_dir: &Path) -> bool {
        crate::host::game_exe(game_dir).is_file() && self.platforms.contains(&ffi::platform_tag()) && self.games.contains(&ffi::game_version())
    }
}

pub fn kept(id: &str) -> Option<&'static Kept> {
    KEPT.into_iter().find(|k| k.id == id)
}

/// What is locked now.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Locks {
    /// Community Achievements: kept installed and on
    pub kept: bool,
    /// its sharing: kept on
    pub sharing: bool,
    /// Recompia Events: kept installed and on
    pub events: bool,
}

/// A kept mod the player unlocked and removed: the pages offer Lock, which installs it again.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Removed {
    pub what: &'static str,
    pub name: &'static str,
}

const SHARING_LOCKED: &str = "Sharing of Community Achievements is locked: unlock it first to switch it off.";

/// Sets the lock `what` (a kept mod's, or "sharing") in the launcher's options; answers with the mod it belongs to.
pub fn set(cfg: &mut Config, what: &str, locked: bool) -> Result<&'static Kept, String> {
    if what == "sharing" {
        cfg.achievements_sharing_unlocked = !locked;
        return Ok(&ACHIEVEMENTS);
    }
    let k = KEPT.into_iter().find(|k| k.what == what).ok_or_else(|| format!("Unknown lock {what}."))?;
    (k.set_unlocked)(cfg, !locked);
    Ok(k)
}

impl Locks {
    pub fn of(cfg: &Config) -> Locks {
        Locks { kept: !cfg.achievements_unlocked, sharing: !cfg.achievements_sharing_unlocked, events: !cfg.events_unlocked }
    }

    /// The kept mod `id` while it is locked.
    fn locked_mod(&self, id: &str) -> Option<&'static Kept> {
        kept(id).filter(|k| (k.locked)(self))
    }

    fn setting_locked(&self, id: &str, key: &str) -> bool {
        self.sharing && kept(id).is_some_and(|k| k.share == Some(key))
    }

    /// A switch: off is refused while the mod is locked (on is always fine).
    pub fn check_switch(&self, id: &str, on: bool) -> Result<(), String> {
        if on { Ok(()) } else { self.check_remove(id) }
    }

    pub fn check_remove(&self, id: &str) -> Result<(), String> {
        self.locked_mod(id).map_or(Ok(()), |k| Err(k.refusal.into()))
    }

    /// A setting's new value: a locked setting takes only on (1).
    pub fn check_setting(&self, id: &str, key: &str, number: Option<f64>) -> Result<(), String> {
        if self.setting_locked(id, key) && number != Some(1.0) {
            return Err(SHARING_LOCKED.into());
        }
        Ok(())
    }

    /// The list with what is locked marked, for the pages.
    pub fn mark(&self, mut view: ModsView) -> ModsView {
        view.locks = Some(*self);
        for m in &mut view.mods {
            let k = kept(&m.id);
            m.lockable = k.is_some();
            m.lock = k.map_or("", |k| k.what);
            m.locked = self.locked_mod(&m.id).is_some();
            for s in &mut m.settings {
                s.lockable = k.is_some_and(|k| k.share == Some(s.key.as_str()));
                s.locked = self.setting_locked(&m.id, &s.key);
            }
        }
        view.removed = KEPT
            .into_iter()
            .filter(|k| !(k.locked)(self) && !view.mods.iter().any(|m| m.id == k.id))
            .map(|k| Removed { what: k.what, name: k.name })
            .collect();
        view
    }

    /// pkp.ini's `[mods] locked` (mod ids) and `locked_settings` (`id:key`), comma-separated, empty when nothing is.
    pub fn ini_values(&self) -> [(&'static str, String); 2] {
        let ids: Vec<&str> = KEPT.into_iter().filter(|k| (k.locked)(self)).map(|k| k.id).collect();
        let keys: Vec<String> =
            KEPT.into_iter().filter(|_| self.sharing).filter_map(|k| k.share.map(|key| format!("{}:{key}", k.id))).collect();
        [("locked", ids.join(",")), ("locked_settings", keys.join(","))]
    }
}

/// Puts the locks into pkp.ini for the game's Mods tab: only when pkp.ini exists (Set up makes it; a pkp.ini made early would read as a
/// finished setup) and a value differs.
pub fn mirror(game_dir: &Path, locks: Locks) -> Result<(), String> {
    let path = game_dir.join(PKP_INI);
    let Ok(text) = std::fs::read(&path) else { return Ok(()) };
    let mut ini = Ini::parse(&String::from_utf8_lossy(&text));
    let mut changed = false;
    for (key, value) in locks.ini_values() {
        if ini.get("mods", key).map(|v| v.trim().to_string()).unwrap_or_default() != value {
            ini.set("mods", key, &value);
            changed = true;
        }
    }
    if changed {
        settings::write_atomic(&path, &ini.to_text())?;
    }
    Ok(())
}

/// One thing `keep` does.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    /// install from the hub, switch on, sharing on
    Install,
    SwitchOn,
    ShareOn,
}

/// What `keep_all` did for one kept mod.
#[derive(Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Done {
    pub what: &'static str,
    pub steps: Vec<Step>,
}

/// The mod as `steps` looks at it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Have {
    pub enabled: bool,
    /// code the player has not allowed (a file that did not come through the launcher): never switched on without the player
    pub needs_yes: bool,
    pub share_off: bool,
}

impl Have {
    pub fn of(m: &ModView) -> Have {
        Have { enabled: m.enabled, needs_yes: m.needs_yes, share_off: m.settings.iter().any(|s| s.key == SHARE && s.number == 0.0) }
    }
}

/// What keeping a mod needs. `on`: it is locked, `sharing`: its sharing is. `ready`: the game is set up and the mod is made for it
/// (`Kept::ready`). `have`: the mod, None when it is not installed.
pub fn steps(on: bool, sharing: bool, ready: bool, have: Option<Have>) -> Vec<Step> {
    if !ready {
        return Vec::new();
    }
    let Some(h) = have else {
        return if on { vec![Step::Install] } else { Vec::new() };
    };
    let mut out = Vec::new();
    if on && !h.enabled && !h.needs_yes {
        out.push(Step::SwitchOn);
    }
    if sharing && h.share_off {
        out.push(Step::ShareOn);
    }
    out
}

fn share_on(game_dir: &Path, id: &str) -> Result<(), String> {
    mods::set_setting(game_dir, id, SHARE, Some(1.0), None).map(|_| ())
}

fn have(game_dir: &Path, k: &Kept) -> Result<Option<Have>, String> {
    let found = mods::list(game_dir)?.mods.iter().find(|m| m.id == k.id).map(Have::of);
    Ok(found.map(|h| Have { share_off: h.share_off && k.share.is_some(), ..h }))
}

/// Installs the better package (mods_install.rs `install_best`: the one the launcher carries unless the hub's is newer), records the yes
/// for it, switches it on and sharing on. False: neither has it now (offline and nothing carried, not on the hub's list for this game) or
/// the download failed (logged; the next launcher start tries again).
fn install(game_dir: &Path, k: &Kept, load: impl FnOnce() -> Result<(Catalog, bool), String>) -> Result<bool, String> {
    let loaded = load().map_err(|e| diagnostic!("mods: the mod hub's list for {}: {e}", k.id)).ok();
    let hub = loaded.as_ref().and_then(|(catalog, offline)| crate::mods_install::hub_entry(catalog, *offline, k.id));
    if let Err(e) = crate::mods_install::install_best(game_dir, hub, k.id, true) {
        diagnostic!("mods: {} not installed now: {e}", k.id);
        return Ok(false);
    }
    mods::set_enabled(game_dir, k.id, true, true)?;
    if have(game_dir, k)?.is_some_and(|h| h.share_off) {
        share_on(game_dir, k.id)?;
    }
    Ok(true)
}

/// Keeps one mod's locks (see the top): returns what was done. `load` gives the hub's list (only asked for when the mod is missing).
pub fn keep(game_dir: &Path, locks: Locks, k: &Kept, load: impl FnOnce() -> Result<(Catalog, bool), String>) -> Result<Vec<Step>, String> {
    let ready = k.ready(game_dir);
    if !ready {
        return Ok(Vec::new());
    }
    let (on, sharing) = ((k.locked)(&locks), locks.sharing && k.share.is_some());
    let (mut done, mut load) = (Vec::new(), Some(load));
    for step in steps(on, sharing, ready, have(game_dir, k)?) {
        let did = match step {
            Step::Install => install(game_dir, k, load.take().expect("one install"))?,
            Step::SwitchOn => mods::set_enabled(game_dir, k.id, true, false).map(|_| true)?,
            Step::ShareOn => share_on(game_dir, k.id).map(|()| true)?,
        };
        if did {
            done.push(step);
        }
        if step == Step::Install {
            break;
        }
    }
    if on || sharing {
        mods::clear_locked_overrides(game_dir, k.id, on, k.share.filter(|_| sharing))?;
    }
    Ok(done)
}

/// Keeps every kept mod: what was done for each. One that fails is logged and the others go on.
pub fn keep_all(game_dir: &Path, locks: Locks, load: impl Fn() -> Result<(Catalog, bool), String>) -> Vec<Done> {
    let mut done = Vec::new();
    for k in KEPT {
        match keep(game_dir, locks, k, &load) {
            Ok(steps) if steps.is_empty() => {}
            Ok(steps) => done.push(Done { what: k.what, steps }),
            Err(e) => diagnostic!("mods: {} was not kept: {e}", k.id),
        }
    }
    done
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::achievements::MOD_ID;
    use crate::mods::testkit::temp_game_dir;
    use std::fs;

    const LOCKED: Locks = Locks { kept: true, sharing: true, events: true };
    const OPEN: Locks = Locks { kept: false, sharing: false, events: false };
    const ON: Have = Have { enabled: true, needs_yes: false, share_off: false };

    #[test]
    fn a_missing_mod_is_installed_only_while_locked_and_set_up() {
        assert_eq!(steps(true, true, true, None), [Step::Install]);
        assert!(steps(false, true, true, None).is_empty(), "unlocked and removed stays removed");
        assert!(steps(true, true, false, None).is_empty(), "no game set up: nothing");
        assert!(steps(true, true, true, Some(ON)).is_empty(), "on and sharing: nothing to do");
    }

    #[test]
    fn a_locked_mod_is_switched_on_and_its_sharing_too() {
        let off = Have { enabled: false, share_off: true, ..ON };
        assert_eq!(steps(true, true, true, Some(off)), [Step::SwitchOn, Step::ShareOn]);
        assert_eq!(steps(true, false, true, Some(off)), [Step::SwitchOn]);
        assert_eq!(steps(false, true, true, Some(off)), [Step::ShareOn]);
        assert!(steps(false, false, true, Some(off)).is_empty());
        let unallowed = Have { enabled: false, needs_yes: true, share_off: false };
        assert!(steps(true, true, true, Some(unallowed)).is_empty(), "code the player did not allow is never switched on");
    }

    #[test]
    fn locked_changes_are_refused() {
        assert!(LOCKED.check_switch(MOD_ID, false).is_err() && LOCKED.check_switch(MOD_ID, true).is_ok());
        assert!(LOCKED.check_remove(MOD_ID).is_err() && LOCKED.check_remove("other").is_ok());
        assert!(LOCKED.check_setting(MOD_ID, SHARE, Some(0.0)).is_err() && LOCKED.check_setting(MOD_ID, SHARE, Some(1.0)).is_ok());
        assert!(LOCKED.check_setting(MOD_ID, "messages", Some(0.0)).is_ok() && LOCKED.check_switch("other", false).is_ok());
        assert!(OPEN.check_switch(MOD_ID, false).is_ok() && OPEN.check_remove(MOD_ID).is_ok() && OPEN.check_setting(MOD_ID, SHARE, Some(0.0)).is_ok());
        let cfg = Config::default();
        assert_eq!(Locks::of(&cfg), LOCKED, "locked unless the player unlocks");
    }

    #[test]
    fn the_game_gets_the_locked_ids() {
        assert_eq!(LOCKED.ini_values(), [("locked", format!("{MOD_ID},recompia_events")), ("locked_settings", format!("{MOD_ID}:share"))]);
        assert_eq!(OPEN.ini_values(), [("locked", String::new()), ("locked_settings", String::new())]);
        let dir = temp_game_dir("lock-ini");
        fs::create_dir_all(&dir).unwrap();
        mirror(&dir, LOCKED).unwrap();
        assert!(!dir.join(PKP_INI).exists(), "no pkp.ini is made before Set up");
        fs::write(dir.join(PKP_INI), "[pkp]\r\njump_momentum = 1\r\n").unwrap();
        mirror(&dir, LOCKED).unwrap();
        let ini = settings::read_pkp(&dir);
        assert_eq!(ini.get("mods.locked").map(String::as_str), Some("community_achievements,recompia_events"));
        assert_eq!(ini.get("pkp.jump_momentum").map(String::as_str), Some("1"));
        mirror(&dir, OPEN).unwrap();
        assert_eq!(settings::read_pkp(&dir).get("mods.locked_settings").map(String::as_str), Some(""));
        let _ = fs::remove_dir_all(&dir);
    }

    /// A game folder with this system's game program and, when `installed`, the mod as a folder with its two settings.
    fn game(name: &str, installed: bool) -> std::path::PathBuf {
        let dir = temp_game_dir(name);
        let mods_dir = mods::ensure_mods_dir(&dir).unwrap();
        fs::write(crate::host::game_exe(&dir), b"MZ").unwrap();
        if installed {
            let m = mods_dir.join(MOD_ID);
            fs::create_dir_all(&m).unwrap();
            fs::write(
                m.join("mod.toml"),
                format!(
                    "id = \"{MOD_ID}\"\nversion = \"0.3.0\"\nname = \"Community Achievements\"\nauthors = [\"Test\"]\nlicense = \"MIT\"\n\n\
                     [[settings]]\nkey = \"messages\"\ntype = \"bool\"\ndefault = true\nlabel = \"Messages\"\n\n\
                     [[settings]]\nkey = \"share\"\ntype = \"bool\"\ndefault = true\nlabel = \"Share\"\n"
                ),
            )
            .unwrap();
        }
        dir
    }

    fn the_mod(dir: &Path) -> Option<ModView> {
        mods::list(dir).unwrap().mods.into_iter().find(|m| m.id == MOD_ID)
    }

    #[test]
    fn offline_the_first_start_installs_the_launchers_own_copy() {
        let dir = game("lock-offline", false);
        let offline = || parse_empty().map(|c| (c, true));
        assert_eq!(keep(&dir, LOCKED, &ACHIEVEMENTS, offline).unwrap(), [Step::Install]);
        let m = the_mod(&dir).unwrap();
        assert!(m.enabled && !Have::of(&m).share_off && Some(m.version.as_str()) == crate::mods_carried::find(MOD_ID).map(|c| c.version));
        let again = game("lock-unreachable", false);
        assert_eq!(keep(&again, LOCKED, &ACHIEVEMENTS, || Err("The mod list could not be loaded.".to_string())).unwrap(), [Step::Install]);
        let _ = fs::remove_dir_all(&again);
        let never = || -> Result<(Catalog, bool), String> { panic!("unlocked: the hub is not asked") };
        assert!(keep(&dir, OPEN, &ACHIEVEMENTS, never).unwrap().is_empty(), "unlocked and missing: nothing");
        assert!(keep(&temp_game_dir("lock-no-game"), LOCKED, &ACHIEVEMENTS, never).unwrap().is_empty(), "no game folder set up: nothing");
        let _ = fs::remove_dir_all(&dir);
    }

    fn parse_empty() -> Result<Catalog, String> {
        crate::mods_catalog::parse(br#"{"schema": 2, "mods": []}"#)
    }

    #[test]
    fn keeping_switches_the_installed_mod_and_its_sharing_back_on() {
        let dir = game("lock-keep", true);
        mods::set_enabled(&dir, MOD_ID, false, false).unwrap();
        mods::set_setting(&dir, MOD_ID, SHARE, Some(0.0), None).unwrap();
        let never = || -> Result<(Catalog, bool), String> { panic!("an installed mod needs no hub") };
        assert_eq!(keep(&dir, LOCKED, &ACHIEVEMENTS, never).unwrap(), [Step::SwitchOn, Step::ShareOn]);
        let m = the_mod(&dir).unwrap();
        assert!(m.enabled && !Have::of(&m).share_off);
        assert!(keep(&dir, LOCKED, &ACHIEVEMENTS, never).unwrap().is_empty(), "nothing more to do");
        mods::set_enabled(&dir, MOD_ID, false, false).unwrap();
        assert!(keep(&dir, OPEN, &ACHIEVEMENTS, never).unwrap().is_empty(), "unlocked: the player's off stays");
        let marked = LOCKED.mark(mods::list(&dir).unwrap());
        let m = marked.mods.iter().find(|m| m.id == MOD_ID).unwrap();
        assert!(m.locked && m.lockable && m.settings.iter().all(|s| s.locked == (s.key == SHARE) && s.lockable == s.locked));
        let open = OPEN.mark(mods::list(&dir).unwrap());
        let m = open.mods.iter().find(|m| m.id == MOD_ID).unwrap();
        assert!(!m.locked && m.lockable && m.settings.iter().all(|s| !s.locked && s.lockable == (s.key == SHARE)), "unlocked: Lock is offered");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn locking_again_removes_profile_exceptions() {
        let dir = game("lock-profile", true);
        let profile = crate::profiles::add(&dir, "Other").unwrap().profiles.last().unwrap().id.clone();
        mods::set_enabled_in(&dir, MOD_ID, false, false, &mods::Scope::Profile(profile.clone()), false).unwrap();
        mods::set_setting_in(&dir, MOD_ID, SHARE, Some(0.0), None, &mods::Scope::Profile(profile.clone()), false).unwrap();
        keep(&dir, LOCKED, &ACHIEVEMENTS, || panic!("already installed")).unwrap();
        let m = mods::list_in(&dir, &mods::Scope::Profile(profile.clone())).unwrap().mods.into_iter().find(|m| m.id == MOD_ID).unwrap();
        assert!(m.enabled && m.enabled_override.is_none());
        assert!(m.settings.iter().filter(|s| s.key == SHARE).all(|s| s.number == 1.0 && !s.overridden));
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn events_are_kept_and_unlocked_apart_from_the_achievements() {
        let mut cfg = Config::default();
        assert!(Locks::of(&cfg).check_remove(EVENTS.id).is_err() && Locks::of(&cfg).check_switch(EVENTS.id, false).is_err());
        assert_eq!(set(&mut cfg, "events", false).unwrap().id, EVENTS.id);
        let locks = Locks::of(&cfg);
        assert_eq!(locks, Locks { events: false, ..LOCKED });
        assert!(locks.check_remove(EVENTS.id).is_ok() && locks.check_remove(MOD_ID).is_err());
        assert_eq!(locks.ini_values()[0].1, MOD_ID);
        assert!(set(&mut cfg, "other", true).is_err());
    }

    #[test]
    fn a_first_start_installs_every_kept_mod_from_the_launchers_copies() {
        let dir = game("lock-all", false);
        let unreachable = || Err("The mod list could not be loaded.".to_string());
        let installed = |what| Done { what, steps: vec![Step::Install] };
        assert_eq!(keep_all(&dir, LOCKED, unreachable), [installed("mod"), installed("events")]);
        let view = LOCKED.mark(mods::list(&dir).unwrap());
        let events = view.mods.iter().find(|m| m.id == EVENTS.id).unwrap();
        assert!(events.enabled && events.locked && events.lockable && events.lock == "events" && !events.needs_yes, "{}", events.message);
        assert_eq!(events.state, "ok", "{}", events.message);
        assert!(view.removed.is_empty());
        assert!(keep_all(&dir, LOCKED, unreachable).is_empty(), "nothing more to do");
        mods::set_enabled(&dir, EVENTS.id, false, false).unwrap();
        assert_eq!(keep_all(&dir, LOCKED, unreachable), [Done { what: "events", steps: vec![Step::SwitchOn] }]);
        let open = Locks { events: false, ..LOCKED };
        mods::remove(&dir, EVENTS.id).unwrap();
        assert!(keep_all(&dir, open, unreachable).is_empty(), "unlocked and removed stays removed");
        assert_eq!(open.mark(mods::list(&dir).unwrap()).removed, [Removed { what: "events", name: "Recompia Events" }]);
        let _ = fs::remove_dir_all(&dir);
    }
}
