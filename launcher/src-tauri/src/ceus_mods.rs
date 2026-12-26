// SPDX-License-Identifier: GPL-3.0-or-later
//! Ceus reads mods/<name>/romfs and two pipe-separated lists in ceus.ini.
//! Only install RomFS content. Keep generated overlays (_*) out of this list.
use serde::Serialize;
use std::io::Read;
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tauri_plugin_dialog::DialogExt;

#[derive(Serialize, Debug)]
pub struct Mod {
    name: String,
    enabled: bool,
    files: usize,
    translation: bool,
}

fn ioerr(e: io::Error) -> String {
    e.to_string()
}

fn metadata(path: &Path) -> Result<fs::Metadata, String> {
    let meta = fs::symlink_metadata(path).map_err(ioerr)?;
    #[cfg(windows)]
    let link = {
        use std::os::windows::fs::MetadataExt;
        meta.file_attributes() & 0x400 != 0
    };
    #[cfg(not(windows))]
    let link = meta.is_symlink();
    if link || !(meta.is_file() || meta.is_dir()) {
        return Err(format!(
            "Choose regular files and folders. {} is a link or special file.",
            path.display()
        ));
    }
    Ok(meta)
}

fn children(dir: &Path) -> Result<Vec<PathBuf>, String> {
    metadata(dir)?;
    fs::read_dir(dir)
        .map_err(ioerr)?
        .map(|e| e.map(|e| e.path()).map_err(ioerr))
        .collect()
}

fn name_of(path: &Path) -> Result<&str, String> {
    path.file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "The mod name must be valid text.".into())
}

fn valid(name: &str) -> bool {
    !name.is_empty()
        && name.trim() == name
        && !name.starts_with(['.', '_'])
        && !name.ends_with('.')
        && !name.contains(['|', '/', '\\', ':'])
        && !name.chars().any(char::is_control)
}

fn mod_entry(name: String, files: usize, enabled: bool) -> Mod {
    let low = name.to_lowercase();
    let translation = ["tradu", "pt-br", "ptbr", "portugu"]
        .iter()
        .any(|s| low.contains(s));
    Mod {
        name,
        enabled,
        files,
        translation,
    }
}

// Walk only ordinary directories, counting and optionally copying the files.
fn tree(dir: &Path, to: Option<&Path>, depth: usize) -> Result<usize, String> {
    if depth > 64 {
        return Err("The mod has too many nested folders.".into());
    }
    if let Some(dst) = to {
        fs::create_dir(dst).map_err(ioerr)?;
    }
    let mut count = 0;
    for path in children(dir)? {
        let target = to.map(|d| d.join(path.file_name().unwrap()));
        if metadata(&path)?.is_dir() {
            count += tree(&path, target.as_deref(), depth + 1)?;
        } else {
            if let Some(dst) = target {
                fs::copy(&path, dst).map_err(ioerr)?;
            }
            count += 1;
        }
    }
    Ok(count)
}

fn setting<'a>(ini: &'a str, key: &str) -> Vec<&'a str> {
    ini.lines()
        .rev()
        .filter_map(|s| s.split_once('='))
        .find(|(k, _)| k.trim() == key)
        .map(|(_, v)| v.trim().split('|').collect())
        .unwrap_or_default()
}

fn installed(dir: &Path, ini: &str) -> Result<Vec<Mod>, String> {
    let order = setting(ini, "mods_order");
    let off = setting(ini, "mods_off");
    let mut list = vec![];
    if !dir.try_exists().map_err(ioerr)? {
        return Ok(list);
    }
    for path in children(dir)? {
        let name = name_of(&path)?;
        if name.starts_with(['.', '_']) || !metadata(&path)?.is_dir() {
            continue;
        }
        let romfs = path.join("romfs");
        if !romfs.is_dir() {
            continue;
        }
        if !valid(name) {
            return Err(format!("Rename the mod folder {name} before editing mods."));
        }
        list.push(mod_entry(
            name.to_string(),
            tree(&romfs, None, 0)?,
            !off.contains(&name),
        ));
    }
    list.sort_by_key(|m| {
        (
            order
                .iter()
                .position(|n| **n == m.name)
                .unwrap_or(usize::MAX),
            m.name.clone(),
        )
    });
    Ok(list)
}

fn save(path: &Path, ini: &str, list: &[Mod]) -> Result<(), String> {
    if list.iter().filter(|m| m.enabled).count() > 15 {
        return Err("Ceus can load up to 15 mods. Switch off another mod first.".into());
    }
    let order = list
        .iter()
        .map(|m| m.name.as_str())
        .collect::<Vec<_>>()
        .join("|");
    if order.len() >= 1024 {
        return Err(
            "The mod names are too long for Ceus. Shorten folder names and try again.".into(),
        );
    }
    let off = list
        .iter()
        .filter(|m| !m.enabled)
        .map(|m| m.name.as_str())
        .collect::<Vec<_>>()
        .join("|");
    let mut text: String = ini
        .split_inclusive('\n')
        .filter(|s| {
            !s.split_once('=')
                .is_some_and(|(k, _)| matches!(k.trim(), "mods_order" | "mods_off"))
        })
        .collect();
    if !text.is_empty() && !text.ends_with('\n') {
        text.push('\n');
    }
    text.push_str(&format!("mods_order = {order}\nmods_off = {off}\n"));
    crate::settings::write_atomic(path, &text)
}

fn discover(dir: &Path, depth: usize, found: &mut Vec<PathBuf>) -> Result<(), String> {
    for path in children(dir)? {
        let name = name_of(&path)?.to_ascii_lowercase();
        if name == "exefs"
            || name == "cheats"
            || name.ends_with(".ips")
            || name.ends_with(".pchtxt")
        {
            return Err(
                "Only RomFS mods are supported. Choose a folder without code patches or cheats."
                    .into(),
            );
        }
        if !metadata(&path)?.is_dir() {
            continue;
        }
        if name == "romfs" {
            found.push(path);
        } else if depth < 6 && name != "__macosx" {
            discover(&path, depth + 1, found)?;
        }
    }
    Ok(())
}

const LIMITS: crate::zipin::Limits = crate::zipin::Limits {
    max_entries: 60000,
    max_file: 512 * 1024 * 1024,
    max_total: 4 * 1024 * 1024 * 1024,
};
const ARCHIVES: &[&str] = &["zip", "rar", "7z", "tar", "tgz", "gz"];

// The archive tool can only write a USTAR stream, never paths on disk. Consume it
// in a fresh staging directory, allowing plain files and directories only.
fn unpack_tar(mut input: impl Read, dir: &Path) -> Result<(), String> {
    fn field(bytes: &[u8]) -> Result<&str, String> {
        std::str::from_utf8(bytes.split(|&b| b == 0).next().unwrap()).map_err(|_| {
            "The archive contains a non-UTF-8 name. Extract it first and choose its folder.".into()
        })
    }
    fn octal(bytes: &[u8]) -> Result<u64, String> {
        u64::from_str_radix(field(bytes)?.trim(), 8).map_err(|_| "Invalid TAR header.".into())
    }
    let mut total = 0;
    let mut block = [0u8; 512];
    for index in 0..=LIMITS.max_entries {
        input.read_exact(&mut block).map_err(ioerr)?;
        if block == [0; 512] {
            // Drain only bounded end padding so a pipe cannot block the producer.
            let mut tail = vec![];
            input.take(65536).read_to_end(&mut tail).map_err(ioerr)?;
            if tail.len() == 65536 || tail.iter().any(|&b| b != 0) {
                return Err("Invalid TAR padding.".into());
            }
            return Ok(());
        }
        let check = octal(&block[148..156])?;
        block[148..156].fill(b' ');
        if check != block.iter().map(|&b| b as u64).sum::<u64>() {
            return Err("Damaged TAR header.".into());
        }
        let size = octal(&block[124..136])?;
        if index >= LIMITS.max_entries || size > LIMITS.max_file || total + size > LIMITS.max_total
        {
            return Err("The archive is too large. Extract it first and choose its folder.".into());
        }
        total += size;
        let mut name = field(&block[..100])?.to_owned();
        let prefix = field(&block[345..500])?;
        if !prefix.is_empty() {
            name = format!("{prefix}/{name}");
        }
        let folder = block[156] == b'5' && size == 0;
        if !folder && !matches!(block[156], 0 | b'0') {
            return Err("The archive contains a link or unsupported entry.".into());
        }
        if folder && (name == "./" || name == ".") {
            continue;
        }
        let name = name.trim_start_matches("./").trim_end_matches('/');
        if !crate::zipin::entry_name_ok(name) || name.split('/').any(|p| p.ends_with(['.', ' '])) {
            return Err("Unsafe mod archive path.".into());
        }
        let path = dir.join(name);
        if folder {
            fs::create_dir_all(path).map_err(ioerr)?;
            continue;
        }
        fs::create_dir_all(path.parent().unwrap()).map_err(ioerr)?;
        let mut output = fs::File::create_new(path).map_err(ioerr)?;
        if io::copy(&mut input.by_ref().take(size), &mut output).map_err(ioerr)? != size {
            return Err("Incomplete mod archive.".into());
        }
        let padding = ((512 - size % 512) % 512) as usize;
        input.read_exact(&mut block[..padding]).map_err(ioerr)?;
    }
    Err("Too many archive entries.".into())
}

fn unpack(source: &Path, dir: &Path) -> Result<(), String> {
    use std::process::Stdio;
    let name = name_of(source)?.to_ascii_lowercase();
    let file = fs::File::open(source).map_err(ioerr)?;
    if name.ends_with(".zip") {
        let mut bytes = Vec::new();
        file.take(LIMITS.max_file + 1)
            .read_to_end(&mut bytes)
            .map_err(ioerr)?;
        if bytes.len() as u64 > LIMITS.max_file {
            return Err("This ZIP is too large. Choose an extracted folder.".into());
        }
        return crate::zipin::extract(&bytes, dir, &LIMITS);
    }
    if name.ends_with(".tar") {
        return unpack_tar(file, dir);
    }
    if name.ends_with(".tgz") || name.ends_with(".tar.gz") {
        return unpack_tar(flate2::read::GzDecoder::new(file), dir);
    }
    if !name.ends_with(".rar") && !name.ends_with(".7z") {
        return Err("Choose a ZIP, RAR, 7z, TAR or TGZ file.".into());
    }
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let root = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let mut cmd = std::process::Command::new(root.join("System32/tar.exe"));
        cmd.creation_flags(0x08000000);
        cmd
    };
    #[cfg(not(windows))]
    let mut cmd = crate::host::command("/usr/bin/bsdtar");
    let unavailable =
        "The system archive tool cannot read this file. Extract it first and choose its folder.";
    let mut child = cmd
        .args(["-cf", "-", "--format", "ustar", "@-"])
        .stdin(file)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| unavailable)?;
    let result = unpack_tar(child.stdout.take().unwrap(), dir);
    if result.is_err() {
        let _ = child.kill();
    }
    let status = child.wait().map_err(ioerr)?;
    if !status.success() {
        return Err(unavailable.into());
    }
    result
}

fn install(dir: &Path, source: &Path, ini: &str, list: &mut Vec<Mod>) -> Result<(), String> {
    let stage = crate::fsutil::temp_beside(&dir.join(".install"));
    fs::create_dir(&stage).map_err(ioerr)?;
    let result = (|| {
        let src = metadata(source)?;
        let base = if src.is_dir() {
            let stage_abs = fs::canonicalize(&stage).map_err(ioerr)?;
            if stage_abs.starts_with(fs::canonicalize(source).map_err(ioerr)?) {
                return Err("Choose a mod folder outside the installation folder.".into());
            }
            source.to_owned()
        } else {
            if src.len() > 512 * 1024 * 1024 {
                return Err(
                    "For an archive larger than 512 MB, extract it first and choose its folder."
                        .into(),
                );
            }
            let unpack_dir = stage.join("unpacked");
            fs::create_dir(&unpack_dir).map_err(ioerr)?;
            unpack(source, &unpack_dir)?;
            unpack_dir
        };
        let mut found = vec![];
        if name_of(&base)?.eq_ignore_ascii_case("romfs") {
            found.push(base.clone());
        } else {
            discover(&base, 0, &mut found)?;
        }
        if found.is_empty() {
            return Err("No romfs folder found. Choose a RomFS mod folder or archive.".into());
        }
        found.sort();
        let mut moves = vec![];
        for romfs in found {
            let parent = romfs.parent().unwrap();
            let raw = if base == parent && !src.is_dir() {
                let stem = source.file_stem().and_then(|n| n.to_str()).unwrap_or("");
                stem.strip_suffix(".tar").unwrap_or(stem)
            } else {
                name_of(parent)?
            };
            if !valid(raw) {
                return Err(
                    "Choose a mod with a plain folder name that does not start with . or _.".into(),
                );
            }
            let mut name = raw.to_string();
            let mut n = 2;
            while dir.join(&name).try_exists().map_err(ioerr)?
                || fs::symlink_metadata(dir.join(&name)).is_ok()
                || list.iter().any(|m| m.name.eq_ignore_ascii_case(&name))
            {
                name = format!("{raw} ({n})");
                n += 1;
            }
            let target = stage.join(moves.len().to_string());
            fs::create_dir(&target).map_err(ioerr)?;
            let files = tree(&romfs, Some(&target.join("romfs")), 0)?;
            if files == 0 {
                return Err("The mod's romfs folder is empty.".into());
            }
            moves.push((target, dir.join(&name)));
            list.insert(moves.len() - 1, mod_entry(name, files, true));
        }
        let mut published = 0;
        let publish = (|| {
            for (from, to) in &moves {
                fs::rename(from, to).map_err(ioerr)?;
                published += 1;
            }
            save(&dir.parent().unwrap().join("ceus.ini"), ini, list)
        })();
        if publish.is_err() {
            for (from, to) in &moves[..published] {
                let _ = fs::rename(to, from);
            }
        }
        publish
    })();
    let _ = fs::remove_dir_all(stage);
    result
}

fn run(data: &Path, action: &str, name: &str, source: Option<&Path>) -> Result<Vec<Mod>, String> {
    let dir = data.join("mods");
    let path = data.join("ceus.ini");
    let ini = match fs::read_to_string(&path) {
        Ok(v) => v,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.to_string()),
    };
    let mut list = installed(&dir, &ini)?;
    if action == "list" {
        return Ok(list);
    }
    fs::create_dir_all(&dir).map_err(ioerr)?;
    metadata(&dir)?;
    match action {
        "open" => {
            crate::play::open_with_shell(&dir)?;
            return Ok(list);
        }
        "zip" | "folder" | "drop" => {
            if let Some(source) = source {
                install(&dir, source, &ini, &mut list)?;
            }
            return Ok(list);
        }
        "enableAll" | "disableAll" => {
            for m in &mut list {
                m.enabled = action == "enableAll";
            }
        }
        _ => {
            let i = list
                .iter()
                .position(|m| m.name == name)
                .ok_or("The mod folder changed. Refresh your mods.")?;
            match action {
                "up" if i > 0 => list.swap(i, i - 1),
                "down" if i + 1 < list.len() => list.swap(i, i + 1),
                "enable" | "disable" => list[i].enabled = action == "enable",
                "translation" if list[i].translation => {
                    list[i].enabled = true;
                    list[..=i].rotate_right(1);
                }
                "delete" => {
                    let old = dir.join(name);
                    let removed = crate::fsutil::temp_beside(&dir.join(".removed"));
                    fs::rename(&old, &removed).map_err(ioerr)?;
                    list.remove(i);
                    if let Err(e) = save(&path, &ini, &list) {
                        fs::rename(&removed, &old).map_err(ioerr)?;
                        return Err(e);
                    }
                    fs::remove_dir_all(&removed).map_err(ioerr)?;
                    return Ok(list);
                }
                _ => return Err("Unknown mod action.".into()),
            }
        }
    }
    save(&path, &ini, &list)?;
    Ok(list)
}

#[tauri::command]
pub async fn ceus_mods(
    app: tauri::AppHandle,
    action: String,
    name: String,
    path: Option<String>,
) -> Result<Vec<Mod>, String> {
    let source = match action.as_str() {
        "folder" => app
            .dialog()
            .file()
            .set_title("Choose a mod folder")
            .blocking_pick_folder(),
        "zip" => app
            .dialog()
            .file()
            .set_title("Choose a mod archive")
            .add_filter("Mod archive", ARCHIVES)
            .blocking_pick_file(),
        _ => None,
    }
    .and_then(|p| p.into_path().ok());
    let source = if action == "drop" {
        Some(
            path.map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .ok_or("Drop a mod folder or archive.")?,
        )
    } else {
        source
    };
    tauri::async_runtime::spawn_blocking(move || {
        let _claim = if action != "list" {
            Some(crate::ceus_cmds::claim(&app)?)
        } else {
            None
        };
        run(
            &crate::ceus_cmds::data_dir()?,
            &action,
            &name,
            source.as_deref(),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn folder_zip_priority_translation_and_removal() {
        let temp = crate::fsutil::temp_beside(&std::env::temp_dir().join("ceus-mods"));
        let data = temp.join("data");
        let folder = temp.join("Extra colours");
        fs::create_dir_all(folder.join("romfs")).unwrap();
        fs::write(folder.join("romfs/file"), "abc").unwrap();
        fs::create_dir_all(data.join("mods/_internal/romfs")).unwrap();
        fs::write(data.join("ceus.ini"), "volume = 80\nmods_order = Old\n").unwrap();
        let act = |action, name| run(&data, action, name, None).unwrap();
        assert_eq!(run(&data, "folder", "", Some(&folder)).unwrap()[0].files, 1);
        let mut zip = crate::zipout::ZipOut::new();
        zip.add("Tradução PT-BR/romfs/pt.txt", b"hello")
            .unwrap();
        let archive = temp.join("pack.zip");
        fs::write(&archive, zip.finish()).unwrap();
        assert!(run(&data, "zip", "", Some(&archive)).unwrap()[0].translation);
        assert!(act("disableAll", "").iter().all(|m| !m.enabled));
        assert!(act("enableAll", "").iter().all(|m| m.enabled));
        assert!(!act("disable", "Extra colours")[1].enabled);
        assert!(act("enable", "Extra colours")[1].enabled);
        assert_eq!(act("up", "Extra colours")[0].name, "Extra colours");
        assert!(act("translation", "Tradução PT-BR")[0].translation);
        assert!(fs::read_to_string(data.join("ceus.ini"))
            .unwrap()
            .starts_with("volume = 80\nmods_order = Tradução PT-BR|Extra colours\n"));
        assert!(run(&data, "delete", "../Extra colours", None).is_err());
        assert_eq!(act("delete", "Extra colours").len(), 1);
        assert_eq!(act("list", "").len(), 1);
        assert!(data.join("mods/_internal/romfs").is_dir());
        assert!(folder.join("romfs/file").is_file());
        fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn tar_reader_keeps_paths_local_and_rejects_links() {
        fn archive(name: &str, kind: u8) -> Vec<u8> {
            let mut data = vec![0; 2048];
            data[..name.len()].copy_from_slice(name.as_bytes());
            data[124..135].copy_from_slice(b"00000000003");
            data[156] = kind;
            data[148..156].fill(b' ');
            let sum = data[..512].iter().map(|&b| b as usize).sum::<usize>();
            data[148..156].copy_from_slice(format!("{sum:07o}\0").as_bytes());
            data[512..515].copy_from_slice(b"abc");
            data
        }
        let temp = crate::fsutil::temp_beside(&std::env::temp_dir().join("ceus-tar"));
        fs::create_dir(&temp).unwrap();
        for name in ["../escape", "mod/../../file", "/abs", "C:/save"] {
            assert!(unpack_tar(&archive(name, b'0')[..], &temp).is_err());
        }
        assert!(unpack_tar(&archive("link", b'2')[..], &temp).is_err());
        unpack_tar(&archive("./Example/romfs/file", b'0')[..], &temp).unwrap();
        assert_eq!(fs::read(temp.join("Example/romfs/file")).unwrap(), b"abc");
        fs::remove_dir_all(temp).unwrap();
    }

    #[cfg(windows)]
    #[test]
    fn windows_archives_install_as_drops() {
        let temp = crate::fsutil::temp_beside(&std::env::temp_dir().join("ceus-archives"));
        let data = temp.join("data");
        fs::create_dir_all(temp.join("romfs")).unwrap();
        fs::write(temp.join("romfs/item"), b"fixture").unwrap();
        let tar = PathBuf::from(std::env::var_os("SystemRoot").unwrap()).join("System32/tar.exe");
        if tar.is_file() {
            for ext in ["7z", "tar", "tar.gz", "tgz"] {
                let archive = temp.join(format!("Example.{ext}"));
                let status = std::process::Command::new(&tar)
                    .current_dir(&temp)
                    .arg("-acf")
                    .arg(&archive)
                    .arg("romfs")
                    .status()
                    .unwrap();
                if !status.success() {
                    continue;
                } // older Windows releases cannot create every format
                let items = run(&data, "drop", "", Some(&archive)).unwrap();
                assert_eq!(
                    fs::read(data.join("mods").join(&items[0].name).join("romfs/item")).unwrap(),
                    b"fixture"
                );
                println!("Imported {ext}");
            }
        }
        fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn failed_install_preserves_existing_files() {
        let temp = crate::fsutil::temp_beside(&std::env::temp_dir().join("ceus-mods"));
        let pack = temp.join("Example");
        let data = temp.join("data");
        fs::create_dir_all(pack.join("romfs")).unwrap();
        fs::write(pack.join("romfs/file"), "abc").unwrap();
        run(&data, "folder", "", Some(&pack)).unwrap();
        fs::write(pack.join("romfs/file"), "def").unwrap();
        run(&data, "folder", "", Some(&pack)).unwrap();
        assert_eq!(
            fs::read(data.join("mods/Example/romfs/file")).unwrap(),
            b"abc"
        );
        assert_eq!(
            fs::read(data.join("mods/Example (2)/romfs/file")).unwrap(),
            b"def"
        );
        fs::create_dir(pack.join("exefs")).unwrap();
        assert!(run(&data, "folder", "", Some(&pack)).is_err());
        assert!(run(&data, "folder", "", Some(&temp)).is_err());
        assert_eq!(run(&data, "list", "", None).unwrap().len(), 2);
        fs::remove_dir_all(temp).unwrap();
    }
}
