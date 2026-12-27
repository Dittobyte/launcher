// SPDX-License-Identifier: GPL-3.0-or-later
//! "Save logs for a bug report": one zip a player attaches to a public issue; "Report a bug" (report.rs) sends the same files, cut to
//! size. What goes in (every file optional, a missing one is skipped):
//!
//!   logs/pkp.log, logs/pkp.log.prev..4    the game's logs of the last five launches, newest first (the last 8 MiB of each)
//!   logs/pkp_crash.txt, _freeze, _fatal   the game's crash, freeze and fatal reports, and those of the co-op programs (recompia-world_*,
//!                                         recompia-server_*)
//!   logs/pkp_stderr.txt                   Linux and macOS: the game's stderr of the last launch (game_stderr.rs)
//!   logs/setup.log                        the launcher's setup log
//!   logs/launcher.log, launcher.log.prev  the launcher's own log (launcher_log.rs)
//!   logs/coop-client.log, -2.log, .prev   the co-op game's logs, one per profile that played
//!   logs/coop-server.log                  the server's log, when this PC hosted a world in the last days
//!   settings/pkp.ini                      the game's settings, private values blanked (SECRET_KEYS, commented-out lines too)
//!   system.txt                            launcher version, OS, CPU, RAM, GPUs
//!
//! Never in it: save data, launcher.json (the online salt), profiles.json and the profiles' folders (profiles/<id>/: names, uids and
//! the players' launcher values), the co-op server's player files, and logs of other players' PCs. Everything is passed through `redact`,
//! with what this PC knows to be private (`Private::of`): account and player uids (and the account folder names made from them), profile
//! ids (the start of their uid), the home folder (as `~`), the OS user name and the players' names (whole words), plus anything shaped
//! like a room code, a `PKCOOP1.` invite or an IPv4 or IPv6 address; then through logbundle_people.rs for what the co-op logs say about
//! other players and the world.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use crate::logbundle_people::People;
use crate::zipout::ZipOut;
use crate::{profiles, saveimport};

/// The most of one file that goes in: its end, where the failure is.
pub const MAX_FILE: u64 = 8 << 20;
const REDACTED: &str = "[removed]";
const IP: &str = "[ip]";
const UID: &str = "[uid]";
const USER: &str = "[user]";
const PLAYER: &str = "[player]";
const PROFILE: &str = "[profile]";
/// Ini keys whose value is blanked (substring of the lower-case key, also on a commented-out line), and `uid` or `*_uid` (not `uuid_repair`).
const SECRET_KEYS: [&str; 12] =
    ["password", "token", "secret", "invite", "room_code", "passphrase", "salt", "nickname", "server", "relay", "private_room", "account_id"];
/// Names shorter than this are not cut out of the text: as whole words they would take ordinary words with them.
const MIN_WORD: usize = 3;
/// What the launcher opens from the game folder as reports (play.rs REPORT_FILES), plus the logs of the four launches before
/// (the game keeps five: nxrt log.h `LogOptions::keep_launches`).
const LOGS: [&str; 15] = [
    "pkp.log", "pkp.log.prev", "pkp.log.prev2", "pkp.log.prev3", "pkp.log.prev4", "pkp_crash.txt", "pkp_freeze.txt", "pkp_fatal.txt",
    crate::game_stderr::FILE, "recompia-world_crash.txt", "recompia-world_freeze.txt", "recompia-world_fatal.txt",
    "recompia-server_crash.txt", "recompia-server_freeze.txt", "recompia-server_fatal.txt",
];
/// A server log older than this is from a world this PC no longer hosts.
const SERVER_LOG_AGE: Duration = Duration::from_secs(7 * 24 * 3600);

/// What a bundle must not give away. `Private::of` gathers it from this PC; tests make their own.
#[derive(Default)]
pub struct Private {
    /// Literal text (any case) and what stands in for it: room codes, uids, group ids.
    pub swap: Vec<(String, String)>,
    /// Home folders, replaced (any case, either slash, JSON-escaped too) by `~`.
    pub homes: Vec<String>,
    /// Whole words (any case) and what stands in for them: the OS user name, the players' names.
    pub words: Vec<(String, String)>,
}

impl Private {
    /// Everything this PC knows that a public bug report must not show: the profiles of `game_dir` and the OS user.
    pub fn of(game_dir: &Path) -> Private {
        let mut p = Private::default();
        let uid = |p: &mut Private, u: &str| {
            p.swap.push((u.to_string(), UID.into()));
            if let Some(k) = saveimport::uid_key(u) {
                p.swap.push((k, UID.into())); // the account folder name the runtime makes from it
            }
        };
        for prof in profiles::load(game_dir).profiles {
            // an added profile's id is "p" and the start of its uid, and pkp.ini names its files by it ([play] player_controls)
            if prof.id != profiles::DEFAULT_ID {
                p.swap.push((prof.id.clone(), PROFILE.into()));
            }
            uid(&mut p, &prof.uid);
            uid(&mut p, &prof.net_uid);
            if prof.nickname != profiles::DEFAULT_NICKNAME {
                p.words.push((prof.nickname.clone(), PLAYER.into())); // the default is nobody's name, and a word the logs use
            }
        }
        for k in ["USERPROFILE", "HOME"] {
            if let Ok(h) = std::env::var(k) {
                if let Some(name) = Path::new(&h).file_name().and_then(|n| n.to_str()) {
                    user_word(&mut p, name);
                }
                p.homes.push(h);
            }
        }
        for k in ["USERNAME", "USER", "LOGNAME"] {
            if let Ok(u) = std::env::var(k) {
                user_word(&mut p, &u);
            }
        }
        p
    }
}

/// System user names every machine of a kind shares (SteamOS, Proton's prefix, Linux): nobody's name, and words the logs need
/// ("Steam Deck", the Proton prefix path).
pub const GENERIC_USERS: [&str; 5] = ["deck", "steamuser", "root", "user", "admin"];

fn user_word(p: &mut Private, name: &str) {
    if !GENERIC_USERS.iter().any(|g| g.eq_ignore_ascii_case(name)) {
        p.words.push((name.to_string(), USER.into()));
    }
}

/// The end of `path` (at most `MAX_FILE` bytes, from a line start) as text; None when it is missing or empty.
fn tail_of(path: &Path) -> Option<String> {
    let mut f = File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    let cut = len > MAX_FILE;
    if cut {
        f.seek(SeekFrom::Start(len - MAX_FILE)).ok()?;
    }
    let mut bytes = Vec::new();
    f.read_to_end(&mut bytes).ok()?;
    let mut text = String::from_utf8_lossy(&bytes).into_owned();
    if text.is_empty() {
        return None;
    }
    if cut {
        text = match text.find('\n') {
            Some(i) => text[i + 1..].to_string(),
            None => text,
        };
        text.insert_str(0, "[earlier lines left out]\n");
    }
    Some(text)
}

/// `hay` with every `needle` replaced by `with`, ASCII case ignored; `word`: only where no letter or digit touches it on either side.
fn replace_ci(hay: &str, needle: &str, with: &str, word: bool) -> String {
    if needle.is_empty() {
        return hay.to_string();
    }
    // ASCII lower-casing keeps every byte where it was, so positions in `low` are positions in `hay`
    let low = hay.to_ascii_lowercase();
    let n = needle.to_ascii_lowercase();
    let is_word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric());
    let mut out = String::with_capacity(hay.len());
    let mut at = 0;
    let mut from = 0;
    while let Some(i) = low[from..].find(&n).map(|i| i + from) {
        let end = i + n.len();
        if word && (is_word(hay[..i].chars().next_back()) || is_word(hay[end..].chars().next())) {
            from = i + low[i..].chars().next().map_or(1, |c| c.len_utf8());
            continue;
        }
        out.push_str(&hay[at..i]);
        out.push_str(with);
        at = end;
        from = end;
    }
    out.push_str(&hay[at..]);
    out
}

fn is_room_code(run: &str) -> bool {
    let parts: Vec<&str> = run.split('-').collect();
    parts.len() == 4 && parts.iter().all(|p| p.len() == 4 && p.bytes().all(|b| b.is_ascii_digit() || b.is_ascii_uppercase()))
}

fn is_ipv4(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    parts.len() == 4 && parts.iter().all(|p| (1..=3).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_digit()) && p.parse::<u16>().is_ok_and(|v| v <= 255))
}

/// A run of name characters (letters, digits, `-`, `.`, `_`) without what it must not show: a `PKCOOP1.` invite whole; else each piece
/// between `_` that is an IPv4 address (a trailing `.` aside), and each piece between `.` and `_` that is a room code.
fn clean_run(run: &str, out: &mut String) {
    if run.starts_with("PKCOOP1.") {
        out.push_str(REDACTED);
        return;
    }
    for (i, piece) in run.split('_').enumerate() {
        if i > 0 {
            out.push('_');
        }
        let core = piece.trim_end_matches('.');
        if is_ipv4(core) {
            out.push_str(IP);
            out.push_str(&piece[core.len()..]);
            continue;
        }
        for (j, part) in piece.split('.').enumerate() {
            if j > 0 {
                out.push('.');
            }
            out.push_str(if is_room_code(part) { REDACTED } else { part });
        }
    }
}

/// `run` (letters, digits, `:`, `.`, `%`) when it is an IPv6 address with at least two groups written and a digit (so `::1` and names
/// like `add::face` stay), a zone or a trailing `.` aside, or one trailing `:` (`<address>: timed out`).
fn is_ipv6(run: &str) -> bool {
    let core = run.trim_end_matches('.');
    let core = core.split('%').next().unwrap_or(core);
    let addr = |s: &str| {
        s.matches(':').count() >= 2 && s.parse::<std::net::Ipv6Addr>().is_ok() && s.split(':').filter(|g| !g.is_empty()).count() >= 2
            && s.bytes().any(|b| b.is_ascii_digit())
    };
    addr(core) || (core.ends_with(':') && !core.ends_with("::") && addr(&core[..core.len() - 1]))
}

/// `run` with an IPv6 address in it (is_ipv6) replaced, a trailing `:` or `.` kept.
fn clean_ipv6(run: &str, out: &mut String) {
    if !is_ipv6(run) {
        return out.push_str(run);
    }
    out.push_str(IP);
    let core = run.trim_end_matches('.');
    if core.ends_with(':') && !core.ends_with("::") {
        out.push(':');
    }
    out.push_str(&run[core.len()..]);
}

/// Each run of `text` whose characters pass `keep` given to `f`; the characters between runs are kept.
pub fn by_runs(text: &str, keep: impl Fn(char) -> bool, mut f: impl FnMut(&str, &mut String)) -> String {
    let mut out = String::with_capacity(text.len());
    let mut start = None;
    for (i, c) in text.char_indices() {
        match (keep(c), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                f(&text[s..i], &mut out);
                start = None;
                out.push(c);
            }
            (false, None) => out.push(c),
            (true, Some(_)) => {}
        }
    }
    if let Some(s) = start {
        f(&text[s..], &mut out);
    }
    out
}

/// `text` without what `private` names, and without anything shaped like a room code, an invite or an IP address.
pub fn redact(text: &str, private: &Private) -> String {
    let mut s = text.to_string();
    let mut homes: Vec<String> = private
        .homes
        .iter()
        .filter(|h| h.trim_end_matches(['/', '\\']).len() > 1)
        .flat_map(|h| {
            let h = h.trim_end_matches(['/', '\\']);
            [h.to_string(), h.replace('\\', "/"), h.replace('/', "\\"), h.replace('/', "\\").replace('\\', "\\\\")]
        })
        .collect();
    homes.sort_by_key(|h| std::cmp::Reverse(h.len()));
    for h in &homes {
        s = replace_ci(&s, h, "~", false);
    }
    for (needle, with) in private.swap.iter().filter(|(n, _)| n.len() >= 8) {
        s = replace_ci(&s, needle, with, false);
    }
    for (word, with) in private.words.iter().filter(|(w, _)| w.trim().chars().count() >= MIN_WORD) {
        s = replace_ci(&s, word.trim(), with, true);
    }
    let s = by_runs(&s, |c| c.is_ascii_alphanumeric() || matches!(c, ':' | '.' | '%'), clean_ipv6);
    by_runs(&s, |c| c.is_ascii_alphanumeric() || matches!(c, '-' | '.' | '_'), clean_run)
}

/// An ini with the value of every private key blanked, on commented-out lines (`; password = x`, `# token=`) too. Comments and layout stay.
pub fn redact_ini(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let body = line.trim_start().trim_start_matches([';', '#']).trim_start();
        let lead = &line[..line.len() - body.len()];
        let key = body.split('=').next().unwrap_or("").trim().to_ascii_lowercase();
        if body.contains('=') && (SECRET_KEYS.iter().any(|k| key.contains(k)) || key == "uid" || key.ends_with("_uid")) {
            let eol = &line[line.trim_end_matches(['\r', '\n']).len()..];
            out.push_str(&format!("{}{} = {}{}", lead, body.split('=').next().unwrap_or("").trim_end(), REDACTED, eol));
        } else {
            out.push_str(line);
        }
    }
    out
}

fn modified(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|m| m.modified()).ok()
}

/// The co-op logs below `coop` (the folder with the players' `world-client-save*` folders and `world-servers`): name in the bundle, file.
/// Newest first, numbered, because the folder names hold profile ids and world names.
fn coop_logs(coop: &Path) -> Vec<(String, PathBuf)> {
    let dirs = |at: &Path, prefix: &str, file: &str| {
        let list = std::fs::read_dir(at).into_iter().flatten().flatten();
        let mut found: Vec<(SystemTime, PathBuf)> = list
            .filter(|e| e.file_name().to_string_lossy().starts_with(prefix))
            .filter_map(|e| {
                let log = e.path().join(file);
                Some((modified(&log)?, log))
            })
            .collect();
        found.sort_by_key(|(t, _)| std::cmp::Reverse(*t));
        found
    };
    let mut out = Vec::new();
    for (i, (_, log)) in dirs(coop, "world-client-save", "client.log").into_iter().take(4).enumerate() {
        let n = if i == 0 { String::new() } else { format!("-{}", i + 1) };
        out.push((format!("logs/coop-client{n}.log"), log.clone()));
        out.push((format!("logs/coop-client{n}.log.prev"), log.with_file_name("client.log.prev")));
    }
    let server = dirs(&coop.join("world-servers"), "", "world-server/server.log").into_iter().next();
    if let Some((_, log)) = server.filter(|(t, _)| t.elapsed().unwrap_or_default() < SERVER_LOG_AGE) {
        out.push(("logs/coop-server.log".into(), log));
    }
    out
}

/// One file of a bundle, ready to be shown to others.
pub struct Item {
    pub name: String,
    pub text: String,
    pub modified: Option<SystemTime>,
}

/// Every file there is but system.txt, made fit for others. `launcher`: the folder with the launcher's own log. `coop`: see `coop_logs`.
pub fn collect(game_dir: &Path, launcher: Option<&Path>, coop: Option<&Path>) -> (Vec<Item>, People) {
    let private = Private::of(game_dir);
    let mut files: Vec<(String, PathBuf)> =
        LOGS.iter().copied().chain([crate::setuplog::FILE]).map(|n| (format!("logs/{n}"), game_dir.join(n))).collect();
    if let Some(dir) = launcher {
        files.extend([crate::launcher_log::FILE, crate::launcher_log::PREV].map(|n| (format!("logs/{n}"), dir.join(n))));
    }
    files.extend(coop.map(coop_logs).unwrap_or_default());
    files.push(("settings/pkp.ini".into(), game_dir.join(crate::settings::PKP_INI)));
    let raw: Vec<(String, PathBuf, String)> = files.into_iter().filter_map(|(n, p)| tail_of(&p).map(|t| (n, p, t))).collect();
    let people = People::of(raw.iter().map(|(_, _, t)| t.as_str()));
    let items = raw
        .into_iter()
        .map(|(name, path, text)| {
            let text = if name.starts_with("settings/") { redact_ini(&text) } else { text };
            Item { text: people.cut(&redact(&text, &private)), modified: modified(&path), name }
        })
        .collect();
    (items, people)
}

/// The folder with this install's co-op logs.
pub fn coop_dir(game_dir: &Path) -> Option<PathBuf> {
    crate::world_server::worlds_root(game_dir).parent().map(Path::to_path_buf)
}

/// The finished zip. `system` is the text of system.txt. Fails only when nothing at all could be gathered.
pub fn build(game_dir: &Path, launcher: Option<&Path>, coop: Option<&Path>, system: &str) -> Result<Vec<u8>, String> {
    let (items, people) = collect(game_dir, launcher, coop);
    if items.is_empty() {
        return Err("There are no logs yet. Start the game once, then try again.".into());
    }
    let mut zip = ZipOut::new();
    for item in &items {
        zip.add(&item.name, item.text.as_bytes())?;
    }
    // it may hold the player's own line (logbundle_cmds.rs), so the other players' names go out of it too
    zip.add("system.txt", people.cut(&redact(system, &Private::of(game_dir))).as_bytes())?;
    Ok(zip.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zipout::read_all;
    use std::fs;

    fn temp(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("pkp-logbundle-{}-{}", tag, std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn private() -> Private {
        Private {
            swap: vec![("9999-8888-7777-6666".into(), REDACTED.into()), ("0123456789abcdef0123456789abcdef".into(), UID.into())],
            homes: vec!["C:\\Users\\Testuser".into(), "/home/testuser".into()],
            words: vec![("Testuser".into(), USER.into()), ("Misty".into(), PLAYER.into()), ("Al".into(), PLAYER.into())],
        }
    }

    #[test]
    fn room_codes_and_invites_are_cut_out_by_shape() {
        let p = Private::default();
        let t = redact("join ABCD-0123-WXYZ-4567 and PKCOOP1.abc_DEF-1 ok; room 9999-8888-7777-6666!", &private());
        assert_eq!(t, "join [removed] and [removed] ok; room [removed]!");
        assert_eq!(redact("frame 12-34 v1.2.3", &p), "frame 12-34 v1.2.3");
        // a room code followed by `.` or `_`, or after `_`
        assert_eq!(redact("code ABCD-0123-WXYZ-4567. next", &p), "code [removed]. next");
        assert_eq!(redact("ABCD-0123-WXYZ-4567_x room_ABCD-0123-WXYZ-4567", &p), "[removed]_x room_[removed]");
    }

    #[test]
    fn addresses_are_cut_out_and_look_alikes_stay() {
        let p = Private::default();
        assert_eq!(redact("relay 192.0.2.1:47610, then 198.51.100.7.", &p), "relay [ip]:47610, then [ip].");
        assert_eq!(redact("peer=203.0.113.250_1 at 10:00:00.5", &p), "peer=[ip]_1 at 10:00:00.5");
        assert_eq!(redact("from [2001:db8::17]:47610 and fe80::1%12 or ::ffff:192.0.2.9", &p), "from [[ip]]:47610 and [ip] or [ip]");
        assert_eq!(redact("2001:db8:0:0:1:2:3:4 x", &p), "[ip] x");
        assert_eq!(redact("connect to 2001:db8::1: timed out, then 2001:db8::2.", &p), "connect to [ip]: timed out, then [ip].");
        // not addresses
        for keep in ["pkp::title::open", "12:34:56", "::1 loopback", "v1.2.3", "300.1.2.3", "1.2.3", "std::fs add::face"] {
            assert_eq!(redact(keep, &p), keep);
        }
    }

    #[test]
    fn home_user_ids_and_names_are_cut_out() {
        let t = redact(
            "save C:\\Users\\Testuser\\Saves and c:/users/testuser/x; json \"C:\\\\Users\\\\Testuser\\\\a\"; Z:\\home\\testuser\\g; /mnt/c/Users/TESTUSER/p",
            &private(),
        );
        assert_eq!(t, "save ~\\Saves and ~/x; json \"~\\\\a\"; Z:~\\g; /mnt/c/Users/[user]/p");
        let t = redact("uid 0123456789ABCDEF0123456789ABCDEF player Misty joined; Mistyland, flash, Al, also", &private());
        assert_eq!(t, "uid [uid] player [player] joined; Mistyland, flash, Al, also");
    }

    #[test]
    fn private_ini_values_are_blanked_on_commented_lines_too() {
        let ini = redact_ini(
            "[net]\r\nroom_code = ABCD\r\nrelay = 192.0.2.1\r\n; password = x\r\n# token=\r\npassword=hunter2\r\nserver = auto\r\nuid = 0123\r\nprivate_room = 1\r\n; coop_uid=9\r\n[account]\r\nnickname = Misty\r\nnetwork_account_id = 0011\r\nmode = auto\r\nuuid_repair = 1\r\n; a comment\r\n",
        );
        assert_eq!(
            ini,
            "[net]\r\nroom_code = [removed]\r\nrelay = [removed]\r\n; password = [removed]\r\n# token = [removed]\r\npassword = [removed]\r\nserver = [removed]\r\nuid = [removed]\r\nprivate_room = [removed]\r\n; coop_uid = [removed]\r\n[account]\r\nnickname = [removed]\r\nnetwork_account_id = [removed]\r\nmode = auto\r\nuuid_repair = 1\r\n; a comment\r\n"
        );
    }

    #[test]
    fn the_bundle_has_the_logs_and_no_secrets_or_saves() {
        let game = temp("game");
        let own = "00112233445566778899aabbccddeeff"; // the profile's [account] uid, and the account folder the runtime names after it
        let folder = saveimport::uid_key(own).unwrap();
        fs::write(game.join("pkp.log"), format!("boot\nroom ABCD-EFGH-JKMN-PQRS\nsave {} {}\n", own, folder)).unwrap();
        fs::write(game.join("pkp.ini"), format!("[net]\nroom_code = ABCD-EFGH-JKMN-PQRS\nrelay = 192.0.2.1\n[account]\nuid = {}\n", own)).unwrap();
        fs::create_dir_all(game.join("saves")).unwrap();
        fs::write(game.join("saves").join("slot.dat"), "SAVEDATA").unwrap();
        let own_logs = game.join("launcher");
        fs::create_dir_all(&own_logs).unwrap();
        fs::write(own_logs.join("launcher.log"), format!("uid {}\n", own)).unwrap();
        let zip = build(&game, Some(&own_logs), None, "launcher 1.0\n").unwrap();
        let files = read_all(&zip);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["logs/pkp.log", "logs/launcher.log", "settings/pkp.ini", "system.txt"]);
        let all: String = files.iter().map(|(_, d)| String::from_utf8_lossy(d).into_owned()).collect();
        for secret in ["ABCD-EFGH-JKMN-PQRS", "SAVEDATA", "192.0.2.", own, &folder] {
            assert!(!all.contains(secret), "{}", secret);
        }
        let _ = fs::remove_dir_all(&game);
    }

    #[test]
    fn a_profiles_id_and_uids_are_cut_out() {
        let game = temp("profile-ids");
        let jake = profiles::add(&game, "Jake").unwrap().profiles.last().unwrap().clone();
        profiles::select(&game, &jake.id).unwrap();
        let ini = fs::read_to_string(game.join("pkp.ini")).unwrap();
        assert!(ini.contains(&jake.id));
        let private = Private::of(&game);
        let out = redact(&ini, &private);
        for secret in [jake.id.as_str(), &jake.uid, &jake.net_uid, &jake.uid[..8]] {
            assert!(!out.contains(secret), "{secret}: {out}");
        }
        assert!(out.contains("profiles/[profile]/controls.ini"), "{out}");
        let _ = fs::remove_dir_all(&game);
    }

    #[test]
    fn a_big_log_keeps_its_end_and_nothing_means_an_error() {
        let game = temp("big");
        let line = "0123456789abcdef\n";
        fs::write(game.join("pkp.log"), line.repeat((MAX_FILE as usize / line.len()) + 100) + "LAST\n").unwrap();
        let t = tail_of(&game.join("pkp.log")).unwrap();
        assert!(t.starts_with("[earlier lines left out]\n0123") && t.ends_with("LAST\n") && t.len() <= MAX_FILE as usize + 64);
        let empty = temp("none");
        assert!(build(&empty, None, None, "x").is_err());
        let _ = (fs::remove_dir_all(&game), fs::remove_dir_all(&empty));
    }

    #[test]
    fn coop_logs_go_in_without_the_other_players_and_their_files() {
        let game = temp("coop");
        let uid = "ffeeddccbbaa99887766554433221100";
        let (client, world) = (game.join("world-client-save-pabcdef01"), game.join("world-servers").join("Our Island").join("world-server"));
        fs::create_dir_all(&client).unwrap();
        fs::create_dir_all(&world).unwrap();
        fs::write(client.join("client.log"), "terminal: slot 2 'Brock' waves\n").unwrap();
        fs::write(world.join("server.log"), format!("server: starting 'Our Island'\nserver: Brock (UUID {uid}) joined slot 2 from 192.0.2.7:1\n")).unwrap();
        fs::write(world.join("players.txt"), uid).unwrap();
        let zip = build(&game, None, Some(&game), "x").unwrap();
        let files = read_all(&zip);
        let names: Vec<&str> = files.iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["logs/coop-client.log", "logs/coop-server.log", "system.txt"]);
        let all: String = files.iter().map(|(_, d)| String::from_utf8_lossy(d).into_owned()).collect();
        for secret in ["Brock", "Our Island", uid, "192.0.2.7"] {
            assert!(!all.contains(secret), "{secret}: {all}");
        }
        assert!(all.contains("slot 2 '[player 1]' waves") && all.contains("[player 1] (UUID [uid 1]) joined slot 2 from [ip]:1"), "{all}");
        let _ = fs::remove_dir_all(&game);
    }
}
