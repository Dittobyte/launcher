// SPDX-License-Identifier: GPL-3.0-or-later
//! Runtime state, background update execution, locking/deferral, events, and Tauri commands for mod loaders (components.rs).

use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

use crate::components::{
    component_root, fetch_release, is_version_newer, pick_asset_for, prune_old_versions, read_cache,
    spec_applicable, tag_version, version_dir_for, write_cache, write_current, CheckCache, ComponentSpec,
    ComponentStatus, ComponentUpdated, FetchOutcome, InstalledRecord, ALL,
};
use crate::gh_product::{self, GhRelease};

#[derive(Clone, Debug)]
struct RuntimeEntry {
    status: ComponentStatus,
    etag: Option<String>,
    cached_release: Option<GhRelease>,
    pending_install: bool,
    in_flight: bool,
}

static STATE: LazyLock<Mutex<HashMap<&'static str, RuntimeEntry>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
static UPDATE_LOCK: Mutex<()> = Mutex::new(());

fn initial_entry(spec: &ComponentSpec, game_dir: &Path) -> RuntimeEntry {
    let root = component_root(spec);
    let cache = root.as_deref().map(read_cache).unwrap_or_default();
    let applicable = spec_applicable(spec, game_dir);
    let installed_version = if applicable {
        root.as_deref().and_then(|r| (spec.installed_version)(r, game_dir))
    } else {
        None
    };
    RuntimeEntry {
        status: ComponentStatus {
            id: spec.id.into(),
            game_id: spec.game_id.into(),
            name: spec.name.into(),
            applicable,
            installed_version,
            available_version: None,
            available_tag: None,
            release_url: None,
            state: "idle".into(),
            pct: None,
            done: None,
            total: None,
            error: None,
        },
        etag: cache.etag,
        cached_release: cache.release,
        pending_install: false,
        in_flight: false,
    }
}

pub(crate) fn snapshot_all(game_dir: &Path) -> Vec<ComponentStatus> {
    let mut map = STATE.lock().unwrap_or_else(|e| e.into_inner());
    let mut out = Vec::with_capacity(ALL.len());
    for spec in ALL {
        let entry = map.entry(spec.id).or_insert_with(|| initial_entry(spec, game_dir));
        let applicable = spec_applicable(spec, game_dir);
        entry.status.applicable = applicable;
        if applicable {
            if let Some(root) = component_root(spec) {
                entry.status.installed_version = (spec.installed_version)(&root, game_dir);
            }
        } else {
            entry.status.installed_version = None;
        }
        out.push(entry.status.clone());
    }
    out
}

fn emit_all(app: &AppHandle, game_dir: &Path) {
    let _ = app.emit("component-status", snapshot_all(game_dir));
}

fn set_entry(app: &AppHandle, game_dir: &Path, id: &'static str, f: impl FnOnce(&mut RuntimeEntry)) {
    {
        let mut map = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let spec = ALL.iter().find(|s| s.id == id).expect("known component");
        let entry = map.entry(id).or_insert_with(|| initial_entry(spec, game_dir));
        f(entry);
    }
    emit_all(app, game_dir);
}

fn install_release(
    app: &AppHandle,
    spec: &ComponentSpec,
    root: &Path,
    game_dir: &Path,
    release: &GhRelease,
    allow_defer: bool,
) -> Result<Option<ComponentUpdated>, String> {
    let Some(picked) = pick_asset_for(spec, release) else {
        return Ok(None);
    };
    let Some(new_ver) = tag_version(spec, &picked.tag) else {
        return Ok(None);
    };
    let prev_ver = (spec.installed_version)(root, game_dir);
    if !is_version_newer(&new_ver, prev_ver.as_deref()) {
        return Ok(None);
    }

    if (spec.is_game_busy)(app) {
        if allow_defer {
            set_entry(app, game_dir, spec.id, |e| {
                e.pending_install = true;
                e.status.state = "deferred".into();
                e.status.available_version = Some(new_ver.clone());
                e.status.available_tag = Some(picked.tag.clone());
                e.status.release_url = (!picked.url.is_empty()).then(|| picked.url.clone());
                e.status.pct = None;
                e.status.done = None;
                e.status.total = None;
                e.status.error = None;
            });
            return Ok(None);
        }
        return Err(format!("Close the game before updating {}.", spec.name));
    }

    set_entry(app, game_dir, spec.id, |e| {
        e.pending_install = false;
        e.status.state = "updating".into();
        e.status.available_version = Some(new_ver.clone());
        e.status.available_tag = Some(picked.tag.clone());
        e.status.release_url = (!picked.url.is_empty()).then(|| picked.url.clone());
        e.status.pct = Some(0.0);
        e.status.done = Some(0);
        e.status.total = Some(picked.size);
        e.status.error = None;
    });

    let safe = gh_product::safe_tag(&picked.tag);
    let staging = root.join("staging").join(&safe);
    let _ = fs::remove_dir_all(&staging);
    fs::create_dir_all(&staging).map_err(|e| format!("Cannot create {}: {e}", staging.display()))?;

    let result = (|| -> Result<Option<ComponentUpdated>, String> {
        let cancel = AtomicBool::new(false);
        let pinned = crate::download::Pinned {
            file: &picked.asset,
            url: &picked.download_url,
            size: picked.size,
            sha256: &picked.sha256,
        };
        let mut last_emit = Instant::now() - Duration::from_secs(1);
        let fetched = crate::download::fetch(&crate::download::agent(true), &pinned, &staging, &cancel, &mut |done| {
            if last_emit.elapsed() >= Duration::from_millis(200) || done >= picked.size {
                last_emit = Instant::now();
                let frac = if picked.size > 0 { (done as f64 / picked.size as f64).min(1.0) } else { 0.0 };
                let pct = (90.0 * frac * 10.0).round() / 10.0;
                set_entry(app, game_dir, spec.id, |e| {
                    e.status.done = Some(done);
                    e.status.total = Some(picked.size);
                    e.status.pct = Some(pct);
                });
            }
        })?;
        if !fetched {
            return Err("download cancelled".into());
        }

        set_entry(app, game_dir, spec.id, |e| e.status.pct = Some(90.0));
        crate::update::extract(&staging, &picked.asset, "unpacked", &cancel)?;
        let top = gh_product::single_top(&staging.join("unpacked"))
            .ok_or_else(|| format!("{} {} archive did not unpack to a single folder.", spec.name, picked.tag))?;

        let _game_lock = match (spec.try_lock_game)(app) {
            Ok(guard) => guard,
            Err(why) => {
                if allow_defer {
                    set_entry(app, game_dir, spec.id, |e| {
                        e.pending_install = true;
                        e.status.state = "deferred".into();
                        e.status.pct = None;
                        e.status.done = None;
                        e.status.total = None;
                    });
                    return Ok(None);
                }
                return Err(why);
            }
        };

        let dest = version_dir_for(root, &picked.tag);
        let _ = fs::remove_dir_all(&dest);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Cannot create {}: {e}", parent.display()))?;
        }
        fs::rename(&top, &dest).map_err(|e| format!("Cannot stage {} to {}: {e}", spec.name, dest.display()))?;
        if let Err(e) = (spec.on_installed)(&dest, game_dir, &picked.tag) {
            let _ = fs::remove_dir_all(&dest);
            return Err(e);
        }
        write_current(
            root,
            &InstalledRecord {
                tag: picked.tag.clone(),
                asset: picked.asset.clone(),
                sha256: picked.sha256.clone(),
            },
        )?;
        Ok(Some(ComponentUpdated {
            id: spec.id.into(),
            game_id: spec.game_id.into(),
            name: spec.name.into(),
            from: prev_ver,
            to: new_ver,
            url: (!picked.url.is_empty()).then(|| picked.url.clone()),
        }))
    })();

    let _ = fs::remove_dir_all(&staging);
    match result {
        Ok(Some(updated)) => {
            prune_old_versions(root, &picked.tag);
            set_entry(app, game_dir, spec.id, |e| {
                e.pending_install = false;
                e.status.installed_version = (spec.installed_version)(root, game_dir).or_else(|| Some(updated.to.clone()));
                e.status.available_version = None;
                e.status.available_tag = None;
                e.status.release_url = updated.url.clone();
                e.status.state = "up_to_date".into();
                e.status.pct = None;
                e.status.done = None;
                e.status.total = None;
                e.status.error = None;
            });
            let _ = app.emit("component-updated", updated.clone());
            Ok(Some(updated))
        }
        Ok(None) => Ok(None),
        Err(e) => {
            set_entry(app, game_dir, spec.id, |ent| {
                ent.pending_install = false;
                ent.status.state = "failed".into();
                ent.status.pct = None;
                ent.status.done = None;
                ent.status.total = None;
                ent.status.error = Some(e.clone());
            });
            Err(e)
        }
    }
}

fn check_one(app: &AppHandle, spec: &ComponentSpec, game_dir: &Path, force_install: bool) -> Result<ComponentStatus, String> {
    if !spec_applicable(spec, game_dir) {
        let snap = snapshot_all(game_dir);
        return Ok(snap.into_iter().find(|s| s.id == spec.id).expect("component"));
    }
    let Some(root) = component_root(spec) else {
        return Err("The launcher's data folder is unknown.".into());
    };

    let (etag, cached_rel) = {
        let mut map = STATE.lock().unwrap_or_else(|e| e.into_inner());
        let entry = map.entry(spec.id).or_insert_with(|| initial_entry(spec, game_dir));
        if entry.in_flight {
            return Ok(entry.status.clone());
        }
        entry.in_flight = true;
        entry.status.state = "checking".into();
        entry.status.error = None;
        (entry.etag.clone(), entry.cached_release.clone())
    };
    emit_all(app, game_dir);

    let result = (|| -> Result<(), String> {
        let app_ver = app.package_info().version.to_string();
        let release = match fetch_release(spec, etag.as_deref(), &app_ver) {
            Ok(FetchOutcome::NotModified) => cached_rel,
            Ok(FetchOutcome::Found { release, etag: next_etag }) => {
                write_cache(&root, &CheckCache { etag: next_etag.clone(), release: release.clone() });
                let mut map = STATE.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(entry) = map.get_mut(spec.id) {
                    entry.etag = next_etag;
                    entry.cached_release = release.clone();
                }
                release
            }
            Err(e) => {
                set_entry(app, game_dir, spec.id, |ent| {
                    ent.status.state = "failed".into();
                    ent.status.error = Some(e.clone());
                });
                return Err(e);
            }
        };

        let Some(rel) = release else {
            set_entry(app, game_dir, spec.id, |ent| {
                ent.pending_install = false;
                ent.status.available_version = None;
                ent.status.available_tag = None;
                ent.status.release_url = None;
                ent.status.state = "up_to_date".into();
                ent.status.error = None;
            });
            return Ok(());
        };

        let Some(picked) = pick_asset_for(spec, &rel) else {
            set_entry(app, game_dir, spec.id, |ent| {
                ent.pending_install = false;
                ent.status.available_version = None;
                ent.status.available_tag = None;
                ent.status.state = "up_to_date".into();
                ent.status.error = None;
            });
            return Ok(());
        };

        let new_ver = tag_version(spec, &picked.tag).unwrap_or_else(|| picked.tag.clone());
        let cur_ver = (spec.installed_version)(&root, game_dir);
        if !is_version_newer(&new_ver, cur_ver.as_deref()) {
            set_entry(app, game_dir, spec.id, |ent| {
                ent.pending_install = false;
                ent.status.installed_version = cur_ver;
                ent.status.available_version = None;
                ent.status.available_tag = None;
                ent.status.release_url = (!picked.url.is_empty()).then(|| picked.url.clone());
                ent.status.state = "up_to_date".into();
                ent.status.error = None;
            });
            return Ok(());
        }

        let auto = crate::config::load_config(app).mod_loaders_auto_update;
        if force_install || auto {
            install_release(app, spec, &root, game_dir, &rel, !force_install)?;
        } else {
            set_entry(app, game_dir, spec.id, |ent| {
                ent.pending_install = false;
                ent.status.available_version = Some(new_ver);
                ent.status.available_tag = Some(picked.tag);
                ent.status.release_url = (!picked.url.is_empty()).then(|| picked.url.clone());
                ent.status.state = "available".into();
                ent.status.error = None;
            });
        }
        Ok(())
    })();

    {
        let mut map = STATE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(entry) = map.get_mut(spec.id) {
            entry.in_flight = false;
        }
    }
    emit_all(app, game_dir);
    let snap = snapshot_all(game_dir).into_iter().find(|s| s.id == spec.id).expect("component");
    match result {
        Ok(()) => Ok(snap),
        Err(e) => Err(e),
    }
}

/// Checks every applicable mod loader on a background thread (at startup and on the 30-minute game schedule).
pub fn check_all_async(app: AppHandle) {
    std::thread::spawn(move || {
        let _guard = UPDATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let game_dir = crate::config::game_dir(&app);
        for spec in ALL {
            if !spec_applicable(spec, &game_dir) {
                continue;
            }
            if let Err(e) = check_one(&app, spec, &game_dir, false) {
                diagnostic!("component {}: {e}", spec.id);
            }
        }
    });
}

/// Runs any deferred mod loader update for `game_id` once the game is idle.
pub fn on_game_idle(app: &AppHandle, game_id: &'static str) {
    run_pending_for(app.clone(), Some(game_id));
}

pub fn on_game_closed(app: &AppHandle) {
    run_pending_for(app.clone(), None);
}

fn run_pending_for(app: AppHandle, game_id: Option<&'static str>) {
    let has_pending = {
        let map = STATE.lock().unwrap_or_else(|e| e.into_inner());
        ALL.iter().any(|s| {
            game_id.is_none_or(|g| s.game_id == g)
                && map.get(s.id).is_some_and(|e| e.pending_install && !e.in_flight)
        })
    };
    if !has_pending {
        return;
    }
    std::thread::spawn(move || {
        let _guard = UPDATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let game_dir = crate::config::game_dir(&app);
        for spec in ALL {
            if game_id.is_some_and(|g| spec.game_id != g) || !spec_applicable(spec, &game_dir) {
                continue;
            }
            let rel = {
                let map = STATE.lock().unwrap_or_else(|e| e.into_inner());
                map.get(spec.id)
                    .filter(|e| e.pending_install && !e.in_flight)
                    .and_then(|e| e.cached_release.clone())
            };
            if let (Some(root), Some(rel)) = (component_root(spec), rel) {
                if let Err(e) = install_release(&app, spec, &root, &game_dir, &rel, true) {
                    diagnostic!("component {}: deferred update failed: {e}", spec.id);
                }
            }
        }
    });
}

#[tauri::command]
pub fn components_status(app: AppHandle) -> Vec<ComponentStatus> {
    snapshot_all(&crate::config::game_dir(&app))
}

#[tauri::command]
pub async fn component_check(app: AppHandle, id: String) -> Result<ComponentStatus, String> {
    let spec = ALL
        .iter()
        .copied()
        .find(|s| s.id == id)
        .ok_or_else(|| "Unknown mod loader.".to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = UPDATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let game_dir = crate::config::game_dir(&app);
        check_one(&app, spec, &game_dir, false)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn component_update(app: AppHandle, id: String) -> Result<ComponentStatus, String> {
    let spec = ALL
        .iter()
        .copied()
        .find(|s| s.id == id)
        .ok_or_else(|| "Unknown mod loader.".to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = UPDATE_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let game_dir = crate::config::game_dir(&app);
        if !spec_applicable(spec, &game_dir) {
            return Err(format!("{} is not installed for this game.", spec.name));
        }
        let cached = {
            let map = STATE.lock().unwrap_or_else(|e| e.into_inner());
            map.get(spec.id).and_then(|e| e.cached_release.clone())
        };
        if let (Some(root), Some(rel)) = (component_root(spec), cached) {
            if let Some(ver) = tag_version(spec, &rel.tag_name) {
                let cur = (spec.installed_version)(&root, &game_dir);
                if is_version_newer(&ver, cur.as_deref()) {
                    install_release(&app, spec, &root, &game_dir, &rel, false)?;
                    return Ok(snapshot_all(&game_dir).into_iter().find(|s| s.id == spec.id).expect("component"));
                }
            }
        }
        check_one(&app, spec, &game_dir, true)
    })
    .await
    .map_err(|e| e.to_string())?
}
