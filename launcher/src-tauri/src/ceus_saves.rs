// SPDX-License-Identifier: GPL-3.0-or-later
//! Ceus keeps full save trees in save_0 and backup-*, and rotating main snapshots in backups/.
use serde::Serialize;
use std::{
    fs,
    io::{self, Read},
    path::{Component, Path, PathBuf},
};
use tauri::AppHandle;
use tauri_plugin_dialog::DialogExt;
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

const MAX_BYTES: u64 = 256 * 1024 * 1024;
const MAX_FILES: usize = 4096;

#[derive(Serialize)]
struct Entry {
    name: String,
    modified: u64,
    bytes: u64,
}

#[derive(Serialize)]
pub struct Saves {
    active: Option<Entry>,
    backups: Vec<Entry>,
    message: String,
}

fn plain_metadata(path: &Path) -> io::Result<fs::Metadata> {
    let meta = fs::symlink_metadata(path)?;
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        check(meta.file_attributes() & 0x400 == 0, "Save folders cannot contain reparse points.")?;
    }
    check(!meta.is_symlink(), "Save folders cannot contain links.")?;
    Ok(meta)
}

fn plain_dir(p: &Path) -> bool {
    plain_metadata(p).is_ok_and(|m| m.is_dir())
}

fn entry(file: &Path, name: String) -> Option<Entry> {
    let meta = plain_metadata(file).ok()?;
    if !meta.is_file() || meta.len() == 0 {
        return None;
    }
    let modified = meta.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
    Some(Entry {
        name,
        modified,
        bytes: meta.len(),
    })
}

fn list(root: &Path, message: String) -> io::Result<Saves> {
    let active = plain_dir(&root.join("save_0"))
        .then(|| entry(&root.join("save_0/main"), "save_0".into()))
        .flatten();
    let mut backups = vec![];
    for (dir, automatic) in [(root.to_owned(), false), (root.join("backups"), true)] {
        if !plain_dir(&dir) {
            continue;
        }
        for item in fs::read_dir(dir)? {
            let item = item?;
            let name = item.file_name().to_string_lossy().into_owned();
            let path = item.path();
            let record = if automatic && name.starts_with("main_") && name.ends_with(".bak") {
                entry(&path, name)
            } else if !automatic && name.starts_with("backup-") && plain_dir(&path) {
                entry(&path.join("main"), name)
            } else {
                None
            };
            if let Some(record) = record {
                backups.push(record);
            }
        }
    }
    backups.sort_by_key(|e| std::cmp::Reverse(e.modified));
    Ok(Saves { active, backups, message })
}

fn check(ok: bool, reason: &str) -> io::Result<()> {
    if ok {
        Ok(())
    } else {
        Err(io::Error::other(reason))
    }
}

// Walk without following links. Keep folder depth and file count bounded even for an incorrectly selected folder.
fn walk(dir: &Path, depth: usize, left: &mut usize, f: &mut impl FnMut(&Path) -> io::Result<()>) -> io::Result<()> {
    check(
        depth <= 12 && plain_dir(dir),
        "Choose a save folder without links or deeply nested files.",
    )?;
    for item in fs::read_dir(dir)? {
        check(*left > 0, "Too many files. Choose the folder containing main.")?;
        *left -= 1;
        let item = item?;
        let ty = plain_metadata(&item.path())?;
        if ty.is_dir() {
            walk(&item.path(), depth + 1, left, f)?;
        } else {
            check(ty.is_file(), "Save folders cannot contain links or special files.")?;
            f(&item.path())?;
        }
    }
    Ok(())
}

fn find_save(dir: &Path) -> io::Result<PathBuf> {
    if entry(&dir.join("main"), String::new()).is_some() {
        return Ok(dir.to_owned());
    }
    let mut best = None;
    let mut left = MAX_FILES;
    walk(dir, 0, &mut left, &mut |file| {
        if file.file_name().is_some_and(|n| n == "main") && file.metadata()?.len() > 0 {
            let time = file.metadata()?.modified()?;
            if best.as_ref().is_none_or(|(t, _)| time > *t) {
                best = Some((time, file.parent().unwrap().to_owned()));
            }
        }
        Ok(())
    })?;
    best.map(|(_, p)| p)
        .ok_or_else(|| io::Error::other("Choose a save folder or ZIP containing a nonempty main file."))
}

fn copy_tree(src: &Path, dst: &Path) -> io::Result<()> {
    check(
        !dst.canonicalize()?.starts_with(src.canonicalize()?),
        "Choose the folder containing main.",
    )?;
    let mut bytes = 0;
    let mut left = MAX_FILES;
    walk(src, 0, &mut left, &mut |file| {
        let out = dst.join(file.strip_prefix(src).unwrap());
        bytes += file.metadata()?.len();
        check(bytes <= MAX_BYTES, "The save is larger than 256 MB.")?;
        fs::create_dir_all(out.parent().unwrap())?;
        fs::copy(file, out)?;
        Ok(())
    })
}

fn unpack(path: &Path, dir: &Path) -> io::Result<()> {
    let mut zip = ZipArchive::new(fs::File::open(path)?)?;
    check(zip.len() <= MAX_FILES, "The ZIP contains too many files.")?;
    let mut remaining = MAX_BYTES;
    for i in 0..zip.len() {
        let mut item = zip.by_index(i)?;
        let rel = item.enclosed_name().ok_or_else(|| io::Error::other("Invalid path in the ZIP."))?;
        check(
            !item.is_symlink()
                && rel.components().count() <= 12
                && rel.components().all(|c| matches!(c, Component::Normal(_) | Component::CurDir))
                && !item.name().contains(':'),
            "Invalid save entry in the ZIP.",
        )?;
        if item.is_dir() {
            continue;
        }
        let out = dir.join(rel);
        fs::create_dir_all(out.parent().unwrap())?;
        let mut file = fs::File::create_new(out)?;
        let written = io::copy(&mut item.by_ref().take(remaining + 1), &mut file)?;
        check(
            written <= remaining && written == item.size(),
            "The save ZIP is too large or incomplete.",
        )?;
        remaining -= written;
        if let Some(time) = item.last_modified() {
            use chrono::{Local, TimeZone};
            if let Some(t) = Local
                .with_ymd_and_hms(
                    time.year().into(),
                    time.month().into(),
                    time.day().into(),
                    time.hour().into(),
                    time.minute().into(),
                    time.second().into(),
                )
                .earliest()
            {
                file.set_modified(t.into())?;
            }
        }
    }
    Ok(())
}

fn export(src: &Path, dst: &Path) -> io::Result<()> {
    check(
        !dst.parent().unwrap().canonicalize()?.starts_with(src.canonicalize()?),
        "Save the ZIP outside the current save folder.",
    )?;
    let output = fs::File::create_new(dst)?;
    let write = || -> io::Result<()> {
        let mut zip = ZipWriter::new(output);
        let mut left = MAX_FILES;
        walk(src, 0, &mut left, &mut |file| {
            let rel = file.strip_prefix(src).unwrap().to_string_lossy().replace('\\', "/");
            zip.start_file(format!("save_0/{rel}"), SimpleFileOptions::default())?;
            io::copy(&mut fs::File::open(file)?, &mut zip)?;
            Ok(())
        })?;
        zip.finish()?.sync_all()
    };
    let result = write();
    if result.is_err() {
        let _ = fs::remove_file(dst);
    }
    result
}

// Stage on the same volume. Never remove the previous save, even if the second rename fails.
fn replace(root: &Path, action: &str, source: &Path) -> io::Result<()> {
    let active = root.join("save_0");
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S").to_string();
    let backup = root.join(format!("backup-{stamp}"));
    check(!backup.try_exists()?, "A backup was just made. Try again in a second.")?;
    let temp = root.join(format!(".stage-{}", chrono::Utc::now().timestamp_micros()));
    fs::create_dir(&temp)?;
    let stage = temp.join("ready");
    let run = || -> io::Result<()> {
        fs::create_dir(&stage)?;
        match action {
            "zip" => {
                let unpacked = temp.join("unpacked");
                fs::create_dir(&unpacked)?;
                unpack(source, &unpacked)?;
                copy_tree(&find_save(&unpacked)?, &stage)?;
            }
            "restore" if source.is_file() => {
                if plain_dir(&active) {
                    copy_tree(&active, &stage)?;
                }
                fs::copy(source, stage.join("main"))?;
            }
            _ => copy_tree(&find_save(source)?, &stage)?,
        }
        check(entry(&stage.join("main"), String::new()).is_some(), "The save has no main file.")?;
        if action == "backup" {
            return fs::rename(&stage, backup);
        }
        let had_save = active.try_exists()?;
        if had_save {
            check(plain_dir(&active), "The current save folder cannot be moved.")?;
            fs::rename(&active, &backup)?;
        }
        if let Err(e) = fs::rename(&stage, &active) {
            if had_save && fs::rename(&backup, &active).is_err() {
                return Err(io::Error::other(format!("Restore the previous save from {}.", backup.display())));
            }
            return Err(e);
        }
        Ok(())
    };
    let result = run();
    let _ = fs::remove_dir_all(temp);
    result
}

#[tauri::command]
pub async fn ceus_saves(app: AppHandle, action: String, backup: Option<String>) -> Result<Saves, String> {
    let root = crate::ceus_cmds::data_dir()?.join("save");
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    if !plain_dir(&root) {
        return Err("The save folder must be a directory.".into());
    }
    let snapshot = |msg: &str| list(&root, msg.into()).map_err(|e| e.to_string());
    if action == "list" {
        return snapshot("");
    }
    if action == "open" {
        crate::play::open_with_shell(&root)?;
        return snapshot("");
    }
    let picked = match action.as_str() {
        "folder" => app
            .dialog()
            .file()
            .set_title("Choose the folder containing main")
            .blocking_pick_folder(),
        "zip" => app.dialog().file().add_filter("Save ZIP", &["zip"]).blocking_pick_file(),
        "export" => app
            .dialog()
            .file()
            .set_file_name("Ceus-save.zip")
            .add_filter("Save ZIP", &["zip"])
            .blocking_save_file(),
        "backup" | "restore" => None,
        _ => return Err("Unknown save action.".into()),
    };
    let path = picked.and_then(|p| p.into_path().ok());
    let _claim = crate::ceus_cmds::claim(&app)?;
    let current = snapshot("")?;
    let active = root.join("save_0");
    let source = match action.as_str() {
        "restore" => {
            let row = current
                .backups
                .iter()
                .find(|e| Some(&e.name) == backup.as_ref())
                .ok_or("Backup not found.")?;
            if row.name.ends_with(".bak") && row.name.starts_with("main_") {
                root.join("backups").join(&row.name)
            } else {
                root.join(&row.name)
            }
        }
        "backup" => active.clone(),
        _ => match path {
            Some(p) => p,
            None => return Ok(current),
        },
    };
    if matches!(action.as_str(), "backup" | "export") && current.active.is_none() {
        return Err("No save found.".into());
    }
    if action == "export" {
        export(&active, &source).map_err(|e| e.to_string())?;
        return snapshot("Save exported");
    }
    replace(&root, &action, &source).map_err(|e| e.to_string())?;
    snapshot(match action.as_str() {
        "backup" => "Backup created",
        "restore" => "Save restored",
        _ => "Save imported",
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scratch() -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ceus-saves-{}-{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap()
        ));
        fs::create_dir(&dir).unwrap();
        dir
    }
    #[test]
    fn round_trip_preserves_previous_save_and_archive() {
        let root = scratch();
        let active = root.join("save_0");
        fs::create_dir(&active).unwrap();
        fs::write(active.join("main"), b"first").unwrap();
        fs::write(active.join("extra"), b"other").unwrap();
        let archive = root.join("copy.zip");
        export(&active, &archive).unwrap();
        fs::write(active.join("main"), b"second").unwrap();
        replace(&root, "zip", &archive).unwrap();
        assert_eq!(fs::read(active.join("main")).unwrap(), b"first");
        assert_eq!(fs::read(active.join("extra")).unwrap(), b"other");
        let snapshot = list(&root, String::new()).unwrap();
        assert_eq!(snapshot.backups.len(), 1);
        assert_eq!(fs::read(root.join(&snapshot.backups[0].name).join("main")).unwrap(), b"second");
        assert!(export(&active, &archive).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn manual_backup_copies_files_without_changing_the_active_save() {
        let root = scratch();
        let active = root.join("save_0");
        fs::create_dir(&active).unwrap();
        fs::write(active.join("main"), b"first").unwrap();
        replace(&root, "backup", &active).unwrap();
        fs::write(active.join("main"), b"second").unwrap();
        let saves = list(&root, String::new()).unwrap();
        assert_eq!(saves.backups.len(), 1);
        assert_eq!(fs::read(root.join(&saves.backups[0].name).join("main")).unwrap(), b"first");
        assert_eq!(fs::read(active.join("main")).unwrap(), b"second");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn bad_zip_leaves_active_untouched() {
        let root = scratch();
        fs::create_dir(root.join("save_0")).unwrap();
        fs::write(root.join("save_0/main"), b"original").unwrap();
        let archive = root.join("bad.zip");
        let mut writer = ZipWriter::new(fs::File::create(&archive).unwrap());
        writer.start_file("../../outside", SimpleFileOptions::default()).unwrap();
        writer.finish().unwrap();
        assert!(replace(&root, "zip", &archive).is_err());
        assert_eq!(fs::read(root.join("save_0/main")).unwrap(), b"original");
        assert_eq!(fs::read_dir(&root).unwrap().count(), 2);
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn automatic_backup_only_replaces_main() {
        let root = scratch();
        fs::create_dir(root.join("save_0")).unwrap();
        fs::create_dir(root.join("backups")).unwrap();
        fs::write(root.join("save_0/main"), b"before").unwrap();
        fs::write(root.join("save_0/extra"), b"keep").unwrap();
        let snapshot = root.join("backups/main_123.bak");
        fs::write(&snapshot, b"restore").unwrap();
        replace(&root, "restore", &snapshot).unwrap();
        assert_eq!(fs::read(root.join("save_0/main")).unwrap(), b"restore");
        assert_eq!(fs::read(root.join("save_0/extra")).unwrap(), b"keep");
        assert_eq!(list(&root, String::new()).unwrap().backups.len(), 2);
        fs::remove_dir_all(root).unwrap();
    }
}
