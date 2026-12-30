// SPDX-License-Identifier: GPL-3.0-or-later
//! "Report a bug": the player's line and the logs become an issue in the reports repository, with nothing for the player to do.
//!
//! As the mod ratings do (ratings.rs), the launcher opens the issue itself with the build's token (report_config.rs). An issue takes no
//! files, so the zip of the logs follows as a few comments (`Packed::parts`, base64). The intake (services/report-intake)
//! puts them together, keeps the zip apart for 90 days, deletes those comments and writes the issue a person reads.
//!
//! Everything here is what logbundle.rs already made fit for others, cut to what fits: the reports and settings whole, then as much of
//! the end of each log as there is room for.

use base64::Engine;
use sha2::{Digest, Sha256};
use std::path::Path;
use std::time::{Duration, SystemTime};

use crate::logbundle::{self, Item};
use crate::zipout::ZipOut;

/// Characters of the player's line.
pub const TEXT_MAX: usize = 300;
/// Bytes of the zip in one comment: GitHub takes 65,536 characters, base64 makes 64,000 of these.
const PART: usize = 48_000;
/// Comments of one report at most: everyone who reports shares one limit of GitHub's.
const PARTS_MAX: usize = 4;
/// The most the zip may have.
pub const ROOM: usize = PART * PARTS_MAX;
/// A crash report older than this is not about what the player reports now.
const CRASH_AGE: Duration = Duration::from_secs(14 * 24 * 3600);
const DAY: Duration = Duration::from_secs(24 * 3600);
/// The start of each log, with the versions, the graphics card and the settings.
const HEAD: usize = 24 << 10;
const WHOLE: usize = 96 << 10;

/// What the player asked to send.
#[derive(Default)]
pub struct Ask {
    pub text: String,
    /// Sent from the message after a crash: the intake counts the same crash instead of opening it twice.
    pub crash: bool,
    pub from_game: bool,
    /// A small JPEG, only when the player ticked it.
    pub picture: Option<Vec<u8>>,
}

/// A report ready to send: the request that opens the issue and one request for each comment.
#[derive(Debug)]
pub struct Packed {
    pub id: String,
    pub issue: String,
    pub parts: Vec<String>,
}

/// One line of at most TEXT_MAX characters, without control characters.
pub fn clean_text(text: &str) -> String {
    let one: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
    one.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(TEXT_MAX).collect()
}

/// The first `head` and the last `tail` bytes of `text`, both at line ends.
fn shorten(text: &str, head: usize, tail: usize) -> String {
    if text.len() <= head + tail {
        return text.to_string();
    }
    let floor = |mut i: usize| {
        while !text.is_char_boundary(i) {
            i -= 1;
        }
        i
    };
    let start = &text[..floor(head)];
    let start = &start[..start.rfind('\n').map_or(0, |i| i + 1)];
    let end = &text[floor(text.len() - tail)..];
    let end = end.find('\n').map_or(end, |i| &end[i + 1..]);
    format!("{start}[lines left out here]\n{end}")
}

fn is_report(name: &str) -> bool {
    ["_crash.txt", "_freeze.txt", "_fatal.txt"].iter().any(|e| name.ends_with(e))
}

/// The zip, at most `room` bytes: each log gets the longest end that fits, the logs of earlier launches a quarter of it, and those go
/// first when there is little room.
pub fn fit(items: &[Item], system: &str, picture: Option<&[u8]>, room: usize) -> Result<Vec<u8>, String> {
    let newest = items.iter().filter(|i| i.name.starts_with("logs/")).filter_map(|i| i.modified).max().unwrap_or(SystemTime::UNIX_EPOCH);
    let old = |i: &Item, than: Duration| i.modified.is_none_or(|m| newest.duration_since(m).unwrap_or_default() > than);
    let mut tail = 4 << 20;
    loop {
        let mut zip = ZipOut::new();
        zip.add("system.txt", system.as_bytes())?;
        if let Some(p) = picture {
            zip.add("screenshot.jpg", p)?;
        }
        for item in items {
            let text = if is_report(&item.name) {
                if old(item, CRASH_AGE) {
                    continue;
                }
                shorten(&item.text, WHOLE.min(tail * 4), 0)
            } else if item.name.starts_with("settings/") {
                shorten(&item.text, WHOLE.min(tail * 4), 0)
            } else if item.name.contains(".prev") || old(item, DAY) {
                if tail / 4 < 32 << 10 {
                    continue;
                }
                shorten(&item.text, 0, tail / 4)
            } else {
                shorten(&item.text, HEAD.min(tail), tail)
            };
            zip.add(&item.name, text.as_bytes())?;
        }
        let zip = zip.finish();
        if zip.len() <= room {
            return Ok(zip);
        }
        if tail < 1 << 10 {
            return Err("The logs do not fit into a report.".into());
        }
        tail = tail * 2 / 3;
    }
}

/// How long before `now` each crash or freeze file was written: one from an earlier start says nothing about what the player reports.
fn report_ages(items: &[Item], now: SystemTime) -> String {
    let age = |i: &Item| Some((i.name.rsplit('/').next()?.to_string(), now.duration_since(i.modified?).unwrap_or_default().as_secs() / 60));
    items.iter().filter(|i| is_report(&i.name)).filter_map(age).map(|(name, min)| format!("{name}: written {} h {} min before this report\n", min / 60, min % 60)).collect()
}

/// Single player or co-op: whichever game wrote its log last.
fn mode(items: &[Item]) -> &'static str {
    let at = |n: &str| items.iter().find(|i| i.name == n).and_then(|i| i.modified);
    match (at("logs/pkp.log"), at("logs/coop-client.log")) {
        (None, None) => "",
        (solo, coop) if coop > solo => "coop",
        _ => "single",
    }
}

fn new_id() -> Result<String, String> {
    let mut b = [0u8; 16];
    pokopia_relay::random::os_random(&mut b).map_err(|e| format!("Cannot make a random id: {e}"))?;
    Ok(b.iter().map(|b| format!("{b:02x}")).collect())
}

/// The requests of a report from files already made fit for others.
pub fn pack(ask: &Ask, items: &[Item], system: &str) -> Result<Packed, String> {
    let id = new_id()?;
    let system = format!("{}\n{}", system.trim_end(), report_ages(items, SystemTime::now()));
    let zip = fit(items, &system, ask.picture.as_deref(), ROOM)?;
    let chunks: Vec<&[u8]> = zip.chunks(PART).collect();
    let sum: String = Sha256::digest(&zip).iter().map(|b| format!("{b:02x}")).collect();
    let body = serde_json::json!({
        "v": 1,
        "id": id,
        "kind": if ask.crash { "crash" } else { "problem" },
        "from": if ask.from_game { "game" } else { "launcher" },
        "mode": mode(items),
        "text": clean_text(&ask.text),
        "launcher": env!("CARGO_PKG_VERSION"),
        "parts": chunks.len(),
        "size": zip.len(),
        "sha256": sum,
    });
    let parts = chunks
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let data = base64::engine::general_purpose::STANDARD.encode(c);
            let part = serde_json::json!({ "v": 1, "id": id, "part": i + 1, "of": chunks.len(), "data": data });
            serde_json::json!({ "body": part.to_string() }).to_string()
        })
        .collect();
    let issue = serde_json::json!({ "title": "report", "labels": ["report"], "body": body.to_string() }).to_string();
    Ok(Packed { id, issue, parts })
}

/// The report of this install.
pub fn make(ask: &Ask, game_dir: &Path) -> Result<Packed, String> {
    let private = logbundle::Private::of(game_dir);
    let (items, people) = logbundle::collect(game_dir, crate::launcher_log::dir(), logbundle::coop_dir(game_dir).as_deref());
    // the line is the player's own words, but what the logs must not show they must not either
    let ask = Ask { text: people.cut(&logbundle::redact(&ask.text, &private)), picture: ask.picture.clone(), ..*ask };
    pack(&ask, &items, &logbundle::redact(&crate::logbundle_cmds::system_text(), &private))
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use crate::zipout::read_all;

    /// Text no compressor makes small.
    pub fn noise(len: usize) -> String {
        let mut x = 0x2545_f491_4f6c_dd1du64;
        let mut s = String::with_capacity(len);
        while s.len() < len {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            s.push_str(&format!("{x:016x}\n"));
        }
        s
    }

    pub fn item(name: &str, text: &str, age: Duration) -> Item {
        Item { name: name.into(), text: text.into(), modified: Some(SystemTime::now() - age) }
    }

    #[test]
    fn a_line_is_one_line() {
        assert_eq!(clean_text("  the\r\nroof \u{7}is\tgone "), "the roof is gone");
        assert_eq!(clean_text(&"ä".repeat(400)).chars().count(), TEXT_MAX);
    }

    #[test]
    fn too_many_logs_are_cut_to_the_room_and_keep_both_ends() {
        let log = format!("FIRST gpu\n{}LAST error\n", noise(3 << 20));
        let items = [
            item("logs/pkp.log", &log, Duration::ZERO),
            item("logs/pkp.log.prev", &log, Duration::ZERO),
            item("logs/pkp_crash.txt", "HOST EXCEPTION\n", Duration::ZERO),
            item("logs/pkp_freeze.txt", "FREEZE\n", 20 * DAY),
        ];
        let zip = fit(&items, "os", Some(&[7; 40_000]), ROOM).unwrap();
        assert!(zip.len() <= ROOM && zip.len() > ROOM / 2, "{}", zip.len());
        let files = read_all(&zip);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert!(names.contains(&"screenshot.jpg") && names.contains(&"logs/pkp_crash.txt") && !names.contains(&"logs/pkp_freeze.txt"), "{names:?}");
        let kept = String::from_utf8(files.iter().find(|(n, _)| n == "logs/pkp.log").unwrap().1.clone()).unwrap();
        assert!(kept.starts_with("FIRST gpu\n") && kept.ends_with("LAST error\n") && kept.contains("[lines left out here]"));
        assert!(fit(&items, &noise(400_000), None, ROOM).is_err(), "what cannot fit is an error, not an endless loop");
    }

    #[test]
    fn a_crash_file_says_how_old_it_is() {
        let min = Duration::from_secs(60);
        let items = [item("logs/pkp.log", "x", Duration::ZERO), item("logs/pkp_crash.txt", "x", 125 * min), item("logs/pkp_freeze.txt", "x", Duration::ZERO)];
        let ages = report_ages(&items, SystemTime::now());
        assert_eq!(ages, "pkp_crash.txt: written 2 h 5 min before this report\npkp_freeze.txt: written 0 h 0 min before this report\n");
    }

    #[test]
    fn a_short_log_is_sent_whole_and_every_request_fits_github() {
        let items = [item("logs/pkp.log", "one\ntwo\n", 2 * DAY), item("logs/coop-client.log", &noise(300_000), Duration::ZERO)];
        let ask = Ask { text: "\"quoted\" \u{1F600}\nline".into(), crash: true, from_game: true, picture: None };
        let p = pack(&ask, &items, "os").unwrap();
        let issue: serde_json::Value = serde_json::from_str(&p.issue).unwrap();
        let body: serde_json::Value = serde_json::from_str(issue["body"].as_str().unwrap()).unwrap();
        assert_eq!((body["kind"].as_str(), body["mode"].as_str(), body["text"].as_str()), (Some("crash"), Some("coop"), Some("\"quoted\" \u{1F600} line")));
        assert_eq!(body["parts"], p.parts.len());
        assert!((2..=PARTS_MAX).contains(&p.parts.len()));
        let mut zip = Vec::new();
        for part in &p.parts {
            let request: serde_json::Value = serde_json::from_str(part).unwrap();
            let text = request["body"].as_str().unwrap();
            assert!(text.len() < 65_536, "{}", text.len());
            let part: serde_json::Value = serde_json::from_str(text).unwrap();
            zip.extend(base64::engine::general_purpose::STANDARD.decode(part["data"].as_str().unwrap()).unwrap());
        }
        assert_eq!(body["size"], zip.len());
        assert!(read_all(&zip).iter().any(|(n, _)| n == "logs/coop-client.log"));
    }
}
