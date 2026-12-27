// SPDX-License-Identifier: GPL-3.0-or-later
//! Install the selected Recompia package beside the other experiments. Only the
//! registry changes the active selection, after this installation succeeds.

use crate::{download, gh_product, update};
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

const MARKER: &str = ".recompia-experiment.sha256";
const REQUIRED: &[&str] = &[
    "experiment.json",
    "pkp_rt.dll",
    "recompia_server_rt.dll",
    "recompia_world_rt.dll",
    "tools/build/pkp_coop.py",
    "tools/build/sdk/recompia_server_rt.lib",
    "tools/build/sdk/recompia_world_rt.lib",
];

const FOUR_PLAYER_SCRIPTS: &[&str] = &[
    "tools/build/recomp/games/pkp/server_bag_owner_300.py",
    "tools/build/recomp/games/pkp/server_talk_storage_300.py",
];

fn require_files(root: &Path, files: &[&str]) -> Result<(), String> {
    for file in files {
        if !root
            .join(file)
            .symlink_metadata()
            .is_ok_and(|m| m.is_file() && m.len() > 0)
        {
            return Err(format!(
                "The experimental Recompia package is missing {file} or it is empty."
            ));
        }
    }
    Ok(())
}

fn check_payload(root: &Path, destination: &Path) -> Result<(), String> {
    require_files(root, REQUIRED)?;
    let metadata: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("experiment.json")).map_err(|e| e.to_string())?)
            .map_err(|e| format!("Invalid experiment metadata: {e}"))?;
    let tag = destination
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Missing experiment tag.")?;
    if metadata["game"] != "recompia" || metadata["tag"] != tag {
        return Err("The experimental package belongs to a different game or version.".into());
    }
    if metadata["features"]
        .as_array()
        .is_some_and(|features| features.iter().any(|f| f == "four-player-coop"))
    {
        require_files(root, FOUR_PLAYER_SCRIPTS)?;
    }
    Ok(())
}

/// The marker identifies the verified archive even after setup adds the game
/// binaries. Never replace an existing installation or discard its saves.
pub fn verify(root: &Path, digest: &str) -> Result<(), String> {
    if !root.symlink_metadata().is_ok_and(|m| m.is_dir())
        || !fs::read_to_string(root.join(MARKER)).is_ok_and(|s| s == digest)
    {
        return Err("The existing experimental folder does not match this release. Its files have been left untouched.".into());
    }
    check_payload(root, root)
}

fn publish(unpacked: &Path, root: &Path, digest: &str) -> Result<(), String> {
    let top = gh_product::single_top(unpacked)
        .ok_or("The Recompia package must contain exactly one installation folder.")?;
    check_payload(&top, root)?;
    let marker = top.join(MARKER);
    fs::File::create_new(&marker)
        .and_then(|mut file| std::io::Write::write_all(&mut file, digest.as_bytes()))
        .map_err(|e| format!("Could not record the experimental package checksum: {e}"))?;
    // Moving a complete directory on the same volume makes setup see either
    // the entire package or nothing. Never merge files into an existing root.
    if root.try_exists().map_err(|e| e.to_string())? {
        return verify(root, digest);
    }
    fs::rename(top, root)
        .map_err(|e| format!("Could not put the experimental package in place: {e}"))
}

fn fetch(work: &Path, pinned: &download::Pinned<'_>, cancel: &AtomicBool) -> Result<bool, String> {
    #[cfg(debug_assertions)]
    if let Some(dir) = std::env::var_os("PKP_EXPERIMENT_FIXTURE") {
        let name = pinned
            .url
            .rsplit('/')
            .next()
            .ok_or("Missing package name.")?;
        if !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        {
            return Err("Invalid fixture file name.".into());
        }
        let mut input = fs::File::open(Path::new(&dir).join(name)).map_err(|e| e.to_string())?;
        let mut output = fs::File::create_new(work.join(pinned.file)).map_err(|e| e.to_string())?;
        let say = download::Said {
            read: &|s| s.to_owned(),
            write: &|s| s.to_owned(),
        };
        let copied = download::copy_checked(
            &mut input,
            &mut output,
            pinned.size,
            cancel,
            &mut |_| {},
            &say,
        )?;
        if !matches!(copied, Some((n, sha)) if n == pinned.size && sha == pinned.sha256) {
            return Err("Experimental fixture failed its size or checksum check.".into());
        }
        return Ok(true);
    }
    download::fetch(&download::agent(true), pinned, work, cancel, &mut |_| {})
}

pub fn install(root: &Path, url: &str, digest: &str, size: u64) -> Result<(), String> {
    if !cfg!(all(windows, target_arch = "x86_64")) {
        return Err("This Recompia experiment requires Windows x64.".into());
    }
    let tag = root
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or("Missing experiment tag.")?;
    if !url.starts_with(&format!(
        "https://github.com/Dittobyte/Recompia/releases/download/{tag}/"
    )) || !url.ends_with("-windows-x64.zip")
        || digest.len() != 64
        || !digest.bytes().all(|b| b.is_ascii_hexdigit())
        || size == 0
    {
        return Err("The experimental Recompia download details are invalid.".into());
    }
    if root.try_exists().map_err(|e| e.to_string())? {
        return verify(root, digest);
    }

    let parent = root.parent().ok_or("Missing experimental game folder.")?;
    fs::create_dir_all(parent).map_err(|e| format!("Cannot create the experiments folder: {e}"))?;
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    let work = parent.join(format!(".install-{}-{stamp}", std::process::id()));
    fs::create_dir(&work).map_err(|e| format!("Could not stage the experimental package: {e}"))?;
    let result = (|| {
        let cancel = AtomicBool::new(false);
        let pinned = download::Pinned {
            file: "package.zip",
            url,
            size,
            sha256: digest,
        };
        if !fetch(&work, &pinned, &cancel)? {
            return Err(update::CANCELLED.into());
        }
        update::extract(&work, pinned.file, "unpacked", &cancel)?;
        publish(&work.join("unpacked"), root, digest)
    })();
    let _ = fs::remove_dir_all(&work);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_publish_a_complete_package_and_keep_existing_saves() {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("experiment-{}-{stamp}", std::process::id()));
        let unpacked = dir.join("unpacked");
        let top = unpacked.join("Recompia-4P-alpha.1");
        let root = dir.join("alpha");
        fs::create_dir_all(&top).unwrap();
        assert!(publish(&unpacked, &root, "first").is_err());
        assert!(!root.exists());
        for file in REQUIRED {
            let path = top.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"payload").unwrap();
        }
        fs::write(
            top.join("experiment.json"),
            br#"{"game":"recompia","tag":"other"}"#,
        )
        .unwrap();
        assert!(publish(&unpacked, &root, "first").is_err());
        fs::write(
            top.join("experiment.json"),
            br#"{"game":"recompia","tag":"alpha","features":["four-player-coop"]}"#,
        )
        .unwrap();
        assert!(publish(&unpacked, &root, "first").is_err());
        for script in FOUR_PLAYER_SCRIPTS {
            let path = top.join(script);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, b"script").unwrap();
        }
        fs::write(unpacked.join("extra"), b"extra").unwrap();
        assert!(publish(&unpacked, &root, "first").is_err());
        fs::remove_file(unpacked.join("extra")).unwrap();
        publish(&unpacked, &root, "first").unwrap();
        fs::write(root.join("save"), b"keep me").unwrap();
        assert!(verify(&root, "first").is_ok());
        assert!(verify(&root, "replacement").is_err());
        fs::remove_file(root.join("pkp_rt.dll")).unwrap();
        assert!(verify(&root, "first").is_err());
        assert_eq!(fs::read(root.join("save")).unwrap(), b"keep me");
        fs::remove_dir_all(dir).unwrap();
    }
}
