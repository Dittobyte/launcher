// SPDX-License-Identifier: GPL-3.0-or-later
//! The shared mods a co-op world's server runs: the world's own list, not the host's Solo switches.
//!
//! `<world>/world-server/mods.json` is the list. It is in the world's folder, so copies and backups of the world take it along. From it
//! the launcher writes layers for the Modtopia core (`config/accounts/<key>/`, as mods_scope.rs has for profiles), always anew:
//!   server   exactly the world's mods, every other mod off
//!   client   the active profile, with the world's shared mods and values: the host's own game in this world
//!   plan     the active profile with every shared mod on: Set up builds their hook points in, so switching one never needs a rebuild
//! A world without a list starts with what the active profile has on, which is what its server ran before there was a list.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::modtopia_ffi::{self as ffi, Core, ModInfo};
use crate::saveimport::account_key_of;
use crate::{fsutil, gamebuild, mods};

/// A mod co-op can share, as Recompia has them in runtime/games/pkp/world/shared/pkp_world_mods.h (and the settings its join compares).
struct Shared {
    id: &'static str,
    name: &'static str,
    settings: &'static [&'static str],
    /// the only version co-op takes ("" for any)
    version: &'static str,
    /// runs in the players' games only; the server just asks every player for it
    players_only: bool,
}

const SHARED: [Shared; 4] = [
    Shared { id: "bigger_stacks", name: "Bigger Stacks", settings: &["size"], version: "", players_only: false },
    Shared { id: "gathering_boost", name: "Gathering Boost", settings: &["factor"], version: "", players_only: false },
    Shared { id: "run_speed", name: "Run Speed", settings: &["walk", "run"], version: "", players_only: false },
    Shared { id: "play_as_pokemon", name: "Play as Pokémon", settings: &[], version: "1.9.11", players_only: true },
];

const SERVER_KEY: &str = "c00b5e70c00b5e70c00b5e7000000001";
const CLIENT_KEY: &str = "c00b5e70c00b5e70c00b5e7000000002";
const PLAN_KEY: &str = "c00b5e70c00b5e70c00b5e7000000003";

/// The record of the hook points recompia-server has (Recompia's pkp_coop.py HOOKS_BUILT).
const SERVER_POINTS: &str = "build/coop-server-mod-hooks-built.tsv";
/// The list's file name in `world-server/`. A restore keeps the live one (world_server/backups.rs).
pub const FILE: &str = "mods.json";

/// The layers are files with fixed names: one writer at a time.
static LAYERS: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
struct Entry {
    on: bool,
    #[serde(default)]
    settings: BTreeMap<String, f64>,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
struct Setup {
    mods: BTreeMap<String, Entry>,
}

#[derive(Serialize, Clone, Debug)]
pub struct SettingRow {
    pub key: String,
    pub label: String,
    pub min: f64,
    pub max: f64,
    pub step: f64,
    pub number: f64,
}

/// One shared mod, as the world's page shows it.
#[derive(Serialize, Clone, Debug)]
pub struct ModRow {
    pub id: &'static str,
    pub name: String,
    /// "" when it is not installed on this PC
    pub version: String,
    pub on: bool,
    /// why the server cannot run it: "" (it can), "missing", "not_allowed", "version" or "broken"
    pub problem: &'static str,
    /// the version co-op needs ("version"), or what the core says ("broken")
    pub detail: String,
    pub settings: Vec<SettingRow>,
}

fn file_of(world: &Path) -> PathBuf {
    world.join("world-server").join(FILE)
}

fn active_key(game_dir: &Path) -> String {
    account_key_of(&crate::profiles::load(game_dir).active_profile().uid)
}

fn layer_dir(game_dir: &Path, key: &str) -> PathBuf {
    game_dir.join("config").join("accounts").join(key)
}

fn problem_of(s: &Shared, m: Option<&ModInfo>) -> (&'static str, String) {
    let Some(m) = m else { return ("missing", String::new()) };
    if m.flags & ffi::FLAG_CODE != 0 && m.flags & ffi::FLAG_NEW_CODE != 0 {
        return ("not_allowed", String::new());
    }
    if !s.version.is_empty() && m.version != s.version {
        return ("version", s.version.into());
    }
    if m.state == ffi::STATE_ERROR {
        return ("broken", m.message.clone());
    }
    ("", String::new())
}

/// The world's list; None when it has none yet. A list that cannot be read is an error: a server without the mods its friends have
/// would turn them away without a word about why.
fn read(world: &Path) -> Result<Option<Setup>, String> {
    let path = file_of(world);
    let body = match fs::read_to_string(&path) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("Cannot read {}: {e}", path.display())),
    };
    serde_json::from_str(&body).map(Some).map_err(|e| format!("Cannot read {}: {e}", path.display()))
}

fn write(world: &Path, setup: &Setup) -> Result<(), String> {
    let path = file_of(world);
    let dir = path.parent().unwrap();
    fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let body = serde_json::to_string_pretty(setup).map_err(|e| e.to_string())?;
    fsutil::write_atomic(&path, body.as_bytes()).map_err(|e| match e {
        fsutil::AtomicFail::Write { tmp, error } => format!("Cannot write {}: {error}", tmp.display()),
        fsutil::AtomicFail::Replace { error } => format!("Cannot update {}: {error}", path.display()),
    })
}

/// What a scan has for the shared mods: their switches and the values of the settings co-op compares.
fn setup_of(core: &Core) -> Setup {
    let mut out = Setup::default();
    let found = core.mods();
    for s in &SHARED {
        let Some((i, m)) = found.iter().enumerate().find(|(_, m)| m.id == s.id) else { continue };
        let settings = core.settings(i as i32).into_iter().filter(|v| s.settings.contains(&v.key.as_str())).map(|v| (v.key, v.number)).collect();
        out.mods.insert(s.id.into(), Entry { on: m.state == ffi::STATE_OK && problem_of(s, Some(m)).0.is_empty(), settings });
    }
    out
}

/// The world's list, completed with the active profile's values for what it does not name (a mod installed later is off).
fn effective(game_dir: &Path, world: &Path) -> Result<Setup, String> {
    let own = read(world)?;
    let solo = setup_of(&mods::open_account(game_dir, &active_key(game_dir)));
    let Some(mut own) = own else { return Ok(solo) };
    for (id, from) in solo.mods {
        let entry = own.mods.entry(id).or_default();
        for (key, value) in from.settings {
            entry.settings.entry(key).or_insert(value);
        }
    }
    Ok(own)
}

/// The shared mods with the world's switches and values.
pub fn list(game_dir: &Path, world: &Path) -> Result<Vec<ModRow>, String> {
    mods::write_mappings(game_dir)?;
    let setup = effective(game_dir, world)?;
    let core = mods::open_account(game_dir, &active_key(game_dir));
    let found = core.mods();
    Ok(SHARED
        .iter()
        .map(|s| {
            let at = found.iter().position(|m| m.id == s.id);
            let m = at.map(|i| &found[i]);
            let entry = setup.mods.get(s.id).cloned().unwrap_or_default();
            let (problem, detail) = problem_of(s, m);
            let settings = at.map(|i| core.settings(i as i32)).unwrap_or_default();
            ModRow {
                id: s.id,
                name: m.map(|m| m.name.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| s.name.into()),
                version: m.map(|m| m.version.clone()).unwrap_or_default(),
                on: entry.on,
                problem,
                detail,
                settings: settings
                    .into_iter()
                    .filter(|v| s.settings.contains(&v.key.as_str()))
                    .map(|v| SettingRow { number: entry.settings.get(&v.key).copied().unwrap_or(v.number), key: v.key, label: v.label, min: v.min, max: v.max, step: v.step })
                    .collect(),
            }
        })
        .collect())
}

/// Switches a shared mod for the world (`on`), or gives one of its settings a value.
pub fn set(game_dir: &Path, world: &Path, id: &str, on: Option<bool>, setting: Option<(&str, f64)>) -> Result<Vec<ModRow>, String> {
    let row = list(game_dir, world)?.into_iter().find(|r| r.id == id).ok_or_else(|| format!("{id} is not a mod co-op can share."))?;
    if on == Some(true) && !row.problem.is_empty() {
        return Err(why(&row.name, row.problem, &row.detail));
    }
    let mut setup = effective(game_dir, world)?;
    let entry = setup.mods.entry(id.into()).or_default();
    if let Some(on) = on {
        entry.on = on;
    }
    if let Some((key, value)) = setting {
        let s = row.settings.iter().find(|s| s.key == key).ok_or_else(|| format!("{id} has no setting {key}."))?;
        if !value.is_finite() {
            return Err(format!("No value for {key}."));
        }
        entry.settings.insert(key.into(), value.clamp(s.min, s.max));
    }
    write(world, &setup)?;
    list(game_dir, world)
}

fn why(name: &str, problem: &str, detail: &str) -> String {
    match problem {
        "missing" => format!("{name} is on for this world but not installed on this PC. Install it on the Mods page, or switch it off for this world."),
        "not_allowed" => format!("{name} has new code. Allow it on the Mods page, or switch it off for this world."),
        "version" => format!("Co-op needs version {detail} of {name}. Install it, or switch the mod off for this world."),
        "points" => format!("{name} is not built into the co-op server yet. Update co-op, then start the server again."),
        _ => format!("{name} cannot run on the server: {detail}"),
    }
}

/// A new, empty layer, or one with a copy of another layer's files.
fn fresh_layer(game_dir: &Path, key: &str, from: Option<&str>) -> Result<(), String> {
    let dir = layer_dir(game_dir, key);
    let failed = |e: std::io::Error| format!("Cannot write {}: {e}", dir.display());
    match fs::remove_dir_all(&dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(failed(e)),
        _ => {}
    }
    fs::create_dir_all(&dir).map_err(failed)?;
    let Some(from) = from.map(|k| layer_dir(game_dir, k)).filter(|d| d.is_dir()) else { return Ok(()) };
    for entry in fs::read_dir(from).map_err(failed)?.flatten() {
        if entry.path().is_file() {
            fs::copy(entry.path(), dir.join(entry.file_name())).map_err(failed)?;
        }
    }
    Ok(())
}

/// Writes the setup's switches and values into the layer the scan has open.
fn apply(core: &Core, setup: &Setup) -> Result<(), String> {
    for (i, m) in core.mods().iter().enumerate() {
        let Some(s) = SHARED.iter().find(|s| s.id == m.id) else { continue };
        let entry = setup.mods.get(s.id).cloned().unwrap_or_default();
        let failed = |_| format!("Could not save the co-op settings of {}.", m.name);
        core.set_enabled(s.id, entry.on).map_err(failed)?;
        for (at, v) in core.settings(i as i32).iter().enumerate() {
            if let Some(value) = entry.settings.get(&v.key).filter(|_| s.settings.contains(&v.key.as_str())) {
                core.set_number(i as i32, at as i32, *value).map_err(failed)?;
            }
        }
    }
    Ok(())
}

/// Before the world's server starts: its layer's key, once every mod the world has on can run there. The first start writes the list down.
pub fn for_server(game_dir: &Path, world: &Path) -> Result<&'static str, String> {
    for row in list(game_dir, world)? {
        if row.on && !row.problem.is_empty() {
            return Err(why(&row.name, row.problem, &row.detail));
        }
    }
    let setup = effective(game_dir, world)?;
    let _one = LAYERS.lock().unwrap_or_else(|e| e.into_inner());
    fresh_layer(game_dir, SERVER_KEY, None)?;
    {
        let core = mods::open_account(game_dir, SERVER_KEY);
        for m in core.mods() {
            core.set_enabled(&m.id, false).map_err(|_| format!("Could not save the co-op settings of {}.", m.name))?;
        }
    }
    // each mod by itself first: a missing point then has a name
    for s in SHARED.iter().filter(|s| setup.mods.get(s.id).is_some_and(|e| e.on)) {
        let core = mods::open_account(game_dir, SERVER_KEY);
        core.set_enabled(s.id, true).map_err(|_| format!("Could not save the co-op settings of {}.", s.name))?;
        drop(core);
        let core = mods::open_account(game_dir, SERVER_KEY);
        let m = core.mods().into_iter().find(|m| m.id == s.id);
        if let Some(m) = m.filter(|m| m.state != ffi::STATE_OK) {
            return Err(why(&m.name, "broken", &m.message));
        }
        if !s.players_only && !points_built(&core, game_dir)? {
            return Err(why(s.name, "points", ""));
        }
        core.set_enabled(s.id, false).map_err(|_| format!("Could not save the co-op settings of {}.", s.name))?;
    }
    apply(&mods::open_account(game_dir, SERVER_KEY), &setup)?;
    if read(world)?.is_none() {
        write(world, &setup)?;
    }
    Ok(SERVER_KEY)
}

fn points_built(core: &Core, game_dir: &Path) -> Result<bool, String> {
    if core.plan_count() == 0 {
        return Ok(true);
    }
    let plan = fsutil::temp_beside(&layer_dir(game_dir, SERVER_KEY).join("points.tsv"));
    core.plan_write(&plan).map_err(|_| format!("Cannot write {}.", plan.display()))?;
    let built = gamebuild::plan_is_in(&game_dir.join(SERVER_POINTS), &plan);
    let _ = fs::remove_file(&plan);
    Ok(built)
}

/// For the host's own game in this PC's world: the active profile's mods, with the shared ones as the world has them.
pub fn for_own_client(game_dir: &Path, world: &Path) -> Result<&'static str, String> {
    let setup = effective(game_dir, world)?;
    let _one = LAYERS.lock().unwrap_or_else(|e| e.into_inner());
    fresh_layer(game_dir, CLIENT_KEY, Some(&active_key(game_dir)))?;
    apply(&mods::open_account(game_dir, CLIENT_KEY), &setup)?;
    Ok(CLIENT_KEY)
}

/// Runs `f` on the scan Set up's hook plan is made from: the active profile, with every shared mod that may run switched on.
pub fn with_plan<T>(game_dir: &Path, f: impl FnOnce(&Core) -> Result<T, String>) -> Result<T, String> {
    let active = active_key(game_dir);
    let off: Vec<&str> = {
        let core = mods::open_account(game_dir, &active);
        let found = core.mods();
        let off: Vec<&str> = SHARED
            .iter()
            .filter(|s| found.iter().any(|m| m.id == s.id && !m.enabled && problem_of(s, Some(m)).0.is_empty()))
            .map(|s| s.id)
            .collect();
        if off.is_empty() {
            return f(&core);
        }
        off
    };
    let _one = LAYERS.lock().unwrap_or_else(|e| e.into_inner());
    fresh_layer(game_dir, PLAN_KEY, Some(&active))?;
    {
        let core = mods::open_account(game_dir, PLAN_KEY);
        for id in off {
            core.set_enabled(id, true).map_err(|_| format!("Could not save the co-op settings of {id}."))?;
        }
    }
    f(&mods::open_account(game_dir, PLAN_KEY))
}

#[cfg(test)]
#[path = "world_mods_tests.rs"]
mod tests;
