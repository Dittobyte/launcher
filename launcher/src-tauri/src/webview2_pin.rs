// SPDX-License-Identifier: GPL-3.0-or-later
//! Which WebView2 the launcher may download for itself (`launcher/webview2.json`), and the note it keeps about using that copy.
//!
//! Microsoft offers only its newest releases, so the pin is read from GitHub when it is needed and the one built in is the reserve.
//! webview2-pin.yml keeps the file current. The address must be Microsoft's download server, whatever the file says.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const URL: &str = "https://raw.githubusercontent.com/Dittobyte/launcher/main/launcher/webview2.json";
const BUILT_IN: &str = include_str!("../../webview2.json");
const HOST: &str = "https://msedge.sf.dl.delivery.mp.microsoft.com/";
pub const EXE: &str = "msedgewebview2.exe";
const NOTE: &str = "state.json";

#[derive(Deserialize, Clone, Debug, PartialEq)]
pub struct Pin {
    pub version: String,
    pub url: String,
    pub size: u64,
    pub sha256: String,
}

/// Digits and dots only: it becomes a folder name.
fn is_version(v: &str) -> bool {
    v.split('.').count() == 4 && v.split('.').all(|n| !n.is_empty() && n.len() < 8 && n.bytes().all(|b| b.is_ascii_digit()))
}

pub fn parse(text: &str) -> Option<Pin> {
    let p: Pin = serde_json::from_str(text).ok()?;
    let good = is_version(&p.version)
        && p.url.starts_with(HOST)
        && p.url.ends_with(".x64.cab")
        && (50 << 20..2 << 30).contains(&p.size)
        && p.sha256.len() == 64
        && p.sha256.bytes().all(|b| b.is_ascii_hexdigit());
    good.then_some(p)
}

pub fn built_in() -> Pin {
    parse(BUILT_IN).expect("webview2.json")
}

/// Free space the download, the unpacked files (a little over twice the download) and some air need.
pub fn space_needed(pin: &Pin) -> u64 {
    pin.size * 7 / 2
}

/// Kept beside the launcher's own copy: use it as long as Windows still has the WebView2 that failed.
#[derive(Serialize, Deserialize, Debug, PartialEq)]
pub struct Note {
    /// Windows' version when it failed; "" when it had none.
    pub windows: String,
    /// The launcher's own copy: the name of its folder.
    pub own: String,
}

pub fn write_note(root: &Path, note: &Note) -> Result<(), String> {
    crate::settings::write_atomic(&root.join(NOTE), &serde_json::to_string(note).map_err(|e| e.to_string())?)
}

pub fn read_note(root: &Path) -> Option<Note> {
    serde_json::from_str(&std::fs::read_to_string(root.join(NOTE)).ok()?).ok()
}

/// The folder of a complete own copy in `root`, the newest one. Unpacking happens under another name, so a version's folder is whole.
pub fn own_copy(root: &Path) -> Option<PathBuf> {
    let number = |v: &str| v.split('.').filter_map(|n| n.parse::<u32>().ok()).collect::<Vec<_>>();
    std::fs::read_dir(root)
        .ok()?
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|v| is_version(v) && root.join(v).join(EXE).is_file())
        .max_by_key(|v| number(v))
        .map(|v| root.join(v))
}

/// Stops using the own copy. This process may still hold some of its files, so the note and the programs go first: what is left is not
/// taken for a copy, and `install` clears it.
pub fn discard(root: &Path) {
    let _ = std::fs::remove_file(root.join(NOTE));
    while let Some(dir) = own_copy(root) {
        if std::fs::remove_file(dir.join(EXE)).is_err() {
            break;
        }
    }
    let _ = std::fs::remove_dir_all(root);
}

/// The own copy to start with, or None for Windows' WebView2: nothing failed so far, the copy is gone, or Windows has another version now.
pub fn chosen(root: &Path, windows: impl FnOnce() -> String) -> Option<PathBuf> {
    let note = read_note(root)?;
    let dir = is_version(&note.own).then(|| root.join(&note.own)).filter(|d| d.join(EXE).is_file())?;
    (note.windows == windows()).then_some(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_pin_is_good_and_a_strange_one_is_refused() {
        let pin = built_in();
        assert!(pin.url.contains(&pin.version));
        let text = |url: &str, version: &str| format!(r#"{{"version":"{version}","url":"{url}","size":{},"sha256":"{}"}}"#, pin.size, pin.sha256);
        assert_eq!(parse(&text(&pin.url, &pin.version)), Some(pin.clone()));
        for url in ["https://example.com/a.x64.cab", "http://msedge.sf.dl.delivery.mp.microsoft.com/a.x64.cab", "https://msedge.sf.dl.delivery.mp.microsoft.com.example.com/a.x64.cab"] {
            assert_eq!(parse(&text(url, &pin.version)), None);
        }
        for version in ["..", "1.2.3", "1.2.3.4/x", "1.2..4"] {
            assert_eq!(parse(&text(&pin.url, version)), None);
        }
    }

    #[test]
    fn the_own_copy_is_used_until_windows_has_another_version() {
        let root = std::env::temp_dir().join(format!("webview2-pin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("159.0.1.2")).unwrap();
        assert_eq!(chosen(&root, String::new), None);
        write_note(&root, &Note { windows: "159.0.4.78".into(), own: "159.0.1.2".into() }).unwrap();
        assert_eq!((chosen(&root, || "159.0.4.78".into()), own_copy(&root)), (None, None), "a folder without the program");
        std::fs::write(root.join("159.0.1.2").join(EXE), "x").unwrap();
        assert_eq!(chosen(&root, || "159.0.4.78".into()), Some(root.join("159.0.1.2")));
        assert_eq!(chosen(&root, || "160.0.0.1".into()), None);
        std::fs::create_dir_all(root.join("99.0.0.1")).unwrap();
        std::fs::write(root.join("99.0.0.1").join(EXE), "x").unwrap();
        assert_eq!(own_copy(&root), Some(root.join("159.0.1.2")));
        discard(&root);
        assert!(!root.exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}
