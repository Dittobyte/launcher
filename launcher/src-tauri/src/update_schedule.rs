// SPDX-License-Identifier: GPL-3.0-or-later
//! The background update checks: one `Checker` for the launcher itself and one for the games, each with a thread, a schedule
//! (schedule.rs), a file of its own and an event of its own, so neither waits for the other.
//!
//! - Launcher: at start and every 5 minutes. `launcher-update-check.json`, event `"launcher-update-check"`.
//! - Games: at start and every 30 minutes; Recompia, then Zonith and Crest. `update-check.json`, events `"update-check"`,
//!   `"zonith-update"`, `"crest-update"`.
//! Both also check when the window gets the focus, a game closes, the PC wakes or is back online, and ask for attention in the taskbar
//! once per new version. An update is offered, never installed by itself (docs/SPEC.md); only the save editor, once installed, is kept
//! current without asking (editor_cmds.rs).

use std::fs;
use std::path::PathBuf;
use std::sync::{Condvar, LazyLock, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Emitter};

use crate::config::config_path;
use crate::release_names::Product;
use crate::releases::{self, Target};
use crate::states::States;
use crate::schedule::{Cadence, ClockEvent, PersistedCheck, Schedule, Trigger, UpdateCheckState, TICK_SECS};
use crate::update_check::{CheckFailure, CheckOutcome};

struct Checker {
    cadence: Cadence,
    file: &'static str,
    event: &'static str,
    /// one look at what is out there
    check: fn(&AppHandle, Trigger) -> Result<CheckOutcome, CheckFailure>,
    epoch: Instant,
    inner: Mutex<RuntimeState>,
    cv: Condvar,
}

struct RuntimeState {
    started: bool,
    in_flight: bool,
    pending_trigger: Option<Trigger>,
    schedule: Schedule,
}

static LAUNCHER: LazyLock<Checker> = LazyLock::new(|| {
    Checker::new(Product::Launcher, Cadence::LAUNCHER, "launcher-update-check.json", "launcher-update-check", |app, _| crate::launcher_update::check(app))
});

static GAMES: LazyLock<Checker> = LazyLock::new(|| Checker::new(Product::Recompia, Cadence::GAMES, "update-check.json", "update-check", check_games));

fn check_games(app: &AppHandle, trigger: Trigger) -> Result<CheckOutcome, CheckFailure> {
    if !crate::guard::game_running(&app.play()) {
        crate::editor_cmds::update_background(app);
    }
    // the page itself loads Zonith's and Crest's lists at start
    if trigger != Trigger::Startup {
        if crate::zonith_cmds::check_background(app) {
            let _ = app.emit("zonith-update", ());
        }
        if crate::crest_cmds::check_background(app) {
            let _ = app.emit("crest-update", ());
        }
        if crate::components::behind() && !crate::guard::game_running(&app.play()) {
            crate::components::update_all_async(app.package_info().version.to_string(), crate::config::game_dir(app));
        }
    }
    crate::update_cmds::check(app)
}

pub fn wall_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn random_jitter(spread: i64) -> i64 {
    let mut b = [0u8; 4];
    let n = if pokopia_relay::random::os_random(&mut b).is_ok() { u32::from_le_bytes(b) } else { wall_secs() as u32 };
    i64::from(n % (spread * 2 + 1) as u32) - spread
}

fn load_persisted(file: &str) -> PersistedCheck {
    let path = crate::config::config_path_on_disk().map(|p| p.with_file_name(file));
    path.ok().and_then(|p| fs::read_to_string(p).ok()).and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
}

impl Checker {
    fn new(product: Product, cadence: Cadence, file: &'static str, event: &'static str, check: fn(&AppHandle, Trigger) -> Result<CheckOutcome, CheckFailure>) -> Checker {
        let mut schedule = Schedule::new(cadence, 0, wall_secs(), load_persisted(file));
        schedule.state.releases_url = product.releases_page();
        Checker {
            cadence,
            file,
            event,
            check,
            epoch: Instant::now(),
            inner: Mutex::new(RuntimeState { started: false, in_flight: false, pending_trigger: None, schedule }),
            cv: Condvar::new(),
        }
    }

    fn mono_secs(&self) -> u64 {
        self.epoch.elapsed().as_secs()
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, RuntimeState> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn state(&self) -> UpdateCheckState {
        self.lock().schedule.state.clone()
    }

    /// The found update, while it is newer than `current`.
    fn target(&self, current: &str) -> Option<Target> {
        self.lock().schedule.latest_target.clone().filter(|t| releases::is_newer(&t.tag, current))
    }

    fn save(&self, app: &AppHandle, p: &PersistedCheck) {
        let path: Option<PathBuf> = config_path(app).ok().map(|c| c.with_file_name(self.file));
        if let (Some(path), Ok(text)) = (path, serde_json::to_string(p)) {
            let _ = crate::settings::write_atomic(&path, &text);
        }
    }

    /// Starts the background thread, once.
    fn start(&'static self, app: AppHandle) {
        if std::mem::replace(&mut self.lock().started, true) {
            return;
        }
        std::thread::spawn(move || {
            self.run_once(&app, Trigger::Startup);
            loop {
                let trigger = {
                    let (mut g, _) = self.cv.wait_timeout(self.lock(), Duration::from_secs(TICK_SECS)).unwrap_or_else(|e| e.into_inner());
                    let (now_m, now_w) = (self.mono_secs(), wall_secs());
                    let clk = g.schedule.observe_clock(now_m, now_w);
                    if let Some(tr) = g.pending_trigger.take() {
                        Some(tr)
                    } else if clk == ClockEvent::Wake {
                        Some(Trigger::Wake)
                    } else {
                        g.schedule.should_trigger(Trigger::Timer, now_m, now_w).then_some(Trigger::Timer)
                    }
                };
                notice_replaced_launcher(&app);
                if let Some(tr) = trigger {
                    self.run_once(&app, tr);
                }
            }
        });
    }

    fn notify_trigger(&self, trigger: Trigger) {
        let mut g = self.lock();
        if g.schedule.should_trigger(trigger, self.mono_secs(), wall_secs()) {
            g.pending_trigger = Some(trigger);
            self.cv.notify_all();
        }
    }

    /// One check, never two at once: a manual check waits for the running one and then asks again.
    fn run_once(&self, app: &AppHandle, trigger: Trigger) -> UpdateCheckState {
        let manual = trigger == Trigger::Manual;
        let checking = {
            let mut g = self.lock();
            while g.in_flight {
                g = self.cv.wait(g).unwrap_or_else(|e| e.into_inner());
                if !manual {
                    return g.schedule.state.clone();
                }
            }
            if !g.schedule.should_trigger(trigger, self.mono_secs(), wall_secs()) {
                return g.schedule.state.clone();
            }
            g.in_flight = true;
            g.schedule.state.state = "checking".into();
            g.schedule.state.clone()
        };
        let _ = app.emit(self.event, checking);

        let result = (self.check)(app, trigger);

        let (now_m, now_w, jitter) = (self.mono_secs(), wall_secs(), random_jitter(self.cadence.jitter_secs));
        let (snap, persisted, notify_tag) = {
            let mut g = self.lock();
            let notify_tag = match result {
                Ok(outcome) => g.schedule.record_outcome(outcome, now_m, now_w, jitter),
                Err(fail) => {
                    diagnostic!("{}: {} ({})", self.event, fail.message, fail.kind);
                    g.schedule.record_failure(fail, now_m, now_w, manual);
                    None
                }
            };
            g.in_flight = false;
            self.cv.notify_all();
            (g.schedule.state.clone(), g.schedule.persisted(), notify_tag)
        };

        self.save(app, &persisted);
        let _ = app.emit(self.event, snap.clone());
        if notify_tag.is_some() {
            crate::window::notify_if_unfocused(app);
        }
        snap
    }
}

/// Starts both background checks once at app startup.
pub fn start(app: AppHandle) {
    LAUNCHER.start(app.clone());
    GAMES.start(app);
}

fn trigger_both(app: &AppHandle, trigger: Trigger) {
    notice_replaced_launcher(app);
    LAUNCHER.notify_trigger(trigger);
    GAMES.notify_trigger(trigger);
}

pub fn on_focus(app: &AppHandle) {
    trigger_both(app, Trigger::Focus);
}

pub fn on_game_closed(app: &AppHandle) {
    trigger_both(app, Trigger::GameClosed);
}

/// The launcher's file was replaced under the running one (a release extracted over the install).
fn notice_replaced_launcher(app: &AppHandle) {
    if crate::single_instance::check_disk_newer() {
        set_disk_newer(app);
    }
}

pub fn set_disk_newer(app: &AppHandle) {
    let snap = {
        let mut g = LAUNCHER.lock();
        if std::mem::replace(&mut g.schedule.state.disk_newer, true) {
            return;
        }
        g.schedule.state.clone()
    };
    let _ = app.emit(LAUNCHER.event, snap);
}

/// What the last background check of Recompia, or of the launcher, found newer than `current`.
pub fn latest_target(product: Product, current: &str) -> Option<Target> {
    match product {
        Product::Recompia => GAMES.target(current),
        Product::Launcher => LAUNCHER.target(current),
    }
}

#[tauri::command]
pub fn update_check_status() -> UpdateCheckState {
    GAMES.state()
}

#[tauri::command]
pub fn launcher_check_status() -> UpdateCheckState {
    LAUNCHER.state()
}

fn trigger_of(manual: Option<bool>, reason: Option<&str>) -> Trigger {
    match reason {
        _ if manual.unwrap_or(false) => Trigger::Manual,
        Some("online") => Trigger::Online,
        Some("focus") => Trigger::Focus,
        Some("game_closed") => Trigger::GameClosed,
        _ => Trigger::Manual,
    }
}

async fn check_now(app: AppHandle, checker: &'static Checker, trigger: Trigger) -> UpdateCheckState {
    tauri::async_runtime::spawn_blocking(move || checker.run_once(&app, trigger)).await.unwrap_or_else(|_| checker.state())
}

/// Checks the games now.
#[tauri::command]
pub async fn check_updates(app: AppHandle, manual: Option<bool>, reason: Option<String>) -> UpdateCheckState {
    check_now(app, &GAMES, trigger_of(manual, reason.as_deref())).await
}

/// Checks the launcher itself now.
#[tauri::command]
pub async fn check_launcher_update(app: AppHandle, manual: Option<bool>, reason: Option<String>) -> UpdateCheckState {
    check_now(app, &LAUNCHER, trigger_of(manual, reason.as_deref())).await
}
