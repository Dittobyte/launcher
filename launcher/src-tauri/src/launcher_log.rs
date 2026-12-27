// SPDX-License-Identifier: GPL-3.0-or-later
//! `launcher.log` in the settings folder: what the launcher's window does at start, its diagnostics, and why it closed. A window start
//! has no console, so without this a crash leaves nothing behind. Rotated to `launcher.log.prev` when it passes 1 MB. The command line
//! modes do not write it.

use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{SystemTime, UNIX_EPOCH};

pub const FILE: &str = "launcher.log";
pub const PREV: &str = "launcher.log.prev";
const MAX_BYTES: u64 = 1 << 20;

static PATH: OnceLock<PathBuf> = OnceLock::new();

/// The folder the log is in, once `start` ran.
pub fn dir() -> Option<&'static Path> {
    PATH.get().and_then(|p| p.parent())
}

pub fn path() -> Option<&'static Path> {
    PATH.get().map(PathBuf::as_path)
}

fn rotate(path: &Path) {
    if fs::metadata(path).is_ok_and(|m| m.len() > MAX_BYTES) {
        let prev = path.with_file_name(PREV);
        let _ = fs::remove_file(&prev);
        let _ = fs::rename(path, prev);
    }
}

fn append(path: &Path, text: &str) {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(crate::setuplog::format_lines(secs, text).as_bytes());
    }
}

/// Appends to the log; nothing before `start`. A log that cannot be written never stops the launcher.
pub fn line(text: &str) {
    if let Some(path) = PATH.get() {
        append(path, text);
    }
}

/// Opens the log for this window start and has a crash written to it. On Windows a crash also shows a message: without one the window
/// would only vanish.
pub fn start() {
    if let Ok(cfg) = crate::config::launcher_config_path() {
        let path = cfg.with_file_name(FILE);
        rotate(&path);
        let _ = (PATH.set(path), crate::diagnostics::LOG.set(line));
    }
    line(&format!("=== Launcher {} starts ({} {})", env!("CARGO_PKG_VERSION"), std::env::consts::OS, std::env::consts::ARCH));
    let before = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        before(info);
        line(&format!("Crash: {info}"));
        #[cfg(windows)]
        {
            use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
            static SHOWN: AtomicBool = AtomicBool::new(false);
            if !SHOWN.swap(true, SeqCst) {
                let why = info.payload_as_str().unwrap_or_default();
                crate::webview2::show_crash(why, path());
            }
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_stamped_and_a_big_log_is_set_aside() {
        let dir = std::env::temp_dir().join(format!("launcher-log-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(FILE);
        append(&path, "one\ntwo");
        let text = fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 2);
        assert!(text.lines().all(|l| l.contains("Z ")) && text.ends_with("two\n"), "{text}");
        rotate(&path);
        assert!(path.is_file());
        fs::write(&path, vec![b'x'; MAX_BYTES as usize + 1]).unwrap();
        rotate(&path);
        assert!(!path.exists() && dir.join(PREV).is_file());
        let _ = fs::remove_dir_all(&dir);
    }
}
