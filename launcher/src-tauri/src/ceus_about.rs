// SPDX-License-Identifier: GPL-3.0-or-later
//! Ceus About actions. The host owns the list of removable files.
use crate::{ceus_cmds, logbundle, play, zipout::ZipOut};
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use tauri::{AppHandle, Manager};

const LOG_LIMIT: u64 = 2 << 20;

pub(crate) struct SetupLog {
    file: fs::File,
    length: u64,
}

impl SetupLog {
    // A failed diagnostic write must never block setup. Replace the old file rather
    // than truncating in place, since it could have a hard link outside the folder.
    pub(crate) fn start(data: &Path) -> Option<Self> {
        if !plain(data, true) {
            return None;
        }
        let dir = data.join("logs");
        fs::create_dir_all(&dir).ok()?;
        if !plain(&dir, true) {
            return None;
        }
        let path = dir.join("setup.log");
        if plain(&path, false) {
            fs::remove_file(&path).ok()?;
        }
        let file = fs::OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(path)
            .ok()?;
        Some(Self { file, length: 0 })
    }

    fn append(&mut self, text: &str) -> std::io::Result<()> {
        let stamp = chrono::Utc::now().format("%Y-%m-%d %H:%M:%SZ");
        let line = format!("{stamp} {text}\n");
        // The child reader already caps each record. Keep the newest half when full.
        if self.length + line.len() as u64 > LOG_LIMIT {
            self.file
                .seek(SeekFrom::Start(self.length.saturating_sub(LOG_LIMIT / 2)))?;
            let mut tail = Vec::new();
            (&mut self.file)
                .take(LOG_LIMIT / 2)
                .read_to_end(&mut tail)?;
            let start = tail.iter().position(|&b| b == b'\n').map_or(0, |i| i + 1);
            self.file.rewind()?;
            self.file.set_len(0)?;
            self.file.write_all(&tail[start..])?;
            self.length = (tail.len() - start) as u64;
        }
        self.file.write_all(line.as_bytes())?;
        self.length += line.len() as u64;
        Ok(())
    }

    pub(crate) fn write(log: &mut Option<Self>, text: &str) {
        if log.as_mut().is_some_and(|file| file.append(text).is_err()) {
            *log = None;
        }
    }
}

fn read_setup_log(data: &Path, open: bool, full: bool) -> Result<String, String> {
    let dir = data.join("logs");
    let path = dir.join("setup.log");
    if !plain(data, true) || !plain(&dir, true) || !plain(&path, false) {
        return Err("There is no setup log yet: it is written when Set up starts.".into());
    }
    if open {
        play::open_with_shell(&path)?;
        return Ok(String::new());
    }
    let max = if full { LOG_LIMIT } else { 32 << 10 };
    let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(max)))
        .map_err(|e| e.to_string())?;
    let mut data_bytes = Vec::new();
    file.take(max)
        .read_to_end(&mut data_bytes)
        .map_err(|e| e.to_string())?;
    let text = String::from_utf8_lossy(&data_bytes);
    Ok(logbundle::redact(&text, &logbundle::Private::of(data)))
}

#[tauri::command]
pub async fn ceus_setup_log(open: bool, full: bool) -> Result<String, String> {
    let data = ceus_cmds::data_dir()?;
    tauri::async_runtime::spawn_blocking(move || read_setup_log(&data, open, full))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn ceus_open_folder(kind: String) -> Result<(), String> {
    let data = ceus_cmds::data_dir()?;
    let path = match kind.as_str() {
        "install" => ceus_cmds::install_dir()?,
        "data" => data,
        "logs" | "screenshots" | "mods" | "save" | "cheats" => data.join(kind),
        _ => return Err("Unknown Ceus folder.".into()),
    };
    if !path.is_dir() {
        return Err("Ceus has not created that folder yet.".into());
    }
    play::open_with_shell(&path)
}

fn plain(path: &Path, directory: bool) -> bool {
    let Ok(meta) = path.symlink_metadata() else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        } // includes junctions
    }
    if directory {
        meta.is_dir()
    } else {
        meta.is_file()
    }
}

fn bundle(data: &Path) -> Result<Vec<u8>, String> {
    if !plain(data, true) {
        return Err("Ceus has no local data folder yet.".into());
    }
    let mut zip = ZipOut::new();
    let mut found = false;
    let private = logbundle::Private::of(data);
    // Only known diagnostic files, never an arbitrary folder or a game dump.
    for name in [
        "logs/Ceus.log",
        "logs/setup.log",
        "logs/play.log",
        "logs/play-anterior.log",
        "ceus.ini",
    ] {
        let path = data.join(name);
        if !plain(path.parent().unwrap(), true) || !plain(&path, false) {
            continue;
        }
        let mut file = fs::File::open(path).map_err(|e| e.to_string())?;
        let len = file.metadata().map_err(|e| e.to_string())?.len();
        let offset = len.saturating_sub(logbundle::MAX_FILE);
        if name.ends_with(".ini") && offset != 0 {
            continue;
        }
        file.seek(SeekFrom::Start(offset))
            .map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        file.take(logbundle::MAX_FILE)
            .read_to_end(&mut bytes)
            .map_err(|e| e.to_string())?;
        let mut text = String::from_utf8_lossy(&bytes).into_owned();
        if name.ends_with(".ini") {
            text = logbundle::redact_ini(&text);
        }
        zip.add(name, logbundle::redact(&text, &private).as_bytes())?;
        found = true;
    }
    if !found {
        return Err("No Ceus logs or settings to save yet.".into());
    }
    Ok(zip.finish())
}

#[tauri::command]
pub async fn ceus_export_logs(app: AppHandle) -> Result<String, String> {
    let data = ceus_cmds::data_dir()?;
    let dir = app
        .path()
        .download_dir()
        .ok()
        .filter(|d| d.is_dir())
        .unwrap_or_else(|| data.clone());
    tauri::async_runtime::spawn_blocking(move || {
        let bytes = bundle(&data)?;
        let path = dir.join(format!(
            "ceus-logs-{}.zip",
            chrono::Local::now().format("%Y%m%d-%H%M%S-%3f")
        ));
        let mut f = fs::File::create_new(&path).map_err(|e| e.to_string())?;
        if let Err(e) = f.write_all(&bytes).and_then(|_| f.sync_all()) {
            drop(f);
            let _ = fs::remove_file(&path);
            return Err(e.to_string());
        }
        drop(f);
        let _ = play::open_with_shell(&dir);
        Ok(crate::dump::fwd(&path))
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub async fn ceus_remove_game_files(app: AppHandle) -> Result<(), String> {
    let claim = ceus_cmds::claim(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let _claim = claim;
        let data = ceus_cmds::data_dir()?;
        let root = data.parent().ok_or("Unknown Ceus folder.")?;
        if !plain(root, true) || !plain(&data, true) || !plain(&data.join("extracted"), true) {
            return Err("No local Ceus game files to remove.".to_string());
        }
        let status = ceus_cmds::command(root)?
            .arg("--delete-game")
            .status()
            .map_err(|e| e.to_string())?;
        ceus_cmds::forget_status();
        if !status.success() {
            return Err(
                "Ceus could not remove all game files. Close the game and try again.".into(),
            );
        }
        Ok(())
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn live_setup_log_keeps_a_bounded_tail_and_resets() {
        let dir = crate::fsutil::temp_beside(&std::env::temp_dir().join("ceus-setup"));
        fs::create_dir(&dir).unwrap();
        assert!(read_setup_log(&dir, false, false).is_err());
        let mut log = SetupLog::start(&dir);
        SetupLog::write(&mut log, "progress 0.2 Preparing");
        assert!(read_setup_log(&dir, false, false)
            .unwrap()
            .contains("Preparing"));
        for _ in 0..150 {
            SetupLog::write(&mut log, &"x".repeat(16384));
        }
        SetupLog::write(&mut log, "[stderr] setup failed");
        assert!(dir.join("logs/setup.log").metadata().unwrap().len() <= LOG_LIMIT);
        let tail = read_setup_log(&dir, false, false).unwrap();
        assert!(!tail.contains("Preparing") && tail.contains("setup failed"));
        drop(log);
        assert!(SetupLog::start(&dir).is_some());
        assert_eq!(read_setup_log(&dir, false, true).unwrap(), "");
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn export_only_includes_diagnostics() {
        let dir = crate::fsutil::temp_beside(&std::env::temp_dir().join("ceus-about"));
        fs::create_dir(&dir).unwrap();
        fs::create_dir(dir.join("logs")).unwrap();
        fs::write(dir.join("logs/prod.keys"), "private").unwrap();
        fs::write(dir.join("save"), "private").unwrap();
        assert!(bundle(&dir).is_err());
        fs::write(dir.join("logs/Ceus.log"), "ok").unwrap();
        fs::write(dir.join("ceus.ini"), "password=private").unwrap();
        let bytes = bundle(&dir).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).unwrap();
        assert_eq!(zip.len(), 2);
        assert!(zip.by_name("logs/Ceus.log").is_ok());
        let mut ini = String::new();
        zip.by_name("ceus.ini")
            .unwrap()
            .read_to_string(&mut ini)
            .unwrap();
        assert!(!ini.contains("private"));
        fs::remove_dir_all(dir).unwrap();
    }
}
