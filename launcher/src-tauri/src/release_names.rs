// SPDX-License-Identifier: GPL-3.0-or-later
//! The two products an install is made of, each with releases and a version of its own, and the file names of those releases:
//!  - Recompia (`Dittobyte/Recompia`): the game's runtime and build kit, `Recompia-<version><suffix>`;
//!  - the launcher (`Dittobyte/launcher`): this program, `Dittobyte-Launcher-<version><suffix>`.
//! Each asset unpacks to one folder of the same name. Recompia's package also carries the newest launcher of the day it was made, so
//! one download is a whole install, but an update of Recompia never puts that copy in place (`is_launchers`): the launcher's files
//! change by the launcher's own update only (launcher_update.rs), and neither product can take the other back to an older version.
//! The launcher file sits at the package's root under the name it has in an install (update.rs, update_apply.rs).
//! Releases no longer carry the old-name copy (`PokopiaRecomp-<v>-<old token>`) a launcher from before the rename needed, so only
//! these names are matched. The launcher file keeps both names: an install from before the rename runs it as the old name, and the
//! package carries a starter under that name (launcher/stub) so old shortcuts keep working. Everything outside these names is the same
//! as before the rename (pkp.exe, pkp.ini, the save, the launcher's data folder).

use std::path::{Path, PathBuf};

/// One of the two things that are released and updated on their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Product {
    Recompia,
    Launcher,
}

impl Product {
    /// GitHub `<owner>/<repository>`.
    pub const fn repo(self) -> &'static str {
        match self {
            Product::Recompia => "Dittobyte/Recompia",
            Product::Launcher => "Dittobyte/launcher",
        }
    }

    /// The asset and top folder prefix.
    pub const fn prefix(self) -> &'static str {
        match self {
            Product::Recompia => "Recompia",
            Product::Launcher => "Dittobyte-Launcher",
        }
    }

    /// The name a player reads.
    pub const fn title(self) -> &'static str {
        match self {
            Product::Recompia => "Recompia",
            Product::Launcher => "Dittobyte launcher",
        }
    }

    pub fn releases_page(self) -> String {
        format!("https://github.com/{}/releases", self.repo())
    }
}

/// The folders only the launcher's own package brings, beside its launcher files (`Host::launchers`): the save editor
/// (editor_app.rs; the folder has the name of the editor before it, so a launcher that knew only that one takes the new one's files in
/// its update), and the launcher's licence notices.
const LAUNCHER_DIRS: [&str; 2] = ["tools/pokohex", "licenses/launcher"];

/// Whose launcher names: a parameter rather than cfg alone, so every host's tests run everywhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Host {
    Windows,
    Linux,
    MacOs,
}

impl Host {
    pub const HERE: Host = if cfg!(windows) {
        Host::Windows
    } else if cfg!(target_os = "macos") {
        Host::MacOs
    } else {
        Host::Linux
    };

    /// The launcher file at the package root, new first. macOS ships a plain binary in a flat folder (make-package.sh), no `.app`.
    pub const fn launchers(self) -> [&'static str; 2] {
        match self {
            Host::Windows => ["Recompia.exe", "PokopiaLauncher.exe"],
            Host::Linux => ["Recompia.AppImage", "PokopiaLauncher.AppImage"],
            Host::MacOs => ["Recompia", "PokopiaLauncher"],
        }
    }
}

/// The platform's asset suffix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Suffixes {
    pub token: &'static str,
}

impl Suffixes {
    pub const WINDOWS: Suffixes = Suffixes { token: "-windows-x64.zip" };
    pub const LINUX_X64: Suffixes = Suffixes { token: "-linux-x86_64.tar.gz" };
    pub const LINUX_ARM64: Suffixes = Suffixes { token: "-linux-aarch64.tar.gz" };
    pub const MACOS: Suffixes = Suffixes { token: "-macos-aarch64.zip" };

    // The macOS zip is a flat folder with the launcher binary at its root, no .app; that folder is
    // the install root the update is applied to.
    pub const HERE: Suffixes = if cfg!(windows) {
        Suffixes::WINDOWS
    } else if cfg!(target_os = "macos") {
        Suffixes::MACOS
    } else if cfg!(target_arch = "aarch64") {
        Suffixes::LINUX_ARM64
    } else {
        Suffixes::LINUX_X64
    };

    /// This platform's package of `product`: `<prefix>-<v>` plus the suffix.
    pub fn matches(self, product: Product, name: &str) -> bool {
        name.strip_prefix(product.prefix()).is_some_and(|rest| rest.starts_with('-')) && name.ends_with(self.token)
    }
}

const NOT_A_PACKAGE: &str = "The downloaded package is not laid out as expected. Nothing was changed.";

/// The unpacked Recompia package in `staged`: `Recompia-<version>/` holding tools/build. Every host's archive puts the same tree under
/// its top folder (tools/ and the runtime library), which is the install root: an update replaces what is in it in place.
pub fn find_recompia(staged: &Path, version: &str) -> Result<PathBuf, String> {
    let root = staged.join(format!("{}-{version}", Product::Recompia.prefix()));
    if root.join("tools").join("build").is_dir() {
        return Ok(root);
    }
    Err(NOT_A_PACKAGE.into())
}

/// The unpacked launcher package in `staged`: `Dittobyte-Launcher-<version>/` and the launcher file's name in it. The package also
/// carries a file of the old launcher name (a stub that starts the new one), so the new name is looked for first. Asked before the
/// install is touched.
pub fn find_launcher(staged: &Path, version: &str, host: Host) -> Result<(PathBuf, &'static str), String> {
    let root = staged.join(format!("{}-{version}", Product::Launcher.prefix()));
    if !root.is_dir() {
        return Err(NOT_A_PACKAGE.into());
    }
    match host.launchers().into_iter().find(|n| root.join(n).is_file()) {
        Some(name) => Ok((root, name)),
        None => Err("The updated launcher file is missing after unpacking. An antivirus program may have blocked or quarantined it. Nothing was changed.".into()),
    }
}

/// Whether the package file `rel` is the launcher's: a launcher file at the root or anything in `LAUNCHER_DIRS`. An update of Recompia
/// passes these over (update_apply.rs): the copy in its package is the launcher of the day it was made, older than one that updated
/// itself since. Any host's names, any case.
pub fn is_launchers(rel: &Path) -> bool {
    let named = |n: &str| [Host::Windows, Host::Linux, Host::MacOs].iter().flat_map(|h| h.launchers()).any(|l| l.eq_ignore_ascii_case(n));
    rel.to_str().is_some_and(named) || LAUNCHER_DIRS.iter().any(|d| rel.starts_with(d))
}

/// Where the package's launcher `name` goes when `running` is the launcher file now: under its own name in `root` when the running file
/// is ours under either scheme's name (an update across the rename), else onto the running file, so a name the player gave it stays.
/// An install from an older macOS `.app` (`Contents/MacOS`, paths.rs) keeps its name too: the bundle's Info.plist names the binary.
pub fn landing(root: &Path, running: &Path, name: &str, host: Host) -> PathBuf {
    let bundle = root.ends_with("Contents/MacOS");
    // any case: Windows and macOS file names are case-insensitive, and a file Explorer shows as ours is ours
    let named = |n: &str| host.launchers().iter().any(|l| l.eq_ignore_ascii_case(n));
    let ours = !bundle && running.parent() == Some(root) && running.file_name().and_then(|n| n.to_str()).is_some_and(named);
    if ours {
        root.join(name)
    } else {
        running.to_path_buf()
    }
}

/// The launcher files of both schemes in `root`: an update across the rename leaves the other name's `.old` there.
pub fn launcher_files(root: &Path, host: Host) -> Vec<PathBuf> {
    host.launchers().iter().map(|n| root.join(n)).collect()
}

/// Which of the two names `launcher`'s file carries (any case): Some(true) the new one, Some(false) the old one, None neither (a name
/// the player gave it).
pub fn is_new_name(launcher: &Path, host: Host) -> Option<bool> {
    let name = launcher.file_name()?.to_str()?;
    host.launchers().iter().position(|l| l.eq_ignore_ascii_case(name)).map(|i| i == 0)
}

/// The other scheme's launcher beside `launcher` when it carries one of the two names: what a shortcut made before or after the
/// rename starts instead. None for a name the player gave it.
pub fn other_name(launcher: &Path, host: Host) -> Option<PathBuf> {
    let new = is_new_name(launcher, host)?;
    Some(launcher.with_file_name(host.launchers()[usize::from(new)]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn each_platform_matches_only_its_recompia_package() {
        for (sx, name, old) in [
            (Suffixes::WINDOWS, "Recompia-1.0.0-windows-x64.zip", "PokopiaRecomp-1.0.0-win64.zip"),
            (Suffixes::LINUX_X64, "Recompia-1.0.0-linux-x86_64.tar.gz", "PokopiaRecomp-1.0.0-linux-x64.tar.gz"),
            (Suffixes::LINUX_ARM64, "Recompia-1.0.0-linux-aarch64.tar.gz", "PokopiaRecomp-1.0.0-linux-arm64.tar.gz"),
            (Suffixes::MACOS, "Recompia-1.0.0-macos-aarch64.zip", "PokopiaRecomp-1.0.0-macos-arm64.zip"),
        ] {
            assert!(sx.matches(Product::Recompia, name), "{name}");
            assert!(!sx.matches(Product::Recompia, old), "{old}: the old-name copies are no longer installed");
            for bad in ["PokopiaRecomp-1.0.0", "RecompiaX-1.0.0", ""] {
                assert!(!sx.matches(Product::Recompia, &format!("{bad}{}", sx.token)), "{bad}");
            }
        }
        // the old tokens under the new prefix (macOS releases before the new tokens) are no match either
        assert!(!Suffixes::MACOS.matches(Product::Recompia, "Recompia-0.14.2-macos-arm64.zip"));
        assert!(!Suffixes::WINDOWS.matches(Product::Recompia, "Recompia-1.0.0-win64.zip"));
    }

    /// A staged folder with the given top folders, each with tools/build and the given files at its root.
    fn staged(name: &str, layout: &[(&str, &[&str])]) -> PathBuf {
        let tmp = std::env::temp_dir().join(format!("nxrt-names-{}-{}", name, std::process::id()));
        let _ = fs::remove_dir_all(&tmp);
        for (top, files) in layout {
            fs::create_dir_all(tmp.join(top).join("tools/build")).unwrap();
            for f in *files {
                fs::write(tmp.join(top).join(f), b"x").unwrap();
            }
        }
        tmp
    }

    #[test]
    fn each_product_takes_only_its_own_packages() {
        assert!(Suffixes::WINDOWS.matches(Product::Launcher, "Dittobyte-Launcher-1.2.0-windows-x64.zip"));
        assert!(!Suffixes::WINDOWS.matches(Product::Recompia, "Dittobyte-Launcher-1.2.0-windows-x64.zip"));
        assert!(!Suffixes::WINDOWS.matches(Product::Launcher, "Recompia-1.2.0-windows-x64.zip"));
        assert!(!Suffixes::LINUX_X64.matches(Product::Launcher, "Dittobyte-Launcher-1.2.0-linux-aarch64.tar.gz"));
    }

    #[test]
    fn the_launcher_package_is_found_and_its_new_launcher_wins_over_a_stub() {
        for (host, [new, old]) in [Host::Windows, Host::Linux, Host::MacOs].map(|h| (h, h.launchers())) {
            let tmp = staged(&format!("new-{host:?}"), &[("Dittobyte-Launcher-1.1.0", &[new, old])]);
            assert_eq!(find_launcher(&tmp, "1.1.0", host).unwrap(), (tmp.join("Dittobyte-Launcher-1.1.0"), new));
            assert!(find_launcher(&tmp, "1.1.1", host).is_err(), "another version's folder is not this package");
            assert!(find_recompia(&tmp, "1.1.0").is_err(), "the launcher's package is not Recompia's");
            let _ = fs::remove_dir_all(&tmp);
        }
    }

    #[test]
    fn an_old_name_folder_is_not_a_package() {
        let tmp = staged("old", &[("PokopiaRecomp-0.15.0", &["PokopiaLauncher.exe"])]);
        assert!(find_recompia(&tmp, "0.15.0").is_err());
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn a_launcher_package_without_a_launcher_and_a_recompia_package_without_tools_are_refused() {
        let tmp = staged("bad", &[("Dittobyte-Launcher-1.0.0", &["README.txt"])]);
        assert!(find_launcher(&tmp, "1.0.0", Host::Windows).unwrap_err().contains("antivirus"));
        fs::create_dir_all(tmp.join("Recompia-0.16.0")).unwrap();
        fs::write(tmp.join("Recompia-0.16.0/Recompia.exe"), b"x").unwrap();
        assert!(find_recompia(&tmp, "0.16.0").is_err(), "a launcher without tools/build is not a package");
        let _ = fs::remove_dir_all(&tmp);
    }

    #[test]
    fn the_launchers_files_are_told_from_the_games() {
        for own in ["Recompia.exe", "recompia.EXE", "PokopiaLauncher.exe", "Recompia.AppImage", "Recompia", "tools/pokohex/pokohex-extract", "licenses/launcher/appimage/SOURCES.txt"] {
            assert!(is_launchers(Path::new(own)), "{own}");
        }
        for game in ["pkp_rt.dll", "Play.bat", "tools/build/pkp_build.py", "tools/pokohexed", "licenses/CREDITS.md", "tools/Recompia.exe", "Recompia.exe.old"] {
            assert!(!is_launchers(Path::new(game)), "{game}");
        }
    }

    #[test]
    fn the_new_launcher_lands_under_its_own_name_unless_the_player_renamed_theirs() {
        let root = Path::new("/games/r");
        for host in [Host::Windows, Host::Linux, Host::MacOs] {
            let [new, old] = host.launchers();
            assert_eq!(landing(root, &root.join(old), old, host), root.join(old), "same scheme: in place, as always");
            assert_eq!(landing(root, &root.join(old), new, host), root.join(new), "across the rename: its own name");
            assert_eq!(landing(root, &root.join(new), old, host), root.join(old), "and back");
            let mine = root.join("My launcher");
            assert_eq!(landing(root, &mine, new, host), mine, "a player's own name stays");
            let elsewhere = Path::new("/other").join(old);
            assert_eq!(landing(root, &elsewhere, new, host), elsewhere, "a launcher outside the install is replaced where it is");
        }
        assert_eq!(landing(root, &root.join("pokopialauncher.exe"), "Recompia.exe", Host::Windows), root.join("Recompia.exe"), "any case");
        let bundle = Path::new("/Applications/R.app/Contents/MacOS");
        let [new, old] = Host::MacOs.launchers();
        assert_eq!(landing(bundle, &bundle.join(old), new, Host::MacOs), bundle.join(old), "a bundle keeps the binary its Info.plist names");
    }

    #[test]
    fn each_name_knows_the_other_and_a_players_own_name_has_none() {
        let root = Path::new("/games/r");
        for host in [Host::Windows, Host::Linux, Host::MacOs] {
            let [new, old] = host.launchers();
            assert_eq!(is_new_name(&root.join(new), host), Some(true));
            assert_eq!(is_new_name(&root.join(old), host), Some(false));
            assert_eq!(other_name(&root.join(new), host), Some(root.join(old)));
            assert_eq!(other_name(&root.join(old), host), Some(root.join(new)));
            assert_eq!(is_new_name(&root.join("My launcher"), host), None);
            assert_eq!(other_name(&root.join("My launcher"), host), None);
        }
        assert_eq!(is_new_name(Path::new("/t/debug/recompia.exe"), Host::Windows), Some(true), "any case");
    }
}
