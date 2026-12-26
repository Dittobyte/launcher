// SPDX-License-Identifier: GPL-3.0-or-later
//! The save editor: Pokopia Editor (github.com/cycalo/Pokopia-Editor, GPL-3.0), a program of its own that opens in its own window. The
//! pure part: which release asset this platform takes, where the program is in the install, and how a new release takes its place.
//! editor_cmds.rs downloads, updates and starts it.
//!
//! `<app local data>/pokopia-editor/app/` is the install: the program (one file; on macOS the .app folder) and `release.json`, the
//! release it came from. The two are swapped in together, so an interrupted update leaves the old release or none, never a mix.

use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

pub const REPO: &str = "cycalo/Pokopia-Editor";
/// A list, not `latest`: some of its releases hold only mods, and then the editor of an earlier one is the newest.
pub const RELEASES_URL: &str = "https://api.github.com/repos/cycalo/Pokopia-Editor/releases?per_page=20";

/// The end of this platform's asset name; None where the editor has no build (Linux on ARM).
pub const ASSET_SUFFIX: Option<&str> = if cfg!(windows) {
    Some("PokopiaEditor.exe")
} else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
    Some("-x86_64.AppImage")
} else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
    Some("-macOS-arm64.zip")
} else {
    None
};

/// What the asset is called in the install: a fixed name, so an update replaces it whatever the release calls it.
const INSTALLED_NAME: &str = if cfg!(windows) {
    "PokopiaEditor.exe"
} else if cfg!(target_os = "macos") {
    "Pokopia Editor.app"
} else {
    "PokopiaEditor.AppImage"
};

const APP_DIR: &str = "app";
const RELEASE_FILE: &str = "release.json";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
struct Release {
    tag: String,
}

/// The installed editor: its release and the file to start.
#[derive(Clone, Debug, PartialEq)]
pub struct Installed {
    pub tag: String,
    pub program: PathBuf,
}

fn program_in(app: &Path) -> PathBuf {
    let p = app.join(INSTALLED_NAME);
    if cfg!(target_os = "macos") { p.join("Contents").join("MacOS").join("PokopiaEditor") } else { p }
}

/// The editor in the launcher's folder for it, when both its program and its release record are there.
pub fn installed(root: &Path) -> Option<Installed> {
    let app = root.join(APP_DIR);
    let r: Release = serde_json::from_str(&fs::read_to_string(app.join(RELEASE_FILE)).ok()?).ok()?;
    let program = program_in(&app);
    (!r.tag.is_empty() && program.is_file()).then_some(Installed { tag: r.tag, program })
}

/// Puts the downloaded `package` (the program file, or the unpacked .app) of release `tag` in place of what is installed. On an error
/// the old install is back where it was.
pub fn install(root: &Path, package: &Path, tag: &str) -> Result<(), String> {
    let (app, new, old) = (root.join(APP_DIR), root.join("app.new"), root.join("app.old"));
    let failed = |e: std::io::Error| format!("The save editor could not be installed: {e}");
    for left in [&new, &old] {
        if left.exists() {
            fs::remove_dir_all(left).map_err(failed)?;
        }
    }
    fs::create_dir_all(&new).map_err(failed)?;
    fs::rename(package, new.join(INSTALLED_NAME)).map_err(failed)?;
    let program = program_in(&new);
    if !program.is_file() {
        let _ = fs::remove_dir_all(&new);
        return Err("The save editor could not be installed: its package is not laid out as expected.".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).map_err(failed)?;
    }
    let record = serde_json::to_string(&Release { tag: tag.into() }).map_err(|e| e.to_string())?;
    fs::write(new.join(RELEASE_FILE), record).map_err(failed)?;
    let had = app.exists();
    if had {
        fs::rename(&app, &old).map_err(failed)?;
    }
    if let Err(e) = fs::rename(&new, &app) {
        if had {
            let _ = fs::rename(&old, &app);
        }
        return Err(failed(e));
    }
    let _ = fs::remove_dir_all(&old);
    Ok(())
}

/// Deletes what the save editor before this one (PokoHex, built into the launcher up to 1.0.1) left behind: its data tool in the
/// launcher's folder and the names and pictures that tool made in the game folder. Both were the launcher's own files.
pub fn remove_previous_editor(install: &Path, game_dir: &Path) {
    let tool = install.join("tools").join("pokohex");
    if ["pokohex-extract", "pokohex-extract.exe"].iter().any(|f| tool.join(f).is_file()) {
        let _ = fs::remove_dir_all(&tool);
    }
    let data = game_dir.join("pokohex_data");
    if data.join("manifest.json").is_file() && data.join("source.txt").is_file() {
        let _ = fs::remove_dir_all(&data);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("editor-app-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// A downloaded package of this platform's kind whose program holds `text`.
    fn package(root: &Path, text: &str) -> PathBuf {
        let p = root.join("download");
        let program = if cfg!(target_os = "macos") { p.join("Contents/MacOS/PokopiaEditor") } else { p.clone() };
        fs::create_dir_all(program.parent().unwrap()).unwrap();
        fs::write(program, text).unwrap();
        p
    }

    #[test]
    fn a_new_release_takes_the_place_of_the_old_one() {
        let root = scratch("install");
        assert_eq!(installed(&root), None);
        for (tag, text) in [("v1.15.0", "one"), ("v1.16.0", "two")] {
            install(&root, &package(&root, text), tag).unwrap();
            let got = installed(&root).unwrap();
            assert_eq!(got.tag, tag);
            assert_eq!(fs::read_to_string(got.program).unwrap(), text);
        }
        assert!(!root.join("app.old").exists() && !root.join("app.new").exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_failed_install_keeps_the_old_release() {
        let root = scratch("failed");
        install(&root, &package(&root, "one"), "v1.15.0").unwrap();
        assert!(install(&root, &root.join("missing"), "v1.16.0").is_err());
        assert_eq!(installed(&root).unwrap().tag, "v1.15.0");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn only_the_previous_editors_own_folders_are_removed() {
        let root = scratch("previous");
        let (tool, data) = (root.join("tools/pokohex"), root.join("pokohex_data"));
        fs::create_dir_all(&tool).unwrap();
        fs::create_dir_all(&data).unwrap();
        fs::create_dir_all(root.join("tools/build")).unwrap();
        fs::write(data.join("mine.txt"), "x").unwrap();
        remove_previous_editor(&root, &root);
        assert!(tool.exists() && data.exists(), "folders that are not recognised stay");
        fs::write(tool.join("pokohex-extract"), "x").unwrap();
        fs::write(data.join("manifest.json"), "{}").unwrap();
        fs::write(data.join("source.txt"), "x").unwrap();
        remove_previous_editor(&root, &root);
        assert!(!tool.exists() && !data.exists() && root.join("tools/build").exists());
        let _ = fs::remove_dir_all(&root);
    }
}
