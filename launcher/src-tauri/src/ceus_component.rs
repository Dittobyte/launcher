// SPDX-License-Identifier: GPL-3.0-or-later
//! Ceus Mod Loader component (`Dittobyte/Ceus` releases prefixed `modloader-v`).
//!
//! Ceus loads the newer of two copies: the one packaged in `<ceus version dir>/modloader/` and the downloaded one in
//! `<ceus data>/modloader/` (holding `ceus-modloader.dll` on Windows or `libceus-modloader.so` on Linux, `VERSION`, and
//! `LICENSE-modtopia.txt`). Never replaces a loader with an older version, and never swaps while Ceus is running or setting up.

use std::any::Any;
use std::cmp::Ordering;
use std::fs;
use std::path::{Path, PathBuf};
use tauri::AppHandle;

use crate::components::{compare_versions, ComponentSpec, ReleaseSource};

pub const LIB_FILE: &str = if cfg!(windows) {
    "ceus-modloader.dll"
} else {
    "libceus-modloader.so"
};

const PLATFORM_SUFFIX: &str = if cfg!(windows) {
    "-windows-x64.zip"
} else {
    "-linux-x64.tar.gz"
};

pub static SPEC: ComponentSpec = ComponentSpec {
    id: "ceus-modloader",
    game_id: "ceus",
    name: "Ceus Mod Loader",
    source: ReleaseSource::Prefixed {
        repo: "Dittobyte/Ceus",
        tag_prefix: "modloader-v",
    },
    asset_prefix: Some("ceus-modloader-"),
    asset_suffixes: &[PLATFORM_SUFFIX],
    platform_supported: crate::ceus_cmds::SUPPORTED,
    require_game_installed: true,
    is_game_installed,
    is_game_busy,
    try_lock_game,
    installed_version,
    on_installed,
};

fn is_game_installed(_game_dir: &Path) -> bool {
    crate::ceus_cmds::is_installed() && crate::ceus_cmds::has_modloader()
}

fn is_game_busy(app: &AppHandle) -> bool {
    use crate::states::States;
    crate::ceus_cmds::game_running()
        || crate::ceus_cmds::preparing()
        || crate::ceus_cmds::busy_reason().is_some()
        || app.updates().busy()
}

fn try_lock_game(app: &AppHandle) -> Result<Box<dyn Any + Send>, String> {
    crate::ceus_cmds::claim(app).map(|c| Box::new(c) as Box<dyn Any + Send>)
}

fn plain_file(path: &Path) -> bool {
    let Ok(meta) = fs::symlink_metadata(path) else {
        return false;
    };
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if meta.file_attributes() & 0x400 != 0 {
            return false;
        }
    }
    meta.is_file()
}

/// Reads a valid numeric version from `<dir>/VERSION` when `<dir>/<LIB_FILE>` is also present.
pub fn read_dir_version(dir: &Path) -> Option<String> {
    if !plain_file(&dir.join(LIB_FILE)) {
        return None;
    }
    let raw = fs::read_to_string(dir.join("VERSION")).ok()?;
    let trimmed = raw.trim();
    crate::components::parse_version(trimmed).map(|_| trimmed.trim_start_matches(['v', 'V']).to_string())
}

/// Effective Ceus Mod Loader version: the newer of the packaged copy and `<ceus data>/modloader/`.
pub fn effective_version(install_dir: Option<&Path>, data_dir: Option<&Path>) -> Option<String> {
    let pkg = install_dir.and_then(|d| read_dir_version(&d.join("modloader")));
    let data = data_dir.and_then(|d| read_dir_version(&d.join("modloader")));
    match (pkg, data) {
        (Some(p), Some(d)) => {
            if compare_versions(&d, &p) == Some(Ordering::Greater) {
                Some(d)
            } else {
                Some(p)
            }
        }
        (Some(p), None) => Some(p),
        (None, Some(d)) => Some(d),
        (None, None) => None,
    }
}

fn installed_version(_root: &Path, _game_dir: &Path) -> Option<String> {
    let install = crate::ceus_cmds::install_dir_opt();
    let data = crate::ceus_cmds::data_dir().ok();
    effective_version(install.as_deref(), data.as_deref())
}

/// Validates an unpacked Ceus Mod Loader folder (`<LIB_FILE>`, `VERSION`, `LICENSE-modtopia.txt`) and atomically swaps
/// it into `<data_dir>/modloader/` when its version is newer than the current effective version.
pub fn activate_in_ceus(
    version_dir: &Path,
    install_dir: Option<&Path>,
    data_dir: &Path,
) -> Result<bool, String> {
    let src_lib = version_dir.join(LIB_FILE);
    let src_ver = version_dir.join("VERSION");
    let src_lic = version_dir.join("LICENSE-modtopia.txt");
    if !plain_file(&src_lib) {
        return Err(format!("Ceus Mod Loader package lacks {LIB_FILE}."));
    }
    if !plain_file(&src_ver) {
        return Err("Ceus Mod Loader package lacks VERSION.".into());
    }
    if !plain_file(&src_lic) {
        return Err("Ceus Mod Loader package lacks LICENSE-modtopia.txt.".into());
    }
    let new_ver = fs::read_to_string(&src_ver)
        .map_err(|e| format!("Cannot read VERSION: {e}"))?;
    let new_ver = new_ver.trim();
    if crate::components::parse_version(new_ver).is_none() {
        return Err(format!("Invalid Ceus Mod Loader VERSION: {new_ver}"));
    }

    if let Some(cur) = effective_version(install_dir, Some(data_dir)) {
        match compare_versions(new_ver, &cur) {
            Some(Ordering::Less) | None => return Ok(false),
            Some(Ordering::Equal) => {
                let dest = data_dir.join("modloader");
                let same = fs::read(dest.join(LIB_FILE)).ok() == fs::read(&src_lib).ok()
                    && fs::read(dest.join("VERSION")).ok() == fs::read(&src_ver).ok()
                    && fs::read(dest.join("LICENSE-modtopia.txt")).ok() == fs::read(&src_lic).ok();
                if same {
                    return Ok(false);
                }
            }
            Some(Ordering::Greater) => {}
        }
    }

    fs::create_dir_all(data_dir).map_err(|e| format!("Cannot create {}: {e}", data_dir.display()))?;
    let staging: PathBuf = crate::fsutil::temp_beside(&data_dir.join(".modloader-stage"));
    fs::create_dir_all(&staging).map_err(|e| format!("Cannot create staging folder: {e}"))?;

    let copy_result = (|| -> Result<(), String> {
        let dst_lib = staging.join(LIB_FILE);
        fs::copy(&src_lib, &dst_lib).map_err(|e| format!("Cannot stage {LIB_FILE}: {e}"))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dst_lib, fs::Permissions::from_mode(0o755))
                .map_err(|e| format!("Cannot set permissions on {LIB_FILE}: {e}"))?;
        }
        fs::copy(&src_ver, staging.join("VERSION")).map_err(|e| format!("Cannot stage VERSION: {e}"))?;
        fs::copy(&src_lic, staging.join("LICENSE-modtopia.txt"))
            .map_err(|e| format!("Cannot stage LICENSE-modtopia.txt: {e}"))?;
        Ok(())
    })();
    if let Err(e) = copy_result {
        let _ = fs::remove_dir_all(&staging);
        return Err(e);
    }

    let dest = data_dir.join("modloader");
    let backup = crate::fsutil::temp_beside(&data_dir.join(".modloader-old"));
    let had_dest = dest.exists();
    if had_dest {
        if let Err(e) = fs::rename(&dest, &backup) {
            let _ = fs::remove_dir_all(&staging);
            return Err(format!("Cannot replace existing Ceus Mod Loader: {e}"));
        }
    }
    if let Err(e) = fs::rename(&staging, &dest) {
        if had_dest {
            let _ = fs::rename(&backup, &dest);
        }
        let _ = fs::remove_dir_all(&staging);
        return Err(format!("Cannot activate Ceus Mod Loader: {e}"));
    }
    if had_dest {
        let _ = fs::remove_dir_all(&backup);
    }
    Ok(true)
}

fn on_installed(version_dir: &Path, _game_dir: &Path, _tag: &str) -> Result<(), String> {
    let data = crate::ceus_cmds::data_dir()?;
    let install = crate::ceus_cmds::install_dir_opt();
    activate_in_ceus(version_dir, install.as_deref(), &data)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = crate::fsutil::temp_beside(&std::env::temp_dir().join(format!("ceus-comp-{name}")));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_loader(dir: &Path, ver: &str, body: &[u8]) {
        fs::create_dir_all(dir).unwrap();
        fs::write(dir.join(LIB_FILE), body).unwrap();
        fs::write(dir.join("VERSION"), format!("{ver}\n")).unwrap();
        fs::write(dir.join("LICENSE-modtopia.txt"), b"MIT\n").unwrap();
    }

    #[test]
    fn effective_version_picks_newer_of_packaged_and_downloaded_numerically() {
        let root = temp_dir("ver");
        let pkg = root.join("pkg");
        let data = root.join("data");
        write_loader(&pkg.join("modloader"), "0.9.0", b"pkg");
        assert_eq!(effective_version(Some(&pkg), Some(&data)).as_deref(), Some("0.9.0"));

        write_loader(&data.join("modloader"), "0.10.0", b"data");
        assert_eq!(effective_version(Some(&pkg), Some(&data)).as_deref(), Some("0.10.0"));

        write_loader(&pkg.join("modloader"), "0.11.0", b"pkg-newer");
        assert_eq!(effective_version(Some(&pkg), Some(&data)).as_deref(), Some("0.11.0"));
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn activate_replaces_only_with_newer_and_preserves_working_copy_on_invalid_pkg() {
        let root = temp_dir("swap");
        let pkg = root.join("pkg");
        let data = root.join("data");
        let stage = root.join("stage");
        write_loader(&pkg.join("modloader"), "0.1.0", b"pkg-0.1");

        // Reject missing license
        fs::create_dir_all(&stage).unwrap();
        fs::write(stage.join(LIB_FILE), b"new").unwrap();
        fs::write(stage.join("VERSION"), "0.2.0\n").unwrap();
        assert!(activate_in_ceus(&stage, Some(&pkg), &data).is_err());
        assert!(!data.join("modloader").exists());

        // Valid newer 0.2.0 installs atomically
        fs::write(stage.join("LICENSE-modtopia.txt"), b"MIT\n").unwrap();
        assert!(activate_in_ceus(&stage, Some(&pkg), &data).unwrap());
        assert_eq!(fs::read(data.join("modloader").join(LIB_FILE)).unwrap(), b"new");
        assert_eq!(effective_version(Some(&pkg), Some(&data)).as_deref(), Some("0.2.0"));

        // Older 0.1.5 is never installed over 0.2.0
        let older = root.join("older");
        write_loader(&older, "0.1.5", b"old");
        assert!(!activate_in_ceus(&older, Some(&pkg), &data).unwrap());
        assert_eq!(fs::read(data.join("modloader").join(LIB_FILE)).unwrap(), b"new");

        // Numeric comparison: 0.10.0 beats 0.2.0
        let newer = root.join("newer");
        write_loader(&newer, "0.10.0", b"v0.10");
        assert!(activate_in_ceus(&newer, Some(&pkg), &data).unwrap());
        assert_eq!(fs::read(data.join("modloader").join(LIB_FILE)).unwrap(), b"v0.10");
        let _ = fs::remove_dir_all(root);
    }
}
