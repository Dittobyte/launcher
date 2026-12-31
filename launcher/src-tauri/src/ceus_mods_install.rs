// SPDX-License-Identifier: GPL-3.0-or-later
//! Safe installation of Ceus Mod Loader mods (folders with `mod.toml`, `.pkmod`/`.zip`/tar/7z/rar archives, and
//! legacy `romfs/` folders). Enforces symlink/junction rejection, traversal & Windows reserved name checks, and
//! entry/size limits. Never executes anything and never touches `known-code.toml`.

use std::collections::HashSet;
use std::io::Read;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::ceus_mods_toml::{format_mods_toml, id_from_name, parse_manifest, Manifest, ModsToml};

pub(crate) const LIMITS: crate::zipin::Limits = crate::zipin::Limits {
    max_entries: 60000,
    max_file: 512 * 1024 * 1024,
    max_total: 4 * 1024 * 1024 * 1024,
};
pub(crate) const ARCHIVES: &[&str] = &["pkmod", "zip", "rar", "7z", "tar", "tgz", "gz"];

pub(crate) fn ioerr(e: io::Error) -> String {
    e.to_string()
}

pub(crate) fn metadata(path: &Path) -> Result<fs::Metadata, String> {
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

pub(crate) fn children(dir: &Path) -> Result<Vec<PathBuf>, String> {
    metadata(dir)?;
    let mut out: Vec<PathBuf> = fs::read_dir(dir)
        .map_err(ioerr)?
        .map(|e| e.map(|e| e.path()).map_err(ioerr))
        .collect::<Result<Vec<_>, _>>()?;
    out.sort();
    Ok(out)
}

pub(crate) fn name_of(path: &Path) -> Result<&str, String> {
    path.file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| "The mod name must be valid text.".into())
}

fn is_windows_reserved(name: &str) -> bool {
    let stem = name.split('.').next().unwrap_or(name).to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

pub(crate) fn safe_segment(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.ends_with(['.', ' '])
        && !name.contains(['/', '\\', ':', '*', '?', '"', '<', '>', '|', '\0'])
        && !name.chars().any(char::is_control)
        && !is_windows_reserved(name)
}

fn valid_mod_folder_name(name: &str) -> bool {
    safe_segment(name) && name.trim() == name && !name.starts_with(['.', '_'])
}

pub(crate) struct CopyBudget {
    pub entries: usize,
    pub bytes: u64,
}

/// Walks only regular directories and files, enforcing depth, segment safety, count, and size limits.
pub(crate) fn walk_tree(
    dir: &Path,
    to: Option<&Path>,
    depth: usize,
    budget: &mut CopyBudget,
) -> Result<usize, String> {
    if depth > 64 {
        return Err("The mod has too many nested folders.".into());
    }
    if let Some(dst) = to {
        fs::create_dir(dst).map_err(ioerr)?;
    }
    let mut count = 0;
    for path in children(dir)? {
        let name = name_of(&path)?;
        if to.is_some() && !safe_segment(name) {
            return Err(format!("Unsafe file or folder name in mod: {name}"));
        }
        let meta = metadata(&path)?;
        let target = to.map(|d| d.join(name));
        if meta.is_dir() {
            count += walk_tree(&path, target.as_deref(), depth + 1, budget)?;
        } else {
            let size = meta.len();
            budget.entries += 1;
            budget.bytes = budget.bytes.saturating_add(size);
            if budget.entries > LIMITS.max_entries
                || size > LIMITS.max_file
                || budget.bytes > LIMITS.max_total
            {
                return Err("The mod is too large or has too many files.".into());
            }
            if let Some(dst) = target {
                fs::copy(&path, dst).map_err(ioerr)?;
            }
            count += 1;
        }
    }
    Ok(count)
}

pub(crate) fn count_files(dir: &Path) -> Result<usize, String> {
    let mut budget = CopyBudget { entries: 0, bytes: 0 };
    walk_tree(dir, None, 0, &mut budget)
}

pub(crate) fn unpack_tar(mut input: impl Read, dir: &Path) -> Result<(), String> {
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
        if index >= LIMITS.max_entries || size > LIMITS.max_file || total + size > LIMITS.max_total {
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
        if !crate::zipin::entry_name_ok(name) || !name.split('/').all(safe_segment) {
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

fn check_unpacked_names(dir: &Path, depth: usize) -> Result<(), String> {
    if depth > 64 {
        return Err("The mod archive has too many nested folders.".into());
    }
    for path in children(dir)? {
        let name = name_of(&path)?;
        if !safe_segment(name) {
            return Err(format!("Unsafe mod archive path: {name}"));
        }
        if metadata(&path)?.is_dir() {
            check_unpacked_names(&path, depth + 1)?;
        }
    }
    Ok(())
}

fn unpack(source: &Path, dir: &Path) -> Result<(), String> {
    use std::process::Stdio;
    let name = name_of(source)?.to_ascii_lowercase();
    let file = fs::File::open(source).map_err(ioerr)?;
    if name.ends_with(".zip") || name.ends_with(".pkmod") {
        let mut bytes = Vec::new();
        file.take(LIMITS.max_file + 1)
            .read_to_end(&mut bytes)
            .map_err(ioerr)?;
        if bytes.len() as u64 > LIMITS.max_file {
            return Err("This archive is too large. Choose an extracted folder.".into());
        }
        crate::zipin::extract(&bytes, dir, &LIMITS)?;
        return check_unpacked_names(dir, 0);
    }
    if name.ends_with(".tar") {
        return unpack_tar(file, dir);
    }
    if name.ends_with(".tgz") || name.ends_with(".tar.gz") {
        return unpack_tar(flate2::read::GzDecoder::new(file), dir);
    }
    if !name.ends_with(".rar") && !name.ends_with(".7z") {
        return Err("Choose a .pkmod, ZIP, RAR, 7z, TAR or TGZ file.".into());
    }
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let root = std::env::var_os("SystemRoot")
            .map(PathBuf::from)
            .unwrap_or_else(|| PathBuf::from(r"C:\Windows"));
        let mut cmd = std::process::Command::new(root.join("System32/tar.exe"));
        cmd.creation_flags(0x0800_0000);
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

enum Discovered {
    Manifest { dir: PathBuf, manifest: Manifest },
    LegacyRomfs { romfs_dir: PathBuf },
}

fn discover_mods(dir: &Path, depth: usize, found: &mut Vec<Discovered>) -> Result<(), String> {
    if depth > 6 {
        return Ok(());
    }
    let mt = dir.join("mod.toml");
    if mt.exists() {
        metadata(&mt)?;
        let text = fs::read_to_string(&mt).map_err(ioerr)?;
        let manifest = parse_manifest(&text)?;
        found.push(Discovered::Manifest {
            dir: dir.to_path_buf(),
            manifest,
        });
        return Ok(());
    }
    for path in children(dir)? {
        let name = name_of(&path)?.to_ascii_lowercase();
        if name == "__macosx" {
            continue;
        }
        if name == "exefs" || name == "cheats" || name.ends_with(".ips") || name.ends_with(".pchtxt") {
            return Err(
                "Only Ceus Mod Loader mods (with mod.toml) and RomFS mods are supported. Emulator code patches and cheats are not used."
                    .into(),
            );
        }
        if !metadata(&path)?.is_dir() {
            continue;
        }
        if name == "romfs" {
            found.push(Discovered::LegacyRomfs { romfs_dir: path });
        } else {
            discover_mods(&path, depth + 1, found)?;
        }
    }
    Ok(())
}

fn unique_folder_name(mods_dir: &Path, base: &str, reserved: &mut HashSet<String>) -> Result<String, String> {
    let mut name = base.to_string();
    let mut n = 2usize;
    while mods_dir.join(&name).try_exists().map_err(ioerr)?
        || fs::symlink_metadata(mods_dir.join(&name)).is_ok()
        || reserved.contains(&name.to_ascii_lowercase())
    {
        name = format!("{base} ({n})");
        n += 1;
    }
    reserved.insert(name.to_ascii_lowercase());
    Ok(name)
}

pub(crate) fn install(mods_dir: &Path, source: &Path, toml: &mut ModsToml) -> Result<(), String> {
    let stage = crate::fsutil::temp_beside(&mods_dir.join(".install"));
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
            if src.len() > LIMITS.max_file {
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

        let mut found = Vec::new();
        if name_of(&base)?.eq_ignore_ascii_case("romfs") {
            found.push(Discovered::LegacyRomfs { romfs_dir: base.clone() });
        } else {
            discover_mods(&base, 0, &mut found)?;
        }
        if found.is_empty() {
            return Err("No mod found. Choose a folder or archive with mod.toml or a romfs folder.".into());
        }

        let archive_stem = || {
            let stem = source.file_stem().and_then(|n| n.to_str()).unwrap_or("");
            stem.strip_suffix(".tar").unwrap_or(stem)
        };

        let mut reserved_names = HashSet::new();
        let mut batch_ids = HashSet::new();
        let mut budget = CopyBudget { entries: 0, bytes: 0 };
        let mut moves: Vec<(PathBuf, PathBuf)> = Vec::new();
        let mut new_entries: Vec<(String, bool)> = Vec::new();

        for item in found {
            match item {
                Discovered::Manifest { dir, manifest } => {
                    if !batch_ids.insert(manifest.id.clone()) {
                        return Err(format!(
                            "The selected archive or folder holds two copies of the same mod ({}).",
                            manifest.id
                        ));
                    }
                    let raw = if dir == base && !src.is_dir() {
                        let st = archive_stem();
                        if valid_mod_folder_name(st) { st } else { &manifest.id }
                    } else {
                        let n = name_of(&dir)?;
                        if valid_mod_folder_name(n) { n } else { &manifest.id }
                    };
                    if !valid_mod_folder_name(raw) {
                        return Err("Choose a mod with a plain folder name that does not start with . or _.".into());
                    }
                    let folder = unique_folder_name(mods_dir, raw, &mut reserved_names)?;
                    let target = stage.join(moves.len().to_string());
                    let files = walk_tree(&dir, Some(&target), 0, &mut budget)?;
                    if files == 0 {
                        return Err("The mod folder is empty.".into());
                    }
                    moves.push((target, mods_dir.join(&folder)));
                    new_entries.push((manifest.id, manifest.default_off));
                }
                Discovered::LegacyRomfs { romfs_dir } => {
                    let parent = romfs_dir.parent().unwrap();
                    let raw = if base == parent && !src.is_dir() {
                        archive_stem()
                    } else {
                        name_of(parent)?
                    };
                    if !valid_mod_folder_name(raw) {
                        return Err("Choose a mod with a plain folder name that does not start with . or _.".into());
                    }
                    let folder = unique_folder_name(mods_dir, raw, &mut reserved_names)?;
                    let id = id_from_name(&folder);
                    let target = stage.join(moves.len().to_string());
                    fs::create_dir(&target).map_err(ioerr)?;
                    let files = walk_tree(&romfs_dir, Some(&target.join("romfs")), 0, &mut budget)?;
                    if files == 0 {
                        return Err("The mod's romfs folder is empty.".into());
                    }
                    moves.push((target, mods_dir.join(&folder)));
                    new_entries.push((id, false));
                }
            }
        }

        let prev_toml = toml.clone();
        for (id, default_off) in &new_entries {
            if !default_off {
                toml.disabled.retain(|d| d != id);
                if !toml.order.contains(id) {
                    toml.order.push(id.clone());
                }
            }
        }

        let mut published = 0;
        let publish = (|| {
            for (from, to) in &moves {
                fs::rename(from, to).map_err(ioerr)?;
                published += 1;
            }
            fs::create_dir_all(mods_dir).map_err(ioerr)?;
            crate::settings::write_atomic(&mods_dir.join("mods.toml"), &format_mods_toml(toml))
        })();
        if publish.is_err() {
            *toml = prev_toml;
            for (from, to) in &moves[..published] {
                let _ = fs::rename(to, from);
            }
        }
        publish
    })();
    let _ = fs::remove_dir_all(stage);
    result
}
