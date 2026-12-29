// SPDX-License-Identifier: GPL-3.0-or-later
//! Thin Tauri commands for the World Server (co-op v3) screens.

use std::path::Path;

use tauri::AppHandle;

use crate::config::game_dir;
use crate::states::WorldServerArg;
use crate::world_mods::{self, ModRow};
use crate::world_server::{self, ServerStatus, StartOptions, WorldBackup, WorldBackupRestored, WorldFolder};
use crate::world_source::{self, V2Save};

#[tauri::command]
pub fn world_server_status(state: WorldServerArg, tail_lines: Option<usize>) -> ServerStatus {
    world_server::status(&state, tail_lines)
}

#[tauri::command]
pub fn world_server_worlds(app: AppHandle) -> Vec<WorldFolder> {
    world_server::list_worlds(&game_dir(&app))
}

#[tauri::command]
pub fn world_server_folder(world_dir: String) -> WorldFolder {
    world_server::world_folder(Path::new(&world_dir))
}

#[tauri::command]
pub async fn world_server_create_from_save(
    app: AppHandle,
    state: WorldServerArg<'_>,
    name: String,
    source_dir: Option<String>,
    profile_id: Option<String>,
) -> Result<WorldFolder, String> {
    let (st, dir) = (state.inner().clone(), game_dir(&app));
    tauri::async_runtime::spawn_blocking(move || {
        world_server::create_world_from_save(&st, &dir, &name, source_dir.as_deref(), profile_id.as_deref())
    })
    .await
    .map_err(|e| format!("Copy task failed: {e}"))?
}

/// The saves of the first online co-op (v2) in `dir`, or in this Recompia folder when it is None.
#[tauri::command]
pub fn world_server_v2_saves(app: AppHandle, dir: Option<String>) -> Vec<V2Save> {
    match dir.as_deref().map(str::trim).filter(|d| !d.is_empty()) {
        Some(d) => world_source::v2_saves(Path::new(d)),
        None => world_source::own_v2_saves(&game_dir(&app)),
    }
}

/// The game version of the co-op programs ("2.0.1a", "3.0.0"); None before Set up has made them.
#[tauri::command]
pub async fn world_server_game(app: AppHandle) -> Option<&'static str> {
    let dir = game_dir(&app);
    tauri::async_runtime::spawn_blocking(move || world_server::coop_game(&dir).map(|g| g.name())).await.ok().flatten()
}

#[tauri::command]
pub async fn world_server_copy_for_newer_game(app: AppHandle, state: WorldServerArg<'_>, world_dir: String, profile_id: Option<String>) -> Result<WorldFolder, String> {
    let (st, dir) = (state.inner().clone(), game_dir(&app));
    tauri::async_runtime::spawn_blocking(move || world_server::copy_world_for_newer_game(&st, &dir, &world_dir, profile_id.as_deref()))
        .await
        .map_err(|e| format!("Copy task failed: {e}"))?
}

#[tauri::command]
pub fn world_server_has_starter(app: AppHandle) -> bool {
    world_server::has_starter_world(&game_dir(&app))
}

#[tauri::command]
pub async fn world_server_create_new(app: AppHandle, name: String) -> Result<WorldFolder, String> {
    tauri::async_runtime::spawn_blocking(move || world_server::create_new_world(&game_dir(&app), &name))
        .await
        .map_err(|e| format!("Create task failed: {e}"))?
}

#[tauri::command]
pub fn world_server_init_world(app: AppHandle, state: WorldServerArg, world_dir: String, profile_id: Option<String>) -> Result<(), String> {
    world_server::init_new_world(&state, &crate::launch::prepare_coop(&app)?, &world_dir, profile_id.as_deref())
}

#[tauri::command]
pub async fn world_server_start(app: AppHandle, state: WorldServerArg<'_>, opts: StartOptions) -> Result<ServerStatus, String> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || world_server::start_server(&st, &crate::launch::prepare_coop(&app)?, &opts))
        .await
        .map_err(|e| format!("Start task failed: {e}"))?
}

#[tauri::command]
pub async fn world_server_stop(state: WorldServerArg<'_>) -> Result<ServerStatus, String> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || world_server::stop_server(&st))
        .await
        .map_err(|e| format!("Stop task failed: {e}"))?
}

#[tauri::command]
pub fn world_server_send(state: WorldServerArg, command: String) -> Result<(), String> {
    world_server::send_command(&state, &command)
}

#[tauri::command]
pub fn world_server_join(
    app: AppHandle,
    state: WorldServerArg,
    address: String,
    port: u16,
    password: String,
    relay: Option<String>,
    server_id: Option<String>,
    profile_id: Option<String>,
) -> Result<(), String> {
    // the window steps aside for a co-op game as it does for a solo one, and comes back when the last player on this PC has closed theirs
    let minimize = crate::config::load_config(&app).minimize_on_play;
    let back = app.clone();
    world_server::join_server(
        &state,
        &crate::launch::prepare_coop(&app)?,
        &address,
        port,
        &password,
        relay.as_deref(),
        server_id.as_deref(),
        profile_id.as_deref(),
        move || crate::window::restore_after_play(&back, minimize),
    )?;
    crate::window::minimize_for_play(&app, minimize && state.any_client_running());
    Ok(())
}

#[tauri::command]
pub fn world_server_open_dir(app: AppHandle, path: Option<String>) -> Result<(), String> {
    world_server::open_world_dir(&game_dir(&app), path.as_deref())
}

#[tauri::command]
pub fn world_server_backups(world_dir: String) -> Vec<WorldBackup> {
    world_server::list_backups(&world_dir)
}

#[tauri::command]
pub async fn world_server_backup_now(state: WorldServerArg<'_>, world_dir: String) -> Result<WorldBackup, String> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || world_server::backup_world_now(&st, &world_dir))
        .await
        .map_err(|e| format!("Backup task failed: {e}"))?
}

#[tauri::command]
pub async fn world_server_restore_backup(
    state: WorldServerArg<'_>,
    world_dir: String,
    name: String,
) -> Result<WorldBackupRestored, String> {
    let st = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || world_server::restore_world_backup(&st, &world_dir, &name))
        .await
        .map_err(|e| format!("Restore task failed: {e}"))?
}

/// The shared mods of a world's server, with the world's own switches and values (world_mods.rs).
#[tauri::command]
pub async fn world_server_mods(app: AppHandle, world_dir: String) -> Result<Vec<ModRow>, String> {
    tauri::async_runtime::spawn_blocking(move || world_mods::list(&game_dir(&app), Path::new(&world_dir)))
        .await
        .map_err(|e| e.to_string())?
}

/// Switches one of them for the world (`on`), or sets its number `key` to `number`. A running server read its list when it started.
#[tauri::command]
pub async fn world_server_set_mod(
    app: AppHandle,
    state: WorldServerArg<'_>,
    world_dir: String,
    id: String,
    on: Option<bool>,
    key: Option<String>,
    number: Option<f64>,
) -> Result<Vec<ModRow>, String> {
    if world_server::is_running(&state) {
        return Err("Stop the world server first.".into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        world_mods::set(&game_dir(&app), Path::new(&world_dir), &id, on, key.as_deref().zip(number))
    })
    .await
    .map_err(|e| e.to_string())?
}
