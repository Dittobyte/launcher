// SPDX-License-Identifier: GPL-3.0-or-later
//! Reports on their way (report.rs): each is a file in the launcher's settings folder until GitHub has all of it. One that cannot be sent
//! now is sent at a later try (report_game.rs `start`), for `KEEP`; how far it got is in the file, so a comment that arrived is not sent
//! again. Only what the player pressed Send for ever gets here.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime};

use crate::download;
use crate::report::Packed;
use crate::report_config::Target;

const KEEP: Duration = Duration::from_secs(14 * 24 * 3600);
const MOST: usize = 10;
/// Reports of this launcher an hour: everyone shares one limit of GitHub's. More wait their turn.
const PER_HOUR: usize = 10;

#[derive(Serialize, Deserialize)]
struct Waiting {
    issue: String,
    parts: Vec<String>,
    /// The issue's number, once it is open.
    number: Option<u64>,
    /// The comments it has.
    sent: usize,
}

#[derive(Debug, PartialEq)]
pub enum Outcome {
    /// The issue is open: its number is the player's report number.
    Sent(u64),
    /// Not now (no connection, GitHub busy): it is kept and tried again.
    Kept,
    /// GitHub will not take it (the token or the repository is gone).
    Refused(u16),
}

enum Fail {
    Later,
    Never(u16),
}

fn post(target: &Target, path: &str, body: &str) -> Result<serde_json::Value, Fail> {
    let answer = download::agent(false)
        .post(&format!("{}/repos/{}/{path}", target.api, target.repo))
        .set("Authorization", &format!("Bearer {}", target.token))
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28")
        .set("Content-Type", "application/json")
        .send_string(body);
    match answer {
        Ok(r) if r.status() < 300 => r.into_string().ok().and_then(|t| serde_json::from_str(&t).ok()).ok_or(Fail::Later),
        Ok(r) => Err(Fail::Never(r.status())),
        Err(ureq::Error::Status(code, r)) => {
            let limited = r.header("retry-after").is_some() || r.header("x-ratelimit-remaining") == Some("0") || {
                code == 403 && r.into_string().is_ok_and(|t| t.to_ascii_lowercase().contains("rate limit"))
            };
            diagnostic!("report: GitHub answered {code}{}", if limited { " (limit)" } else { "" });
            Err(if limited || code == 429 || code >= 500 { Fail::Later } else { Fail::Never(code) })
        }
        Err(e) => {
            diagnostic!("report: {}", e.kind());
            Err(Fail::Later)
        }
    }
}

/// One sender at a time, over every launcher process.
fn lock(dir: &Path) -> Option<File> {
    File::create(dir.join("lock")).ok()
}

/// When each outbox opened issues in the last hour.
static OPENED: Mutex<BTreeMap<PathBuf, Vec<Instant>>> = Mutex::new(BTreeMap::new());

fn may_open(dir: &Path, now: Instant) -> bool {
    let mut opened = OPENED.lock().unwrap_or_else(|e| e.into_inner());
    let times = opened.entry(dir.to_path_buf()).or_default();
    times.retain(|t| now.duration_since(*t) < Duration::from_secs(3600));
    times.len() < PER_HOUR
}

fn opened(dir: &Path, now: Instant) {
    OPENED.lock().unwrap_or_else(|e| e.into_inner()).entry(dir.to_path_buf()).or_default().push(now);
}

/// Sends what is left of one report. The file goes once everything arrived.
fn push(target: &Target, file: &Path) -> Outcome {
    let Some(mut w) = fs::read_to_string(file).ok().and_then(|t| serde_json::from_str::<Waiting>(&t).ok()) else {
        let _ = fs::remove_file(file);
        return Outcome::Refused(0);
    };
    let save = |w: &Waiting| {
        if let Err(e) = serde_json::to_string(w).map_err(|e| e.to_string()).and_then(|t| crate::settings::write_atomic(file, &t)) {
            diagnostic!("report: {e}");
        }
    };
    let number = match w.number {
        Some(n) => n,
        None => {
            let dir = file.parent().unwrap_or(file);
            if !may_open(dir, Instant::now()) {
                return Outcome::Kept;
            }
            match post(target, "issues", &w.issue).and_then(|v| v["number"].as_u64().ok_or(Fail::Later)) {
                Ok(n) => {
                    opened(dir, Instant::now());
                    w.number = Some(n);
                    save(&w);
                    n
                }
                Err(Fail::Later) => return Outcome::Kept,
                Err(Fail::Never(code)) => return Outcome::Refused(code),
            }
        }
    };
    while w.sent < w.parts.len() {
        match post(target, &format!("issues/{number}/comments"), &w.parts[w.sent]) {
            Ok(_) => {
                w.sent += 1;
                save(&w);
            }
            Err(Fail::Later) => return Outcome::Sent(number), // the report is there; the rest of its logs follows at the next try
            Err(Fail::Never(_)) => break,
        }
    }
    let _ = fs::remove_file(file);
    Outcome::Sent(number)
}

/// The waiting reports, oldest first; those too old, or too many, are deleted.
fn waiting(dir: &Path) -> Vec<PathBuf> {
    let mut list: Vec<(SystemTime, PathBuf)> = fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "json"))
        // the name starts with the time it was made: sending rewrites the file
        .filter_map(|p| Some((SystemTime::UNIX_EPOCH + Duration::from_secs(p.file_stem()?.to_str()?.split('-').next()?.parse().ok()?), p)))
        .collect();
    list.sort();
    let extra = list.len().saturating_sub(MOST);
    let mut keep = Vec::new();
    for (i, (made, path)) in list.into_iter().enumerate() {
        if i < extra || made.elapsed().unwrap_or_default() > KEEP {
            let _ = fs::remove_file(path);
        } else {
            keep.push(path);
        }
    }
    keep
}

/// Keeps `report` on the disk and sends it. A refused one is not kept: the caller has another way (logbundle_cmds.rs).
pub fn send(target: &Target, dir: &Path, report: Packed) -> Result<Outcome, String> {
    send_then(target, dir, report, || {})
}

/// `send`; `queued` runs once the report is safely in the outbox, before the network: what would make it anew is forgotten there.
pub fn send_then(target: &Target, dir: &Path, report: Packed, queued: impl FnOnce()) -> Result<Outcome, String> {
    fs::create_dir_all(dir).map_err(|e| format!("Cannot create {}: {e}", dir.display()))?;
    let lock = lock(dir);
    let _ = lock.as_ref().map(File::lock);
    let made = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap_or_default().as_secs();
    let file = dir.join(format!("{made}-{}.json", &report.id));
    let w = Waiting { issue: report.issue, parts: report.parts, number: None, sent: 0 };
    crate::settings::write_atomic(&file, &serde_json::to_string(&w).map_err(|e| e.to_string())?)?;
    queued();
    waiting(dir);
    let out = push(target, &file);
    if let Outcome::Refused(_) = out {
        let _ = fs::remove_file(&file);
    }
    Ok(out)
}

/// Tries what waits, oldest first, until one does not get through. A refused one stays: an update may bring a token that works.
pub fn drain(target: &Target, dir: &Path) {
    if !dir.is_dir() {
        return;
    }
    let lock = lock(dir);
    if !lock.as_ref().is_some_and(|f| f.try_lock().is_ok()) {
        return;
    }
    for file in waiting(dir) {
        if !matches!(push(target, &file), Outcome::Sent(_)) || file.exists() {
            break;
        }
    }
}

#[cfg(test)]
#[path = "report_route_tests.rs"]
mod tests;
