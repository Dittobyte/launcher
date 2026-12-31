// SPDX-License-Identifier: GPL-3.0-or-later
//! Ceus is a headless host during setup and the game itself on Play. Versions are separate
//! from CEUS_DATA so a failed update never overwrites a save, build, or working executable.
use crate::gh_product::{self, GhRelease, Latest, Progress, ReleaseRow};
use crate::gh_product_job::{Claim, GhProduct};
use crate::states::States;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

pub(crate) const SUPPORTED: bool = cfg!(all(
    target_arch = "x86_64",
    any(windows, target_os = "linux")
));
pub(crate) const SUFFIX: &str = if cfg!(windows) {
    "-win64.zip"
} else {
    "-linux-x86_64.tar.gz"
};
const EXE: &str = if cfg!(windows) {
    "Ceus.exe"
} else {
    "Ceus.AppImage"
};
static CEUS: GhProduct = GhProduct::new(
    "ceus",
    "Ceus",
    "https://api.github.com/repos/Dittobyte/Ceus/releases?per_page=100",
)
.with_page_until(is_ceus_release);
static GAME: AtomicBool = AtomicBool::new(false);
static PREPARE: Mutex<Option<Progress>> = Mutex::new(None);
static HOST: Mutex<Option<Result<Host, String>>> = Mutex::new(None);

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

pub fn game_running() -> bool {
    GAME.load(SeqCst)
}
pub fn preparing() -> bool {
    lock(&PREPARE).is_some()
}
pub fn downloading() -> bool {
    CEUS.running() && !game_running() && !preparing()
}
pub fn busy_reason() -> Option<&'static str> {
    CEUS.running()
        .then_some("Ceus is busy. Close the game or wait for its task to finish.")
}

pub(crate) fn claim(app: &AppHandle) -> Result<Claim, String> {
    if !SUPPORTED {
        return Err("Ceus requires Windows or Linux on x64.".into());
    }
    let updates = app.updates();
    let _swap = updates.hold_swap();
    if updates.busy() {
        return Err("The launcher is updating. Let it finish first.".into());
    }
    CEUS.claim().ok_or_else(|| "Ceus is busy.".into())
}

pub fn check_background(app: &AppHandle) -> bool {
    SUPPORTED && CEUS.check_background("Dittobyte/Ceus", &app.package_info().version.to_string())
}

#[derive(Serialize, Deserialize)]
struct Installed {
    tag: String,
}

fn valid_tag(tag: &str) -> bool {
    let v = tag.strip_prefix('v').unwrap_or(tag);
    v.split('.').count() == 3
        && v.split('.')
            .all(|p| !p.is_empty() && p.bytes().all(|c| c.is_ascii_digit()))
        && crate::releases::is_newer(tag, "0.27.3")
}

fn is_ceus_release(r: &GhRelease) -> bool {
    !r.draft && !r.prerelease && valid_tag(&r.tag_name)
}

fn latest(list: &[GhRelease]) -> Option<Latest> {
    let mut candidates = list.to_vec();
    for release in &mut candidates {
        let name = format!(
            "Ceus-{}{}",
            release.tag_name.trim_start_matches('v'),
            SUFFIX
        );
        release.assets.retain(|asset| asset.name == name);
    }
    gh_product::latest(&candidates, SUFFIX, "Ceus", valid_tag)
}

// The supported host protocol starts after 0.27.3. Stable discovery still
// requires a numeric tag. A prerelease may be installed by the registry only.
fn valid_package_tag(tag: &str) -> bool {
    valid_tag(tag) || (tag.contains('-') && gh_product::safe_tag(tag) == tag
        && crate::releases::is_newer(tag, "0.27.3"))
}

fn package(root: &Path, tag: &str) -> PathBuf {
    root.join("versions").join(tag)
}

fn installed(root: &Path) -> Option<Installed> {
    let i: Installed = serde_json::from_slice(&fs::read(root.join("current.json")).ok()?).ok()?;
    (valid_package_tag(&i.tag) && package(root, &i.tag).join(EXE).is_file()).then_some(i)
}

fn activate(
    root: &Path,
    top: &Path,
    tag: String,
    verify: impl FnOnce(&Path) -> Result<(), String>,
) -> Result<(), String> {
    let exe = top.join(EXE);
    if !valid_package_tag(&tag) || !exe.is_file() || exe.is_symlink() {
        return Err("Invalid Ceus release package.".into());
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).map_err(|e| e.to_string())?;
    }
    let old = installed(root);
    if old
        .as_ref()
        .is_some_and(|i| !crate::releases::is_newer(&tag, &i.tag))
    {
        return Err("Ceus is already up to date.".into());
    }
    // Probe the staged host before touching the active version. A missing library,
    // an unusable AppImage or an unsupported protocol leaves the old install usable.
    verify(top)?;
    let dest = package(root, &tag);
    fs::create_dir_all(root.join("versions")).map_err(|e| e.to_string())?;
    if dest.exists() {
        fs::remove_dir_all(&dest).map_err(|e| e.to_string())?;
    }
    fs::rename(top, &dest).map_err(|e| e.to_string())?;
    crate::settings::write_atomic(
        &root.join("current.json"),
        &serde_json::to_string(&Installed { tag }).map_err(|e| e.to_string())?,
    )?;
    *lock(&HOST) = None;
    if let Some(i) = old {
        let _ = fs::remove_dir_all(package(root, &i.tag));
    }
    Ok(())
}

fn place(root: PathBuf, tag: String) -> crate::gh_product_job::Place {
    Box::new(move |top, cancel| {
        if cancel.load(SeqCst) {
            return Err(crate::update::CANCELLED.into());
        }
        activate(&root, top, tag, |dir| {
            query::<Host>(command_in(&root, dir)?, "--status")?;
            if cancel.load(SeqCst) {
                return Err(crate::update::CANCELLED.into());
            }
            Ok(())
        })
    })
}

pub(crate) fn matches_experiment(root: &Path, tag: &str) -> bool {
    installed(root).is_some_and(|i| i.tag == tag)
}

pub(crate) fn install_experiment(app: &AppHandle, root: &Path, release: Latest) -> Result<(), String> {
    let _claim = claim(app)?;
    let tag = release.tag.clone();
    if !valid_package_tag(&tag) || release.asset != format!("Ceus-{}{}", tag.trim_start_matches('v'), SUFFIX) {
        return Err("Incompatible Ceus experiment.".into());
    }
    CEUS.run(app, root, &release, place(root.to_owned(), tag))
}

#[tauri::command]
pub async fn ceus_download(app: AppHandle) -> Result<(), String> {
    crate::gh_product_job::require_stable("ceus")?;
    let claim = claim(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        let (list, err) = CEUS.releases(&app.package_info().version.to_string(), true);
        if err.is_some() {
            return Err("Could not check Ceus releases. Try again later.".into());
        }
        let release = latest(&list).ok_or("No compatible Ceus release is available yet.")?;
        let root = CEUS.dir()?;
        let tag = release.tag.clone();
        CEUS.download(
            app,
            claim,
            release,
            place(root, tag),
        )
    })
    .await
    .map_err(|e| e.to_string())?
}

pub(crate) fn command(root: &Path) -> Result<Command, String> {
    let i = installed(root).ok_or("Download Ceus first.")?;
    let dir = package(root, &i.tag);
    command_in(root, &dir)
}

fn command_in(root: &Path, dir: &Path) -> Result<Command, String> {
    let mut cmd = crate::host::command(dir.join(EXE));
    if let Some(launcher) = crate::paths::launcher_path().filter(|p| p.is_absolute() && p.is_file())
    {
        cmd.env("CEUS_LAUNCHER", &launcher);
        // Directly opening Ceus should lead back here, even after moving Dittobyte.
        let marker = dir.join("Dittobyte.path");
        if let Some(path) = launcher.to_str() {
            if fs::read_to_string(&marker).ok().as_deref() != Some(path) {
                crate::settings::write_atomic(&marker, path)?;
            }
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let data = root.join("data");
    fs::create_dir_all(&data).map_err(|e| e.to_string())?;
    cmd.current_dir(dir)
        .env("CEUS_DATA", data)
        .env("DITTOBYTE_LAUNCHER", "1")
        .env_remove("NXRT_FS_SAVE_DIR")
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    Ok(cmd)
}

#[derive(Clone, Default, Deserialize)]
struct Host {
    ready: bool,
    rebuild: bool,
    #[serde(skip)]
    party: Vec<serde_json::Value>,
}

fn probe(root: &Path) -> Result<Host, String> {
    let mut status: Host = query(command(root)?, "--status")?;
    if status.ready {
        if let Ok(party) = query::<serde_json::Value>(command(root)?, "--party") {
            status.party = party["party"].as_array().cloned().unwrap_or_default();
        }
    }
    Ok(status)
}

fn query<T: serde::de::DeserializeOwned>(mut cmd: Command, arg: &str) -> Result<T, String> {
    let mut child =
        crate::proc_tree::spawn(cmd.arg(arg).stdout(Stdio::piped())).map_err(|e| e.to_string())?;
    let stdout = child.stdout.take().ok_or("No Ceus output.")?;
    let reader = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.take(65536).read_to_string(&mut text);
        text
    });
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
            if !status.success() {
                return Err(format!("Ceus status failed ({status})."));
            }
            let text = reader.join().unwrap_or_default();
            return text
                .lines()
                .rev()
                .find_map(|l| serde_json::from_str(l).ok())
                .ok_or_else(|| "Ceus returned an invalid status.".into());
        }
        if start.elapsed() > Duration::from_secs(30) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Ceus did not answer in time.".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

// A newly selected source takes priority over the previous import until setup succeeds.
fn pending_dump(root: &Path) -> bool {
    root.join("pending-dump.txt").is_file()
}

fn dump(root: &Path) -> String {
    if let Ok(path) = fs::read_to_string(root.join("pending-dump.txt")) {
        return path;
    }
    fs::read_to_string(root.join("dump.txt")).unwrap_or_default()
}

#[derive(Serialize)]
pub struct CeusStatus {
    party: Vec<serde_json::Value>,
    supported: bool,
    releases: Vec<ReleaseRow>,
    latest: Option<Latest>,
    release_error: Option<String>,
    installed: Option<Installed>,
    update: bool,
    ready: bool,
    rebuild: bool,
    dump: String,
    pending: bool,
    job: Option<Progress>,
    prepare: Option<Progress>,
    running: bool,
    error: Option<String>,
}

#[tauri::command]
pub async fn ceus_status(
    app: AppHandle,
    refresh: Option<bool>,
    check: Option<bool>,
) -> Result<CeusStatus, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let root = CEUS.dir()?;
        let (mut list, release_error) = if SUPPORTED {
            CEUS.releases(
                &app.package_info().version.to_string(),
                refresh.unwrap_or(false),
            )
        } else {
            (vec![], None)
        };
        let latest = if let Some(pin) = crate::experiments::active("ceus") {
            list.retain(|r| r.prerelease && r.tag_name == pin.tag);
            None
        } else {
            list.retain(|r| valid_tag(&r.tag_name));
            latest(&list)
        };
        let installed = installed(&root);
        let update = latest
            .as_ref()
            .zip(installed.as_ref())
            .is_some_and(|(l, i)| crate::releases::is_newer(&l.tag, &i.tag));
        if installed.is_some() && (check.unwrap_or(false) || lock(&HOST).is_none()) {
            if let Ok(_claim) = claim(&app) {
                *lock(&HOST) = Some(probe(&root));
            }
        }
        let status = lock(&HOST).clone().unwrap_or_else(|| Ok(Host::default()));
        let error = status.as_ref().err().cloned();
        let host = status.unwrap_or_default();
        Ok(CeusStatus {
            party: host.party,
            supported: SUPPORTED,
            releases: gh_product::rows(&list, "Ceus"),
            latest,
            release_error,
            installed,
            update,
            ready: host.ready && !pending_dump(&root),
            rebuild: host.rebuild && !pending_dump(&root),
            dump: dump(&root),
            pending: pending_dump(&root),
            job: CEUS.job(),
            prepare: lock(&PREPARE).clone(),
            running: game_running(),
            error,
        })
    })
    .await
    .map_err(|e| e.to_string())?
}

#[tauri::command]
pub fn ceus_set_dump(app: AppHandle, path: String) -> Result<(), String> {
    let _claim = claim(&app)?;
    let root = CEUS.dir()?;
    if path.is_empty() {
        if pending_dump(&root) {
            fs::remove_file(root.join("pending-dump.txt")).map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    if !(Path::new(&path).is_absolute() && Path::new(&path).is_dir()) {
        return Err("Choose a folder containing your game files.".into());
    }
    fs::create_dir_all(&root).map_err(|e| e.to_string())?;
    crate::settings::write_atomic(&root.join("pending-dump.txt"), &path)
}

#[tauri::command]
pub fn ceus_open_dir() -> Result<(), String> {
    let path = CEUS.dir()?.join("data");
    fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    crate::play::open_with_shell(&path)
}

#[tauri::command]
pub fn ceus_cancel() {
    CEUS.cancel();
}
pub(crate) fn data_dir() -> Result<PathBuf, String> {
    Ok(CEUS.dir()?.join("data"))
}
pub(crate) fn install_dir() -> Result<PathBuf, String> {
    let root = CEUS.dir()?;
    Ok(package(
        &root,
        &installed(&root).ok_or("Download Ceus first.")?.tag,
    ))
}
pub(crate) fn install_dir_opt() -> Option<PathBuf> {
    let root = CEUS.dir().ok()?;
    Some(package(&root, &installed(&root)?.tag))
}
pub(crate) fn is_installed() -> bool {
    install_dir_opt().is_some()
}
pub(crate) fn has_modloader() -> bool {
    let in_pkg = install_dir_opt().is_some_and(|d| d.join("modloader").is_dir());
    let in_data = data_dir().is_ok_and(|d| d.join("modloader").is_dir());
    in_pkg || in_data
}
pub(crate) fn forget_status() {
    *lock(&HOST) = None;
}

fn report(app: &AppHandle, p: Progress) {
    *lock(&PREPARE) = (p.state == "running").then(|| p.clone());
    let _ = app.emit("ceus-prepare", p);
}

fn progress(line: &str) -> Option<Progress> {
    let (n, text) = line.strip_prefix("progress ")?.split_once(' ')?;
    let f = n.parse::<f64>().ok()?;
    if !f.is_finite() {
        return None;
    }
    Some(Progress {
        state: "running".into(),
        pct: Some((f * 100.).clamp(0., 100.)),
        message: Some(text.into()),
        ..Default::default()
    })
}

// Bound both the queue and each record, including output without newlines.
fn setup_output(
    stream: impl Read + Send + 'static,
    stderr: bool,
    tx: std::sync::mpsc::SyncSender<(bool, String)>,
) {
    std::thread::spawn(move || {
        use std::io::{BufRead, BufReader};
        let mut stream = BufReader::new(stream);
        loop {
            let mut bytes = Vec::new();
            match (&mut stream).take(16384).read_until(b'\n', &mut bytes) {
                Ok(0) | Err(_) => break,
                Ok(_) => {
                    let line = String::from_utf8_lossy(&bytes)
                        .trim_end_matches(['\r', '\n'])
                        .to_string();
                    if tx.send((stderr, line)).is_err() {
                        break;
                    }
                }
            }
        }
    });
}

fn prepare(app: &AppHandle, root: &Path, mut cmd: Command) -> Result<(), String> {
    use crate::ceus_about::SetupLog;
    let mut log = SetupLog::start(&root.join("data"));
    SetupLog::write(&mut log, "Ceus setup started.");
    let mut child = crate::proc_tree::spawn(cmd.stdout(Stdio::piped()).stderr(Stdio::piped()))
        .map_err(|e| {
            SetupLog::write(&mut log, &format!("Could not start Ceus: {e}"));
            e.to_string()
        })?;
    let (tx, rx) = std::sync::mpsc::sync_channel(64);
    setup_output(
        child.stdout.take().ok_or("No Ceus setup output.")?,
        false,
        tx.clone(),
    );
    setup_output(
        child.stderr.take().ok_or("No Ceus error output.")?,
        true,
        tx,
    );
    let mut diagnostic = None;
    let mut reason = None;
    let mut cancelled = false;
    loop {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok((stderr, line)) => {
                if stderr {
                    SetupLog::write(&mut log, &format!("[stderr] {line}"));
                    if !line.trim().is_empty() {
                        diagnostic = Some(line);
                    }
                } else {
                    SetupLog::write(&mut log, &line);
                    if let Some(p) = progress(&line) {
                        report(app, p);
                    } else if !line.trim().is_empty() {
                        reason = Some(line);
                    }
                }
            }
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            _ => {}
        }
        if CEUS.cancelled() && !cancelled {
            cancelled = true;
            if let Ok(mut c) = command(root) {
                let _ = c.arg("--cancel-prepare").stdout(Stdio::null()).status();
            }
        }
    }
    let status = child.wait().map_err(|e| e.to_string())?;
    SetupLog::write(&mut log, &format!("Ceus setup ended ({status})."));
    if status.success() {
        Ok(())
    } else {
        Err(reason
            .or(diagnostic)
            .unwrap_or_else(|| format!("Ceus setup failed ({status}).")))
    }
}

#[tauri::command]
pub fn ceus_prepare(app: AppHandle, rebuild: Option<bool>) -> Result<(), String> {
    let claim = claim(&app)?;
    let root = CEUS.dir()?;
    let mut cmd = command(&root)?;
    cmd.arg("--prepare");
    let folder = dump(&root);
    if rebuild.unwrap_or(false) {
        cmd.arg("--rebuild");
    } else if !folder.is_empty()
        && (pending_dump(&root)
            || !lock(&HOST)
                .as_ref()
                .is_some_and(|h| h.as_ref().is_ok_and(|s| s.rebuild)))
    {
        cmd.arg(format!("--game={folder}"));
    }
    report(
        &app,
        Progress {
            state: "running".into(),
            ..Default::default()
        },
    );
    std::thread::spawn(move || {
        let start = Instant::now();
        let result = prepare(&app, &root, cmd).and_then(|()| {
            if !rebuild.unwrap_or(false) && pending_dump(&root) {
                crate::settings::write_atomic(&root.join("dump.txt"), &folder)?;
                fs::remove_file(root.join("pending-dump.txt")).map_err(|e| e.to_string())?;
            }
            Ok(())
        });
        let p = match result {
            Ok(()) => Progress::end("done", None),
            Err(_) if CEUS.cancelled() => Progress::end("cancelled", None),
            Err(e) => Progress::end("error", Some(e)),
        };
        forget_status();
        *lock(&PREPARE) = None;
        drop(claim);
        let _ = app.emit("ceus-prepare", p.clone());
        crate::components::on_game_idle(&app, "ceus");
        crate::notify::task_ended(
            &app,
            "Ceus",
            if p.state == "done" {
                "Set up finished."
            } else {
                "Set up stopped."
            },
            "",
            start.elapsed(),
            p.state == "error",
            p.state == "cancelled",
        );
    });
    Ok(())
}

#[tauri::command]
pub fn ceus_play(app: AppHandle) -> Result<(), String> {
    let claim = claim(&app)?;
    let root = CEUS.dir()?;
    let config = crate::config::load_config(&app);
    let mut cmd = command(&root)?;
    crate::ceus_settings::prepare_play(&root.join("data"))?;
    // Older builds accept overrides that bypass the 30 FPS setting.
    cmd.env_remove("CEUS_SETTINGS")
        .env("CEUS_FPS", "30")
        .env("CEUS_PRESENT_INTERVAL", "2");
    if !config.discord_presence {
        cmd.env("CEUS_DISCORD", "0");
    }
    let mut child = cmd
        .arg("--play")
        .stdout(Stdio::null())
        .spawn()
        .map_err(|e| format!("Could not start Ceus: {e}"))?;
    GAME.store(true, SeqCst);
    let _ = app.emit(
        "ceus-game",
        serde_json::json!({"state":"running","code":null}),
    );
    let minimize = config.minimize_on_play;
    crate::window::minimize_for_play(&app, minimize);
    std::thread::spawn(move || {
        let code = child.wait().ok().and_then(|s| s.code());
        GAME.store(false, SeqCst);
        forget_status();
        drop(claim);
        crate::window::restore_after_play(&app, minimize);
        let _ = app.emit(
            "ceus-game",
            serde_json::json!({"state":"exited","code":code}),
        );
        crate::update_schedule::on_game_closed(&app);
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_verified_ceus_packages_are_candidates() {
        let release = |tag: &str, name: String, draft: bool, digest: &str| {
            json!({
                "tag_name":tag,"prerelease":draft, "assets":[{"name":name,"browser_download_url":"https://example.com/asset","digest":digest}]
            })
        };
        let digest = format!("sha256:{}", "ab".repeat(32));
        let body = json!([
            release("v1.0.3", format!("Ceus-1.0.3{SUFFIX}"), true, &digest),
            release("v1.0.2", format!("Ceus-1.0.2{SUFFIX}"), false, ""),
            release("v1.0.1", format!("Other-1.0.1{SUFFIX}"), false, &digest),
            release("v1.0.0", format!("Ceus-1.0.0{SUFFIX}"), false, &digest),
            release("v0.27.3", format!("Ceus-0.27.3{SUFFIX}"), false, &digest)
        ]);
        let list = gh_product::parse_releases(body.to_string().as_bytes()).unwrap();
        assert_eq!(latest(&list).unwrap().tag, "v1.0.0");
        assert!(latest(&list[4..]).is_none());
        assert!(!valid_tag("../v2.0.0"));
        assert!(valid_package_tag("v0.28.0-alpha.1"));
        assert!(!valid_tag("v0.28.0-alpha.1"));
        assert!(!valid_package_tag("v0.27.3-alpha.1"));
        assert!(!valid_package_tag("v0.29.0-alpha/other"));
        for ml in ["modloader-v0.1.0", "modloader-v0.29.0", "modloader-v1.0.0"] {
            assert!(!valid_tag(ml) && !valid_package_tag(ml), "{ml}");
        }
        let ml_list = gh_product::parse_releases(json!([
            release("modloader-v1.0.0", format!("ceus-modloader-1.0.0{SUFFIX}"), false, &digest),
            release("modloader-v0.99.0", format!("Ceus-0.99.0{SUFFIX}"), false, &digest),
            release("v0.29.0", format!("Ceus-0.29.0{SUFFIX}"), false, &digest),
        ]).to_string().as_bytes()).unwrap();
        assert_eq!(latest(&ml_list).unwrap().tag, "v0.29.0");
        assert!(latest(&ml_list[..2]).is_none());
    }

    #[test]
    fn many_modloader_releases_cannot_push_ceus_off_the_release_pages() {
        let digest = format!("sha256:{}", "ab".repeat(32));
        let ml = |i: usize| json!({"tag_name": format!("modloader-v0.{i}.0"), "assets": [{"name": format!("ceus-modloader-0.{i}.0-windows-x64.zip"), "size": 100, "browser_download_url": "https://example.com/ml", "digest": digest}]});
        let page1: Vec<_> = (21..=120).rev().map(ml).collect();
        let mut page2: Vec<_> = (1..=20).rev().map(ml).collect();
        page2.push(json!({"tag_name": "v0.29.0", "assets": [{"name": format!("Ceus-0.29.0{SUFFIX}"), "size": 1000, "browser_download_url": "https://example.com/ceus", "digest": digest}]}));
        let (body, _) = crate::gh_product_job::fetch_release_pages(
            "https://api.github.com/repos/Dittobyte/Ceus/releases?per_page=100",
            None,
            Some(is_ceus_release),
            |url, _| Ok(crate::gh_product_job::PageResp::Body {
                body: serde_json::to_vec(if url.ends_with("page=2") { &page2 } else { &page1 }).unwrap(),
                etag: (!url.ends_with("page=2")).then(|| "\"e1\"".into()),
                next: (!url.ends_with("page=2")).then(|| "https://api.github.com/repos/Dittobyte/Ceus/releases?per_page=100&page=2".into()),
            }),
        ).unwrap().unwrap();
        let mut list = gh_product::parse_releases(&body).unwrap();
        list.retain(|r| valid_tag(&r.tag_name));
        assert_eq!((list.len(), latest(&list).unwrap().tag.as_str()), (1, "v0.29.0"));
    }

    #[test]
    fn package_swap_preserves_data_and_rejects_broken_updates() {
        let root = std::env::temp_dir().join(format!(
            "ceus-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let staging = root.join("unpacked");
        let data = root.join("data/save");
        fs::create_dir_all(&data).unwrap();
        fs::write(data.join("main"), b"keep").unwrap();
        fs::create_dir(&staging).unwrap();
        fs::write(staging.join(EXE), b"old").unwrap();
        activate(&root, &staging, "v1.0.0".into(), |_| Ok(())).unwrap();
        fs::create_dir(&staging).unwrap();
        assert!(activate(&root, &staging, "v1.0.1".into(), |_| Ok(())).is_err());
        assert_eq!(installed(&root).unwrap().tag, "v1.0.0");
        fs::write(staging.join(EXE), b"invalid executable").unwrap();
        assert!(activate(&root, &staging, "v1.0.1".into(), |dir| {
            query::<Host>(command_in(&root, dir)?, "--status").map(|_| ())
        })
        .is_err());
        assert_eq!(installed(&root).unwrap().tag, "v1.0.0");
        assert_eq!(
            fs::read(package(&root, "v1.0.0").join(EXE)).unwrap(),
            b"old"
        );
        assert_eq!(
            fs::read_to_string(staging.join("Dittobyte.path")).unwrap(),
            crate::paths::launcher_path().unwrap().to_string_lossy()
        );
        fs::write(staging.join(EXE), b"new").unwrap();
        activate(&root, &staging, "v1.0.1".into(), |_| Ok(())).unwrap();
        assert_eq!(installed(&root).unwrap().tag, "v1.0.1");
        assert_eq!(fs::read(data.join("main")).unwrap(), b"keep");
        assert_eq!(
            fs::read(package(&root, "v1.0.1").join(EXE)).unwrap(),
            b"new"
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn selecting_a_replacement_preserves_the_existing_source_until_setup() {
        let root = crate::fsutil::temp_beside(&std::env::temp_dir().join("ceus-source-test"));
        fs::create_dir_all(&root).unwrap();
        fs::write(root.join("dump.txt"), "previous").unwrap();
        assert!(!pending_dump(&root));
        fs::write(root.join("pending-dump.txt"), "selection").unwrap();
        assert!(pending_dump(&root));
        assert_eq!(dump(&root), "selection");
        fs::remove_file(root.join("pending-dump.txt")).unwrap();
        assert_eq!(dump(&root), "previous");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn setup_reads_progress_and_ignores_diagnostics() {
        let p = progress("progress 0.125 Importing game files").unwrap();
        assert_eq!(p.pct, Some(12.5));
        assert_eq!(p.message.as_deref(), Some("Importing game files"));
        assert!(progress("progress NaN invalid").is_none());
        assert!(progress("error").is_none());
    }
}
