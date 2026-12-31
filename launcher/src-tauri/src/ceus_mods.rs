// SPDX-License-Identifier: GPL-3.0-or-later
//! Ceus Mod Loader management: reads/writes `mods/mods.toml`, lists folders with `mod.toml`, `.pkmod`/`.zip` archives,
//! and legacy `romfs/` folders, performs one-time migration from `ceus.ini`, and delegates safe installation to
//! `ceus_mods_install.rs`.

use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::{
    fs, io,
    path::{Path, PathBuf},
};
use tauri_plugin_dialog::DialogExt;

use crate::ceus_mods_install::{
    children, count_files, install, ioerr, metadata, name_of, ARCHIVES, LIMITS,
};
use crate::ceus_mods_toml::{
    format_mods_toml, id_from_name, id_from_name_pre, ini_has_legacy_mod_keys, ini_legacy_keys,
    merge_legacy_into_mods_toml, parse_known_code, parse_manifest, parse_mods_toml,
    strip_legacy_mod_keys, ModsToml,
};

#[derive(Serialize, Debug, Clone)]
pub struct Mod {
    pub id: String,
    pub source: String,
    pub name: String,
    pub version: String,
    pub authors: String,
    pub description: String,
    /// "folder" | "archive" | "romfs"
    pub kind: String,
    pub files: usize,
    pub enabled: bool,
    pub has_code: bool,
    pub code_held: bool,
    pub error: Option<String>,
    pub duplicate: bool,
}

#[derive(Serialize, Debug)]
pub struct ModsView {
    pub loader_supported: bool,
    pub mods: Vec<Mod>,
}

struct ScannedMod {
    info: Mod,
    default_off: bool,
}

const PLATFORM: &str = if cfg!(windows) {
    "windows-x64"
} else if cfg!(target_os = "macos") {
    "macos-arm64"
} else if cfg!(target_arch = "aarch64") {
    "linux-arm64"
} else {
    "linux-x64"
};
const MOD_LIB: &str = if cfg!(windows) {
    "mod.dll"
} else if cfg!(target_os = "macos") {
    "mod.dylib"
} else {
    "mod.so"
};

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(64);
    for b in digest {
        use std::fmt::Write;
        let _ = write!(&mut hex, "{b:02x}");
    }
    hex
}

fn is_code_held(id: &str, sha: Option<&str>, known: &HashMap<String, String>) -> bool {
    match sha {
        Some(s) => known.get(id).map(String::as_str) != Some(s),
        None => true,
    }
}

fn scan_folder(
    source: &str,
    path: &Path,
    known: &HashMap<String, String>,
) -> Result<ScannedMod, String> {
    let manifest_path = path.join("mod.toml");
    let files = count_files(path)?;
    if manifest_path.is_file() {
        let text = fs::read_to_string(&manifest_path).map_err(ioerr)?;
        let mut sha = sha256_hex(text.as_bytes());
        match parse_manifest(&text) {
            Ok(m) => {
                let bin = path.join("bin");
                let has_code = bin.is_dir();
                if has_code {
                    let lib = bin.join(PLATFORM).join(MOD_LIB);
                    if lib.is_file() {
                        if let Ok(bytes) = fs::read(&lib) {
                            let ls = sha256_hex(&bytes);
                            sha = sha256_hex(format!("{sha}{ls}").as_bytes());
                        }
                    }
                }
                let code_held = has_code && is_code_held(&m.id, Some(&sha), known);
                Ok(ScannedMod {
                    info: Mod {
                        id: m.id,
                        source: source.to_string(),
                        name: m.name,
                        version: m.version,
                        authors: m.authors,
                        description: m.description,
                        kind: "folder".into(),
                        files,
                        enabled: true,
                        has_code,
                        code_held,
                        error: None,
                        duplicate: false,
                    },
                    default_off: m.default_off,
                })
            }
            Err(err) => Ok(ScannedMod {
                info: Mod {
                    id: id_from_name_pre(source, ""),
                    source: source.to_string(),
                    name: source.to_string(),
                    version: String::new(),
                    authors: String::new(),
                    description: String::new(),
                    kind: "folder".into(),
                    files,
                    enabled: false,
                    has_code: path.join("bin").is_dir(),
                    code_held: false,
                    error: Some(err),
                    duplicate: false,
                },
                default_off: false,
            }),
        }
    } else {
        Ok(ScannedMod {
            info: Mod {
                id: id_from_name(source),
                source: source.to_string(),
                name: source.to_string(),
                version: String::new(),
                authors: String::new(),
                description: String::new(),
                kind: "romfs".into(),
                files,
                enabled: true,
                has_code: false,
                code_held: false,
                error: None,
                duplicate: false,
            },
            default_off: false,
        })
    }
}

fn broken_archive(source: &str, err: &str) -> ScannedMod {
    ScannedMod {
        info: Mod {
            id: id_from_name_pre(source, ""),
            source: source.to_string(),
            name: source.to_string(),
            version: String::new(),
            authors: String::new(),
            description: String::new(),
            kind: "archive".into(),
            files: 0,
            enabled: false,
            has_code: false,
            code_held: false,
            error: Some(err.to_string()),
            duplicate: false,
        },
        default_off: false,
    }
}

fn scan_archive(
    source: &str,
    path: &Path,
    known: &HashMap<String, String>,
) -> Result<ScannedMod, String> {
    let meta = metadata(path)?;
    if meta.len() > LIMITS.max_file {
        return Ok(broken_archive(source, "The mod archive is larger than 512 MB."));
    }
    let bytes = match fs::read(path) {
        Ok(b) => b,
        Err(e) => return Ok(broken_archive(source, &e.to_string())),
    };
    let sha = sha256_hex(&bytes);
    let mut archive = match zip::ZipArchive::new(io::Cursor::new(&bytes)) {
        Ok(z) => z,
        Err(e) => return Ok(broken_archive(source, &format!("Cannot read archive: {e}"))),
    };

    let mut manifest_idx: Option<(usize, String)> = None;
    let mut files = 0usize;
    let mut entry_names = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index(i) else {
            return Ok(broken_archive(source, "Damaged archive entry."));
        };
        let name = entry.name().replace('\\', "/");
        if !entry.is_dir() && !name.ends_with('/') {
            files += 1;
        }
        if name == "mod.toml" {
            manifest_idx = Some((i, String::new()));
        } else if manifest_idx.is_none() {
            if let Some((top, rest)) = name.split_once('/') {
                if rest == "mod.toml" && !top.is_empty() {
                    manifest_idx = Some((i, format!("{top}/")));
                }
            }
        }
        entry_names.push(name);
    }

    if let Some((idx, prefix)) = manifest_idx {
        let mut text = String::new();
        let read_res = archive
            .by_index(idx)
            .map_err(|e| e.to_string())
            .and_then(|f| f.take(1 << 20).read_to_string(&mut text).map_err(|e| e.to_string()));
        let m = match read_res.and_then(|_| parse_manifest(&text)) {
            Ok(m) => m,
            Err(err) => return Ok(broken_archive(source, &err)),
        };
        let bin_pre = format!("{prefix}bin/");
        let has_code = entry_names.iter().any(|n| n.starts_with(&bin_pre));
        let code_held = has_code && is_code_held(&m.id, Some(&sha), known);
        Ok(ScannedMod {
            info: Mod {
                id: m.id,
                source: source.to_string(),
                name: m.name,
                version: m.version,
                authors: m.authors,
                description: m.description,
                kind: "archive".into(),
                files,
                enabled: true,
                has_code,
                code_held,
                error: None,
                duplicate: false,
            },
            default_off: m.default_off,
        })
    } else {
        let stem = Path::new(source)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or(source);
        Ok(ScannedMod {
            info: Mod {
                id: id_from_name(stem),
                source: source.to_string(),
                name: stem.to_string(),
                version: String::new(),
                authors: String::new(),
                description: String::new(),
                kind: "archive".into(),
                files,
                enabled: true,
                has_code: false,
                code_held: false,
                error: None,
                duplicate: false,
            },
            default_off: false,
        })
    }
}

fn scan_mods_dir(dir: &Path) -> Result<Vec<ScannedMod>, String> {
    if !dir.try_exists().map_err(ioerr)? {
        return Ok(vec![]);
    }
    let known_text = fs::read_to_string(dir.join(".loader").join("known-code.toml")).unwrap_or_default();
    let known = parse_known_code(&known_text);
    let mut found = Vec::new();
    for path in children(dir)? {
        let source = name_of(&path)?;
        if source.starts_with(['.', '_']) || source == "mods.toml" {
            continue;
        }
        let meta = metadata(&path)?;
        if meta.is_dir() {
            found.push(scan_folder(source, &path, &known)?);
        } else {
            let low = source.to_ascii_lowercase();
            if low.ends_with(".pkmod") || low.ends_with(".zip") {
                found.push(scan_archive(source, &path, &known)?);
            }
        }
    }
    for i in 0..found.len() {
        if found[i].info.error.is_some() {
            continue;
        }
        for j in 0..i {
            if found[j].info.error.is_some() || found[j].info.id != found[i].info.id {
                continue;
            }
            let cmp = crate::components::compare_versions(&found[j].info.version, &found[i].info.version)
                .unwrap_or(std::cmp::Ordering::Equal);
            let (winner, loser) = if cmp != std::cmp::Ordering::Less { (j, i) } else { (i, j) };
            let win_src = found[winner].info.source.clone();
            let win_ver = found[winner].info.version.clone();
            let note = if win_ver.is_empty() {
                format!("Same mod ID as {win_src}: only one copy loads.")
            } else {
                format!("Same mod ID as {win_src} ({win_ver}): only one copy loads.")
            };
            found[loser].info.duplicate = true;
            found[loser].info.error = Some(note);
        }
    }
    Ok(found)
}

fn order_for_ui(mut scanned: Vec<ScannedMod>, toml: &ModsToml) -> Vec<Mod> {
    let disabled: HashSet<&str> = toml.disabled.iter().map(String::as_str).collect();
    let order_pos = |id: &str| toml.order.iter().position(|x| x == id);
    for m in &mut scanned {
        let in_order = order_pos(&m.info.id).is_some();
        m.info.enabled = !disabled.contains(m.info.id.as_str()) && (!m.default_off || in_order);
    }
    scanned.sort_by(|a, b| {
        let pa = order_pos(&a.info.id).unwrap_or(usize::MAX);
        let pb = order_pos(&b.info.id).unwrap_or(usize::MAX);
        pa.cmp(&pb)
            .then_with(|| a.info.id.cmp(&b.info.id))
            .then_with(|| a.info.source.cmp(&b.info.source))
    });
    // mods.toml: later wins; UI: higher in the list wins -> reverse load order.
    scanned.into_iter().rev().map(|s| s.info).collect()
}

fn read_mods_toml(mods_dir: &Path) -> Result<ModsToml, String> {
    match fs::read_to_string(mods_dir.join("mods.toml")) {
        Ok(text) => Ok(parse_mods_toml(&text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(ModsToml::default()),
        Err(e) => Err(ioerr(e)),
    }
}

fn write_mods_toml(mods_dir: &Path, toml: &ModsToml) -> Result<(), String> {
    fs::create_dir_all(mods_dir).map_err(ioerr)?;
    crate::settings::write_atomic(&mods_dir.join("mods.toml"), &format_mods_toml(toml))
}

fn read_ini(data: &Path) -> Result<String, String> {
    match fs::read_to_string(data.join("ceus.ini")) {
        Ok(v) => Ok(v),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(ioerr(e)),
    }
}

fn migrate_if_needed(
    data: &Path,
    mods_dir: &Path,
    scanned: &[ScannedMod],
    toml: &mut ModsToml,
    can_write: bool,
) -> Result<(), String> {
    let ini = read_ini(data)?;
    if !ini_has_legacy_mod_keys(&ini) {
        return Ok(());
    }
    let (legacy_order, legacy_off) = ini_legacy_keys(&ini);
    let map: HashMap<String, String> = scanned
        .iter()
        .map(|s| (s.info.source.clone(), s.info.id.clone()))
        .collect();
    merge_legacy_into_mods_toml(toml, &legacy_order, &legacy_off, &map);
    if !can_write {
        return Ok(());
    }
    write_mods_toml(mods_dir, toml)?;
    let launcher_txt = mods_dir.join(".loader").join("launcher.txt");
    if launcher_txt.is_file() {
        let _ = crate::settings::write_atomic(&launcher_txt, "\n\n");
    }
    let stripped = strip_legacy_mod_keys(&ini);
    crate::settings::write_atomic(&data.join("ceus.ini"), &stripped)
}

fn rebuild_order_from_ui(ui_mods: &[Mod], prev_order: &[String]) -> Vec<String> {
    let present: HashSet<&str> = ui_mods.iter().map(|m| m.id.as_str()).collect();
    let mut order: Vec<String> = prev_order
        .iter()
        .filter(|id| !present.contains(id.as_str()))
        .cloned()
        .collect();
    for m in ui_mods.iter().rev() {
        if !order.contains(&m.id) {
            order.push(m.id.clone());
        }
    }
    order
}

fn run(
    data: &Path,
    loader_supported: bool,
    can_write: bool,
    action: &str,
    target: &str,
    source: Option<&Path>,
) -> Result<ModsView, String> {
    if !loader_supported {
        if action == "list" {
            return Ok(ModsView { loader_supported: false, mods: vec![] });
        }
        return Err("Mods need a newer version of Ceus. Update Ceus first.".into());
    }

    let mods_dir = data.join("mods");
    let scanned = scan_mods_dir(&mods_dir)?;
    let mut toml = read_mods_toml(&mods_dir)?;
    migrate_if_needed(data, &mods_dir, &scanned, &mut toml, can_write)?;
    let mut list = order_for_ui(scanned, &toml);
    if action == "list" {
        return Ok(ModsView { loader_supported: true, mods: list });
    }

    fs::create_dir_all(&mods_dir).map_err(ioerr)?;
    metadata(&mods_dir)?;
    match action {
        "open" => {
            crate::play::open_with_shell(&mods_dir)?;
            return Ok(ModsView { loader_supported: true, mods: list });
        }
        "zip" | "folder" | "drop" => {
            if let Some(src) = source {
                install(&mods_dir, src, &mut toml)?;
            }
            let refreshed = scan_mods_dir(&mods_dir)?;
            return Ok(ModsView {
                loader_supported: true,
                mods: order_for_ui(refreshed, &toml),
            });
        }
        "enableAll" | "disableAll" => {
            let enable = action == "enableAll";
            toml.order = rebuild_order_from_ui(&list, &toml.order);
            for m in &mut list {
                m.enabled = enable;
                if enable {
                    toml.disabled.retain(|d| d != &m.id);
                } else if !toml.disabled.contains(&m.id) {
                    toml.disabled.push(m.id.clone());
                }
            }
        }
        _ => {
            let i = list
                .iter()
                .position(|m| m.source == target || m.id == target)
                .ok_or("The mod folder changed. Refresh your mods.")?;
            let id = list[i].id.clone();
            let src_name = list[i].source.clone();
            match action {
                "up" if i > 0 => {
                    list.swap(i, i - 1);
                    toml.order = rebuild_order_from_ui(&list, &toml.order);
                }
                "down" if i + 1 < list.len() => {
                    list.swap(i, i + 1);
                    toml.order = rebuild_order_from_ui(&list, &toml.order);
                }
                "up" | "down" => {}
                "enable" | "disable" => {
                    let on = action == "enable";
                    if on {
                        toml.disabled.retain(|d| d != &id);
                    } else if !toml.disabled.contains(&id) {
                        toml.disabled.push(id.clone());
                    }
                    if !toml.order.contains(&id) {
                        toml.order = rebuild_order_from_ui(&list, &toml.order);
                    }
                    for m in &mut list {
                        if m.id == id {
                            m.enabled = on;
                        }
                    }
                }
                "delete" => {
                    let old = mods_dir.join(&src_name);
                    let is_dir = metadata(&old)?.is_dir();
                    let removed = crate::fsutil::temp_beside(&mods_dir.join(".removed"));
                    fs::rename(&old, &removed).map_err(ioerr)?;
                    list.remove(i);
                    let still_has_id = list.iter().any(|m| m.id == id);
                    if !still_has_id {
                        toml.order.retain(|x| x != &id);
                        toml.disabled.retain(|x| x != &id);
                    }
                    if let Err(e) = write_mods_toml(&mods_dir, &toml) {
                        let _ = fs::rename(&removed, &old);
                        return Err(e);
                    }
                    if is_dir {
                        let _ = fs::remove_dir_all(&removed);
                    } else {
                        let _ = fs::remove_file(&removed);
                    }
                    let refreshed = scan_mods_dir(&mods_dir)?;
                    return Ok(ModsView {
                        loader_supported: true,
                        mods: order_for_ui(refreshed, &toml),
                    });
                }
                _ => return Err("Unknown mod action.".into()),
            }
        }
    }
    write_mods_toml(&mods_dir, &toml)?;
    Ok(ModsView { loader_supported: true, mods: list })
}

#[tauri::command]
pub async fn ceus_mods(
    app: tauri::AppHandle,
    action: String,
    name: String,
    path: Option<String>,
) -> Result<ModsView, String> {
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
        let loader_supported = crate::ceus_cmds::has_modloader();
        let (claim_guard, can_write) = if action != "list" {
            (Some(crate::ceus_cmds::claim(&app)?), true)
        } else {
            match crate::ceus_cmds::claim(&app) {
                Ok(c) => (Some(c), true),
                Err(_) => (None, false),
            }
        };
        let _claim = claim_guard;
        run(
            &crate::ceus_cmds::data_dir()?,
            loader_supported,
            can_write,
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
    use crate::ceus_mods_install::unpack_tar;

    fn temp_dir(name: &str) -> PathBuf {
        let d = crate::fsutil::temp_beside(&std::env::temp_dir().join(name));
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn lists_mixed_mod_kinds_detects_code_held_and_reverses_mods_toml_order() {
        let temp = temp_dir("ceus-mods-mixed");
        let data = temp.join("data");
        let mods = data.join("mods");

        let code_dir = mods.join("quiet-menus");
        fs::create_dir_all(code_dir.join("bin").join(PLATFORM)).unwrap();
        fs::write(
            code_dir.join("mod.toml"),
            "id = \"quiet_menus\"\nname = \"Quiet Menus\"\nversion = \"1.0.0\"\nauthors = [\"Contributors\"]\ndescription = \"Mutes menu sounds.\"\n",
        )
        .unwrap();
        fs::write(code_dir.join("bin").join(PLATFORM).join(MOD_LIB), b"fake-code").unwrap();

        let mut pk = crate::zipout::ZipOut::new();
        pk.add(
            "lucky-charm/mod.toml",
            b"id = \"lucky_charm\"\nname = \"Lucky Charm\"\nversion = \"2.1.0\"\nauthors = \"Author\"\ndescription = \"Shiny boost.\"\n",
        )
        .unwrap();
        pk.add("lucky-charm/changes/test.toml", b"a = 1\n").unwrap();
        fs::write(mods.join("lucky-charm.pkmod"), pk.finish()).unwrap();

        fs::create_dir_all(mods.join("Old Textures/romfs")).unwrap();
        fs::write(mods.join("Old Textures/romfs/tex.bntx"), b"tex").unwrap();

        fs::write(
            mods.join("mods.toml"),
            "order = [\"fs-old-textures\", \"quiet_menus\", \"lucky_charm\"]\ndisabled = [\"fs-old-textures\"]\n",
        )
        .unwrap();

        let view = run(&data, true, true, "list", "", None).unwrap();
        assert!(view.loader_supported);
        let ids: Vec<&str> = view.mods.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(ids, ["lucky_charm", "quiet_menus", "fs-old-textures"]);
        assert_eq!(view.mods[0].kind, "archive");
        assert_eq!(view.mods[0].files, 2);
        assert!(view.mods[0].enabled && !view.mods[0].has_code);
        assert!(view.mods[1].has_code && view.mods[1].code_held);
        assert_eq!(view.mods[2].kind, "romfs");
        assert!(!view.mods[2].enabled);

        let moved = run(&data, true, true, "up", "quiet-menus", None).unwrap();
        assert_eq!(moved.mods[0].id, "quiet_menus");
        let saved = parse_mods_toml(&fs::read_to_string(mods.join("mods.toml")).unwrap());
        assert_eq!(saved.order, ["fs-old-textures", "lucky_charm", "quiet_menus"]);

        fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn migrates_ceus_ini_once_and_skips_when_old_ceus_lacks_modloader() {
        let temp = temp_dir("ceus-mods-mig");
        let data = temp.join("data");
        fs::create_dir_all(data.join("mods/Alpha/romfs")).unwrap();
        fs::create_dir_all(data.join("mods/Beta/romfs")).unwrap();
        fs::write(data.join("mods/Alpha/romfs/a"), b"1").unwrap();
        fs::write(data.join("mods/Beta/romfs/b"), b"2").unwrap();
        fs::write(
            data.join("ceus.ini"),
            "volume = 80\nmods_order = Alpha|Beta\nmods_off = Beta\n",
        )
        .unwrap();

        let old = run(&data, false, true, "list", "", None).unwrap();
        assert!(!old.loader_supported && old.mods.is_empty());
        assert!(!data.join("mods/mods.toml").exists());
        assert!(fs::read_to_string(data.join("ceus.ini")).unwrap().contains("mods_order"));

        let migrated = run(&data, true, true, "list", "", None).unwrap();
        assert_eq!(migrated.mods[0].id, "fs-alpha");
        assert!(migrated.mods[0].enabled);
        assert_eq!(migrated.mods[1].id, "fs-beta");
        assert!(!migrated.mods[1].enabled);
        let ini_after = fs::read_to_string(data.join("ceus.ini")).unwrap();
        assert!(ini_after.contains("volume = 80"));
        assert!(!ini_after.contains("mods_order") && !ini_after.contains("mods_off"));
        let toml_after = parse_mods_toml(&fs::read_to_string(data.join("mods/mods.toml")).unwrap());
        assert_eq!(toml_after.order, ["fs-beta", "fs-alpha"]);
        assert_eq!(toml_after.disabled, ["fs-beta"]);

        fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn installs_whole_manifest_mod_multi_mod_archive_and_never_allows_code() {
        let temp = temp_dir("ceus-mods-inst");
        let data = temp.join("data");

        let mut z = crate::zipout::ZipOut::new();
        z.add("pack/my_code/mod.toml", b"id = \"my_code\"\nname = \"My Code\"\nversion = \"1.0.0\"\n").unwrap();
        z.add(&format!("pack/my_code/bin/{PLATFORM}/{MOD_LIB}"), b"bin").unwrap();
        z.add("pack/my_code/changes/a.toml", b"x = 1\n").unwrap();
        z.add("pack/OldPack/romfs/file.bin", b"rom").unwrap();
        let archive = temp.join("bundle.zip");
        fs::write(&archive, z.finish()).unwrap();

        let view = run(&data, true, true, "zip", "", Some(&archive)).unwrap();
        assert_eq!(view.mods.len(), 2);
        let code_mod = view.mods.iter().find(|m| m.id == "my_code").unwrap();
        assert!(code_mod.has_code && code_mod.code_held);
        assert!(data.join("mods/my_code/changes/a.toml").is_file());
        assert!(data.join("mods/my_code/bin").join(PLATFORM).join(MOD_LIB).is_file());
        assert!(!data.join("mods/.loader/known-code.toml").exists());
        assert!(data.join("mods/OldPack/romfs/file.bin").is_file());

        for i in 0..20 {
            let d = data.join(format!("mods/extra_mod_{i:02}/romfs"));
            fs::create_dir_all(&d).unwrap();
            fs::write(d.join("f"), b"x").unwrap();
        }
        let many = run(&data, true, true, "enableAll", "", None).unwrap();
        assert_eq!(many.mods.len(), 22);
        assert!(many.mods.iter().all(|m| m.enabled));

        let mut bad_zip = crate::zipout::ZipOut::new();
        bad_zip.add("mod/mod.toml", b"id = \"bad_res\"\nversion = \"1.0.0\"\n").unwrap();
        bad_zip.add("mod/CON.txt", b"nope").unwrap();
        let bad_file = temp.join("bad.pkmod");
        fs::write(&bad_file, bad_zip.finish()).unwrap();
        assert!(run(&data, true, true, "zip", "", Some(&bad_file)).is_err());

        fs::remove_dir_all(temp).unwrap();
    }

    #[test]
    fn duplicate_ids_are_flagged_and_tar_rejects_traversal_and_links() {
        let temp = temp_dir("ceus-mods-dup");
        let data = temp.join("data");
        fs::create_dir_all(data.join("mods/My Mod/romfs")).unwrap();
        fs::create_dir_all(data.join("mods/My_Mod/romfs")).unwrap();
        fs::write(data.join("mods/My Mod/romfs/a"), b"1").unwrap();
        fs::write(data.join("mods/My_Mod/romfs/b"), b"2").unwrap();
        let view = run(&data, true, true, "list", "", None).unwrap();
        assert_eq!(view.mods.len(), 2);
        assert_eq!(view.mods.iter().filter(|m| m.duplicate).count(), 1);
        let after = run(&data, true, true, "delete", "My_Mod", None).unwrap();
        assert_eq!(after.mods.len(), 1);
        assert_eq!(after.mods[0].source, "My Mod");
        assert!(!after.mods[0].duplicate);

        fn tar_entry(name: &str, kind: u8) -> Vec<u8> {
            let mut d = vec![0; 2048];
            d[..name.len()].copy_from_slice(name.as_bytes());
            d[124..135].copy_from_slice(b"00000000003");
            d[156] = kind;
            d[148..156].fill(b' ');
            let sum = d[..512].iter().map(|&b| b as usize).sum::<usize>();
            d[148..156].copy_from_slice(format!("{sum:07o}\0").as_bytes());
            d[512..515].copy_from_slice(b"abc");
            d
        }
        let tar_out = temp.join("tar");
        fs::create_dir(&tar_out).unwrap();
        for bad in ["../escape", "mod/../../file", "/abs", "C:/save", "mod/NUL.txt"] {
            assert!(unpack_tar(&tar_entry(bad, b'0')[..], &tar_out).is_err(), "{bad}");
        }
        assert!(unpack_tar(&tar_entry("link", b'2')[..], &tar_out).is_err());
        fs::remove_dir_all(temp).unwrap();
    }
}
