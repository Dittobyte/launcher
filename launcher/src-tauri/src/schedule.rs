// SPDX-License-Identifier: GPL-3.0-or-later
//! When to look for an update: the pure state machine behind update_schedule.rs, one `Schedule` per product (release_names.rs).
//!
//! - A check at start, then one per `Cadence`: the launcher itself every 5 minutes, the games every 30 (± 5 minutes of jitter).
//! - Focus, game close, PC wake, or back online triggers a check if the last one is older than the cadence's `stale_secs`.
//! - Failures retry sooner with growing backoff (1, 5, 15, 30 min, at most the normal interval), respecting Retry-After.
//! - `PersistedCheck` goes to disk so >24 h of failures in a row survive restarts.

use serde::{Deserialize, Serialize};

use crate::releases::{Target, UpdateInfo};
use crate::update_check::{CheckFailure, CheckOutcome, MAX_RETRY_AFTER_SECS};

/// How often one product is looked at while the launcher is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cadence {
    pub normal_secs: u64,
    pub jitter_secs: i64,
    /// a trigger other than the timer checks only when the last check is older than this
    pub stale_secs: u64,
}

impl Cadence {
    /// The launcher: a check is one small request (update_check.rs), so a new launcher is offered within minutes.
    pub const LAUNCHER: Cadence = Cadence { normal_secs: 5 * 60, jitter_secs: 10, stale_secs: 2 * 60 };
    pub const GAMES: Cadence = Cadence { normal_secs: 30 * 60, jitter_secs: 5 * 60, stale_secs: 10 * 60 };
}

const PENDING_RETRY_SECS: u64 = 5 * 60;
const BACKOFF_SECS: [u64; 4] = [60, 5 * 60, 15 * 60, 30 * 60];
const FAIL_NOTICE_AFTER_SECS: u64 = 24 * 3600;
/// How often the scheduler looks at the clock.
pub const TICK_SECS: u64 = 30;
const WAKE_JUMP_SECS: u64 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Startup,
    Timer,
    Manual,
    Focus,
    GameClosed,
    Wake,
    Online,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClockEvent {
    Normal,
    Wake,
    WallBackward,
    WallForward,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct PersistedCheck {
    pub last_checked_at: u64,
    pub last_ok_at: u64,
    pub first_fail_at: u64,
    pub consecutive_failures: u32,
    pub last_error_kind: Option<String>,
    pub last_error_message: Option<String>,
}

/// What the page hears of one product's checks (update_schedule.rs).
#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct UpdateCheckState {
    /// "idle" | "checking" | "up_to_date" | "not_following" | "available" | "pending" | "error"
    pub state: String,
    pub last_checked_at: u64,
    pub last_ok_at: u64,
    pub update: Option<UpdateInfo>,
    pub pending_tag: Option<String>,
    pub error_kind: Option<String>,
    pub error_message: Option<String>,
    pub show_error: bool,
    pub consecutive_failures: u32,
    pub next_check_at: u64,
    pub releases_url: String,
    pub disk_newer: bool,
}

/// Pure scheduling state using monotonic seconds and wall epoch seconds so tests control time deterministically.
#[derive(Clone, Debug)]
pub struct Schedule {
    cadence: Cadence,
    pub last_checked_mono: Option<u64>,
    pub last_checked_wall: u64,
    pub last_ok_wall: u64,
    pub first_fail_wall: u64,
    pub consecutive_failures: u32,
    pub next_due_mono: u64,
    pub next_due_wall: u64,
    pub last_tick_mono: u64,
    pub last_tick_wall: u64,
    pub notified_tag: Option<String>,
    pub state: UpdateCheckState,
    pub latest_target: Option<Target>,
}

impl Schedule {
    pub fn new(cadence: Cadence, now_mono: u64, now_wall: u64, persisted: PersistedCheck) -> Self {
        let mut s = Self {
            cadence,
            last_checked_mono: None,
            last_checked_wall: persisted.last_checked_at.min(now_wall),
            last_ok_wall: persisted.last_ok_at.min(now_wall),
            first_fail_wall: persisted.first_fail_at.min(now_wall),
            consecutive_failures: persisted.consecutive_failures,
            next_due_mono: now_mono,
            next_due_wall: now_wall,
            last_tick_mono: now_mono,
            last_tick_wall: now_wall,
            notified_tag: None,
            state: UpdateCheckState { state: "idle".into(), ..Default::default() },
            latest_target: None,
        };
        s.state.last_checked_at = s.last_checked_wall;
        s.state.last_ok_at = s.last_ok_wall;
        s.state.consecutive_failures = s.consecutive_failures;
        if s.consecutive_failures > 0 && s.first_fail_wall > 0 && now_wall.saturating_sub(s.first_fail_wall) >= FAIL_NOTICE_AFTER_SECS {
            s.state.state = "error".into();
            s.state.error_kind = persisted.last_error_kind;
            s.state.error_message = persisted.last_error_message;
            s.state.show_error = true;
        }
        s
    }

    pub fn persisted(&self) -> PersistedCheck {
        PersistedCheck {
            last_checked_at: self.last_checked_wall,
            last_ok_at: self.last_ok_wall,
            first_fail_at: self.first_fail_wall,
            consecutive_failures: self.consecutive_failures,
            last_error_kind: self.state.error_kind.clone(),
            last_error_message: self.state.error_message.clone(),
        }
    }

    /// Detects PC sleep/wake or wall clock jumps between scheduler ticks and heals any future timestamps.
    pub fn observe_clock(&mut self, now_mono: u64, now_wall: u64) -> ClockEvent {
        let dm = now_mono.saturating_sub(self.last_tick_mono);
        let event = if now_wall < self.last_tick_wall {
            self.last_checked_wall = self.last_checked_wall.min(now_wall);
            self.last_ok_wall = self.last_ok_wall.min(now_wall);
            if self.first_fail_wall > now_wall {
                self.first_fail_wall = now_wall;
            }
            self.state.last_checked_at = self.last_checked_wall;
            self.state.last_ok_at = self.last_ok_wall;
            self.next_due_wall = now_wall.saturating_add(self.next_due_mono.saturating_sub(now_mono));
            self.state.next_check_at = self.next_due_wall;
            ClockEvent::WallBackward
        } else {
            let dw = now_wall - self.last_tick_wall;
            if dw > dm.saturating_add(WAKE_JUMP_SECS) || dm > TICK_SECS + WAKE_JUMP_SECS {
                ClockEvent::Wake
            } else if dw > dm.saturating_add(15) {
                ClockEvent::WallForward
            } else {
                ClockEvent::Normal
            }
        };
        self.last_tick_mono = now_mono;
        self.last_tick_wall = now_wall;
        event
    }

    pub fn age_since_last_check(&self, now_mono: u64, now_wall: u64) -> u64 {
        match self.last_checked_mono {
            Some(m) => now_mono.saturating_sub(m).max(now_wall.saturating_sub(self.last_checked_wall)),
            None => u64::MAX,
        }
    }

    pub fn should_trigger(&self, trigger: Trigger, now_mono: u64, now_wall: u64) -> bool {
        match trigger {
            Trigger::Manual | Trigger::Startup => true,
            Trigger::Timer => now_mono >= self.next_due_mono || (self.next_due_wall > 0 && now_wall >= self.next_due_wall),
            Trigger::Online => self.consecutive_failures > 0 || self.age_since_last_check(now_mono, now_wall) >= self.cadence.stale_secs,
            Trigger::Focus | Trigger::GameClosed | Trigger::Wake => self.age_since_last_check(now_mono, now_wall) >= self.cadence.stale_secs,
        }
    }

    fn normal_delay(&self, jitter_signed: i64) -> u64 {
        let j = jitter_signed.clamp(-self.cadence.jitter_secs, self.cadence.jitter_secs);
        (self.cadence.normal_secs as i64 + j).max(60) as u64
    }

    /// A failed check is tried again sooner than the next normal one, never later (unless GitHub names a time).
    fn failure_delay(&self, failures: u32, retry_after: Option<u64>) -> u64 {
        let idx = failures.saturating_sub(1).min((BACKOFF_SECS.len() - 1) as u32) as usize;
        let base = BACKOFF_SECS[idx].min(self.cadence.normal_secs);
        match retry_after {
            Some(ra) => base.max(ra.clamp(1, MAX_RETRY_AFTER_SECS)),
            None => base,
        }
    }

    pub fn record_outcome(&mut self, outcome: CheckOutcome, now_mono: u64, now_wall: u64, jitter_signed: i64) -> Option<String> {
        self.last_checked_mono = Some(now_mono);
        self.last_checked_wall = now_wall;
        self.last_ok_wall = now_wall;
        self.first_fail_wall = 0;
        self.consecutive_failures = 0;

        self.state.last_checked_at = now_wall;
        self.state.last_ok_at = now_wall;
        self.state.error_kind = None;
        self.state.error_message = None;
        self.state.show_error = false;
        self.state.consecutive_failures = 0;

        let mut notify_tag = None;
        let delay = match outcome {
            CheckOutcome::UpToDate { .. } => {
                self.state.state = "up_to_date".into();
                self.state.update = None;
                self.state.pending_tag = None;
                self.latest_target = None;
                self.normal_delay(jitter_signed)
            }
            CheckOutcome::NotFollowing => {
                self.state.state = "not_following".into();
                self.state.update = None;
                self.state.pending_tag = None;
                self.latest_target = None;
                self.normal_delay(jitter_signed)
            }
            CheckOutcome::PlatformPending { tag } => {
                self.state.state = "pending".into();
                self.state.update = None;
                self.state.pending_tag = Some(tag);
                self.latest_target = None;
                PENDING_RETRY_SECS
            }
            CheckOutcome::UpdateAvailable { update, target } => {
                if self.notified_tag.as_deref() != Some(update.tag.as_str()) {
                    self.notified_tag = Some(update.tag.clone());
                    notify_tag = Some(update.tag.clone());
                }
                self.state.state = "available".into();
                self.state.update = Some(update);
                self.state.pending_tag = None;
                self.latest_target = Some(target);
                self.normal_delay(jitter_signed)
            }
        };
        self.next_due_mono = now_mono.saturating_add(delay);
        self.next_due_wall = now_wall.saturating_add(delay);
        self.state.next_check_at = self.next_due_wall;
        notify_tag
    }

    pub fn record_failure(&mut self, fail: CheckFailure, now_mono: u64, now_wall: u64, manual: bool) {
        self.last_checked_mono = Some(now_mono);
        self.last_checked_wall = now_wall;
        if self.consecutive_failures == 0 || self.first_fail_wall == 0 {
            self.first_fail_wall = now_wall;
        }
        self.consecutive_failures = self.consecutive_failures.saturating_add(1);
        let delay = self.failure_delay(self.consecutive_failures, fail.retry_after_secs);
        self.next_due_mono = now_mono.saturating_add(delay);
        self.next_due_wall = now_wall.saturating_add(delay);

        let failed_for = now_wall.saturating_sub(self.first_fail_wall);
        self.state.state = "error".into();
        self.state.last_checked_at = now_wall;
        self.state.error_kind = Some(fail.kind.into());
        self.state.error_message = Some(fail.message);
        self.state.consecutive_failures = self.consecutive_failures;
        self.state.show_error = manual || failed_for >= FAIL_NOTICE_AFTER_SECS;
        self.state.next_check_at = self.next_due_wall;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::release_names::{Product, Suffixes};
    use crate::update_check::target_from_latest;

    #[test]
    fn backoff_ladder_respects_retry_after_and_24h_notice_threshold() {
        let mut s = Schedule::new(Cadence::GAMES, 0, 1_000_000, PersistedCheck::default());
        let fail = || CheckFailure { kind: "offline", message: "offline".into(), retry_after_secs: None };

        s.record_failure(fail(), 10, 1_000_010, false);
        assert_eq!((s.next_due_mono, s.state.show_error), (10 + 60, false));
        s.record_failure(fail(), 70, 1_000_070, false);
        assert_eq!(s.next_due_mono, 70 + 300);
        s.record_failure(fail(), 370, 1_000_370, false);
        assert_eq!(s.next_due_mono, 370 + 900);
        s.record_failure(fail(), 1270, 1_001_270, false);
        assert_eq!(s.next_due_mono, 1270 + 1800);

        s.record_failure(CheckFailure { kind: "rate_limited", message: "limit".into(), retry_after_secs: Some(3600) }, 3070, 1_003_070, false);
        assert_eq!(s.next_due_mono, 3070 + 3600);

        s.record_failure(fail(), 3100, 1_003_100, true);
        assert!(s.state.show_error, "manual failure shows notice immediately");

        s.record_failure(fail(), 90_000, 1_000_010 + FAIL_NOTICE_AFTER_SECS, false);
        assert!(s.state.show_error, "background failure past 24h shows notice");

        let notify = s.record_outcome(CheckOutcome::UpToDate { latest_tag: "v0.26.5".into() }, 90_100, 1_090_100, 0);
        assert_eq!((notify, s.consecutive_failures, s.state.show_error, s.state.state.as_str()), (None, 0, false, "up_to_date"));
        assert_eq!(s.next_due_mono, 90_100 + Cadence::GAMES.normal_secs);
    }

    #[test]
    fn clock_changes_and_wake_detection_behave_safely() {
        let mut s = Schedule::new(Cadence::GAMES, 100, 1_000_000, PersistedCheck::default());
        s.record_outcome(CheckOutcome::UpToDate { latest_tag: "v0.26.5".into() }, 100, 1_000_000, 0);
        assert!(!s.should_trigger(Trigger::Focus, 200, 1_000_100), "within 10 min cooldown");
        assert!(s.should_trigger(Trigger::Focus, 700, 1_000_600), "after 10 min cooldown");

        assert_eq!(s.observe_clock(130, 1_000_000 - 7200), ClockEvent::WallBackward);
        assert!(s.last_checked_wall <= 1_000_000 - 7200);
        assert!(!s.should_trigger(Trigger::Focus, 200, 1_000_000 - 7130));
        assert!(s.should_trigger(Trigger::Focus, 700, 1_000_000 - 6630));

        let wall_before = s.last_tick_wall;
        assert_eq!(s.observe_clock(160, wall_before + 7200), ClockEvent::Wake);
        assert!(s.should_trigger(Trigger::Wake, 160, wall_before + 7200));
    }

    #[test]
    fn taskbar_attention_fires_once_per_version() {
        let mut s = Schedule::new(Cadence::GAMES, 0, 1_000, PersistedCheck::default());
        let mk = |tag: &str| {
            let asset = format!("Recompia-{}-windows-x64.zip", tag.trim_start_matches('v'));
            let target = target_from_latest(Product::Recompia, tag, &asset, 100, Suffixes::WINDOWS).unwrap();
            CheckOutcome::UpdateAvailable {
                update: UpdateInfo { tag: tag.into(), name: tag.into(), url: Product::Recompia.releases_page(), size: 100 },
                target,
            }
        };
        assert_eq!(s.record_outcome(mk("v0.27.0"), 10, 1_010, 0).as_deref(), Some("v0.27.0"));
        assert_eq!(s.record_outcome(mk("v0.27.0"), 2000, 3_000, 0), None);
        assert_eq!(s.record_outcome(mk("v0.27.1"), 4000, 5_000, 0).as_deref(), Some("v0.27.1"));
    }

    #[test]
    fn the_launcher_is_checked_every_five_minutes_and_the_games_every_thirty() {
        for (cadence, secs) in [(Cadence::LAUNCHER, 5 * 60), (Cadence::GAMES, 30 * 60)] {
            let mut s = Schedule::new(cadence, 0, 1_000, PersistedCheck::default());
            assert!(s.should_trigger(Trigger::Startup, 0, 1_000), "at every start");
            s.record_outcome(CheckOutcome::UpToDate { latest_tag: "v1.0.0".into() }, 0, 1_000, 0);
            assert!(!s.should_trigger(Trigger::Timer, secs - 1, 1_000 + secs - 1));
            assert!(s.should_trigger(Trigger::Timer, secs, 1_000 + secs));
            for n in 1..8 {
                s.record_failure(CheckFailure { kind: "offline", message: String::new(), retry_after_secs: None }, 0, 1_000, false);
                assert!(s.next_due_mono <= secs, "failure {n} is tried again no later than the next check");
            }
        }
    }
}
