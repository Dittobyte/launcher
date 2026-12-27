// SPDX-License-Identifier: GPL-3.0-or-later
//! The command behind "Save logs for a bug report" (logbundle.rs builds the zip).

use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

use crate::config::game_dir;
use crate::preflight::{self, Vulkan};
use crate::{host, logbundle, play, recompia_version};

#[derive(Serialize)]
pub struct Saved {
    /// The zip, with forward slashes.
    pub path: String,
}

/// launcher and Recompia version, OS, CPU, RAM and GPUs, one fact a line.
pub fn system_text() -> String {
    let (vulkan, ram, cpu) = preflight::machine();
    let mut t = format!("Dittobyte launcher {}\nRecompia {}\nOS: {} ({})\n", env!("CARGO_PKG_VERSION"), recompia_version::here().unwrap_or_else(|| "unknown".into()), host::os_name(), std::env::consts::ARCH);
    t.push_str(&format!("CPU: {}\n", cpu.unwrap_or_else(|| "unknown".into())));
    if let Some(r) = ram {
        t.push_str(&format!("RAM: {} GiB\n", r >> 30));
    }
    match vulkan {
        Vulkan::Gpus(g) => g.iter().for_each(|g| t.push_str(&format!("GPU: {} (Vulkan {}.{}{})\n", g.name, g.api.0, g.api.1, if g.software { ", software" } else { "" }))),
        Vulkan::NoLoader(e) | Vulkan::Failed(e) => t.push_str(&format!("GPU: not found ({})\n", e)),
    }
    t
}

/// Saves the logs as `recompia-logs-<time>.zip` in Downloads, else on the desktop, else in the game folder. `line`: what the player wrote
/// for a report that could not be sent (report_game.rs), "" for none.
pub fn save_zip(game: &Path, line: &str) -> Result<PathBuf, String> {
    let dir = [dirs::download_dir(), dirs::desktop_dir()].into_iter().flatten().find(|d| d.is_dir()).unwrap_or_else(|| game.to_path_buf());
    let path = dir.join(format!("recompia-logs-{}.zip", chrono::Local::now().format("%Y%m%d-%H%M%S")));
    let mut system = system_text();
    if !line.is_empty() {
        system.push_str(&format!("Report: {line}\n"));
    }
    let zip = logbundle::build(game, crate::launcher_log::dir(), logbundle::coop_dir(game).as_deref(), &system)?;
    std::fs::write(&path, zip).map_err(|e| format!("Cannot write {}: {}", crate::dump::fwd(&path), e))?;
    Ok(path)
}

/// Writes `recompia-logs-<time>.zip` where the player finds it, shows the folder and says where the file is.
#[tauri::command]
pub async fn save_log_bundle(app: AppHandle, _public_relay: Option<String>) -> Result<Saved, String> {
    let game = game_dir(&app);
    let out = tauri::async_runtime::spawn_blocking(move || save_zip(&game, "")).await.map_err(|e| e.to_string())??;
    // the folder opens as a convenience: a file manager that does not start is not a failed save
    let _ = out.parent().map(play::open_with_shell);
    Ok(Saved { path: crate::dump::fwd(&out) })
}
