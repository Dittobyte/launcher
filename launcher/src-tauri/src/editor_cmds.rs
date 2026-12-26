// SPDX-License-Identifier: GPL-3.0-or-later
//! The save editor's commands (editor_app.rs is the pure part). The editor is downloaded the first time it is opened, from its own
//! GitHub releases, and checked against the SHA-256 GitHub lists. After that it keeps itself current: every opening takes a newer
//! release first, and the background check of the games installs one too (`update_background`), never while the editor is open.
//!
//! It opens the active profile's save and writes it itself, so the launcher keeps everything else away from that save meanwhile
//! (guard.rs Need::Editor) and makes a before-edit copy first; the copy goes again when the save was not changed.
//! Events: `pokopia-editor-progress` (gh_product::Progress) while a download runs, `pokopia-editor-state` { state: running | exited, code }.

use serde::Serialize;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use tauri::{AppHandle, Emitter};

use crate::config::game_dir;
use crate::editor_app::{self, Installed, ASSET_SUFFIX, REPO};
use crate::gh_product::{self, Latest, Progress};
use crate::gh_product_job::{Claim, GhProduct};
use crate::guard::{ensure_idle, Need};
use crate::{saveimport, savebackup};

static EDITOR: GhProduct = GhProduct::new("pokopia-editor", "Pokopia Editor", editor_app::RELEASES_URL);
static OPEN: AtomicBool = AtomicBool::new(false);

const BUSY: &str = "The save editor is being downloaded. Let it finish first.";

/// The editor this launcher started is open, or about to open.
pub fn is_open() -> bool {
    OPEN.load(SeqCst)
}

/// Holds `OPEN`; dropped when the editor closes or does not start.
struct Opened;

impl Opened {
    fn claim() -> Option<Opened> {
        (!OPEN.swap(true, SeqCst)).then_some(Opened)
    }
}

impl Drop for Opened {
    fn drop(&mut self) {
        OPEN.store(false, SeqCst);
    }
}

fn version(app: &AppHandle) -> String {
    app.package_info().version.to_string()
}

fn installed() -> Option<Installed> {
    editor_app::installed(&EDITOR.dir().ok()?)
}

fn latest_of(list: &[gh_product::GhRelease]) -> Option<Latest> {
    gh_product::latest(list, ASSET_SUFFIX?, "Pokopia Editor", |_| true)
}

/// `latest` when it is newer than the installed editor.
fn newer(latest: Option<Latest>, have: &Installed) -> Option<Latest> {
    latest.filter(|l| crate::releases::is_newer(&l.tag, &have.tag))
}

#[derive(Serialize)]
pub struct EditorStatus {
    /// this system has a build of the editor
    pub supported: bool,
    /// the installed release's tag
    pub installed: Option<String>,
    pub open: bool,
    pub job: Option<Progress>,
}

/// From this PC only, so the page never waits for GitHub.
#[tauri::command]
pub fn editor_status() -> EditorStatus {
    EditorStatus { supported: ASSET_SUFFIX.is_some(), installed: installed().map(|i| i.tag), open: is_open(), job: EDITOR.job() }
}

fn install(app: &AppHandle, claim: Claim, latest: Latest) -> Result<(), String> {
    let root = EDITOR.dir()?;
    let tag = latest.tag.clone();
    EDITOR.download_now(app, claim, &latest, Box::new(move |package, _| editor_app::install(&root, package, &tag)))
}

/// The newest editor this launcher can get now: the first one is downloaded, an installed one is updated when GitHub has a newer
/// release and stays as it is when that fails. None: the player stopped the download.
fn current(app: &AppHandle) -> Result<Option<Installed>, String> {
    let claim = EDITOR.claim().ok_or(BUSY)?;
    let have = installed();
    if have.is_some() {
        EDITOR.check_background(REPO, &version(app));
    }
    let (list, err) = EDITOR.releases(&version(app), have.is_none());
    let latest = latest_of(&list);
    let wanted = match &have {
        Some(i) => newer(latest, i),
        None => Some(latest.ok_or_else(|| match err {
            Some(_) => "Could not reach GitHub to download the save editor. Check the internet connection, then try again.",
            None => "The save editor has no release for this system right now.",
        })?),
    };
    let Some(wanted) = wanted else { return Ok(have) };
    match install(app, claim, wanted) {
        Ok(()) => Ok(Some(installed().ok_or("The save editor could not be installed: its package is not laid out as expected.")?)),
        Err(_) if EDITOR.cancelled() => Ok(None),
        Err(e) if have.is_some() => {
            diagnostic!("save editor: not updated: {e}");
            Ok(installed())
        }
        Err(e) => Err(e),
    }
}

/// The active profile's save folder.
fn save_folder(app: &AppHandle) -> Result<PathBuf, String> {
    let (sd, key) = saveimport::locate(&game_dir(app));
    let save = sd.join("account").join(key);
    if !saveimport::is_save_folder(&save) {
        return Err("There is no save to edit yet. Play the game once, or import a save in Settings, then try again.".into());
    }
    Ok(save)
}

/// Opens the active profile's save in the newest editor. False: the player stopped the download it needed first.
#[tauri::command]
pub async fn editor_open(app: AppHandle) -> Result<bool, String> {
    tauri::async_runtime::spawn_blocking(move || open(app)).await.map_err(|e| e.to_string())?
}

const GAME_RUNS: &str = "The game is running. Close it first, then edit the save.";

fn open(app: AppHandle) -> Result<bool, String> {
    if ASSET_SUFFIX.is_none() {
        return Err("The save editor has no version for this system.".into());
    }
    ensure_idle(&app, &[Need::Game(GAME_RUNS), Need::Update])?;
    save_folder(&app)?;
    let Some(editor) = current(&app)? else { return Ok(false) };

    // the download can take minutes: from here on Play, a profile change and a restore are refused, and what started meanwhile is seen
    let opened = Opened::claim().ok_or("The save editor is already open.")?;
    ensure_idle(&app, &[Need::Game(GAME_RUNS), Need::Update])?;
    let save = save_folder(&app)?;
    let dir = game_dir(&app);
    let copy = savebackup::safety_copy(&dir, savebackup::KIND_EDIT)?;

    // host::command: from the AppImage the editor must not inherit the launcher's libraries
    let mut cmd = crate::host::command(&editor.program);
    cmd.arg(&save).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            if let Some(c) = &copy {
                savebackup::after_edit(&dir, c);
            }
            return Err(format!("Could not start the save editor: {e}"));
        }
    };
    emit_state(&app, "running", None);
    std::thread::spawn(move || {
        let code = child.wait().ok().and_then(|s| s.code());
        if let Some(c) = &copy {
            savebackup::after_edit(&dir, c);
        }
        drop(opened);
        emit_state(&app, "exited", code);
    });
    Ok(true)
}

#[derive(Serialize, Clone)]
struct StateEvent {
    state: &'static str,
    code: Option<i32>,
}

fn emit_state(app: &AppHandle, state: &'static str, code: Option<i32>) {
    let _ = app.emit("pokopia-editor-state", StateEvent { state, code });
}

/// Stops the download.
#[tauri::command]
pub fn editor_cancel() {
    EDITOR.cancel();
}

/// An installed editor is updated by itself, on a thread of its own: the check of the games that calls this does not wait for it. One
/// that was never opened is not downloaded.
pub fn update_background(app: &AppHandle) {
    let Some(have) = installed().filter(|_| !is_open() && !EDITOR.running()) else { return };
    let app = app.clone();
    std::thread::spawn(move || {
        let Some(claim) = EDITOR.claim() else { return };
        EDITOR.check_background(REPO, &version(&app));
        let (list, _) = EDITOR.releases(&version(&app), false);
        let Some(latest) = newer(latest_of(&list), &have) else { return };
        if is_open() {
            return;
        }
        if let Err(e) = install(&app, claim, latest) {
            diagnostic!("save editor: not updated: {e}");
        }
    });
}
