// SPDX-License-Identifier: GPL-3.0-or-later
//! The save editor inside the Save Editor page (editor_app.rs is the pure part). The editor is a program without a window that talks to
//! the page over its stdin and stdout. One with pages of its own sends the save's data to them (its launcher/backend/wire.py); an older
//! one sends pictures and takes the page's mouse and keyboard (launcher/editor/host, wire.py and stage.py). This module starts and ends it and passes the messages on; it reads only what the launcher
//! must know, whether there are unsaved edits and why it stopped.
//!
//! It opens the active profile's save and writes it itself, so the launcher keeps everything else away from that save meanwhile
//! (guard.rs Need::Editor) and makes a before-edit copy first; the copy goes again when the save was not changed.

use serde_json::{json, Value};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Condvar, LazyLock, Mutex, MutexGuard};
use std::time::Duration;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::AppHandle;

use crate::config::game_dir;
use crate::editor_app;
use crate::guard::{ensure_idle, Need};
use crate::{saveimport, savebackup};

const GAME_RUNS: &str = "The game is running. Close it first, then edit the save.";
/// A picture of the page is a few MB at most; more is no message of the editor.
const MESSAGE_LIMIT: usize = 64 << 20;
/// How long the editor gets to end by itself.
const PATIENCE: Duration = Duration::from_secs(4);

/// The editor that runs, from before it starts until its save is free again.
#[derive(Default)]
struct Running {
    program: Mutex<Option<(Child, Option<ChildStdin>)>>,
    dirty: AtomicBool,
    /// the save is on the screen; before that there is nothing to end in good order
    ready: AtomicBool,
    closing: AtomicBool,
    ended: Mutex<bool>,
    ending: Condvar,
}

static NOW: LazyLock<Mutex<Option<Arc<Running>>>> = LazyLock::new(Default::default);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn now() -> Option<Arc<Running>> {
    lock(&NOW).clone()
}

/// The editor has a save open, or is about to.
pub fn is_open() -> bool {
    now().is_some()
}

/// The open editor holds edits that are not saved.
pub fn is_dirty() -> bool {
    now().is_some_and(|r| r.dirty.load(SeqCst))
}

impl Running {
    fn end(self: &Arc<Self>) {
        let mut slot = lock(&NOW);
        if slot.as_ref().is_some_and(|r| Arc::ptr_eq(r, self)) {
            *slot = None;
        }
        drop(slot);
        *lock(&self.ended) = true;
        self.ending.notify_all();
    }

    /// Whether it ended within `t`.
    fn wait(&self, t: Duration) -> bool {
        let (g, _) = self.ending.wait_timeout_while(lock(&self.ended), t, |e| !*e).unwrap_or_else(|e| e.into_inner());
        *g
    }
}

/// Closes the open editor without saving; returns when its save is free. The page asks the player about unsaved edits first.
pub fn close() {
    let Some(r) = now() else { return };
    r.closing.store(true, SeqCst);
    if let Some((child, stdin)) = lock(&r.program).as_mut() {
        *stdin = None; // the end of its input closes it
        if !r.ready.load(SeqCst) {
            let _ = child.kill();
        }
    }
    if !r.wait(PATIENCE) {
        diagnostic!("save editor: did not close by itself");
        if let Some((child, _)) = lock(&r.program).as_mut() {
            let _ = child.kill();
        }
        r.wait(PATIENCE);
    }
}

type Page = Channel<InvokeResponseBody>;

/// A message to the page in the editor's own format: `J` and a JSON object.
fn tell(page: &Page, message: Value) {
    let mut body = b"J".to_vec();
    body.extend(message.to_string().into_bytes());
    let _ = page.send(InvokeResponseBody::Raw(body));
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

/// Opens the active profile's save. `page` gets the editor's messages, then `{ t: "ended", error }`.
#[tauri::command]
pub async fn editor_open(app: AppHandle, page: Page, language: String) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || open(app, page, &language)).await.map_err(|e| e.to_string())?
}

/// The page's messages for the editor, one JSON object per line. Lost when the editor has closed.
#[tauri::command(async)]
pub fn editor_input(lines: String) {
    let Some(r) = now() else { return };
    if let Some((_, Some(stdin))) = lock(&r.program).as_mut() {
        let _ = stdin.write_all(lines.as_bytes()).and_then(|_| stdin.write_all(b"\n")).and_then(|_| stdin.flush());
    };
}

#[tauri::command]
pub async fn editor_close() -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(close).await.map_err(|e| e.to_string())
}

fn open(app: AppHandle, page: Page, language: &str) -> Result<(), String> {
    close(); // of a page that was loaded again
    ensure_idle(&app, &[Need::Game(GAME_RUNS), Need::Update])?;
    let r = Arc::new(Running::default());
    {
        let mut slot = lock(&NOW);
        if slot.is_some() {
            return Err("The save editor is already open.".into());
        }
        *slot = Some(r.clone());
    }
    let started = start(&app, &r, page, language);
    if started.is_err() {
        r.end();
    }
    started
}

fn start(app: &AppHandle, r: &Arc<Running>, page: Page, language: &str) -> Result<(), String> {
    // from here on Play, a profile change and a restore are refused; what began just before is seen now
    ensure_idle(app, &[Need::Game(GAME_RUNS), Need::Update])?;
    let dir = game_dir(app);
    let save = save_folder(app)?;
    let romfs = editor_app::romfs(&dir)?;
    let package = editor_app::package(&crate::paths::package_dir(), &dir)
        .ok_or("This package has no save editor (tools/pokohex). Extract the release zip again so tools/ is complete.")?;
    let root = crate::paths::local_data_dir().ok_or("The launcher's data folder is not known.")?.join("save-editor");
    let program = editor_app::program(&root, &package, || tell(&page, json!({ "t": "unpack" })))?;
    if r.closing.load(SeqCst) {
        return Err("The save editor is closed.".into()); // the page was left meanwhile
    }
    if let Some(module) = editor_app::serve_pages(&package, &program) {
        tell(&page, json!({ "t": "pages", "module": module }));
    }
    let copy = savebackup::safety_copy(&dir, savebackup::KIND_EDIT)?;
    let drop_copy = |copy: &Option<savebackup::Entry>| {
        if let Some(c) = copy {
            savebackup::after_edit(&dir, c);
        }
    };
    let (mut child, mut out) = match spawn(&program, &save, &root.join("state"), &romfs, editor_app::language(language)) {
        Ok(x) => x,
        Err(e) => {
            drop_copy(&copy);
            return Err(format!("Could not start the save editor: {e}"));
        }
    };
    let stdin = child.stdin.take();
    *lock(&r.program) = Some((child, stdin));
    if r.closing.load(SeqCst) {
        if let Some((child, _)) = lock(&r.program).as_mut() {
            let _ = child.kill();
        }
    }
    let r = r.clone();
    std::thread::spawn(move || {
        let failure = pass_on(&mut out, &page, &r.dirty, &r.ready);
        // its output has ended, so it is ending: not waited for under the lock `close` needs to stop it
        let status = loop {
            if let Some((child, _)) = lock(&r.program).as_mut() {
                if let Ok(Some(s)) = child.try_wait() {
                    break Some(s);
                }
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        if let Some(c) = &copy {
            savebackup::after_edit(&dir, c);
        }
        let error = failure.or_else(|| {
            let bad = status.filter(|s| !s.success() && !r.closing.load(SeqCst))?;
            diagnostic!("save editor: ended with {bad}");
            Some(bad.to_string())
        });
        r.end();
        tell(&page, json!({ "t": "ended", "error": error }));
    });
    Ok(())
}

fn spawn(program: &Path, save: &Path, state: &Path, romfs: &Path, language: &str) -> std::io::Result<(Child, std::process::ChildStdout)> {
    std::fs::create_dir_all(state)?;
    let log = std::fs::File::create(state.join("editor.log"))?;
    // host::command: from the AppImage the editor must not inherit the launcher's libraries
    let mut cmd = crate::host::command(program);
    cmd.arg("--save").arg(save).arg("--state").arg(state).arg("--romfs").arg(romfs).args(["--language", language]);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(log);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    let mut child = cmd.spawn()?;
    let out = child.stdout.take().ok_or_else(|| std::io::Error::other("no output"))?;
    Ok((child, out))
}

/// Every message of the editor to the page, until its output ends. Returns why it failed when it said so.
fn pass_on(out: &mut impl Read, page: &Page, dirty: &AtomicBool, ready: &AtomicBool) -> Option<String> {
    let mut failure = None;
    while let Some(message) = next_message(out) {
        if message[0] == b'J' {
            let m: Value = serde_json::from_slice(&message[1..]).unwrap_or_default();
            match m["t"].as_str() {
                Some("edited") => dirty.store(m["edited"] == true, SeqCst),
                Some("ready") => ready.store(true, SeqCst),
                Some("failed") => {
                    failure = Some(m["text"].as_str().unwrap_or_default().to_string());
                    continue;
                }
                _ => {}
            }
        }
        let _ = page.send(InvokeResponseBody::Raw(message));
    }
    dirty.store(false, SeqCst);
    failure
}

/// The next message without its length; None at the end, or when it is none.
fn next_message(out: &mut impl Read) -> Option<Vec<u8>> {
    let mut n = [0; 4];
    out.read_exact(&mut n).ok()?;
    let n = u32::from_le_bytes(n) as usize;
    if n == 0 || n > MESSAGE_LIMIT {
        return None;
    }
    let mut message = vec![0; n];
    out.read_exact(&mut message).ok()?;
    Some(message)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(body: &[u8]) -> Vec<u8> {
        [&(body.len() as u32).to_le_bytes(), body].concat()
    }

    #[test]
    fn messages_reach_the_page_and_tell_of_unsaved_edits() {
        let got = Arc::new(Mutex::new(Vec::new()));
        let to = got.clone();
        let page: Page = Channel::new(move |body| {
            if let InvokeResponseBody::Raw(b) = body {
                to.lock().unwrap().push(b);
            }
            Ok(())
        });
        let picture = b"F\0\0\x01\xffpng".as_slice();
        let edited = br#"J{"t":"edited","edited":true}"#.as_slice();
        let dirty = AtomicBool::new(false);
        let stream = [message(picture), message(edited)].concat();
        // the end of the stream is the end of the edits; before it they count
        struct Ends<'a>(&'a [u8], &'a AtomicBool, bool);
        impl Read for Ends<'_> {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                if self.0.is_empty() {
                    self.2 = self.1.load(SeqCst);
                }
                self.0.read(buf)
            }
        }
        let mut s = Ends(&stream, &dirty, false);
        assert_eq!(pass_on(&mut s, &page, &dirty, &AtomicBool::default()), None);
        assert!(s.2 && !dirty.load(SeqCst));
        assert_eq!(*got.lock().unwrap(), [picture.to_vec(), edited.to_vec()]);

        let failed = message(br#"J{"t":"failed","text":"no save"}"#);
        assert_eq!(pass_on(&mut failed.as_slice(), &page, &dirty, &AtomicBool::default()).as_deref(), Some("no save"));
        assert_eq!(got.lock().unwrap().len(), 2, "the failure goes out once, when it has ended");
    }

    #[test]
    fn what_is_no_message_ends_the_reading() {
        assert_eq!(next_message(&mut u32::MAX.to_le_bytes().as_slice()), None);
        assert_eq!(next_message(&mut [0u8; 4].as_slice()), None);
        assert_eq!(next_message(&mut [9, 0, 0, 0, b'J'].as_slice()), None);
    }
}
