// SPDX-License-Identifier: GPL-3.0-or-later
//! Which Recompia is installed beside this launcher. The launcher has a version of its own (Cargo's), so the package says its own in
//! `tools/build/version.txt`: the release puts the file in, and an update writes it into every package it installs (update.rs), so an
//! older package that lacks it is known too. A package from before the file, extracted by hand, is known by the newest entry of the
//! CHANGELOG.txt it carries.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::releases::Version;

fn file(root: &Path) -> PathBuf {
    root.join("tools").join("build").join("version.txt")
}

fn known(version: &str) -> Option<String> {
    let v = version.trim().trim_start_matches(['v', 'V']);
    Version::parse(v).map(|_| v.to_string())
}

/// The first `## <version>` of a changelog; an `Unreleased` section above it is passed over.
fn newest_entry(changelog: &str) -> Option<String> {
    changelog.lines().filter_map(|l| l.strip_prefix("## ")).find_map(|l| known(l.split_whitespace().next()?))
}

/// The version of the Recompia package in the folder `root`, without a leading `v`. None: there is none, or it does not say.
pub fn installed(root: &Path) -> Option<String> {
    if !root.join("tools").join("build").is_dir() {
        return None;
    }
    let written = fs::read_to_string(file(root)).ok().and_then(|t| known(&t));
    written.or_else(|| newest_entry(&fs::read_to_string(root.join("CHANGELOG.txt")).ok()?))
}

/// `installed` for the launcher's own folder.
pub fn here() -> Option<String> {
    installed(&crate::paths::package_dir())
}

/// Writes `version` into the unpacked package `root`, before it is put in place.
pub fn write(root: &Path, version: &str) -> io::Result<()> {
    fs::write(file(root), format!("{version}\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_package_says_its_version_and_an_older_one_is_known_by_its_changelog() {
        let root = std::env::temp_dir().join(format!("nxrt-recompia-version-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("CHANGELOG.txt"), "# Changelog\r\n\r\n## Unreleased\r\n- x\r\n\r\n## 0.27.2 (26 December)\r\n\r\n## 0.27.1\r\n").unwrap();
        assert_eq!(installed(&root), None, "a changelog without the build kit is no package");
        fs::create_dir_all(root.join("tools/build")).unwrap();
        assert_eq!(installed(&root).as_deref(), Some("0.27.2"));
        write(&root, "0.28.0-beta.1").unwrap();
        assert_eq!(installed(&root).as_deref(), Some("0.28.0-beta.1"), "the file wins");
        fs::write(file(&root), "nonsense").unwrap();
        assert_eq!(installed(&root).as_deref(), Some("0.27.2"));
        fs::remove_file(root.join("CHANGELOG.txt")).unwrap();
        assert_eq!(installed(&root), None);
        let _ = fs::remove_dir_all(&root);
    }
}
