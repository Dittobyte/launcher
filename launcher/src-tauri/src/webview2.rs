// SPDX-License-Identifier: GPL-3.0-or-later
//! Windows: the launcher opens even when Windows' WebView2 does not work.
//!
//! WebView2 draws the launcher's pages and is part of Windows, so a missing or damaged one used to close the window at once. Windows'
//! own is always tried first. When the window cannot be made with it, the launcher starts again in a mode without a window (`ARG`),
//! says so in a plain Windows message and offers to download a copy from Microsoft for itself only (webview2_pin.rs). It is unpacked to
//! `webview2/<version>` in the launcher's local folder and used until Windows has another version; then Windows' own is tried again,
//! and once that works the copy is deleted.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use windows::core::{GUID, HSTRING};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
use windows::Win32::UI::Shell::{IProgressDialog, PROGDLG_AUTOTIME};
use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, IDYES, MB_ICONERROR, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MB_YESNO, MESSAGEBOX_STYLE};

use crate::webview2_pin::{self as pin, Note, Pin};
use crate::webview2_texts::{texts, Texts};
use crate::{download, host, launcher_log, paths, preflight, single_instance};

/// The start that repairs instead of opening the window. Internal, as `--updated` is.
pub const ARG: &str = "--webview2-recovery";
const FOLDER_VAR: &str = "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER";
const PAGE: &str = "https://developer.microsoft.com/microsoft-edge/webview2/";
/// CLSID_ProgressDialog (shlguid.h)
const PROGRESS_DIALOG: GUID = GUID::from_u128(0xf8383852_fcd3_11d1_a6b9_006097df5bd4);
const TITLE: &str = "Dittobyte Launcher";

static OWN: AtomicBool = AtomicBool::new(false);

fn root() -> Option<PathBuf> {
    paths::local_data_dir().map(|d| d.join("webview2"))
}

/// The version WebView2 itself reports: Windows' own, as long as the own copy is not chosen yet. "" when there is none.
fn windows_version() -> String {
    tauri::webview_version().unwrap_or_default()
}

/// Before the window: the own copy, when Windows' WebView2 failed earlier and has not changed since.
pub fn choose() {
    let Some(dir) = root().and_then(|r| pin::chosen(&r, windows_version)) else { return };
    diagnostic!("WebView2: the launcher's own copy, {}", dir.display());
    let _ = host::CHILD_ENV.set((FOLDER_VAR, std::env::var_os(FOLDER_VAR)));
    std::env::set_var(FOLDER_VAR, &dir);
    OWN.store(true, SeqCst);
}

/// The window is there. With Windows' own WebView2, an own copy from earlier is not needed any more.
pub fn works() {
    if !OWN.load(SeqCst) {
        if let Some(root) = root().filter(|r| r.is_dir()) {
            std::thread::spawn(move || match std::fs::remove_dir_all(&root) {
                Ok(()) => diagnostic!("WebView2: Windows' own works, the launcher's copy is deleted"),
                Err(e) => diagnostic!("WebView2: cannot delete {}: {e}", root.display()),
            });
        }
    }
}

/// The window could not be made: starts the launcher again, with an own copy that is already there or to get one, and ends this process.
pub fn window_failed(error: &str) -> ! {
    diagnostic!("The window could not be made: {error}");
    let own = OWN.load(SeqCst);
    diagnostic!("WebView2: {} is in use. {}", if own { "the launcher's own copy" } else { "Windows' own" }, facts());
    if own {
        // it does not work either: the next start tries Windows' again, and a new copy can be downloaded
        if let Some(root) = root() {
            pin::discard(&root);
        }
        offer_page(texts(), texts().own_failed, error);
        std::process::exit(1);
    }
    let ready = root().is_some_and(|root| {
        let Some(own) = pin::own_copy(&root).and_then(|d| d.file_name().map(|n| n.to_string_lossy().into_owned())) else { return false };
        pin::write_note(&root, &Note { windows: windows_version(), own }).is_ok()
    });
    restart(!ready)
}

/// Starts this launcher again with the arguments it was given.
fn restart(repair: bool) -> ! {
    single_instance::release();
    let mut cmd = host::command(std::env::current_exe().unwrap_or_default());
    cmd.args(std::env::args_os().skip(1).filter(|a| a != ARG));
    if repair {
        cmd.arg(ARG);
    }
    if let Err(e) = cmd.spawn() {
        diagnostic!("The launcher could not start again: {e}");
        offer_page(texts(), texts().failed, &e.to_string());
    }
    std::process::exit(0)
}

/// What tells a missing WebView2 from a damaged or redirected one, for the log.
fn facts() -> String {
    let version = windows_version();
    let mut out = vec![format!("Reported version: {}", if version.is_empty() { "none" } else { &version })];
    for var in ["ProgramFiles(x86)", "ProgramFiles", "LOCALAPPDATA"] {
        if let Some(base) = std::env::var_os(var) {
            let apps = Path::new(&base).join("Microsoft").join("EdgeWebView").join("Application");
            for e in std::fs::read_dir(&apps).into_iter().flatten().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(|c: char| c.is_ascii_digit())) {
                out.push(format!("{}: {}", e.path().display(), if e.path().join(pin::EXE).is_file() { "program found" } else { "program MISSING" }));
            }
        }
    }
    if let Some(v) = std::env::var_os(FOLDER_VAR) {
        out.push(format!("{FOLDER_VAR}={}", v.to_string_lossy()));
    }
    out.extend(policies());
    out.join("; ")
}

/// Policies that point WebView2 at another folder. They win over the launcher's choice.
fn policies() -> Vec<String> {
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    let key = HSTRING::from(r"Software\Policies\Microsoft\Edge\WebView2\BrowserExecutableFolder");
    let exe = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
    let mut out = Vec::new();
    for (hive, hive_name) in [(HKEY_LOCAL_MACHINE, "HKLM"), (HKEY_CURRENT_USER, "HKCU")] {
        for name in ["*", exe.as_str()] {
            let (mut buf, mut len) = ([0u16; 512], 1024u32);
            // SAFETY: the buffer and its size in bytes belong together and outlive the call.
            let got = unsafe { RegGetValueW(hive, &key, &HSTRING::from(name), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr().cast()), Some(&mut len)) };
            if got.is_ok() {
                out.push(format!("policy {hive_name} {name}={}", String::from_utf16_lossy(&buf[..(len as usize / 2).saturating_sub(1)])));
            }
        }
    }
    out
}

fn message(text: &str, style: MESSAGEBOX_STYLE) -> bool {
    // SAFETY: plain call; both strings outlive it.
    unsafe { MessageBoxW(None, &HSTRING::from(text), &HSTRING::from(TITLE), style | MB_SETFOREGROUND) == IDYES }
}

/// Says what went wrong and offers Microsoft's WebView2 page.
fn offer_page(t: &Texts, text: &str, error: &str) {
    let log = launcher_log::path().map(|p| format!("\n{}", p.display())).unwrap_or_default();
    if message(&format!("{text}\n\n{}\n\n{error}{log}", t.open_page), MB_YESNO | MB_ICONERROR) {
        if let Err(e) = crate::play::open_url(PAGE) {
            diagnostic!("{e}");
        }
    }
}

/// A crash of the window start (launcher_log.rs), before the process ends.
pub fn show_crash(why: &str, log: Option<&Path>) {
    let log = log.map(|p| p.display().to_string()).unwrap_or_default();
    message(&format!("{}\n\n{why}\n\n{log}", texts().crashed), MB_OK | MB_ICONERROR);
}

/// The start with `ARG`: asks, downloads, and opens the launcher with its own copy.
pub fn recover(guard: Option<single_instance::PrimaryGuard>) -> ! {
    // a second start finds this one instead of asking the same question again
    if let Some(guard) = guard {
        single_instance::spawn_listener(guard, |_| {});
    }
    let t = texts();
    let pin = newest_pin();
    let mb = |n: u64| n.div_ceil(1 << 20);
    let ask = t.ask.replace("{size}", &mb(pin.size).to_string()).replace("{space}", &format!("{:.1}", pin::space_needed(&pin) as f64 / f64::from(1 << 30)));
    if !message(&ask, MB_YESNO | MB_ICONWARNING) {
        diagnostic!("WebView2: the download was declined");
        std::process::exit(1);
    }
    match install(&pin, t) {
        Ok(true) => {
            diagnostic!("WebView2: own copy {} is ready", pin.version);
            restart(false)
        }
        Ok(false) => diagnostic!("WebView2: the download was cancelled"),
        Err(e) => {
            diagnostic!("WebView2: {e}");
            offer_page(t, t.failed, &e);
        }
    }
    std::process::exit(1)
}

/// The pin on GitHub, else the one built in.
fn newest_pin() -> Pin {
    let get = || -> Option<Pin> {
        let text = download::agent(false).get(pin::URL).timeout(std::time::Duration::from_secs(10)).call().ok()?.into_string().ok()?;
        pin::parse(&text)
    };
    get().unwrap_or_else(|| {
        diagnostic!("WebView2: the list on GitHub cannot be read; using the built-in one");
        pin::built_in()
    })
}

/// The Windows progress window; it closes when this is dropped.
struct Progress(Option<IProgressDialog>);

impl Progress {
    fn open(line: &str) -> Progress {
        // SAFETY: COM calls on the one thread this process has for it.
        let dialog = unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            CoCreateInstance::<_, IProgressDialog>(&PROGRESS_DIALOG, None, CLSCTX_INPROC_SERVER).ok()
        };
        let p = Progress(dialog);
        if let Some(d) = &p.0 {
            unsafe {
                let _ = d.SetTitle(&HSTRING::from(TITLE));
                p.line(line);
                let _ = d.StartProgressDialog(None, None::<&windows::core::IUnknown>, PROGDLG_AUTOTIME, None);
            }
        }
        p
    }

    fn line(&self, text: &str) {
        if let Some(d) = &self.0 {
            let _ = unsafe { d.SetLine(1, &HSTRING::from(text), false, None) };
        }
    }

    fn set(&self, done: u64, total: u64) {
        if let Some(d) = &self.0 {
            let _ = unsafe { d.SetProgress64(done, total) };
        }
    }

    fn cancelled(&self) -> bool {
        self.0.as_ref().is_some_and(|d| unsafe { d.HasUserCancelled() }.as_bool())
    }
}

impl Drop for Progress {
    fn drop(&mut self) {
        if let Some(d) = &self.0 {
            let _ = unsafe { d.StopProgressDialog() };
        }
    }
}

/// Downloads and unpacks the own copy and notes it. Ok(false): cancelled. Whatever is half done is deleted.
fn install(pin: &Pin, t: &Texts) -> Result<bool, String> {
    let root = root().ok_or("The launcher's folder could not be found.")?;
    let _ = std::fs::remove_dir_all(&root); // left by a start that was cut off
    std::fs::create_dir_all(&root).map_err(|e| format!("cannot create {}: {e}", root.display()))?;
    let done = install_in(&root, pin, t);
    if !matches!(done, Ok(true)) {
        let _ = std::fs::remove_dir_all(&root);
    }
    done
}

fn install_in(root: &Path, pin: &Pin, t: &Texts) -> Result<bool, String> {
    if preflight::free_bytes(root).is_some_and(|free| free < pin::space_needed(pin)) {
        return Err(t.no_space.into());
    }
    let progress = Progress::open(t.downloading);
    let cancel = AtomicBool::new(false);
    let file = download::Pinned { file: "webview2.cab", url: &pin.url, size: pin.size, sha256: &pin.sha256 };
    let mut shown = 0;
    let got = download::fetch(&download::agent(false), &file, root, &cancel, &mut |n| {
        if n >= shown + (1 << 20) || n == pin.size {
            shown = n;
            progress.set(n, pin.size);
            cancel.store(progress.cancelled(), SeqCst);
        }
    })?;
    if !got {
        return Ok(false);
    }
    progress.line(t.unpacking);
    let (cab, tmp) = (root.join(file.file), root.join("unpacking"));
    std::fs::create_dir_all(&tmp).map_err(|e| format!("cannot create {}: {e}", tmp.display()))?;
    let mut expand = host::command(system32("expand.exe"));
    // names only: expand.exe cannot open a path with characters outside the PC's code page (a user folder in another script)
    expand.current_dir(root).arg(file.file).arg("-F:*").arg("unpacking");
    if !run(expand, &progress)? {
        return Ok(false);
    }
    // the package holds one folder, named after itself
    let inner = std::fs::read_dir(&tmp).map_err(|e| e.to_string())?.flatten().map(|e| e.path()).find(|d| d.join(pin::EXE).is_file());
    let inner = inner.ok_or("The downloaded WebView2 is not complete.")?;
    // Windows 10: WebView2's sandboxed processes need to read the files (Microsoft's instructions for a copy of one's own)
    let mut grant = host::command(system32("icacls.exe"));
    grant.arg(&inner).args(["/grant", "*S-1-15-2-2:(OI)(CI)(RX)", "/grant", "*S-1-15-2-1:(OI)(CI)(RX)", "/Q"]);
    if let Err(e) = run(grant, &progress) {
        diagnostic!("WebView2: rights not set: {e}");
    }
    std::fs::rename(&inner, root.join(&pin.version)).map_err(|e| format!("cannot move {}: {e}", inner.display()))?;
    let _ = (std::fs::remove_dir_all(&tmp), std::fs::remove_file(&cab));
    pin::write_note(root, &Note { windows: windows_version(), own: pin.version.clone() })?;
    Ok(true)
}

/// By its full path: another `expand` can come first in PATH.
fn system32(exe: &str) -> PathBuf {
    std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| r"C:\Windows".into()).join("System32").join(exe)
}

/// Runs a tool without a console window. Ok(false): cancelled.
fn run(mut cmd: std::process::Command, progress: &Progress) -> Result<bool, String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let name = cmd.get_program().to_string_lossy().into_owned();
    let null = std::process::Stdio::null;
    let mut child = cmd.creation_flags(CREATE_NO_WINDOW).stdin(null()).stdout(null()).stderr(null()).spawn().map_err(|e| format!("{name}: {e}"))?;
    loop {
        if let Some(status) = child.try_wait().map_err(|e| format!("{name}: {e}"))? {
            return if status.success() { Ok(true) } else { Err(format!("{name}: {status}")) };
        }
        if progress.cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(false);
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}
