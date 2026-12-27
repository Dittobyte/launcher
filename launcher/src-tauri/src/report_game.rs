// SPDX-License-Identifier: GPL-3.0-or-later
//! The way from "Report a bug" in the game to the launcher. The game gathers and sends nothing itself: it writes `<id>.request` into a
//! folder the launcher names in `NXRT_REPORT_DIR` (with `<id>.png` when the player ticked the picture), and every launcher that runs
//! looks there, the window as well as `--play`. The answer is `<id>.result`, which the game shows. With no launcher running the request
//! waits for the next start. The game's texts are in `texts.txt` in the same folder, in the player's language.
//!
//! Request and texts: UTF-8, one `key<TAB>value` a line. Request keys: `text`. Result: `sent<TAB><number>`, `kept`, or
//! `saved<TAB><path>` (GitHub refused: the logs are a zip on this PC).

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::report::{self, Ask};
use crate::report_config::{self, Target};
use crate::report_outbox::{self, Outcome};

pub const DIR_ENV: &str = "NXRT_REPORT_DIR";
const LOOK: Duration = Duration::from_secs(2);
const RETRY: Duration = Duration::from_secs(10 * 60);
/// A request taken by a launcher that ended before it answered is taken again after this.
const TAKEN: Duration = Duration::from_secs(10 * 60);
const RESULT_AGE: Duration = Duration::from_secs(24 * 3600);
const PICTURE_MAX: u64 = 64 << 20;

fn root() -> Option<PathBuf> {
    crate::config::launcher_config_path().ok()?.parent().map(|d| d.join("reports"))
}

pub fn outbox() -> Option<PathBuf> {
    root().map(|r| r.join("outbox"))
}

/// Names the folder to a game about to start. Without a place to send to the game gets none, and its F1 key opens the settings.
pub fn give_to(cmd: &mut std::process::Command) {
    cmd.env_remove(DIR_ENV);
    if report_config::target().is_none() {
        return;
    }
    if let Some(dir) = root().map(|r| r.join("game")).filter(|d| fs::create_dir_all(d).is_ok()) {
        cmd.env(DIR_ENV, dir);
    }
}

/// The game's texts by key, from the page (report-texts.js).
pub fn write_texts(texts: &HashMap<String, String>) -> Result<(), String> {
    let Some(dir) = root().map(|r| r.join("game")) else { return Ok(()) };
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let mut lines: Vec<String> = texts.iter().map(|(k, v)| format!("{k}\t{}\n", v.replace(['\t', '\r', '\n'], " "))).collect();
    lines.sort();
    crate::settings::write_atomic(&dir.join("texts.txt"), &lines.concat())
}

fn value<'a>(request: &'a str, key: &str) -> Option<&'a str> {
    request.lines().find_map(|l| l.split_once('\t').filter(|(k, _)| *k == key).map(|(_, v)| v))
}

fn age(path: &Path) -> Duration {
    fs::metadata(path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).unwrap_or_default()
}

/// The requests to answer now, each taken by its new name, so another launcher leaves it alone.
fn take(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for path in fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()) {
        match path.extension().and_then(|x| x.to_str()) {
            Some("request") => {}
            Some("taken") if age(&path) > TAKEN => {}
            Some("result" | "png") if age(&path) > RESULT_AGE => {
                let _ = fs::remove_file(&path);
                continue;
            }
            _ => continue,
        }
        let taken = path.with_extension("taken");
        // written anew, so its age counts from now
        let Ok(text) = fs::read(&path) else { continue };
        if (path == taken || fs::rename(&path, &taken).is_ok()) && fs::write(&taken, text).is_ok() {
            out.push(taken);
        }
    }
    out
}

fn answer(target: &Target, outbox: &Path, game_dir: &Path, taken: &Path) -> String {
    let request = String::from_utf8_lossy(&fs::read(taken).unwrap_or_default()).into_owned();
    let png = taken.with_extension("png");
    let picture = fs::metadata(&png).ok().filter(|m| m.len() <= PICTURE_MAX).and_then(|_| fs::read(&png).ok()).and_then(|b| crate::report_picture::small(&b));
    let ask = Ask { text: value(&request, "text").unwrap_or("").to_string(), crash: false, from_game: true, picture };
    // from here the outbox sends it: a launcher that ends now must not make a second report of the request
    let forget = || {
        let _ = fs::remove_file(&png);
        let _ = fs::remove_file(taken);
    };
    match report::make(&ask, game_dir).and_then(|r| report_outbox::send_then(target, outbox, r, forget)) {
        Ok(Outcome::Sent(n)) => format!("sent\t{n}"),
        Ok(Outcome::Kept) => "kept".into(),
        failed => {
            diagnostic!("report: from the game: {failed:?}");
            match crate::logbundle_cmds::save_zip(game_dir, &ask.text) {
                Ok(path) => format!("saved\t{}", path.display()),
                Err(_) => "failed".into(),
            }
        }
    }
}

/// Answers every request in `dir`.
fn serve_in(target: &Target, dir: &Path, outbox: &Path, game_dir: &Path) {
    // `--play` calls this once more as the game ends: it waits for a send of the thread, which would die with the process
    static SERVING: Mutex<()> = Mutex::new(());
    let _one = SERVING.lock().unwrap_or_else(|e| e.into_inner());
    for taken in take(dir) {
        let result = answer(target, outbox, game_dir, &taken);
        let _ = crate::settings::write_atomic(&taken.with_extension("result"), &result);
        let _ = fs::remove_file(taken.with_extension("png"));
        let _ = fs::remove_file(&taken);
    }
}

pub fn serve(game_dir: &Path) {
    if let (Some(target), Some(root)) = (report_config::target(), root()) {
        serve_in(&target, &root.join("game"), &root.join("outbox"), game_dir);
    }
}

/// Looks for the game's requests from now on, and sends what an earlier start could not. Nothing runs in a build that cannot send.
pub fn start(game_dir: impl Fn() -> PathBuf + Send + 'static) {
    let (Some(target), Some(root)) = (report_config::target(), root()) else { return };
    std::thread::spawn(move || {
        let (dir, outbox) = (root.join("game"), root.join("outbox"));
        let mut tried: Option<Instant> = None;
        loop {
            serve_in(&target, &dir, &outbox, &game_dir());
            if tried.is_none_or(|t| t.elapsed() >= RETRY) {
                report_outbox::drain(&target, &outbox);
                tried = Some(Instant::now());
            }
            std::thread::sleep(LOOK);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_is_taken_once_and_old_answers_go() {
        let dir = std::env::temp_dir().join(format!("report-take-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a1.request"), "text\tthe roof: gone\n").unwrap();
        fs::write(dir.join("a1.png"), "x").unwrap();
        fs::write(dir.join("b.tmp"), "half").unwrap();
        fs::write(dir.join("old.result"), "kept").unwrap();
        fs::File::options().write(true).open(dir.join("old.result")).unwrap().set_modified(std::time::SystemTime::now() - 2 * RESULT_AGE).unwrap();
        assert_eq!(take(&dir), [dir.join("a1.taken")]);
        assert_eq!(value(&fs::read_to_string(dir.join("a1.taken")).unwrap(), "text"), Some("the roof: gone"));
        assert!(take(&dir).is_empty() && dir.join("a1.png").is_file() && dir.join("b.tmp").is_file() && !dir.join("old.result").exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
