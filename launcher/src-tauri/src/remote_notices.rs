// SPDX-License-Identifier: GPL-3.0-or-later
//! Notices the project can change without a release: `NOTICES.md` of the launcher's repository, read raw from GitHub. The page reads and
//! checks the text (src/remote-notices-model.js). The last good copy is kept in the settings folder for a start without internet, and
//! beside the shared launcher.json the notices the player closed: the page's own storage reaches the disk only seconds later, or never
//! when the launcher is ended before that.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use tauri::AppHandle;

use crate::{
    config::{config_path, launcher_config_path},
    download,
};

const URL: &str = "https://raw.githubusercontent.com/Dittobyte/launcher/main/NOTICES.md";
const LIMIT: u64 = 64 * 1024;
/// How many closed notices are remembered, the newest ones.
const CLOSED_MAX: usize = 100;
static CLOSED: Mutex<()> = Mutex::new(());

/// The file as text: none for one that is too large, empty or not text (what is kept then stays).
fn usable(body: &[u8]) -> Option<&str> {
    let text = std::str::from_utf8(body).ok()?;
    (body.len() as u64 <= LIMIT && text.contains("# Launcher notices")).then_some(text)
}

fn fetch() -> Result<Vec<u8>, String> {
    let resp = download::agent(false).get(URL).call().map_err(|e| e.to_string())?;
    let mut body = Vec::new();
    resp.into_reader().take(LIMIT + 1).read_to_end(&mut body).map_err(|e| e.to_string())?;
    Ok(body)
}

fn load(cache: &Path, refresh: bool, fetch: impl FnOnce() -> Result<Vec<u8>, String>) -> String {
    let kept = std::fs::read(cache).ok().and_then(|b| usable(&b).map(str::to_owned)).unwrap_or_default();
    if !refresh {
        return kept;
    }
    match fetch() {
        Ok(body) => match usable(&body) {
            Some(text) => {
                if text != kept {
                    if let Err(e) = crate::settings::write_atomic(cache, text) {
                        diagnostic!("notices not kept: {}", e);
                    }
                }
                text.to_owned()
            }
            None => kept,
        },
        Err(e) => {
            diagnostic!("notices: {}", e);
            kept
        }
    }
}

/// The notices' text: the kept copy, or with `refresh` the one on GitHub (the kept copy when that fails, "" when there is none).
#[tauri::command]
pub async fn remote_notices(app: AppHandle, refresh: Option<bool>) -> String {
    let Ok(cache) = config_path(&app).map(|p| p.with_file_name("notices.md")) else { return String::new() };
    tauri::async_runtime::spawn_blocking(move || load(&cache, refresh.unwrap_or(false), fetch)).await.unwrap_or_default()
}

fn closed_file() -> Result<PathBuf, String> {
    Ok(launcher_config_path()?.with_file_name("closed-notices.json"))
}

/// None of them when the file is missing or damaged: a notice then shows once more.
fn read_closed(file: &Path) -> Vec<String> {
    std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

fn add_closed(file: &Path, keys: Vec<String>) -> Result<(), String> {
    let _one = CLOSED.lock().unwrap_or_else(|e| e.into_inner());
    let kept = read_closed(file);
    let mut all = kept.clone();
    for key in keys {
        if !key.is_empty() && !all.contains(&key) {
            all.push(key);
        }
    }
    if all == kept {
        return Ok(());
    }
    all.drain(..all.len().saturating_sub(CLOSED_MAX));
    crate::settings::write_atomic(file, &serde_json::to_string(&all).map_err(|e| e.to_string())?)
}

/// What the closed notices are remembered by (noticeKey in src/remote-notices-model.js).
#[tauri::command]
pub fn closed_notices() -> Vec<String> {
    closed_file().map(|f| read_closed(&f)).unwrap_or_default()
}

/// Remembers closed notices. Not async: they are on the disk before the launcher can be closed.
#[tauri::command]
pub fn close_notices(keys: Vec<String>) -> Result<(), String> {
    add_closed(&closed_file()?, keys)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_good_copy_stays() {
        let dir = std::env::temp_dir().join(format!("notices-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cache = dir.join("notices.md");
        let good = "# Launcher notices\n\n## A\n- where: solo\n";
        assert_eq!(load(&cache, true, || Err("offline".into())), "");
        assert_eq!(load(&cache, true, || Ok(good.into())), good);
        assert_eq!(load(&cache, false, || panic!("no request without refresh")), good);
        for bad in [Err("offline".into()), Ok(b"404: Not Found".to_vec()), Ok(vec![0xff; 9]), Ok(format!("{good}{}", "x".repeat(70_000)).into_bytes())] {
            assert_eq!(load(&cache, true, || bad), good);
        }
        // taking every notice out empties it for the players too
        assert_eq!(load(&cache, true, || Ok(b"# Launcher notices\n".to_vec())), "# Launcher notices\n");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn closed_notices_are_kept() {
        let dir = std::env::temp_dir().join(format!("closed-notices-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("closed-notices.json");
        let add = |keys: &[&str]| add_closed(&file, keys.iter().map(|k| k.to_string()).collect()).unwrap();
        assert!(read_closed(&file).is_empty());
        add(&[]);
        assert!(!file.exists(), "nothing closed, no file");
        add(&["a"]);
        add(&["b", "a", ""]);
        assert_eq!(read_closed(&file), ["a", "b"]);
        std::fs::write(&file, "[\"a").unwrap();
        assert!(read_closed(&file).is_empty());
        add(&["c"]);
        assert_eq!(read_closed(&file), ["c"], "a damaged file does not stop the next one");
        let many: Vec<String> = (0..CLOSED_MAX).map(|n| n.to_string()).collect();
        add_closed(&file, many.clone()).unwrap();
        assert_eq!(read_closed(&file), many, "the oldest goes first");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// Reads the real file: cargo test live_notices -- --ignored
    #[test]
    #[ignore = "needs internet"]
    fn live_notices() {
        let body = fetch().unwrap();
        assert!(usable(&body).unwrap().contains("coop-beta"));
    }
}
