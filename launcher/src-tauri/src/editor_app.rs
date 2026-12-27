// SPDX-License-Identifier: GPL-3.0-or-later
//! The save editor's program: Pokopia Editor (github.com/cycalo/Pokopia-Editor, GPL-3.0), built by launcher/editor/build.py and
//! shipped with the launcher as one file, `tools/pokohex/editor.tar.gz` (the folder keeps the name launchers up to 1.0.1 take a save
//! editor's files from in an update), with `editor.json` beside it. The pure part: finding that package and unpacking it into the
//! launcher's data folder. editor_cmds.rs runs it.
//!
//! `<app local data>/save-editor/` holds `app-<release>-<build>/editor/`, the unpacked program, to which it adds the names and pictures
//! it makes from the player's game files, and `state/`, the player's editor settings and 3D models. A new package takes a new folder
//! and the old one goes, so an unpacking that was cut off never counts as a program.
//!
//! An editor with pages of its own (`"ui": 1` in `editor.json`) has them in `editor/web/`. The window loads them from there, read only,
//! through the `editor-ui` protocol, so its pages and its program are always of one version. One without is drawn as a picture.

use serde::Deserialize;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::Mutex;

const ARCHIVE: &str = "editor.tar.gz";
const RECORD: &str = "editor.json";
const PROGRAM: &str = if cfg!(windows) { "editor.exe" } else { "editor" };

#[derive(Deserialize, Clone, Debug, PartialEq)]
struct Record {
    /// the release of Pokopia Editor
    tag: String,
    /// tells two builds of one release apart
    build: String,
    /// the kind of pages it brings; 0: none, it sends pictures
    #[serde(default)]
    ui: u32,
}

/// The save editor package that came with this launcher.
#[derive(Clone, Debug, PartialEq)]
pub struct Package {
    dir: PathBuf,
    pub tag: String,
    build: String,
    ui: u32,
}

fn package_in(dir: PathBuf) -> Option<Package> {
    let r: Record = serde_json::from_str(&fs::read_to_string(dir.join(RECORD)).ok()?).ok()?;
    let plain = |s: &str| !s.is_empty() && s.len() < 60 && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c));
    (dir.join(ARCHIVE).is_file() && plain(&r.tag) && plain(&r.build)).then_some(Package { dir, tag: r.tag, build: r.build, ui: r.ui })
}

/// `PKP_SAVE_EDITOR` (a build of your own), else beside the launcher, then in the game folder.
pub fn package(launcher: &Path, game_dir: &Path) -> Option<Package> {
    if let Some(dir) = std::env::var_os("PKP_SAVE_EDITOR") {
        return package_in(dir.into());
    }
    [launcher, game_dir].iter().find_map(|d| package_in(d.join("tools").join("pokohex")))
}

/// The unpacked program of `p` in `root`; unpacked now when it is not there yet (`unpacking` is called first).
pub fn program(root: &Path, p: &Package, unpacking: impl FnOnce()) -> Result<PathBuf, String> {
    let name = format!("app-{}-{}", p.tag, p.build);
    let program = root.join(&name).join("editor").join(PROGRAM);
    if program.is_file() {
        return Ok(program);
    }
    unpacking();
    let failed = |e: std::io::Error| format!("The save editor could not be unpacked: {e}");
    let work = root.join("unpacking");
    if work.exists() {
        fs::remove_dir_all(&work).map_err(failed)?;
    }
    fs::create_dir_all(&work).map_err(failed)?;
    fs::copy(p.dir.join(ARCHIVE), work.join(ARCHIVE)).map_err(failed)?;
    crate::update::extract(&work, ARCHIVE, "app", &AtomicBool::new(false)).map_err(|e| e.replace("the update", "the save editor"))?;
    if !work.join("app").join("editor").join(PROGRAM).is_file() {
        return Err("The save editor could not be unpacked: its package is not laid out as expected.".into());
    }
    let to = root.join(&name);
    if to.exists() {
        fs::remove_dir_all(&to).map_err(failed)?;
    }
    fs::rename(work.join("app"), &to).map_err(failed)?;
    let _ = fs::remove_dir_all(&work);
    for old in fs::read_dir(root).into_iter().flatten().flatten() {
        let n = old.file_name().to_string_lossy().into_owned();
        if n.starts_with("app-") && n != name {
            let _ = fs::remove_dir_all(old.path());
        }
    }
    Ok(program)
}

/// The protocol the window loads the editor's own pages through (http://editor-ui.localhost/ on Windows, editor-ui://localhost/ elsewhere).
pub const PROTOCOL: &str = "editor-ui";
/// The pages this launcher can show (src/pages/recompia-save-editor.js).
const UI: u32 = 1;
const WEB: &str = "web";

/// The unpacked editor whose pages are served, `app-<release>-<build>`; None before one with pages was opened.
static PAGES: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Serves the pages of the unpacked `program` of `p` from now on. Returns the path of its page module in the protocol, or None when it
/// has none this launcher can show.
pub fn serve_pages(p: &Package, program: &Path) -> Option<String> {
    let app = program.parent()?.parent()?;
    let found = p.ui == UI && program.with_file_name(WEB).join("editor.js").is_file();
    *PAGES.lock().unwrap_or_else(|e| e.into_inner()) = found.then(|| app.to_path_buf());
    // the version is in the address, so the window never shows pages it kept from another one
    found.then(|| format!("{}/editor.js", app.file_name().unwrap_or_default().to_string_lossy()))
}

/// The `editor-ui` protocol: `<app folder>/<file>`, a file of its `editor/web/`, or `<app folder>/icons/<file>`, one of the pictures
/// the editor made from the player's game files.
pub fn respond(request: &tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    let app = PAGES.lock().unwrap_or_else(|e| e.into_inner()).clone();
    respond_from(app.as_deref(), request)
}

fn respond_from(app: Option<&Path>, request: &tauri::http::Request<Vec<u8>>) -> tauri::http::Response<Vec<u8>> {
    let path = crate::local_files::percent_decode(request.uri().path());
    let file = app.and_then(|app| {
        let (folder, file) = path.trim_start_matches('/').split_once('/')?;
        let editor = app.join("editor");
        let root = if file.starts_with("icons/") { editor.join("lib").join("data") } else { editor.join(WEB) };
        (app.file_name()? == folder).then_some((root, file))
    });
    match file {
        Some((root, file)) => crate::local_files::respond_file(&root, file),
        None => crate::local_files::not_found(),
    }
}

/// The romfs the game plays, from `[fs] romfs` (relative paths are relative to the game folder).
pub fn romfs(game_dir: &Path) -> Result<PathBuf, String> {
    let value = crate::settings::read_pkp(game_dir).get("fs.romfs").map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let value = value.ok_or("The save editor needs the game files: choose them on the Set up page first.")?;
    let path = PathBuf::from(value);
    let path = if path.is_absolute() { path } else { game_dir.join(path) };
    if !path.is_dir() {
        return Err(format!("The game files are not where pkp.ini says ({}). Choose them again on the Set up page.", path.display()));
    }
    Ok(path)
}

/// The launcher's language as the editor names it; one the editor does not have stays English there.
pub fn language(launcher: &str) -> &str {
    match launcher {
        "zh-CN" => "zh-Hans",
        "zh-TW" => "zh-Hant",
        "pt-BR" => "pt",
        other => other,
    }
}

/// Deletes what the save editor before this one (PokoHex, up to launcher 1.0.1) left behind: its data tool beside the new package and
/// the names and pictures that tool made in the game folder. Both were the launcher's own files.
pub fn remove_previous_editor(install: &Path, game_dir: &Path) {
    let tool = install.join("tools").join("pokohex");
    if ["pokohex-extract", "pokohex-extract.exe"].iter().any(|f| tool.join(f).is_file()) {
        for f in ["browse-textures.cmd", "browse-textures.ps1", "LICENSE.txt", "pokohex-extract", "pokohex-extract.exe"] {
            let _ = fs::remove_file(tool.join(f));
        }
        let _ = fs::remove_dir(&tool); // only when nothing else is in it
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

    /// A launcher folder whose save editor package holds a program with `text`.
    fn launcher(root: &Path, build: &str, text: &str) -> PathBuf {
        let install = root.join(format!("install-{build}"));
        let dir = install.join("tools").join("pokohex");
        fs::create_dir_all(dir.join("editor")).unwrap();
        fs::write(dir.join("editor").join(PROGRAM), text).unwrap();
        let mut tar = std::process::Command::new(if cfg!(windows) { "C:/Windows/System32/tar.exe" } else { "tar" });
        assert!(tar.current_dir(&dir).args(["-czf", ARCHIVE, "editor"]).status().unwrap().success());
        fs::write(dir.join(RECORD), format!(r#"{{"tag":"v1.15.0","build":"{build}"}}"#)).unwrap();
        install
    }

    #[test]
    fn a_new_build_is_unpacked_once_and_the_old_one_goes() {
        let root = scratch("unpack");
        let data = root.join("data");
        for (build, text) in [("aa", "one"), ("bb", "two")] {
            let p = package(&launcher(&root, build, text), &root).unwrap();
            assert_eq!(p.tag, "v1.15.0");
            let mut told = false;
            let exe = program(&data, &p, || told = true).unwrap();
            assert!(told);
            assert_eq!(fs::read_to_string(&exe).unwrap(), text);
            assert_eq!(program(&data, &p, || panic!("unpacked twice")).unwrap(), exe);
        }
        let left: Vec<_> = fs::read_dir(&data).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        assert_eq!(left, ["app-v1.15.0-bb"]);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn a_damaged_package_leaves_no_program() {
        let root = scratch("damaged");
        let install = launcher(&root, "aa", "one");
        let p = package(&install, &root).unwrap();
        fs::write(install.join("tools/pokohex").join(ARCHIVE), "no archive").unwrap();
        assert!(program(&root.join("data"), &p, || ()).is_err());
        assert!(!root.join("data/app-v1.15.0-aa").exists());
        fs::write(install.join("tools/pokohex").join(RECORD), r#"{"tag":"../x","build":"aa"}"#).unwrap();
        assert_eq!(package(&install, &root), None);
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn pages_are_served_only_from_the_open_editor() {
        let root = scratch("pages");
        let install = launcher(&root, "aa", "one");
        let app = root.join("app-v2-aa");
        let web = app.join("editor").join(WEB);
        fs::create_dir_all(&web).unwrap();
        fs::write(web.join("editor.js"), "export const a = 1;").unwrap();
        fs::write(app.join("editor").join("secret.txt"), "x").unwrap();
        let icons = app.join("editor").join("lib").join("data").join("icons");
        fs::create_dir_all(&icons).unwrap();
        fs::write(icons.join("a.png"), "x").unwrap();
        fs::write(icons.join("../item.txt"), "x").unwrap();
        let program = app.join("editor").join(PROGRAM);
        let p = package(&install, &root).unwrap();
        assert_eq!(serve_pages(&p, &program), None, "an editor that says nothing of pages sends pictures");
        assert_eq!(serve_pages(&Package { ui: UI + 1, ..p.clone() }, &program), None, "pages of a later kind");
        assert_eq!(serve_pages(&Package { ui: UI, ..p }, &program).as_deref(), Some("app-v2-aa/editor.js"));

        let get = |path: &str| {
            let r = tauri::http::Request::builder().uri(format!("http://editor-ui.localhost/{path}")).body(Vec::new()).unwrap();
            respond_from(Some(&app), &r)
        };
        let ok = get("app-v2-aa/editor.js");
        assert_eq!((ok.status().as_u16(), ok.headers()["Content-Type"].to_str().unwrap()), (200, "text/javascript; charset=utf-8"));
        assert_eq!(get("app-v2-aa/icons/a.png").headers()["Content-Type"], "image/png");
        for path in ["app-v2-aa/icons/../item.txt", "app-v2-aa/item.txt", "app-v1-aa/editor.js", "editor.js", "app-v2-aa/", "app-v2-aa/../secret.txt", "app-v2-aa/%2e%2e/secret.txt", "app-v2-aa/none.js"] {
            assert_eq!(get(path).status().as_u16(), 404, "{path}");
        }
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn only_the_previous_editors_own_files_are_removed() {
        let root = scratch("previous");
        let (tool, data) = (root.join("tools/pokohex"), root.join("pokohex_data"));
        fs::create_dir_all(&tool).unwrap();
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("mine.txt"), "x").unwrap();
        fs::write(tool.join(ARCHIVE), "x").unwrap();
        fs::write(tool.join("LICENSE.txt"), "x").unwrap();
        remove_previous_editor(&root, &root);
        assert!(tool.join("LICENSE.txt").exists() && data.exists(), "what is not recognised stays");
        fs::write(tool.join("pokohex-extract"), "x").unwrap();
        fs::write(data.join("manifest.json"), "{}").unwrap();
        fs::write(data.join("source.txt"), "x").unwrap();
        remove_previous_editor(&root, &root);
        assert!(!tool.join("pokohex-extract").exists() && !tool.join("LICENSE.txt").exists() && !data.exists());
        assert!(tool.join(ARCHIVE).exists(), "the new editor's package stays");
        fs::remove_file(tool.join(ARCHIVE)).unwrap();
        fs::write(tool.join("pokohex-extract"), "x").unwrap();
        remove_previous_editor(&root, &root);
        assert!(!tool.exists());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn the_game_files_come_from_pkp_ini() {
        let game = scratch("romfs");
        assert!(romfs(&game).is_err());
        fs::write(game.join(crate::settings::PKP_INI), "[fs]\nromfs = romfs\n").unwrap();
        assert!(romfs(&game).unwrap_err().contains("pkp.ini"));
        fs::create_dir_all(game.join("romfs")).unwrap();
        assert_eq!(romfs(&game).unwrap(), game.join("romfs"));
        let _ = fs::remove_dir_all(&game);
    }
}
